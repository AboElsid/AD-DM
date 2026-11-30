use reqwest::Url;
use serde::Serialize;

pub const EXPIRED_STATUS: &str = "Link expired; partial file kept";
pub const MAX_AUTOMATIC_REFRESHES: u8 = 3;

#[derive(Serialize)]
pub struct RefreshWork {
    pub id: String,
    pub page_url: String,
    pub resource_url: String,
}

pub fn web_url(input: &str) -> Option<Url> {
    if input.len() > 8192 || input.contains(['\r', '\n']) {
        return None;
    }
    let mut url = Url::parse(input).ok()?;
    if !matches!(url.scheme(), "http" | "https")
        || !url.has_host()
        || !url.username().is_empty()
        || url.password().is_some()
    {
        return None;
    }
    url.set_fragment(None);
    Some(url)
}

pub fn resource_url(input: &str) -> Option<String> {
    let mut url = web_url(input)?;
    url.set_query(None);
    Some(url.into())
}

pub fn replacement_url(previous: &str, candidate: &str) -> Option<String> {
    let previous = web_url(previous)?;
    let candidate = web_url(candidate)?;
    (previous.origin() == candidate.origin()
        && previous.path() == candidate.path()
        && previous.query() != candidate.query()
        && resource_parameters(&previous).eq(resource_parameters(&candidate)))
    .then(|| candidate.into())
}

fn resource_parameters(url: &Url) -> impl Iterator<Item = (String, String)> + '_ {
    url.query_pairs()
        .filter(|(name, _)| {
            let key = name.to_ascii_lowercase();
            !(key.starts_with("x-amz-")
                || key.starts_with("x-goog-")
                || matches!(
                    key.as_str(),
                    "sig"
                        | "signature"
                        | "token"
                        | "auth"
                        | "auth_token"
                        | "access_token"
                        | "expires"
                        | "expiry"
                        | "expiration"
                        | "exp"
                        | "policy"
                        | "key-pair-id"
                        | "hdnea"
                        | "hdnts"
                        | "sv"
                        | "sp"
                        | "se"
                        | "srt"
                        | "sr"
                        | "st"
                        | "spr"
                        | "ske"
                        | "skt"
                        | "sks"
                        | "skv"
                        | "skoid"
                        | "sktid"
                        | "sip"
                ))
        })
        .map(|(key, value)| (key.into_owned(), value.into_owned()))
}
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn accepts_a_new_query_for_only_the_original_resource() {
        let old = "https://files.example.com/item?sig=old";
        assert_eq!(
            replacement_url(old, "https://files.example.com/item?sig=new#top").as_deref(),
            Some("https://files.example.com/item?sig=new")
        );
        for unrelated in [
            old,
            "https://files.example.com/other?sig=new",
            "https://files.example.com:8443/item?sig=new",
            "http://files.example.com/item?sig=new",
            "https://guest@files.example.com/item?sig=new",
        ] {
            assert!(replacement_url(old, unrelated).is_none());
        }
        assert_eq!(
            resource_url(old).as_deref(),
            Some("https://files.example.com/item")
        );
        assert!(replacement_url(
            "https://files.example.com/item?id=1&sig=old",
            "https://files.example.com/item?id=2&sig=new",
        )
        .is_none());
    }
}
