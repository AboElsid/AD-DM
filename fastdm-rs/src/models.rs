use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum AppTheme {
    OledBlack,
    OledRed,
    LightFluent,
}

impl Default for AppTheme {
    fn default() -> Self {
        Self::OledBlack
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum AppLanguage {
    English,
    Arabic,
}

impl Default for AppLanguage {
    fn default() -> Self {
        Self::English
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AppSettings {
    pub theme: AppTheme,
    #[serde(default)]
    pub language: AppLanguage,
    pub download_dir: String,
    pub default_quality: String,
    pub concurrent_fragments: u32,
    pub audio_bitrate: String,
    pub clipboard_monitor: bool,
    #[serde(default)]
    pub ext_banner_dismissed: bool,
}

impl Default for AppSettings {
    fn default() -> Self {
        let dir = dirs::download_dir()
            .unwrap_or_else(|| std::path::PathBuf::from("."))
            .to_string_lossy()
            .to_string();
        Self {
            theme: AppTheme::OledBlack,
            language: AppLanguage::English,
            download_dir: dir,
            default_quality: "Best Available".to_string(),
            concurrent_fragments: 8,
            audio_bitrate: "192K".to_string(),
            clipboard_monitor: false,
            ext_banner_dismissed: false,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DownloadTask {
    pub id: String,
    pub url: String,
    pub title: String,
    pub badge: String,
    pub state: String, // "running" | "paused" | "done" | "error"
    pub progress: f64,
    pub status: String,
    pub save_dir: String,
    #[serde(default = "default_mode")]
    pub mode: String,
    #[serde(default = "default_quality")]
    pub quality: String,
    #[serde(default)]
    pub trim_start: String,
    #[serde(default)]
    pub trim_end: String,
    #[serde(default)]
    pub subtitles: bool,
    #[serde(default)]
    pub playlist: bool,
    #[serde(default)]
    pub referer: String,
    #[serde(default)]
    pub file_path: String,
}

#[derive(Debug, Deserialize)]
pub struct DownloadRequest {
    pub url: String,
    #[serde(default = "default_mode")]
    pub mode: String,
    #[serde(default = "default_quality")]
    pub quality: String,
    #[serde(default)]
    pub trim_start: String,
    #[serde(default)]
    pub trim_end: String,
    #[serde(default)]
    pub subtitles: bool,
    #[serde(default)]
    pub playlist: bool,
    #[serde(default)]
    pub title: String,
    #[serde(default)]
    pub referer: String,
    #[serde(default)]
    pub open_only: bool,
}

fn default_mode() -> String {
    "Auto / Video (MP4)".to_string()
}

fn default_quality() -> String {
    "Best Available".to_string()
}

#[derive(Debug, Deserialize)]
pub struct IdRequest {
    pub id: String,
}

#[derive(Debug, Deserialize)]
pub struct FolderRequest {
    pub path: Option<String>,
}

#[derive(Debug, Serialize)]
pub struct StateResponse {
    pub download_dir: String,
    pub pending_url: String,
    pub tasks: Vec<DownloadTask>,
}
