use std::collections::{HashMap, HashSet};
use std::path::Path;
use std::time::Duration;

use futures_util::{stream, StreamExt};
use percent_encoding::percent_decode_str;
use reqwest::{header, Client, Url};
use scraper::{Html, Selector};

use crate::models::{AppSettings, DownloadRequest};
use crate::{categories, link_refresh, network_settings};

const MAX_PAGE_BYTES: usize = 4 * 1024 * 1024;

#[derive(Debug, Clone, Copy)]
pub enum ScanError {
    InvalidUrl,
    NetworkSettings,
    Fetch,
    PageTooLarge,
}

struct Candidate {
    url: Url,
    name: Option<String>,
    download: bool,
}

pub struct LinkedFile {
    pub url: Url,
    pub name: String,
    pub bytes: Option<u64>,
}

pub struct ScanResult {
    pub page: Url,
    pub files: Vec<LinkedFile>,
}

impl LinkedFile {
    pub fn request(&self, page: &Url) -> DownloadRequest {
        DownloadRequest {
            url: self.url.as_str().to_owned(),
            mode: "Direct File (8x)".into(),
            title: self.name.clone(),
            filename_hint: Some(self.name.clone()),
            referer: if page.origin() == self.url.origin() {
                page.as_str().to_owned()
            } else {
                String::new()
            },
            page_url: page.as_str().to_owned(),
            ..Default::default()
        }
    }
}

pub async fn scan(input: &str, settings: &AppSettings) -> Result<ScanResult, ScanError> {
    let url = link_refresh::web_url(input.trim()).ok_or(ScanError::InvalidUrl)?;
    let client = network_settings::client_builder(settings)
        .map_err(|_| ScanError::NetworkSettings)?
        .referer(false)
        .timeout(Duration::from_secs(20))
        .build()
        .map_err(|_| ScanError::NetworkSettings)?;
    let mut response = client
        .get(url)
        .send()
        .await
        .map_err(|_| ScanError::Fetch)?
        .error_for_status()
        .map_err(|_| ScanError::Fetch)?;
    let page = response.url().clone();
    if response
        .content_length()
        .is_some_and(|len| len > MAX_PAGE_BYTES as u64)
    {
        return Err(ScanError::PageTooLarge);
    }
    let mut data = Vec::new();
    while let Some(chunk) = response.chunk().await.map_err(|_| ScanError::Fetch)? {
        if data.len() + chunk.len() > MAX_PAGE_BYTES {
            return Err(ScanError::PageTooLarge);
        }
        data.extend_from_slice(&chunk);
    }
    let candidates = parse_links(&String::from_utf8_lossy(&data), &page);
    let files = stream::iter(candidates)
        .map(|candidate| inspect(&client, &page, candidate))
        .buffered(6)
        .filter_map(std::future::ready)
        .collect()
        .await;
    Ok(ScanResult { page, files })
}

fn parse_links(source: &str, page: &Url) -> Vec<Candidate> {
    let html = Html::parse_document(source);
    let base_selector = Selector::parse("base[href]").expect("static selector");
    let anchor_selector = Selector::parse("a[href], area[href]").expect("static selector");
    let base = html
        .select(&base_selector)
        .next()
        .and_then(|element| element.value().attr("href"))
        .and_then(|href| page.join(href).ok())
        .and_then(|url| link_refresh::web_url(url.as_str()))
        .unwrap_or_else(|| page.clone());
    let mut seen = HashMap::<Url, usize>::new();
    let mut links: Vec<Candidate> = Vec::new();
    for element in html.select(&anchor_selector) {
        let attrs = element.value();
        let Some(href) = attrs
            .attr("href")
            .map(str::trim)
            .filter(|href| !href.is_empty() && !href.starts_with('#'))
        else {
            continue;
        };
        let Some(url) = base
            .join(href)
            .ok()
            .and_then(|url| link_refresh::web_url(url.as_str()))
        else {
            continue;
        };
        if &url == page {
            continue;
        }
        let download = attrs.attr("download");
        let name = download.and_then(valid_name);
        if let Some(&index) = seen.get(&url) {
            let prior = &mut links[index];
            prior.download |= download.is_some();
            if prior.name.is_none() {
                prior.name = name;
            }
        } else {
            seen.insert(url.clone(), links.len());
            links.push(Candidate {
                url,
                name,
                download: download.is_some(),
            });
        }
    }
    links
}

async fn inspect(client: &Client, page: &Url, candidate: Candidate) -> Option<LinkedFile> {
    let url = candidate.url;
    let path_name = url
        .path_segments()
        .and_then(|mut parts| parts.next_back())
        .and_then(|name| valid_name(&percent_decode_str(name).decode_utf8_lossy()));
    let likely_file = candidate.download || path_name.as_deref().is_some_and(has_file_extension);

    // Probe extensionless links from this site. A cross-site link needs a file cue.
    if !likely_file
        && (url.origin() != page.origin() || path_name.as_deref().is_some_and(is_page_extension))
    {
        return None;
    }
    let mut bytes = None;
    let mut name = candidate.name;
    let mut is_file = likely_file;
    if let Ok(response) = client
        .head(url.clone())
        .timeout(Duration::from_secs(5))
        .send()
        .await
    {
        if response.status().is_success() {
            let headers = response.headers();
            let content_type = headers
                .get(header::CONTENT_TYPE)
                .and_then(|value| value.to_str().ok())
                .and_then(|value| value.split(';').next())
                .unwrap_or("")
                .trim()
                .to_ascii_lowercase();
            let disposition = headers
                .get(header::CONTENT_DISPOSITION)
                .and_then(|value| value.to_str().ok())
                .unwrap_or("");
            let attached = disposition
                .split(';')
                .next()
                .is_some_and(|kind| kind.trim().eq_ignore_ascii_case("attachment"));
            if matches!(content_type.as_str(), "text/html" | "application/xhtml+xml") && !attached {
                return None;
            }
            is_file |= attached
                || ["video/", "audio/", "image/"]
                    .iter()
                    .any(|kind| content_type.starts_with(kind))
                || matches!(
                    content_type.as_str(),
                    "application/octet-stream"
                        | "application/pdf"
                        | "application/zip"
                        | "text/plain"
                        | "text/csv"
                );
            name = name.or_else(|| disposition_name(disposition));
            bytes = headers
                .get(header::CONTENT_LENGTH)
                .and_then(|value| value.to_str().ok())
                .and_then(|value| value.parse().ok());
        }
    }
    is_file.then(|| LinkedFile {
        url,
        name: name
            .or(path_name)
            .unwrap_or_else(|| "downloaded_file".into()),
        bytes,
    })
}

fn valid_name(name: &str) -> Option<String> {
    let name = name.trim();
    (name.chars().count() <= 255 && categories::valid_component(name)).then(|| name.to_owned())
}

fn disposition_name(header: &str) -> Option<String> {
    let mut fallback = None;
    for part in header.split(';').skip(1) {
        let Some((key, value)) = part.trim().split_once('=') else {
            continue;
        };
        if key.eq_ignore_ascii_case("filename*") {
            if let Some((encoding, rest)) = value.trim().split_once('\'') {
                if encoding.eq_ignore_ascii_case("utf-8") {
                    if let Some((_, encoded)) = rest.split_once('\'') {
                        if let Ok(decoded) = percent_decode_str(encoded).decode_utf8() {
                            if let Some(name) = valid_name(&decoded) {
                                return Some(name);
                            }
                        }
                    }
                }
            }
        } else if key.eq_ignore_ascii_case("filename") {
            fallback = valid_name(value.trim().trim_matches('"'));
        }
    }
    fallback
}

fn extension(name: &str) -> Option<&str> {
    Path::new(name).extension().and_then(|ext| ext.to_str())
}

fn is_page_extension(name: &str) -> bool {
    extension(name).is_some_and(|ext| {
        matches!(
            ext.to_ascii_lowercase().as_str(),
            "htm" | "html" | "xhtml" | "php" | "asp" | "aspx" | "jsp" | "cfm" | "cgi"
        )
    })
}

fn has_file_extension(name: &str) -> bool {
    extension(name).is_some_and(|ext| !ext.is_empty()) && !is_page_extension(name)
}

pub fn matches_filter(
    file: &LinkedFile,
    extensions: &HashSet<String>,
    min: u64,
    max: u64,
    pattern: Option<&regex::Regex>,
) -> bool {
    if !extensions.is_empty()
        && !extension(&file.name).is_some_and(|ext| extensions.contains(&ext.to_ascii_lowercase()))
    {
        return false;
    }
    if (min != 0 || max != 0)
        && !file
            .bytes
            .is_some_and(|size| size >= min && (max == 0 || size <= max))
    {
        return false;
    }
    pattern
        .is_none_or(|pattern| pattern.is_match(&file.name) || pattern.is_match(file.url.as_str()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn extracts_unique_http_links_with_html_base_and_download_name() {
        let page = Url::parse("https://example.test/index.html").unwrap();
        let links = parse_links(
            r##"<base href="/assets/">
          <a href="report?id=1&amp;v=2">Report</a><a href="report?id=1&amp;v=2#top" download="Report.pdf">Copy</a>
          <a href="//files.example.test/bundle.zip">Bundle</a><a href="#x">Anchor</a>
          <a href="javascript:void(0)">Script</a><a href="file:///secret">File</a>"##,
            &page,
        );
        assert_eq!(links.len(), 2);
        assert_eq!(
            links[0].url.as_str(),
            "https://example.test/assets/report?id=1&v=2"
        );
        assert!(links[0].download);
        assert_eq!(links[0].name.as_deref(), Some("Report.pdf"));
        assert_eq!(
            links[1].url.as_str(),
            "https://files.example.test/bundle.zip"
        );
    }

    #[test]
    fn validates_names_and_combines_extension_size_and_regex_filters() {
        let name =
            disposition_name("attachment; filename=old.pdf; filename*=UTF-8''R%C3%A9sum%C3%A9.pdf")
                .unwrap();
        assert_eq!(name, "Résumé.pdf");
        assert!(disposition_name("attachment; filename=../elsewhere").is_none());
        let file = LinkedFile {
            url: Url::parse("https://example.test/report").unwrap(),
            name,
            bytes: Some(2048),
        };
        let extensions = HashSet::from(["pdf".to_string()]);
        let pattern = regex::Regex::new("report$").unwrap();
        assert!(matches_filter(
            &file,
            &extensions,
            1024,
            2048,
            Some(&pattern)
        ));
        assert!(!matches_filter(&file, &extensions, 4096, 0, Some(&pattern)));
    }
}
