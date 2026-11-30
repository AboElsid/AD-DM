use std::collections::HashSet;
use std::fs::File;
use std::io::Read;
use std::path::PathBuf;
use std::sync::LazyLock;

use crate::models::MAX_BATCH_LINKS;

pub const IMPORT_LIMIT_BYTES: usize = 2 * 1024 * 1024;

pub enum ImportSource {
    File(PathBuf),
    Text(String),
}

#[derive(Debug, Clone, Copy)]
pub enum ImportError {
    Unsupported,
    Unreadable,
    Large,
    InvalidText,
    Empty,
    TooMany,
}

pub fn read_links(sources: Vec<ImportSource>) -> Result<Vec<String>, ImportError> {
    let mut links = Vec::new();
    let mut seen = HashSet::new();
    for source in sources {
        match source {
            ImportSource::File(path) => {
                let extension = path
                    .extension()
                    .and_then(|ext| ext.to_str())
                    .unwrap_or("")
                    .to_ascii_lowercase();
                if !matches!(extension.as_str(), "txt" | "csv" | "url") {
                    return Err(ImportError::Unsupported);
                }
                let file = File::open(path).map_err(|_| ImportError::Unreadable)?;
                let mut data = Vec::new();
                file.take((IMPORT_LIMIT_BYTES + 1) as u64)
                    .read_to_end(&mut data)
                    .map_err(|_| ImportError::Unreadable)?;
                let text = decode(&data)?;
                collect(&text, extension == "csv", &mut links, &mut seen)?;
            }
            ImportSource::Text(text) => {
                if text.len() > IMPORT_LIMIT_BYTES {
                    return Err(ImportError::Large);
                }
                collect(&text, false, &mut links, &mut seen)?;
            }
        }
    }
    if links.is_empty() {
        Err(ImportError::Empty)
    } else {
        Ok(links)
    }
}

fn decode(bytes: &[u8]) -> Result<String, ImportError> {
    if bytes.len() > IMPORT_LIMIT_BYTES {
        return Err(ImportError::Large);
    }
    if let Some(data) = bytes
        .strip_prefix(&[0xff, 0xfe])
        .or_else(|| bytes.strip_prefix(&[0xfe, 0xff]))
    {
        if data.len() % 2 != 0 {
            return Err(ImportError::InvalidText);
        }
        let utf16: Vec<_> = data
            .chunks_exact(2)
            .map(|pair| {
                if bytes[0] == 0xff {
                    u16::from_le_bytes([pair[0], pair[1]])
                } else {
                    u16::from_be_bytes([pair[0], pair[1]])
                }
            })
            .collect();
        return String::from_utf16(&utf16).map_err(|_| ImportError::InvalidText);
    }
    let bytes = bytes.strip_prefix(&[0xef, 0xbb, 0xbf]).unwrap_or(bytes);
    std::str::from_utf8(bytes)
        .map(str::to_owned)
        .map_err(|_| ImportError::InvalidText)
}

fn collect(
    text: &str,
    csv: bool,
    links: &mut Vec<String>,
    seen: &mut HashSet<String>,
) -> Result<(), ImportError> {
    if csv {
        let mut reader = csv::ReaderBuilder::new()
            .has_headers(false)
            .flexible(true)
            .from_reader(text.as_bytes());
        for record in reader.records() {
            for cell in record.map_err(|_| ImportError::InvalidText)?.iter() {
                collect_text(cell, links, seen)?;
            }
        }
    } else {
        collect_text(text, links, seen)?;
    }
    Ok(())
}

fn collect_text(
    text: &str,
    links: &mut Vec<String>,
    seen: &mut HashSet<String>,
) -> Result<(), ImportError> {
    static URLS: LazyLock<regex::Regex> = LazyLock::new(|| {
        regex::Regex::new(r#"(?i)https?://[^\s<>"']+"#).expect("static link pattern")
    });
    let mut push = |candidate| {
        if let Some(url) = crate::link_refresh::web_url(candidate) {
            let url: String = url.into();
            if seen.insert(url.clone()) {
                if links.len() == MAX_BATCH_LINKS {
                    return Err(ImportError::TooMany);
                }
                links.push(url);
            }
        }
        Ok(())
    };
    for line in text.lines().map(str::trim) {
        if !line.contains(char::is_whitespace) && crate::link_refresh::web_url(line).is_some() {
            push(line)?;
        } else {
            for found in URLS.find_iter(line) {
                let mut candidate = found.as_str().trim_end_matches(['.', ',', ';']);
                if candidate.ends_with(')')
                    && candidate.matches(')').count() > candidate.matches('(').count()
                {
                    candidate = &candidate[..candidate.len() - 1];
                }
                push(candidate)?;
            }
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn imports_unique_urls_from_quoted_csv_and_text() {
        let mut links = Vec::new();
        let mut seen = HashSet::new();
        collect(
            "name,url\nTest,\"https://example.test/report?values=1,2\"\n",
            true,
            &mut links,
            &mut seen,
        )
        .unwrap();
        collect("URL=https://example.test/report?values=1,2#part\nSee (https://example.test/other.pdf).", false,
            &mut links, &mut seen).unwrap();
        assert_eq!(
            links,
            [
                "https://example.test/report?values=1,2",
                "https://example.test/other.pdf"
            ]
        );
    }

    #[test]
    fn reads_windows_unicode_text() {
        let mut bytes = vec![0xff, 0xfe];
        bytes.extend(
            "https://example.test/ملف.txt"
                .encode_utf16()
                .flat_map(u16::to_le_bytes),
        );
        assert_eq!(decode(&bytes).unwrap(), "https://example.test/ملف.txt");
    }
}
