use reqwest::header::{self, HeaderMap, HeaderName, HeaderValue};
use reqwest::Url;
use serde::{Deserialize, Serialize};

use crate::{link_refresh, models::DownloadRequest};

pub const SESSION_NEEDED: &str = "Browser session needed; send this link again from the browser";
pub const SESSION_REDIRECT: &str = "Browser session could not follow this redirect";
pub const MEDIA_COOKIES_FAILED: &str = "yt-dlp could not read browser cookies";

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Deserialize, Serialize)]
pub enum CookieBrowser {
    #[default]
    None,
    Chrome,
    Edge,
    Brave,
    Firefox,
}

impl CookieBrowser {
    pub const ALL: [Self; 5] = [
        Self::None,
        Self::Chrome,
        Self::Edge,
        Self::Brave,
        Self::Firefox,
    ];

    pub fn yt_dlp_name(self) -> Option<&'static str> {
        match self {
            Self::None => None,
            Self::Chrome => Some("chrome"),
            Self::Edge => Some("edge"),
            Self::Brave => Some("brave"),
            Self::Firefox => Some("firefox"),
        }
    }
}

#[derive(Deserialize)]
pub struct BrowserDownload {
    url: String,
    page_url: String,
    #[serde(default)]
    title: String,
    #[serde(default)]
    cookie: String,
    #[serde(default)]
    user_agent: String,
    #[serde(default)]
    accept_language: String,
}

#[derive(Clone)]
pub struct BrowserSession {
    target: Url,
    headers: HeaderMap,
}

impl BrowserSession {
    pub fn allows(&self, url: &Url) -> bool {
        self.target.origin() == url.origin()
            && self.target.path() == url.path()
            && url.username().is_empty()
            && url.password().is_none()
    }

    pub fn headers(&self, custom_user_agent: bool) -> HeaderMap {
        let mut headers = self.headers.clone();
        if custom_user_agent {
            headers.remove(header::USER_AGENT);
        }
        headers
    }
}

impl BrowserDownload {
    pub fn into_download(self, origin: &str) -> Option<(DownloadRequest, BrowserSession)> {
        let target = link_refresh::web_url(&self.url)?;
        let page = link_refresh::web_url(&self.page_url)?;
        if target.origin() != page.origin() || !secure_target(&target) {
            return None;
        }

        let mut headers = HeaderMap::new();
        insert_header(&mut headers, header::COOKIE, &self.cookie, 16 * 1024)?;
        insert_header(&mut headers, header::USER_AGENT, &self.user_agent, 1024)?;
        insert_header(
            &mut headers,
            header::ACCEPT_LANGUAGE,
            &self.accept_language,
            256,
        )?;
        insert_header(&mut headers, header::REFERER, page.as_str(), 8192)?;
        let request = DownloadRequest {
            url: target.as_str().to_owned(),
            page_url: page.as_str().to_owned(),
            referer: page.into(),
            mode: "Direct File (8x)".into(),
            title: self.title.chars().take(255).collect(),
            extension_origin: origin.to_owned(),
            ..Default::default()
        };
        Some((request, BrowserSession { target, headers }))
    }
}

fn secure_target(url: &Url) -> bool {
    url.scheme() == "https"
        || url.host_str().is_some_and(|host| {
            host == "localhost"
                || host == "[::1]"
                || host
                    .parse::<std::net::Ipv4Addr>()
                    .is_ok_and(|ip| ip.is_loopback())
        })
}

fn insert_header(
    headers: &mut HeaderMap,
    name: HeaderName,
    value: &str,
    limit: usize,
) -> Option<()> {
    if value.len() > limit {
        return None;
    }
    if !value.is_empty() {
        let mut value = HeaderValue::from_str(value).ok()?;
        if name == header::COOKIE || name == header::REFERER {
            value.set_sensitive(true);
        }
        headers.insert(name, value);
    }
    Some(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn request(url: &str, page_url: &str) -> BrowserDownload {
        BrowserDownload {
            url: url.into(),
            page_url: page_url.into(),
            title: String::new(),
            cookie: "fixture=example".into(),
            user_agent: "Test Browser".into(),
            accept_language: "en".into(),
        }
    }

    #[test]
    fn browser_headers_are_scoped_to_a_single_origin_and_path() {
        let (download, session) = request(
            "https://example.test/file?sig=old",
            "https://example.test/page",
        )
        .into_download("test-extension")
        .unwrap();
        assert!(session.allows(&Url::parse("https://example.test/file?sig=new").unwrap()));
        assert!(!session.allows(&Url::parse("https://example.test/other").unwrap()));
        assert!(!session.allows(&Url::parse("http://example.test/file").unwrap()));
        assert!(session
            .headers(false)
            .get(header::COOKIE)
            .unwrap()
            .is_sensitive());
        assert!(session.headers(true).get(header::USER_AGENT).is_none());
        assert!(!serde_json::to_string(&download)
            .unwrap()
            .contains("fixture=example"));
    }

    #[test]
    fn rejects_cross_origin_http_and_malformed_cookie_input() {
        assert!(
            request("https://example.test/file", "https://other.test/page")
                .into_download("ext")
                .is_none()
        );
        assert!(
            request("http://example.test/file", "http://example.test/page")
                .into_download("ext")
                .is_none()
        );
        let mut invalid = request("https://example.test/file", "https://example.test/page");
        invalid.cookie.push_str("\r\nInjected: test");
        assert!(invalid.into_download("ext").is_none());
    }
}
