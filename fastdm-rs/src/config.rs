pub const BRIDGE_HOST: &str = "127.0.0.1";
pub const BRIDGE_PORT: u16 = 47890;

pub const USER_AGENT: &str =
    "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/128.0.0.0 Safari/537.36";

pub const MEDIA_DOMAINS: &[&str] = &[
    "youtube.com",
    "youtu.be",
    "facebook.com",
    "fb.watch",
    "fb.com",
    "tiktok.com",
    "instagram.com",
    "twitter.com",
    "x.com",
    "vimeo.com",
    "twitch.tv",
    "reddit.com",
    "soundcloud.com",
    "dailymotion.com",
    "bilibili.com",
    "bandcamp.com",
    "mixcloud.com",
    "rumble.com",
    "odysee.com",
    "kick.com",
    "threads.net",
    "threads.com",
    "dai.ly",
];

pub const DIRECT_EXTENSIONS: &[&str] = &[
    ".zip", ".rar", ".7z", ".exe", ".msi", ".iso", ".pdf", ".dmg", ".tar.gz", ".apk", ".bin",
    ".tar", ".gz", ".xz", ".bz2", ".zst", ".torrent", ".deb", ".rpm", ".msix", ".msixbundle",
    ".doc", ".docx", ".xls", ".xlsx", ".ppt", ".pptx", ".odt", ".ods", ".odp", ".epub",
    ".csv", ".txt", ".json", ".xml", ".jpg", ".jpeg", ".png", ".webp", ".gif", ".svg",
];

pub fn ytdlp_path() -> String {
    #[cfg(windows)]
    {
        let managed = managed_ytdlp_path();
        if managed.is_file() {
            return managed.to_string_lossy().into_owned();
        }
    }
    let executable = std::env::current_exe().ok();
    let working_directory = std::env::current_dir().ok();
    find_ytdlp(executable.as_deref(), working_directory.as_deref())
        .map(|path| path.to_string_lossy().into_owned())
        .unwrap_or_else(|| "yt-dlp".to_owned())
}

#[cfg(windows)]
pub fn managed_ytdlp_path() -> std::path::PathBuf {
    crate::manager::app_config_dir().join("runtime").join("yt-dlp.exe")
}

fn find_ytdlp(
    executable: Option<&std::path::Path>,
    working_directory: Option<&std::path::Path>,
) -> Option<std::path::PathBuf> {
    let executable_dir = executable.and_then(std::path::Path::parent);
    let adjacent = |dir: &std::path::Path| {
        [
            r"runtime\yt-dlp.exe",
            "yt-dlp.exe",
            r".venv\Scripts\yt-dlp.exe",
        ]
        .into_iter()
        .map(|relative| dir.join(relative))
        .find(|path| path.is_file())
    };

    executable_dir
        .and_then(adjacent)
        .or_else(|| {
            // A source build lives several directories below the project's virtual environment.
            let crate_dir = executable_dir?.ancestors().find(|dir| {
                dir.file_name().is_some_and(|name| name == "fastdm-rs")
                    && dir.join("Cargo.toml").is_file()
            })?;
            adjacent(crate_dir.parent()?)
        })
        .or_else(|| working_directory.and_then(adjacent))
}

pub fn ffmpeg_location() -> Option<String> {
    let exe = std::env::current_exe().ok()?;
    let dir = exe.parent()?;
    [dir.join("runtime"), dir.to_path_buf()]
        .into_iter()
        .find(|path| path.join("ffmpeg.exe").is_file())
        .map(|path| path.to_string_lossy().into_owned())
}

pub fn is_media_url(url: &str) -> bool {
    reqwest::Url::parse(url).ok().is_some_and(|url| {
        url.host_str().is_some_and(|host| {
            MEDIA_DOMAINS.iter().any(|domain| {
                host == *domain || host.strip_suffix(domain).is_some_and(|prefix| prefix.ends_with('.'))
            })
        })
    })
}

pub fn is_direct_file_url(url: &str) -> bool {
    reqwest::Url::parse(url).ok().is_some_and(|url| {
        let path = url.path().to_ascii_lowercase();
        DIRECT_EXTENSIONS.iter().any(|extension| path.ends_with(extension))
    })
}

pub fn format_bytes(bytes: u64) -> String {
    let units = ["B", "KB", "MB", "GB", "TB"];
    let mut val = bytes as f64;
    for unit in units {
        if val < 1024.0 {
            return format!("{:.1} {}", val, unit);
        }
        val /= 1024.0;
    }
    format!("{:.1} PB", val)
}

pub fn safe_filename(name: &str) -> String {
    let cleaned: String = name
        .chars()
        .map(|c| if "<>:\"/\\|?*".contains(c) { '_' } else { c })
        .collect();
    let trimmed = cleaned.trim();
    if trimmed.is_empty() {
        "download".to_string()
    } else {
        trimmed.to_string()
    }
}

pub fn url_filename(url: &str) -> &str {
    url.split(['?', '#'])
        .next()
        .and_then(|path| path.rsplit('/').next())
        .filter(|name| !name.is_empty())
        .unwrap_or("downloaded_file")
}

#[cfg(all(test, windows))]
mod tests {
    use super::find_ytdlp;
    use std::path::PathBuf;

    #[test]
    fn source_build_finds_project_tool_from_an_unrelated_working_directory() {
        let root = std::env::temp_dir().join(format!("addm-tools-{}", uuid::Uuid::new_v4()));
        let crate_dir = root.join("fastdm-rs");
        let exe = crate_dir.join(r"target\release\ad-dm-updated.exe");
        let expected = root.join(r".venv\Scripts\yt-dlp.exe");
        std::fs::create_dir_all(&crate_dir).unwrap();
        std::fs::write(crate_dir.join("Cargo.toml"), "").unwrap();
        std::fs::create_dir_all(expected.parent().unwrap()).unwrap();
        std::fs::write(&expected, "").unwrap();

        let unrelated = PathBuf::from(std::env::var_os("SystemRoot").unwrap());
        assert_eq!(
            find_ytdlp(Some(&exe), Some(&unrelated)),
            Some(expected.clone())
        );

        std::fs::remove_file(expected).unwrap();
        std::fs::remove_file(crate_dir.join("Cargo.toml")).unwrap();
        for dir in [
            root.join(r".venv\Scripts"),
            root.join(".venv"),
            crate_dir,
            root,
        ] {
            std::fs::remove_dir(dir).unwrap();
        }
    }
}
