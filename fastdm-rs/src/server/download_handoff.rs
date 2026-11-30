use std::{sync::Arc, time::Duration};

use axum::http::{header, HeaderMap, StatusCode};
use reqwest::Response;
use serde::Deserialize;

use crate::{
    categories::valid_component, link_refresh::web_url, manager::DownloadManager,
    models::DownloadRequest, network_settings,
};

#[derive(Deserialize)]
pub(super) struct DownloadHandoff {
    url: String,
    filename: String,
    #[serde(default)]
    referer: String,
    mime: String,
    size: Option<u64>,
    etag: Option<String>,
    disposition: Option<String>,
}

impl DownloadHandoff {
    pub(super) async fn accept(
        self,
        manager: Arc<DownloadManager>,
        extension_origin: &str,
    ) -> Result<String, StatusCode> {
        if !valid_component(&self.filename)
            || self.filename.encode_utf16().count() > 255
            || !self.has_evidence()
        {
            return Err(StatusCode::BAD_REQUEST);
        }
        let url = web_url(&self.url).ok_or(StatusCode::BAD_REQUEST)?;
        let page = web_url(&self.referer).map(String::from).unwrap_or_default();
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
            request = request.header(header::REFERER, &page);
        }

        let response = tokio::time::timeout(Duration::from_secs(4), request.send())
            .await
            .map_err(|_| StatusCode::GATEWAY_TIMEOUT)?
            .map_err(|_| StatusCode::BAD_GATEWAY)?;

        if !self.matches_response(&response) {
            return Err(StatusCode::CONFLICT);
        }
        // Leave the browser in control if the desktop cannot create its destination.
        let request = DownloadRequest {
            url: url.into(),
            title: self.filename.clone(),
            filename_hint: Some(self.filename),
            mode: "Direct File (8x)".into(),
            referer: page.clone(),
            page_url: page,
            extension_origin: extension_origin.into(),
            ..Default::default()
        };
        manager
            .enqueue_captured_download(request, response)
            .await
            .map_err(|_| StatusCode::CONFLICT)
    }

    fn has_evidence(&self) -> bool {
        !self.mime.is_empty()
            && (self.size.is_some_and(|size| size > 0)
                || self.etag.as_ref().is_some_and(|value| !value.is_empty())
                || self
                    .disposition
                    .as_ref()
                    .is_some_and(|value| !value.is_empty()))
    }

    fn matches_response(&self, response: &Response) -> bool {
        response.status() == StatusCode::OK
            && self.matches_headers(response.headers(), response.content_length())
    }

    fn matches_headers(&self, headers: &HeaderMap, length: Option<u64>) -> bool {
        let get = |name| headers.get(name).and_then(|value| value.to_str().ok());
        let Some(mime) = get(header::CONTENT_TYPE)
            .and_then(|value| value.split(';').next())
            .map(str::trim)
        else {
            return false;
        };
        let disposition = get(header::CONTENT_DISPOSITION);
        let rotating_name =
            installer_mime(&self.mime)
                && installer_mime(mime)
                && self.disposition.as_deref().zip(disposition).is_some_and(
                    |(observed, received)| {
                        same_installer_attachment(&self.filename, observed, received)
                    },
                );

        (self.mime.eq_ignore_ascii_case(mime) || rotating_name)
            && self.size.is_none_or(|size| length == Some(size))
            && self
                .etag
                .as_deref()
                .is_none_or(|etag| get(header::ETAG) == Some(etag))
            && self
                .disposition
                .as_deref()
                .is_none_or(|expected| disposition == Some(expected) || rotating_name)
    }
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

fn same_installer_attachment(filename: &str, observed: &str, received: &str) -> bool {
    // Some CDNs attach a new reference to the same installer filename on every GET.
    fn installer_name(filename: &str) -> Option<&str> {
        if !valid_component(filename) {
            return None;
        }
        let (stem, extension) = filename.rsplit_once('.')?;
        let (base, suffix) = stem.rsplit_once('_')?;
        let rotating_suffix = (6..=16).contains(&suffix.len())
            && suffix.contains('-')
            && suffix.bytes().any(|byte| byte.is_ascii_alphabetic())
            && suffix
                .bytes()
                .all(|byte| byte.is_ascii_alphanumeric() || byte == b'-');
        (extension.eq_ignore_ascii_case("exe") && !base.is_empty() && rotating_suffix)
            .then_some(base)
    }

    let Some(base) = installer_name(filename) else {
        return false;
    };
    [observed, received].iter().all(|disposition| {
        attachment_filename(disposition)
            .as_deref()
            .and_then(installer_name)
            .is_some_and(|name| base.eq_ignore_ascii_case(name))
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn accepts_chunked_installer_with_a_rotating_attachment_name() {
        let handoff = DownloadHandoff {
            url: "https://cdn.example.test/download/78.814".into(),
            filename: "inert-tool_KQu-4y5.exe".into(),
            referer: String::new(),
            mime: "application/x-msdownload".into(),
            size: None,
            etag: None,
            disposition: Some("attachment; filename*=UTF-8''inert-tool_KQu-4y5.exe".into()),
        };
        let mut headers = HeaderMap::new();
        headers.insert(
            header::CONTENT_TYPE,
            "application/octet-stream".parse().unwrap(),
        );
        headers.insert(
            header::CONTENT_DISPOSITION,
            "attachment; filename*=UTF-8''inert-tool_YZVc9-9.exe"
                .parse()
                .unwrap(),
        );
        assert!(handoff.matches_headers(&headers, None));
        headers.insert(header::CONTENT_TYPE, "text/html".parse().unwrap());
        assert!(!handoff.matches_headers(&headers, None));
        headers.insert(
            header::CONTENT_TYPE,
            "application/octet-stream".parse().unwrap(),
        );
        headers.insert(
            header::CONTENT_DISPOSITION,
            "attachment; filename=other-tool_YZVc9-9.exe"
                .parse()
                .unwrap(),
        );
        assert!(!handoff.matches_headers(&headers, None));
    }
}
