use std::{sync::Arc, time::Duration};

use axum::http::{header, StatusCode};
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
        let headers = response.headers();
        let get = |name| headers.get(name).and_then(|value| value.to_str().ok());
        response.status() == StatusCode::OK
            && get(header::CONTENT_TYPE)
                .and_then(|value| value.split(';').next())
                .is_some_and(|mime| self.mime.eq_ignore_ascii_case(mime.trim()))
            && self
                .size
                .is_none_or(|size| response.content_length() == Some(size))
            && self
                .etag
                .as_deref()
                .is_none_or(|etag| get(header::ETAG) == Some(etag))
            && self
                .disposition
                .as_deref()
                .is_none_or(|value| get(header::CONTENT_DISPOSITION) == Some(value))
    }
}
