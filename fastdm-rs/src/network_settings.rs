use std::net::Ipv6Addr;

use reqwest::{header::HeaderValue, Url};
use serde::{Deserialize, Serialize};

pub const INVALID_NETWORK_SETTINGS: &str = "Invalid proxy or User-Agent settings";
pub const MEDIA_PROXY_FAILED: &str = "Media download interrupted with the configured proxy";

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum ProxyMode {
    None,
    #[default]
    System,
    Http,
    Socks5,
}

impl ProxyMode {
    pub const ALL: [Self; 4] = [Self::None, Self::System, Self::Http, Self::Socks5];

    pub fn manual(self) -> bool {
        matches!(self, Self::Http | Self::Socks5)
    }
}

#[derive(Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct ProxySettings {
    pub mode: ProxyMode,
    pub host: String,
    pub port: u16,
    pub username: String,
    #[cfg_attr(windows, serde(with = "protected_password"))]
    #[cfg_attr(not(windows), serde(skip))]
    pub password: String,
}

impl std::fmt::Debug for ProxySettings {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ProxySettings")
            .field("mode", &self.mode)
            .field("host", &self.host)
            .field("port", &self.port)
            .finish_non_exhaustive()
    }
}

impl Default for ProxySettings {
    fn default() -> Self {
        Self {
            mode: ProxyMode::System,
            host: String::new(),
            port: 8080,
            username: String::new(),
            password: String::new(),
        }
    }
}

pub enum ProxyRoute {
    Direct,
    System,
    Manual(Url),
}

impl ProxySettings {
    pub fn route(&self) -> Result<ProxyRoute, ()> {
        let scheme = match self.mode {
            ProxyMode::None => return Ok(ProxyRoute::Direct),
            ProxyMode::System => return Ok(ProxyRoute::System),
            ProxyMode::Http => "http",
            ProxyMode::Socks5 => "socks5h",
        };
        let host = self.host.trim();
        if host.is_empty()
            || self.port == 0
            || self.host.len() > 255
            || self.username.len() > 1024
            || self.password.len() > 1024
            || host
                .chars()
                .any(|c| c.is_whitespace() || c.is_control() || "/\\@?#%".contains(c))
            || (self.username.is_empty() && !self.password.is_empty())
        {
            return Err(());
        }
        let address = if host.contains(':') {
            let host = host
                .strip_prefix('[')
                .and_then(|inner| inner.strip_suffix(']'))
                .unwrap_or(host);
            format!("[{}]", host.parse::<Ipv6Addr>().map_err(|_| ())?)
        } else {
            host.to_owned()
        };
        let mut url =
            Url::parse(&format!("{scheme}://{address}:{}/", self.port)).map_err(|_| ())?;
        if !self.username.is_empty() {
            url.set_username(&self.username)?;
            url.set_password(Some(&self.password))?;
        }
        Ok(ProxyRoute::Manual(url))
    }
}

pub fn user_agent(value: &str) -> Result<&str, ()> {
    let value = value.trim();
    if value.is_empty() {
        return Ok(crate::config::USER_AGENT);
    }
    if value.len() > 1024 || HeaderValue::from_str(value).is_err() {
        return Err(());
    }
    Ok(value)
}

pub fn client_builder(settings: &crate::models::AppSettings) -> Result<reqwest::ClientBuilder, ()> {
    let builder = reqwest::Client::builder()
        .user_agent(user_agent(&settings.custom_user_agent)?)
        .connect_timeout(std::time::Duration::from_secs(20))
        .read_timeout(std::time::Duration::from_secs(60));
    match settings.proxy.route()? {
        ProxyRoute::System => Ok(builder),
        ProxyRoute::Direct => Ok(builder.no_proxy()),
        ProxyRoute::Manual(url) => Ok(builder.proxy(reqwest::Proxy::all(url).map_err(|_| ())?)),
    }
}

pub fn ytdlp_proxy_input(proxy: &Url) -> String {
    // yt-dlp parses stdin configuration with POSIX shlex.
    format!("--proxy '{}'\n", proxy.as_str().replace('\'', "'\"'\"'"))
}

#[cfg(windows)]
mod protected_password {
    use base64::{engine::general_purpose::STANDARD, Engine};
    use serde::{Deserialize, Deserializer, Serializer};
    use std::io;
    use std::ptr::{null, null_mut};
    use windows_sys::Win32::Foundation::LocalFree;
    use windows_sys::Win32::Security::Cryptography::{
        CryptProtectData, CryptUnprotectData, CRYPTPROTECT_UI_FORBIDDEN, CRYPT_INTEGER_BLOB,
    };

    pub fn serialize<S: Serializer>(password: &str, serializer: S) -> Result<S::Ok, S::Error> {
        if password.is_empty() {
            return serializer.serialize_str("");
        }
        let protected = protect(password.as_bytes(), true).map_err(serde::ser::Error::custom)?;
        serializer.serialize_str(&STANDARD.encode(protected))
    }

    pub fn deserialize<'de, D: Deserializer<'de>>(deserializer: D) -> Result<String, D::Error> {
        let encoded = String::deserialize(deserializer)?;
        if encoded.is_empty() {
            return Ok(String::new());
        }
        let password = STANDARD
            .decode(encoded)
            .ok()
            .and_then(|protected| protect(&protected, false).ok())
            .and_then(|bytes| String::from_utf8(bytes).ok());
        Ok(password.unwrap_or_default())
    }

    fn protect(bytes: &[u8], encrypt: bool) -> io::Result<Vec<u8>> {
        let input = CRYPT_INTEGER_BLOB {
            cbData: bytes.len().try_into().map_err(io::Error::other)?,
            pbData: bytes.as_ptr().cast_mut(),
        };
        let mut output = CRYPT_INTEGER_BLOB {
            cbData: 0,
            pbData: null_mut(),
        };
        let success = unsafe {
            if encrypt {
                CryptProtectData(
                    &input,
                    null(),
                    null(),
                    null(),
                    null(),
                    CRYPTPROTECT_UI_FORBIDDEN,
                    &mut output,
                )
            } else {
                CryptUnprotectData(
                    &input,
                    null_mut(),
                    null(),
                    null(),
                    null(),
                    CRYPTPROTECT_UI_FORBIDDEN,
                    &mut output,
                )
            }
        };
        if success == 0 {
            return Err(io::Error::last_os_error());
        }
        if output.cbData == 0 || output.pbData.is_null() {
            if !output.pbData.is_null() {
                unsafe { LocalFree(output.pbData.cast()) };
            }
            return Err(io::Error::other("No proxy data returned from Windows"));
        }
        let data = unsafe {
            let data = std::slice::from_raw_parts(output.pbData, output.cbData as usize).to_vec();
            LocalFree(output.pbData.cast());
            data
        };
        Ok(data)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn formats_an_ipv6_socks_proxy_and_percent_encodes_credentials() {
        let settings = ProxySettings {
            mode: ProxyMode::Socks5,
            host: "::1".into(),
            port: 1080,
            username: "a@b".into(),
            password: "x#y".into(),
        };
        let ProxyRoute::Manual(url) = settings.route().unwrap() else {
            panic!("expected a manual proxy")
        };
        assert_eq!(url.as_str(), "socks5h://a%40b:x%23y@[::1]:1080/");
        assert!(ytdlp_proxy_input(&url).starts_with("--proxy 'socks5h://"));
    }

    #[test]
    fn rejects_input_that_is_not_a_proxy_host_or_valid_header() {
        let settings = ProxySettings {
            mode: ProxyMode::Http,
            host: "proxy.example/path".into(),
            ..Default::default()
        };
        assert!(settings.route().is_err());
        assert!(user_agent("header\r\ninjected").is_err());
        assert_eq!(user_agent(" ").unwrap(), crate::config::USER_AGENT);
    }

    #[cfg(windows)]
    #[test]
    fn windows_round_trips_proxy_password_without_plaintext_json() {
        let settings = ProxySettings {
            password: "synthetic-proxy-password".into(),
            ..Default::default()
        };
        let stored = serde_json::to_string(&settings).unwrap();
        assert!(!stored.contains(&settings.password));
        let restored: ProxySettings = serde_json::from_str(&stored).unwrap();
        assert_eq!(restored.password, settings.password);
    }
}
