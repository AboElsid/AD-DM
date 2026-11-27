use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::{
    atomic::{AtomicBool, Ordering},
    Arc, Mutex,
};

use uuid::Uuid;

use crate::config::{is_media_url, DIRECT_EXTENSIONS};
use crate::engines::{direct::run_direct, media::run_media};
use crate::models::{AppSettings, DownloadRequest, DownloadTask, StateResponse};

fn app_config_dir() -> PathBuf {
    dirs::config_dir()
        .unwrap_or_else(|| PathBuf::from("."))
        .join("AD-DM")
}

fn settings_path() -> PathBuf {
    app_config_dir().join("settings.json")
}

fn tasks_path() -> PathBuf {
    app_config_dir().join("tasks.json")
}

pub struct DownloadManager {
    settings: Mutex<AppSettings>,
    pending_url: Mutex<String>,
    tasks: Mutex<Vec<DownloadTask>>,
    cancels: Mutex<HashMap<String, Arc<AtomicBool>>>,
    pause_flags: Mutex<HashMap<String, Arc<AtomicBool>>>,
    live_ext: Mutex<Option<(String, String)>>,
}

impl DownloadManager {
    pub fn new() -> Self {
        let loaded_settings = std::fs::read_to_string(settings_path())
            .ok()
            .and_then(|s| serde_json::from_str::<AppSettings>(&s).ok())
            .unwrap_or_default();

        let mut loaded_tasks = std::fs::read_to_string(tasks_path())
            .ok()
            .and_then(|s| serde_json::from_str::<Vec<DownloadTask>>(&s).ok())
            .unwrap_or_default();

        for t in &mut loaded_tasks {
            if t.state == "running" {
                t.state = "paused".to_string();
                t.status = "Paused (recovered after restart — click Resume)".to_string();
            }
        }

        Self {
            settings: Mutex::new(loaded_settings),
            pending_url: Mutex::new(String::new()),
            tasks: Mutex::new(loaded_tasks),
            cancels: Mutex::new(HashMap::new()),
            pause_flags: Mutex::new(HashMap::new()),
            live_ext: Mutex::new(None),
        }
    }

    pub fn mark_extension_seen(&self, browser: String, version: String) {
        *self.live_ext.lock().unwrap() = Some((browser, version));
    }

    pub fn get_live_extension(&self) -> Option<(String, String)> {
        self.live_ext.lock().unwrap().clone()
    }

    pub fn persist_tasks(&self) {
        let tasks = self.tasks.lock().unwrap().clone();
        let path = tasks_path();
        if let Some(parent) = path.parent() {
            let _ = std::fs::create_dir_all(parent);
        }
        if let Ok(json) = serde_json::to_string_pretty(&tasks) {
            let _ = std::fs::write(path, json);
        }
    }

    pub fn get_settings(&self) -> AppSettings {
        self.settings.lock().unwrap().clone()
    }

    pub fn save_settings(&self, new_settings: AppSettings) {
        *self.settings.lock().unwrap() = new_settings.clone();
        let path = settings_path();
        if let Some(parent) = path.parent() {
            let _ = std::fs::create_dir_all(parent);
        }
        if let Ok(json) = serde_json::to_string_pretty(&new_settings) {
            let _ = std::fs::write(path, json);
        }
    }

    pub fn get_state(&self) -> StateResponse {
        let dir = self.get_download_dir();
        let mut pending_guard = self.pending_url.lock().unwrap();
        let pending = std::mem::take(&mut *pending_guard);
        let mut tasks = self.tasks.lock().unwrap().clone();
        tasks.reverse();
        StateResponse {
            download_dir: dir,
            pending_url: pending,
            tasks,
        }
    }

    pub fn set_pending_url(&self, url: String) {
        *self.pending_url.lock().unwrap() = url;
    }

    pub fn get_download_dir(&self) -> String {
        self.settings.lock().unwrap().download_dir.clone()
    }

    pub fn browse_folder(&self) -> String {
        if let Some(folder) = rfd::FileDialog::new().pick_folder() {
            let path = folder.to_string_lossy().to_string();
            let mut s = self.get_settings();
            s.download_dir = path.clone();
            self.save_settings(s);
            return path;
        }
        self.get_download_dir()
    }

    pub fn update_task<F: FnOnce(&mut DownloadTask)>(&self, id: &str, f: F) {
        let mut state_changed = false;
        {
            let mut tasks = self.tasks.lock().unwrap();
            if let Some(t) = tasks.iter_mut().find(|t| t.id == id) {
                let prev = t.state.clone();
                f(t);
                if t.state != prev {
                    state_changed = true;
                }
            }
        }
        if state_changed {
            self.persist_tasks();
        }
    }

    pub fn pause_task(&self, id: &str) {
        if let Some(flag) = self.pause_flags.lock().unwrap().get(id) {
            flag.store(true, Ordering::Relaxed);
        }
    }

    pub fn cancel_task(&self, id: &str) {
        if let Some(flag) = self.cancels.lock().unwrap().get(id) {
            flag.store(true, Ordering::Relaxed);
        }
    }

    pub fn remove_task(&self, id: &str) {
        self.tasks.lock().unwrap().retain(|t| t.id != id);
        self.cancels.lock().unwrap().remove(id);
        self.pause_flags.lock().unwrap().remove(id);
        self.persist_tasks();
    }

    pub fn pause_all(&self) {
        let running_ids: Vec<String> = self
            .tasks
            .lock()
            .unwrap()
            .iter()
            .filter(|t| t.state == "running")
            .map(|t| t.id.clone())
            .collect();
        for id in running_ids {
            self.pause_task(&id);
        }
    }

    pub fn resume_all(self: &Arc<Self>) {
        let paused_ids: Vec<String> = self
            .tasks
            .lock()
            .unwrap()
            .iter()
            .filter(|t| t.state == "paused")
            .map(|t| t.id.clone())
            .collect();
        for id in paused_ids {
            self.resume_task(&id);
        }
    }

    pub fn clear_finished(&self) {
        self.tasks.lock().unwrap().retain(|t| t.state == "running" || t.state == "paused");
        self.persist_tasks();
    }

    pub fn resume_task(self: &Arc<Self>, id: &str) {
        let task_opt = {
            let mut tasks = self.tasks.lock().unwrap();
            if let Some(t) = tasks.iter_mut().find(|t| t.id == id) {
                t.state = "running".into();
                t.status = "Resuming from saved position...".into();
                Some(t.clone())
            } else {
                None
            }
        };
        if let Some(task) = task_opt {
            self.persist_tasks();
            self.spawn_worker(task);
        }
    }

    pub fn enqueue(self: &Arc<Self>, req: DownloadRequest) -> String {
        let id = Uuid::new_v4().to_string()[..10].to_string();
        let low = req.url.to_lowercase();
        let is_hls_or_dash = low.contains(".m3u8") || low.contains(".mpd");
        let use_direct = req.mode == "Direct File (8x)"
            || (req.mode == "Auto / Video (MP4)"
                && !is_hls_or_dash
                && !is_media_url(&req.url)
                && DIRECT_EXTENSIONS.iter().any(|ext| low.contains(ext)));

        let badge = if use_direct {
            "DIRECT RUST".to_string()
        } else if req.mode == "Audio (MP3)" {
            "MP3 AUDIO".to_string()
        } else if is_hls_or_dash {
            "HLS / DASH".to_string()
        } else {
            format!("MEDIA {}", req.quality.split_whitespace().next().unwrap_or("BEST"))
        };

        let save_dir = self.get_download_dir();
        let task = DownloadTask {
            id: id.clone(),
            url: req.url,
            title: if req.title.is_empty() { "Fetching...".to_string() } else { req.title },
            badge,
            state: "running".into(),
            progress: 0.0,
            status: "Starting...".into(),
            save_dir,
            mode: req.mode,
            quality: req.quality,
            trim_start: req.trim_start,
            trim_end: req.trim_end,
            subtitles: req.subtitles,
            playlist: req.playlist,
            referer: req.referer,
            file_path: String::new(),
        };

        self.tasks.lock().unwrap().push(task.clone());
        self.persist_tasks();
        self.spawn_worker(task);
        id
    }

    fn spawn_worker(self: &Arc<Self>, task: DownloadTask) {
        let cancel = Arc::new(AtomicBool::new(false));
        let pause = Arc::new(AtomicBool::new(false));
        self.cancels.lock().unwrap().insert(task.id.clone(), cancel.clone());
        self.pause_flags.lock().unwrap().insert(task.id.clone(), pause.clone());

        let mgr = Arc::clone(self);
        let use_direct = task.badge == "DIRECT RUST";
        if use_direct {
            tokio::spawn(async move {
                run_direct(mgr, task, cancel, pause).await;
            });
        } else {
            tokio::spawn(async move {
                run_media(mgr, task, cancel, pause).await;
            });
        }
    }
}
