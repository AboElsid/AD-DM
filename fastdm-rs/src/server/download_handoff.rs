use std::{sync::Arc, time::Duration};

use axum::http::{header, StatusCode};
use reqwest::Response;
use serde::Deserialize;

use crate::{
    categories::valid_component, link_refresh::web_url, manager::DownloadManager,
    models::DownloadRequest, network_settings,
};

#[derive(Deserialize)]
pub(super) struct DirectDownloadLink {
    url: String,
    referer: Option<String>,
    filename: Option<String>,
    #[serde(default)]
    explicit: bool,
    browser_mime: Option<String>,
    browser_size: Option<u64>,
    browser_user_agent: Option<String>,
}

impl DirectDownloadLink {
    pub(super) async fn accept(
        self,
        manager: Arc<DownloadManager>,
        origin: &str,
    ) -> Result<String, StatusCode> {
        let url = web_url(&self.url).ok_or(StatusCode::BAD_REQUEST)?;
        let page = self
            .referer
            .as_deref()
            .and_then(web_url)
            .map(String::from)
            .unwrap_or_default();
        let (response, size_hint) = fetch_download(
            &manager,
            url.clone(),
            &page,
            self.browser_user_agent.as_deref(),
        )
        .await?;
        if let (Some(expected), Some(actual)) = (self.browser_size, response.content_length()) {
            if expected != actual {
                return Err(StatusCode::CONFLICT);
            }
        }
        let name = direct_link_filename(
            &response,
            self.filename.as_deref(),
            self.explicit,
            self.browser_mime.as_deref(),
        )
        .ok_or(StatusCode::UNSUPPORTED_MEDIA_TYPE)?;
        stage_download(manager, url, page, name, origin, response, size_hint).await
    }
}

fn direct_link_filename(
    response: &Response,
    hint: Option<&str>,
    explicit: bool,
    browser_mime: Option<&str>,
) -> Option<String> {
    if response.status() != StatusCode::OK {
        return None;
    }
    let headers = response.headers();
    let mime = headers
        .get(header::CONTENT_TYPE)
        .and_then(|value| value.to_str().ok())
        .unwrap_or_default()
        .split(';')
        .next()
        .unwrap_or_default()
        .trim()
        .to_ascii_lowercase();
    let disposition = headers
        .get(header::CONTENT_DISPOSITION)
        .and_then(|value| value.to_str().ok());
    let attached = disposition
        .and_then(|value| value.split(';').next())
        .is_some_and(|value| value.trim().eq_ignore_ascii_case("attachment"));
    let binary = installer_mime(&mime)
        || matches!(
            mime.as_str(),
            "application/zip"
                | "application/gzip"
                | "application/x-gzip"
                | "application/x-7z-compressed"
                | "application/vnd.rar"
                | "application/x-rar-compressed"
                | "application/x-tar"
                | "application/x-iso9660-image"
                | "application/x-msi"
                | "application/vnd.android.package-archive"
                | "application/zstd"
                | "application/x-bzip2"
        );
    let explicitly_requested_file = explicit
        && (matches!(
            mime.as_str(),
            "application/pdf" | "text/plain" | "text/csv" | "application/json"
        ) || ["image/", "audio/", "video/"]
            .iter()
            .any(|prefix| mime.starts_with(prefix)));
    if let Some(expected) = browser_mime {
        let expected = expected.split(';').next().unwrap_or_default().trim();
        if (!expected.is_empty() && !mime.eq_ignore_ascii_case(expected))
            || (!attached
                && (mime.is_empty()
                    || matches!(mime.as_str(), "text/html" | "application/xhtml+xml")))
        {
            return None;
        }
    } else if !attached && !binary && !explicitly_requested_file {
        return None;
    }
    let url_name = response
        .url()
        .path_segments()?
        .next_back()
        .and_then(|value| {
            percent_encoding::percent_decode_str(value)
                .decode_utf8()
                .ok()
        });
    disposition
        .and_then(attachment_filename)
        .filter(|name| valid_download_name(name))
        .or_else(|| {
            hint.filter(|name| valid_download_name(name))
                .map(str::to_owned)
        })
        .or_else(|| {
            url_name
                .filter(|name| valid_download_name(name))
                .map(|name| name.into_owned())
        })
}

fn valid_download_name(name: &str) -> bool {
    valid_component(name) && name.encode_utf16().count() <= 255
}

async fn fetch_download(
    manager: &DownloadManager,
    url: reqwest::Url,
    page: &str,
    user_agent: Option<&str>,
) -> Result<(Response, Option<u64>), StatusCode> {
    let settings = manager.get_settings();
    let client = network_settings::client_builder(&settings)
        .and_then(|builder| {
            // Chrome supplies the resolved URL. A new redirect may point to a login page.
            builder
                .redirect(reqwest::redirect::Policy::none())
                .build()
                .map_err(|_| ())
        })
        .map_err(|_| StatusCode::SERVICE_UNAVAILABLE)?;
    let mut request = client
        .get(url.clone())
        .header(header::ACCEPT_ENCODING, "identity");
    if !page.is_empty() {
        request = request.header(header::REFERER, page);
    }

    if settings.custom_user_agent.trim().is_empty() {
        if let Some(agent) = user_agent.filter(|agent| !agent.is_empty() && agent.len() <= 512) {
            request = request.header(header::USER_AGENT, agent);
        }
    }

    let probe = request.try_clone();
    let response = tokio::time::timeout(Duration::from_secs(4), request.send())
        .await
        .map_err(|_| StatusCode::GATEWAY_TIMEOUT)?
        .map_err(|_| StatusCode::BAD_GATEWAY)?;
    let size_hint = if response.status() == StatusCode::OK && response.content_length().is_none() {
        if let Some(probe) = probe {
            tokio::time::timeout(
                Duration::from_millis(900),
                probe.header(header::RANGE, "bytes=0-0").send(),
            )
            .await
            .ok()
            .and_then(Result::ok)
            .and_then(|probe| range_size_hint(&response, &probe))
        } else {
            None
        }
    } else {
        None
    };
    Ok((response, size_hint))
}

fn range_size_hint(response: &Response, probe: &Response) -> Option<u64> {
    if probe.status() != StatusCode::PARTIAL_CONTENT
        || [header::CONTENT_TYPE, header::ETAG, header::LAST_MODIFIED]
            .iter()
            .any(|name| response.headers().get(name) != probe.headers().get(name))
    {
        return None;
    }
    let value = probe.headers().get(header::CONTENT_RANGE)?.to_str().ok()?;
    let (start, end, total) = crate::engines::direct::parse_content_range(value)?;
    (start == 0 && end == 0 && total > 0).then_some(total)
}

async fn stage_download(
    manager: Arc<DownloadManager>,
    url: reqwest::Url,
    page: String,
    filename: String,
    origin: &str,
    response: Response,
    size_hint: Option<u64>,
) -> Result<String, StatusCode> {
    let request = DownloadRequest {
        url: url.into(),
        title: filename.clone(),
        filename_hint: Some(filename),
        mode: "Direct File (8x)".into(),
        referer: page.clone(),
        page_url: page,
        extension_origin: origin.into(),
        ..Default::default()
    };
    manager
        .enqueue_captured_download(request, response, size_hint)
        .await
        .map_err(|_| StatusCode::CONFLICT)
}

fn installer_mime(mime: &str) -> bool {
    [
        "application/octet-stream",
        "application/x-msdownload",
        "application/vnd.microsoft.portable-executable",
    ]
    .iter()
    .any(|known| mime.eq_ignore_ascii_case(known))
}

fn attachment_filename(disposition: &str) -> Option<String> {
    let mut parts = disposition.split(';');
    if !parts.next()?.trim().eq_ignore_ascii_case("attachment") {
        return None;
    }
    let mut filename = None;
    for (key, value) in parts.filter_map(|part| part.split_once('=')) {
        let key = key.trim();
        let value = value.trim();
        if key.eq_ignore_ascii_case("filename*") {
            if let Some((charset, rest)) = value.split_once('\'') {
                if charset.eq_ignore_ascii_case("UTF-8") {
                    if let Some((_, encoded)) = rest.split_once('\'') {
                        if let Ok(name) =
                            percent_encoding::percent_decode_str(encoded).decode_utf8()
                        {
                            return Some(name.into_owned());
                        }
                    }
                }
            }
        } else if key.eq_ignore_ascii_case("filename") {
            filename = Some(value.trim_matches('"').to_owned());
        }
    }
    filename
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn size_hint_uses_only_a_matching_single_byte_range() {
        let url = reqwest::Url::parse("https://example.test/file").unwrap();
        let response: Response = axum::http::Response::builder()
            .header(header::CONTENT_TYPE, "video/webm")
            .header(header::ETAG, "\"same\"")
            .body(reqwest::Body::from("stream"))
            .unwrap()
            .into();
        let probe = |range, etag| -> Response {
            use reqwest::ResponseBuilderExt;
            axum::http::Response::builder()
                .url(url.clone())
                .status(StatusCode::PARTIAL_CONTENT)
                .header(header::CONTENT_TYPE, "video/webm")
                .header(header::ETAG, etag)
                .header(header::CONTENT_RANGE, range)
                .body(reqwest::Body::from("x"))
                .unwrap()
                .into()
        };
        assert_eq!(
            range_size_hint(&response, &probe("bytes 0-0/54577976", "\"same\"")),
            Some(54577976)
        );
        assert_eq!(
            range_size_hint(&response, &probe("bytes 0-0/54577976", "\"other\"")),
            None
        );
        assert_eq!(
            range_size_hint(&response, &probe("bytes 1-1/54577976", "\"same\"")),
            None
        );
    }

    #[tokio::test]
    async fn direct_link_preflight_distinguishes_a_file_from_an_html_page() {
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let base = format!("http://{}", listener.local_addr().unwrap());
        let routes = axum::Router::new()
            .route(
                "/100MB.bin",
                axum::routing::get(|| async {
                    (
                        [(header::CONTENT_TYPE, "application/octet-stream")],
                        "fixture",
                    )
                }),
            )
            .route(
                "/login.zip",
                axum::routing::get(|| async { axum::response::Html("Sign in") }),
            )
            .route(
                "/file-download/796",
                axum::routing::get(|| async {
                    (
                        [
                            (header::CONTENT_TYPE, "video/webm"),
                            (
                                header::CONTENT_DISPOSITION,
                                "attachment; filename=50mb.webm",
                            ),
                        ],
                        "fixture",
                    )
                }),
            )
            .route(
                "/report.pdf",
                axum::routing::get(|| async {
                    ([(header::CONTENT_TYPE, "application/pdf")], "fixture")
                }),
            );
        let server = tokio::spawn(async { axum::serve(listener, routes).await.unwrap() });
        let client = reqwest::Client::builder().no_proxy().build().unwrap();
        for (path, explicit, browser_mime, expected) in [
            ("/100MB.bin", false, None, Some("100MB.bin")),
            ("/login.zip", true, None, None),
            ("/report.pdf", true, None, Some("report.pdf")),
            ("/report.pdf", false, None, None),
            (
                "/report.pdf",
                false,
                Some("application/pdf"),
                Some("report.pdf"),
            ),
            (
                "/file-download/796",
                false,
                Some("video/webm"),
                Some("50mb.webm"),
            ),
            ("/login.zip", false, Some("video/webm"), None),
            ("/login.zip", false, Some("text/html"), None),
        ] {
            let response = client.get(format!("{base}{path}")).send().await.unwrap();
            assert_eq!(
                direct_link_filename(&response, None, explicit, browser_mime).as_deref(),
                expected
            );
        }
        server.abort();
    }
}
