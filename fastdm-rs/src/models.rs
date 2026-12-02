use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum AppTheme {
    OledBlack,
    OledRed,
    LightFluent,
}

impl Default for AppTheme {
    fn default() -> Self {
        Self::LightFluent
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

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum CompletionAction {
    #[default]
    None,
    OpenFile,
    OpenFolder,
    Sleep,
    ShutDown,
}

impl CompletionAction {
    #[cfg(windows)]
    pub const ALL: [Self; 5] = [Self::None, Self::OpenFile, Self::OpenFolder, Self::Sleep, Self::ShutDown];
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AppSettings {
    pub theme: AppTheme,
    #[serde(default)]
    pub language: AppLanguage,
    pub download_dir: String,
    pub default_quality: String,
    pub concurrent_fragments: u32,
    #[serde(default = "default_max_concurrent")]
    pub max_concurrent: usize,
    #[serde(default)]
    pub speed_limit_kib: u32,
    #[serde(default = "speed_limit_enabled_default")]
    pub speed_limit_enabled: bool,
    #[serde(default)]
    pub download_notifications: bool,
    #[serde(default = "enabled_by_default")]
    pub download_completion_popup: bool,
    #[serde(default)]
    pub after_completion: CompletionAction,
    #[serde(default)]
    pub schedule: crate::scheduler::QueueSchedule,
    #[serde(default)]
    pub proxy: crate::network_settings::ProxySettings,
    #[serde(default)]
    pub custom_user_agent: String,
    #[serde(default)]
    pub cookies_from_browser: crate::browser_session::CookieBrowser,
    #[serde(default = "default_history_limit")]
    pub history_limit: u32,
    #[serde(default)]
    pub start_with_windows: bool,
    #[serde(default)]
    pub start_minimized_to_tray: bool,
    #[serde(default)]
    pub auto_categorize: bool,
    #[serde(default = "crate::categories::default_category_names")]
    pub category_names: [String; 6],
    pub audio_bitrate: String,
    pub clipboard_monitor: bool,
    #[serde(default = "enabled_by_default")]
    pub confirm_browser_downloads: bool,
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
            theme: AppTheme::default(),
            language: AppLanguage::English,
            download_dir: dir,
            default_quality: "Best Available".to_string(),
            concurrent_fragments: 8,
            max_concurrent: default_max_concurrent(),
            speed_limit_kib: 0,
            speed_limit_enabled: speed_limit_enabled_default(),
            download_notifications: true,
            download_completion_popup: true,
            after_completion: CompletionAction::None,
            schedule: crate::scheduler::QueueSchedule::default(),
            proxy: Default::default(),
            custom_user_agent: String::new(),
            cookies_from_browser: Default::default(),
            history_limit: default_history_limit(),
            start_with_windows: false,
            start_minimized_to_tray: false,
            auto_categorize: false,
            category_names: crate::categories::default_category_names(),
            audio_bitrate: "192K".to_string(),
            clipboard_monitor: false,
            confirm_browser_downloads: enabled_by_default(),
            ext_banner_dismissed: false,
        }
    }
}

fn enabled_by_default() -> bool {
    true
}

fn default_max_concurrent() -> usize {
    3
}

fn speed_limit_enabled_default() -> bool {
    true
}

pub const MAX_HISTORY_LIMIT: u32 = 10_000;

fn default_history_limit() -> u32 {
    1_000
}

pub const MAX_SPEED_LIMIT_KIB: u32 = 1024 * 1024;

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum DownloadPriority {
    High,
    #[default]
    Normal,
    Low,
}

impl DownloadPriority {
    pub const ALL: [Self; 3] = [Self::High, Self::Normal, Self::Low];
}

impl AppSettings {
    pub fn task_rate_limit(&self, task_limit_kib: u32) -> Option<u64> {
        let task = (task_limit_kib > 0).then(|| u64::from(task_limit_kib) * 1024);
        // Reserve a share for each slot so media processes and direct workers
        // can run together without each taking the entire configured budget.
        let global = (self.speed_limit_enabled && self.speed_limit_kib > 0).then(|| {
            u64::from(self.speed_limit_kib) * 1024 / self.max_concurrent.clamp(1, 8) as u64
        });
        match (global, task) {
            (Some(global), Some(task)) => Some(global.min(task)),
            _ => global.or(task),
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
    #[serde(skip)]
    pub speed_bytes_per_sec: Option<u64>,
    #[serde(skip)]
    pub eta_seconds: Option<u64>,
    #[serde(skip)]
    pub transferred_bytes: Option<u64>,
    #[serde(skip)]
    pub transfer_total_bytes: Option<u64>,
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
    pub page_url: String,
    #[serde(default)]
    pub extension_origin: String,
    #[serde(default)]
    pub automatic_refreshes: u8,
    #[serde(default)]
    pub resume_validator: String,
    #[serde(default)]
    pub resume_total: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub final_size_bytes: Option<u64>,
    #[serde(default)]
    pub file_path: String,
    #[serde(default = "legacy_partial_default")]
    pub legacy_partial: bool,
    #[serde(default)]
    pub speed_limit_kib: u32,
    #[serde(default)]
    pub priority: DownloadPriority,
    #[serde(default)]
    pub integrity: crate::file_integrity::FileIntegrity,
    #[serde(default)]
    pub requires_browser_session: bool,
    #[serde(default)]
    pub filename_hint: Option<String>,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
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
    pub page_url: String,
    #[serde(skip)]
    pub extension_origin: String,
    #[serde(skip)]
    pub filename_hint: Option<String>,
    #[serde(default)]
    pub open_only: bool,
    #[serde(skip)]
    pub requires_browser_session: bool,
}

fn legacy_partial_default() -> bool {
    true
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

pub const MAX_BATCH_LINKS: usize = 100;

pub fn collect_batch_links(input: &str) -> Vec<String> {
    let mut seen = std::collections::HashSet::new();
    input.lines().map(str::trim)
        .filter_map(|line| reqwest::Url::parse(line).ok())
        .filter(|url| matches!(url.scheme(), "http" | "https") && url.host().is_some())
        .map(|mut url| {
            url.set_fragment(None);
            url.to_string()
        })
        .filter(|url| seen.insert(url.clone()))
        .take(MAX_BATCH_LINKS + 1)
        .collect()
}

impl Default for DownloadRequest {
    fn default() -> Self {
        Self {
            url: String::new(),
            mode: default_mode(),
            quality: default_quality(),
            trim_start: String::new(),
            trim_end: String::new(),
            subtitles: false,
            playlist: false,
            title: String::new(),
            referer: String::new(),
            page_url: String::new(),
            extension_origin: String::new(),
            filename_hint: None,
            open_only: false,
            requires_browser_session: false,
        }
    }
}
