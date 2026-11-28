pub const BRIDGE_HOST: &str = "127.0.0.1";
pub const BRIDGE_PORT: u16 = 47890;

pub const USER_AGENT: &str =
    "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/128.0.0.0 Safari/537.36";

pub const MEDIA_DOMAINS: &[&str] = &[
    "youtube.com",
    "youtu.be",
    "facebook.com",
    "fb.watch",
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
];

pub const DIRECT_EXTENSIONS: &[&str] = &[
    ".zip", ".rar", ".7z", ".exe", ".msi", ".iso", ".pdf", ".dmg", ".tar.gz", ".apk", ".bin",
];

pub fn ytdlp_path() -> String {
    if let Ok(exe) = std::env::current_exe() {
        if let Some(dir) = exe.parent() {
            for rel in [
                r"runtime\yt-dlp.exe",
                "yt-dlp.exe",
                r".venv\Scripts\yt-dlp.exe",
                r"..\.venv\Scripts\yt-dlp.exe",
            ] {
                let p = dir.join(rel);
                if p.exists() {
                    return p.to_string_lossy().to_string();
                }
            }
        }
    }
    for candidate in [
        r".\runtime\yt-dlp.exe",
        r".\.venv\Scripts\yt-dlp.exe",
        r"..\.venv\Scripts\yt-dlp.exe",
        r".\yt-dlp.exe",
    ] {
        if std::path::Path::new(candidate).exists() {
            return candidate.to_string();
        }
    }
    "yt-dlp".to_string()
}

pub fn ffmpeg_location() -> Option<String> {
    if let Ok(exe) = std::env::current_exe() {
        if let Some(dir) = exe.parent() {
            for rel in [r"runtime\ffmpeg.exe", "ffmpeg.exe"] {
                let p = dir.join(rel);
                if p.is_file() {
                    return p.parent().map(|d| d.to_string_lossy().to_string());
                }
            }
        }
    }
    None
}

pub fn is_media_url(url: &str) -> bool {
    let low = url.to_lowercase();
    MEDIA_DOMAINS.iter().any(|d| low.contains(d))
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
