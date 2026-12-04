use std::collections::{HashMap, VecDeque};
use std::path::PathBuf;
use std::sync::{
    atomic::{AtomicBool, Ordering},
    Arc, Mutex,
};

use uuid::Uuid;

use crate::queue_store::{HistoryEntry, QueueStore};
#[cfg(windows)]
use crate::{completion::{PowerRequest, QueueCompletion}, models::CompletionAction};

use crate::categories::Category;
use crate::browser_session::BrowserSession;
use crate::config::{is_direct_file_url, is_media_url, url_filename};
use crate::engines::{direct::run_direct, media::run_media};
use crate::file_integrity::{self, HashStatus};
#[cfg(windows)]
use crate::file_integrity::HashMatch;
use crate::link_refresh::{self, RefreshWork};
use crate::models::{AppSettings, DownloadPriority, DownloadRequest, DownloadTask, StateResponse};
use crate::scheduler::{QueueScheduler, SCHEDULE_WAIT};
use crate::notifications::DownloadNotice;

pub(crate) fn app_config_dir() -> PathBuf {
    if let Some(path) = std::env::var_os("AD_DM_DATA_DIR").filter(|value| !value.is_empty()) {
        return PathBuf::from(path);
    }
    dirs::config_dir()
        .unwrap_or_else(|| PathBuf::from("."))
        .join("AD-DM")
}

fn settings_path() -> PathBuf {
    app_config_dir().join("settings.json")
}

const AWAITING_CONFIRMATION: &str = "awaiting_confirmation";

pub(crate) enum CapturedDownloadDecision {
    Start,
    Later,
    Cancel,
}

pub struct DownloadManager {
    settings: Mutex<AppSettings>,
    store: Mutex<QueueStore>,
    dispatch_lock: Mutex<()>,
    #[cfg(windows)]
    updating_app: AtomicBool,
    pending_url: Mutex<String>,
    show_window: AtomicBool,
    download_notices: Mutex<VecDeque<DownloadNotice>>,
    tasks: Mutex<Vec<DownloadTask>>,
    cancels: Mutex<HashMap<String, Arc<AtomicBool>>>,
    pause_flags: Mutex<HashMap<String, Arc<AtomicBool>>>,
    scheduler: Mutex<QueueScheduler>,
    browser_sessions: Mutex<HashMap<String, BrowserSession>>,
    captured_responses: Mutex<HashMap<String, (std::time::Instant, reqwest::Response)>>,
    live_ext: Mutex<Option<(String, String)>>,
    #[cfg(windows)]
    completion: Mutex<QueueCompletion>,
}

impl DownloadManager {
    pub fn new() -> anyhow::Result<Self> {
        let loaded_settings = std::fs::read_to_string(settings_path())
            .ok()
            .and_then(|s| serde_json::from_str::<AppSettings>(&s).ok())
            .unwrap_or_default();

        Self::open(&app_config_dir(), loaded_settings)
    }

    fn open(config_dir: &std::path::Path, loaded_settings: AppSettings) -> anyhow::Result<Self> {
        let (store, mut loaded_tasks) = QueueStore::open(config_dir, loaded_settings.history_limit)?;
        for task in &mut loaded_tasks {
            if task.state == "running" {
                task.state = "queued".into();
                task.status = "Queued after restart".into();
            }
        }

        Ok(Self {
            store: Mutex::new(store),
            dispatch_lock: Mutex::new(()),
            #[cfg(windows)]
            updating_app: AtomicBool::new(false),
            settings: Mutex::new(loaded_settings),
            pending_url: Mutex::new(String::new()),
            show_window: AtomicBool::new(false),
            download_notices: Mutex::new(VecDeque::new()),
            tasks: Mutex::new(loaded_tasks),
            cancels: Mutex::new(HashMap::new()),
            pause_flags: Mutex::new(HashMap::new()),
            scheduler: Mutex::new(QueueScheduler::default()),
            browser_sessions: Mutex::new(HashMap::new()),
            captured_responses: Mutex::new(HashMap::new()),
            live_ext: Mutex::new(None),
            #[cfg(windows)]
            completion: Mutex::new(QueueCompletion::default()),
        })
    }

    pub fn mark_extension_seen(&self, browser: String, version: String) {
        *self.live_ext.lock().unwrap() = Some((browser, version));
    }

    pub fn get_live_extension(&self) -> Option<(String, String)> {
        self.live_ext.lock().unwrap().clone()
    }

    pub fn persist_tasks(&self) {
        let tasks = self.tasks.lock().unwrap();
        let limit = self.settings.lock().unwrap().history_limit;
        if let Err(error) = self.store.lock().unwrap().save(&tasks, limit) {
            eprintln!("Could not save download queue: {error}");
        }
    }

    pub fn get_settings(&self) -> AppSettings {
        self.settings.lock().unwrap().clone()
    }

    pub fn save_settings(&self, new_settings: AppSettings) {
        let before = std::mem::replace(&mut *self.settings.lock().unwrap(), new_settings.clone());
        if before.history_limit != new_settings.history_limit {
            if let Err(error) = self.store.lock().unwrap().set_history_limit(new_settings.history_limit) {
                eprintln!("Could not trim download history: {error}");
            }
        }
        let path = settings_path();
        if let Some(parent) = path.parent() {
            let _ = std::fs::create_dir_all(parent);
        }
        if let Ok(json) = serde_json::to_string_pretty(&new_settings) {
            let _ = std::fs::write(path, json);
        }
    }

    pub fn download_history(&self, previous: Option<u64>) -> anyhow::Result<Option<(u64, Vec<HistoryEntry>)>> {
        self.store.lock().unwrap().history_since(previous)
    }

    pub fn get_state(&self) -> StateResponse {
        let pending = std::mem::take(&mut *self.pending_url.lock().unwrap());
        self.state_with_pending(pending)
    }

    pub fn queue_state(&self) -> StateResponse {
        self.state_with_pending(String::new())
    }

    fn state_with_pending(&self, pending: String) -> StateResponse {
        let dir = self.get_download_dir();
        let saved = self.tasks.lock().unwrap();
        let mut tasks: Vec<_> = saved.iter().filter(|task| task.state == "queued").cloned().collect();
        tasks.sort_by_key(|task| task.priority);
        tasks.extend(saved.iter().rev().filter(|task| task.state != "queued" && task.state != AWAITING_CONFIRMATION).cloned());
        StateResponse {
            download_dir: dir,
            pending_url: pending,
            tasks,
        }
    }

    pub fn request_window(&self) {
        self.show_window.store(true, Ordering::Release);
        #[cfg(windows)]
        crate::ui::show_native_window();
    }

    pub fn take_window_request(&self) -> bool {
        self.show_window.swap(false, Ordering::AcqRel)
    }

    pub fn set_pending_url(&self, url: String) {
        *self.pending_url.lock().unwrap() = url;
        self.request_window();
    }

    pub(crate) fn take_download_notices(&self) -> VecDeque<DownloadNotice> {
        std::mem::take(&mut *self.download_notices.lock().unwrap())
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
        let mut terminal_task = None;
        {
            let mut tasks = self.tasks.lock().unwrap();
            if let Some(t) = tasks.iter_mut().find(|t| t.id == id) {
                let prev = t.state.clone();
                f(t);
                if prev == "running" && t.state == "paused" && t.status.starts_with("Paused")
                    && self.scheduler.lock().unwrap().held.remove(id)
                {
                    t.state = "queued".into();
                    t.status = SCHEDULE_WAIT.into();
                }
                if t.state != prev {
                    if t.state == "done" {
                        self.store.lock().unwrap().stage_completed(t);
                    }
                    if t.requires_browser_session && (t.state == "done" || t.status == "Cancelled") {
                        self.browser_sessions.lock().unwrap().remove(id);
                    }
                    #[cfg(windows)]
                    self.completion.lock().unwrap().record_transition(t, &prev);
                    if prev == "running" {
                        terminal_task = Some(t.clone());
                    }
                    if t.state != "running" {
                        t.speed_bytes_per_sec = None;
                        t.eta_seconds = None;
                    }
                    state_changed = true;
                }
            }
        }
        if state_changed {
            self.persist_tasks();
        }
        let notice = terminal_task.and_then(|task| {
            let settings = self.settings.lock().unwrap();
            DownloadNotice::for_transition(
                &task, "running", settings.download_completion_popup, settings.download_notifications,
            )
        });
        if let Some(notice) = notice {
            let raise_window = notice.popup;
            let mut inbox = self.download_notices.lock().unwrap();
            if inbox.len() >= crate::notifications::NOTICE_LIMIT {
                let index = inbox.iter().position(|queued| !queued.popup).unwrap_or(0);
                inbox.remove(index);
            }
            inbox.push_back(notice);
            drop(inbox);
            if raise_window {
                self.request_window();
            }
        }
    }

    pub fn pause_task(&self, id: &str) {
        let _dispatch = self.dispatch_lock.lock().unwrap();
        self.scheduler.lock().unwrap().held.remove(id);
        if let Some(flag) = self.pause_flags.lock().unwrap().get(id) {
            flag.store(true, Ordering::Relaxed);
        }
        self.update_task(id, |task| {
            if task.state == "queued" {
                task.state = "paused".into();
                task.status = "Paused".into();
            }
        });
    }

    pub fn set_task_speed_limit(&self, id: &str, limit_kib: u32) {
        self.update_task(id, |task| task.speed_limit_kib = limit_kib);
        self.persist_tasks();
    }

    pub fn set_task_priority(&self, id: &str, priority: DownloadPriority) {
        let _dispatch = self.dispatch_lock.lock().unwrap();
        self.update_task(id, |task| task.priority = priority);
        self.persist_tasks();
    }

    pub fn set_expected_hashes(self: &Arc<Self>, id: &str, sha256: String, md5: String) {
        let mut should_check = false;
        self.update_task(id, |task| {
            task.integrity.expected_sha256 = sha256;
            task.integrity.expected_md5 = md5;
            should_check = task.state == "done" && task.integrity.has_expected_hash()
                && task.integrity.computed.is_none() && task.integrity.status == HashStatus::Idle;
        });
        self.persist_tasks();
        if should_check {
            self.check_file_integrity(id);
        }
    }

    pub fn recover_hash_checks(self: &Arc<Self>) {
        let pending: Vec<_> = self.tasks.lock().unwrap().iter()
            .filter(|task| task.state == "done" && task.integrity.has_expected_hash()
                && task.integrity.computed.is_none())
            .map(|task| task.id.clone())
            .collect();
        for id in pending {
            self.check_file_integrity(&id);
        }
    }

    pub fn check_file_integrity(self: &Arc<Self>, id: &str) {
        self.start_hash_check(id, false);
    }

    fn start_hash_check(self: &Arc<Self>, id: &str, at_completion: bool) {
        let mut file = None;
        self.update_task(id, |task| {
            if task.state != "done" || (at_completion && !task.integrity.has_expected_hash()) {
                return;
            }
            let already_checking = task.integrity.status.is_checking();
            if at_completion {
                task.integrity.status = HashStatus::CheckingCompletion;
            } else if !already_checking {
                task.integrity.status = HashStatus::Checking;
            }
            if !already_checking {
                file = Some(PathBuf::from(&task.file_path));
                task.integrity.computed = None;
            }
        });
        let Some(file) = file else { return };
        let manager = self.clone();
        let id = id.to_owned();
        tokio::task::spawn_blocking(move || {
            let computed = file_integrity::compute(&file);
            manager.update_task(&id, |task| {
                #[cfg(windows)]
                let check_blocks_completion = task.integrity.status == HashStatus::CheckingCompletion;
                task.integrity.status = if computed.is_ok() { HashStatus::Idle } else { HashStatus::Failed };
                task.integrity.computed = computed.ok();
                #[cfg(windows)]
                if check_blocks_completion && (task.integrity.status == HashStatus::Failed
                    || [task.integrity.sha256_match(), task.integrity.md5_match()].contains(&HashMatch::Mismatch))
                {
                    manager.completion.lock().unwrap().interrupt(&id);
                }
            });
            manager.persist_tasks();
        });
    }

    pub fn move_queued_task(&self, id: &str, target: &str, after: bool) {
        if id == target {
            return;
        }
        let _dispatch = self.dispatch_lock.lock().unwrap();
        {
            let mut tasks = self.tasks.lock().unwrap();
            let Some(from) = tasks.iter().position(|task| task.id == id && task.state == "queued") else {
                return;
            };
            let Some(to) = tasks.iter().position(|task| {
                task.id == target && task.state == "queued" && task.priority == tasks[from].priority
            }) else {
                return;
            };
            let task = tasks.remove(from);
            let destination = to - usize::from(from < to) + usize::from(after);
            tasks.insert(destination, task);
        }
        self.persist_tasks();
    }

    pub fn cancel_task(&self, id: &str) {
        let _dispatch = self.dispatch_lock.lock().unwrap();
        self.take_captured_response(id);
        self.scheduler.lock().unwrap().held.remove(id);
        if let Some(flag) = self.cancels.lock().unwrap().get(id) {
            flag.store(true, Ordering::Relaxed);
        }
        self.update_task(id, |task| {
            if task.state == "queued" {
                task.state = "error".into();
                task.status = "Cancelled".into();
            }
        });
    }

    pub fn remove_task(&self, id: &str) {
        let _dispatch = self.dispatch_lock.lock().unwrap();
        if self.cancels.lock().unwrap().contains_key(id) {
            return;
        }
        self.tasks.lock().unwrap().retain(|task| {
            #[cfg(windows)]
            if task.id == id && task.state == "queued" {
                self.completion.lock().unwrap().interrupt(id);
            }
            task.id != id
        });
        self.browser_sessions.lock().unwrap().remove(id);
        self.take_captured_response(id);
        self.persist_tasks();
    }

    pub fn pause_selected(&self, selected: &std::collections::HashSet<String>) {
        for id in selected {
            self.pause_task(id);
        }
    }

    pub fn resume_selected(self: &Arc<Self>, selected: &std::collections::HashSet<String>) {
        let dispatch = self.dispatch_lock.lock().unwrap();
        let mut changed = false;
        for task in self.tasks.lock().unwrap().iter_mut() {
            if selected.contains(&task.id) && matches!(task.state.as_str(), "paused" | "error") {
                #[cfg(windows)]
                let previous = task.state.clone();
                task.state = "queued".into();
                task.status = "Queued".into();
                #[cfg(windows)]
                self.completion.lock().unwrap().record_transition(task, &previous);
                changed = true;
            }
        }
        if changed {
            #[cfg(windows)]
            { self.completion.lock().unwrap().pending = None; }
            self.persist_tasks();
            drop(dispatch);
            self.dispatch();
        }
    }

    pub fn clear_completed(&self) {
        self.tasks.lock().unwrap().retain(|task| task.state != "done");
        self.persist_tasks();
    }

    pub fn clear_finished(&self) {
        {
            let mut tasks = self.tasks.lock().unwrap();
            tasks.retain(|task| {
                matches!(
                    task.state.as_str(),
                    "running" | "paused" | "queued" | "expired" | AWAITING_CONFIRMATION
                )
            });
            self.browser_sessions.lock().unwrap().retain(|id, _| tasks.iter().any(|task| &task.id == id));
        }
        self.persist_tasks();
    }

    pub fn enqueue(self: &Arc<Self>, req: DownloadRequest) -> String {
        self.enqueue_batch(vec![req]).pop().unwrap()
    }

    pub fn browser_session(&self, id: &str) -> Option<BrowserSession> {
        self.browser_sessions.lock().unwrap().get(id).cloned()
    }

    pub fn enqueue_browser_download(self: &Arc<Self>, req: DownloadRequest, session: BrowserSession) -> String {
        let mut new_task = self.make_task(req, &self.get_settings());
        new_task.requires_browser_session = true;
        let dispatch = self.dispatch_lock.lock().unwrap();
        let id = {
            let mut tasks = self.tasks.lock().unwrap();
            let matching = tasks.iter_mut().find(|task| {
                task.requires_browser_session
                    && matches!(task.state.as_str(), "running" | "queued" | "paused" | "expired")
                    && task.extension_origin == new_task.extension_origin
                    && task.page_url == new_task.page_url
                    && (task.url == new_task.url
                        || link_refresh::replacement_url(&task.url, &new_task.url).is_some())
            });
            let id = if let Some(task) = matching {
                if task.state != "running" {
                    #[cfg(windows)]
                    let previous = task.state.clone();
                    task.url = new_task.url;
                    task.state = "queued".into();
                    task.status = "Queued".into();
                    #[cfg(windows)]
                    self.completion.lock().unwrap().record_transition(task, &previous);
                }
                task.id.clone()
            } else {
                let id = new_task.id.clone();
                tasks.push(new_task);
                id
            };
            self.browser_sessions.lock().unwrap().insert(id.clone(), session);
            id
        };
        #[cfg(windows)]
        { self.completion.lock().unwrap().pending = None; }
        self.persist_tasks();
        drop(dispatch);
        self.dispatch();
        id
    }

    pub async fn enqueue_captured_download(
        self: &Arc<Self>,
        request: DownloadRequest,
        response: reqwest::Response,
        size_hint: Option<u64>,
    ) -> std::io::Result<String> {
        let settings = self.get_settings();
        let mut task = self.make_task(request, &settings);
        if settings.confirm_browser_downloads {
            task.state = AWAITING_CONFIRMATION.into();
            task.status = "Awaiting confirmation".into();
        }
        task.resume_total = response.content_length();
        task.transfer_total_bytes = task.resume_total.or(size_hint);
        let directory = std::path::Path::new(&task.save_dir);
        tokio::fs::create_dir_all(directory).await?;
        let probe = directory.join(format!(".{}.addm-check", task.id));
        tokio::fs::OpenOptions::new().write(true).create_new(true).open(&probe).await?;
        tokio::fs::remove_file(probe).await?;
        let id = task.id.clone();
        {
            let _dispatch = self.dispatch_lock.lock().unwrap();
            let mut captured = self.captured_responses.lock().unwrap();
            // Park only a small number of live responses while the desktop queue is busy.
            if captured.len() >= 8 {
                return Err(std::io::ErrorKind::WouldBlock.into());
            }
            let mut tasks = self.tasks.lock().unwrap();
            if tasks.iter().filter(|task| task.state == AWAITING_CONFIRMATION).count() >= 8 {
                return Err(std::io::ErrorKind::WouldBlock.into());
            }
            tasks.push(task);
            let saved = self.store.lock().unwrap().save(&tasks, settings.history_limit);
            if let Err(error) = saved {
                tasks.pop();
                return Err(std::io::Error::other(error.to_string()));
            }
            captured.insert(id.clone(), (std::time::Instant::now(), response));
            #[cfg(windows)]
            { self.completion.lock().unwrap().pending = None; }
        }
        if settings.confirm_browser_downloads {
            self.request_window();
        }
        self.dispatch();
        Ok(id)
    }

    pub(crate) fn pending_captured_download(&self) -> Option<DownloadTask> {
        self.tasks.lock().unwrap().iter()
            .find(|task| task.state == AWAITING_CONFIRMATION).cloned()
    }

    pub(crate) fn resolve_captured_download(
        self: &Arc<Self>,
        id: &str,
        directory: &std::path::Path,
        decision: CapturedDownloadDecision,
    ) -> anyhow::Result<bool> {
        let start = matches!(decision, CapturedDownloadDecision::Start);
        let cancel = matches!(decision, CapturedDownloadDecision::Cancel);
        let history_limit = self.get_settings().history_limit;
        let dispatch = self.dispatch_lock.lock().unwrap();
        {
            let mut tasks = self.tasks.lock().unwrap();
            let Some(index) = tasks.iter().position(|task| task.id == id && task.state == AWAITING_CONFIRMATION) else {
                return Ok(false);
            };
            let original = tasks[index].clone();
            if cancel {
                tasks.remove(index);
            } else {
                let task = &mut tasks[index];
                task.save_dir = directory.to_string_lossy().into_owned();
                task.state = if start { "queued" } else { "paused" }.into();
                task.status = if start { "Queued" } else { "Paused" }.into();
            }
            if let Err(error) = self.store.lock().unwrap().save(&tasks, history_limit) {
                if cancel {
                    tasks.insert(index, original);
                } else {
                    tasks[index] = original;
                }
                return Err(error);
            }
        }
        if !start {
            self.take_captured_response(id);
        }
        #[cfg(windows)]
        { self.completion.lock().unwrap().pending = None; }
        drop(dispatch);
        if start {
            self.dispatch();
        }
        Ok(true)
    }

    pub fn take_captured_response(&self, id: &str) -> Option<reqwest::Response> {
        self.captured_responses.lock().unwrap().remove(id).map(|(_, response)| response)
    }

    pub fn enqueue_batch(self: &Arc<Self>, requests: Vec<DownloadRequest>) -> Vec<String> {
        let settings = self.get_settings();
        let tasks: Vec<_> = requests.into_iter().map(|req| self.make_task(req, &settings)).collect();
        let ids = tasks.iter().map(|task| task.id.clone()).collect();
        {
            let _dispatch = self.dispatch_lock.lock().unwrap();
            if !tasks.is_empty() {
                #[cfg(windows)]
                { self.completion.lock().unwrap().pending = None; }
                self.tasks.lock().unwrap().extend(tasks);
                self.persist_tasks();
            }
        }
        self.dispatch();
        ids
    }

    fn make_task(&self, req: DownloadRequest, settings: &AppSettings) -> DownloadTask {
        let id = Uuid::new_v4().to_string();
        let is_hls_or_dash = link_refresh::web_url(&req.url).is_some_and(|url| {
            let path = url.path().to_ascii_lowercase();
            path.ends_with(".m3u8") || path.ends_with(".mpd")
        });
        let use_direct = req.mode == "Direct File (8x)"
            || (req.mode == "Auto / Video (MP4)"
                && !is_hls_or_dash
                && !is_media_url(&req.url)
                && is_direct_file_url(&req.url));

        let badge = if use_direct {
            "DIRECT RUST".to_string()
        } else if req.mode == "Audio (MP3)" {
            "MP3 AUDIO".to_string()
        } else if is_hls_or_dash {
            "HLS / DASH".to_string()
        } else {
            format!("MEDIA {}", req.quality.split_whitespace().next().unwrap_or("BEST"))
        };

        let save_dir = if settings.auto_categorize {
            let category = if use_direct {
                Category::from_filename(req.filename_hint.as_deref().unwrap_or_else(|| url_filename(&req.url)))
            } else if req.mode == "Audio (MP3)" {
                Category::Audio
            } else {
                match Category::from_filename(url_filename(&req.url)) {
                    Category::Audio => Category::Audio,
                    _ => Category::Video,
                }
            };
            category.directory(std::path::Path::new(&settings.download_dir), &settings.category_names)
                .to_string_lossy()
                .into_owned()
        } else {
            settings.download_dir.clone()
        };
        let page_url = link_refresh::web_url(&req.page_url)
            .or_else(|| link_refresh::web_url(&req.referer))
            .map(Into::into)
            .unwrap_or_default();
        DownloadTask {
            id,
            url: req.url,
            title: if req.title.is_empty() { "Fetching...".to_string() } else { req.title },
            badge,
            state: if req.requires_browser_session { "paused" } else { "queued" }.into(),
            progress: 0.0,
            speed_bytes_per_sec: None,
            eta_seconds: None,
            transferred_bytes: None,
            transfer_total_bytes: None,
            status: if req.requires_browser_session { crate::browser_session::SESSION_NEEDED } else { "Queued" }.into(),
            save_dir,
            mode: req.mode,
            quality: req.quality,
            trim_start: req.trim_start,
            trim_end: req.trim_end,
            subtitles: req.subtitles,
            playlist: req.playlist,
            referer: req.referer,
            page_url,
            extension_origin: req.extension_origin,
            automatic_refreshes: 0,
            resume_validator: String::new(),
            resume_total: None,
            final_size_bytes: None,
            file_path: String::new(),
            legacy_partial: false,
            speed_limit_kib: 0,
            priority: DownloadPriority::default(),
            integrity: Default::default(),
            requires_browser_session: req.requires_browser_session,
            filename_hint: req.filename_hint,
        }
    }

    pub fn pending_link_refreshes(&self, extension_origin: &str) -> Vec<RefreshWork> {
        self.tasks.lock().unwrap().iter().filter_map(|task| {
            if task.state != "expired" || task.extension_origin != extension_origin
                || task.automatic_refreshes >= link_refresh::MAX_AUTOMATIC_REFRESHES
            {
                return None;
            }
            let page_url = link_refresh::web_url(&task.page_url)?;
            Some(RefreshWork {
                id: task.id.clone(),
                page_url: page_url.into(),
                resource_url: link_refresh::resource_url(&task.url)?,
            })
        }).collect()
    }

    pub fn refresh_link(self: &Arc<Self>, id: &str, url: &str, origin: Option<&str>) -> bool {
        let dispatch = self.dispatch_lock.lock().unwrap();
        let mut changed = false;
        self.update_task(id, |task| {
            if task.state != "expired" || origin.is_some_and(|owner| {
                task.extension_origin != owner || task.automatic_refreshes >= link_refresh::MAX_AUTOMATIC_REFRESHES
            }) {
                return;
            }
            let Some(url) = link_refresh::replacement_url(&task.url, url) else {
                return;
            };
            task.url = url;
            if origin.is_some() {
                task.automatic_refreshes += 1;
            }
            task.state = "queued".into();
            task.status = "Queued".into();
            changed = true;
        });
        if changed {
            #[cfg(windows)]
            { self.completion.lock().unwrap().pending = None; }
            drop(dispatch);
            self.dispatch();
        }
        changed
    }

    #[cfg(windows)]
    pub fn start_app_update(&self, launch: impl FnOnce() -> anyhow::Result<()>) -> anyhow::Result<bool> {
        let _dispatch = self.dispatch_lock.lock().unwrap();
        if !self.cancels.lock().unwrap().is_empty()
            || self.tasks.lock().unwrap().iter().any(|task| {
                matches!(task.integrity.status, HashStatus::Checking | HashStatus::CheckingCompletion)
            })
        {
            return Ok(false);
        }
        self.persist_tasks();
        launch()?;
        self.updating_app.store(true, Ordering::Relaxed);
        Ok(true)
    }

    pub fn dispatch(self: &Arc<Self>) {
        let _dispatch = self.dispatch_lock.lock().unwrap();
        #[cfg(windows)]
        if self.updating_app.load(Ordering::Relaxed) {
            return;
        }
        self.captured_responses.lock().unwrap().retain(|_, (received, _)| {
            received.elapsed() < std::time::Duration::from_secs(15)
        });
        let active = self.cancels.lock().unwrap();
        let settings = self.get_settings();
        let max_concurrent = settings.max_concurrent.clamp(1, 8);
        let slots = max_concurrent.saturating_sub(active.len());
        let mut tasks = self.tasks.lock().unwrap();
        let has_queued = tasks.iter().any(|task| task.state == "queued");
        #[cfg(windows)]
        let verifying = tasks.iter().any(|task| task.integrity.status == HashStatus::CheckingCompletion);
        let mut scheduler = self.scheduler.lock().unwrap();
        scheduler.update(settings.schedule, has_queued || !active.is_empty());
        if !scheduler.open && settings.schedule.stop_minute.is_some() {
            let pauses = self.pause_flags.lock().unwrap();
            for task in tasks.iter().filter(|task| task.state == "running") {
                if let Some(flag) = pauses.get(&task.id) {
                    if !flag.load(Ordering::Relaxed) {
                        scheduler.held.insert(task.id.clone());
                        flag.store(true, Ordering::Relaxed);
                    }
                }
            }
        }
        let open = scheduler.open;
        drop(scheduler);
        let mut status_changed = false;
        for task in tasks.iter_mut().filter(|task| task.state == "queued") {
            if !open && task.status != SCHEDULE_WAIT {
                task.status = SCHEDULE_WAIT.into();
                status_changed = true;
            } else if open && task.status == SCHEDULE_WAIT {
                task.status = "Queued".into();
                status_changed = true;
            }
        }
        let mut waiting: Vec<_> = tasks.iter_mut()
            .filter(|task| open && slots != 0 && task.state == "queued" && !active.contains_key(&task.id))
            .collect();
        waiting.sort_by_key(|task| task.priority);
        let ready: Vec<_> = waiting.into_iter().take(slots)
            .map(|task| {
                task.state = "running".into();
                task.status = "Starting...".into();
                task.clone()
            })
            .collect();
        drop(tasks);
        #[cfg(windows)]
        if active.is_empty() && !has_queued && !verifying
            && self.completion.lock().unwrap().finish(settings.after_completion)
        {
            self.request_window();
        }
        drop(active);
        if status_changed || !ready.is_empty() {
            self.persist_tasks();
        }
        for task in ready {
            let rate = settings.task_rate_limit(task.speed_limit_kib);
            self.spawn_worker(task, rate);
        }
    }

    pub fn schedule_open(&self) -> bool {
        self.scheduler.lock().unwrap().open
    }

    #[cfg(windows)]
    pub fn queue_completion_action(&self) -> Option<CompletionAction> {
        self.completion.lock().unwrap().run_action
    }

    #[cfg(windows)]
    pub fn set_queue_completion_action(&self, action: Option<CompletionAction>) {
        let mut completion = self.completion.lock().unwrap();
        completion.run_action = action;
        completion.pending = None;
    }

    #[cfg(windows)]
    pub fn pending_power_action(&self) -> Option<PowerRequest> {
        self.completion.lock().unwrap().pending.clone()
    }

    #[cfg(windows)]
    pub fn claim_power_action(&self, id: uuid::Uuid) -> Option<CompletionAction> {
        let _dispatch = self.dispatch_lock.lock().unwrap();
        let mut completion = self.completion.lock().unwrap();
        if completion.pending.as_ref()?.id == id {
            return completion.pending.take().map(|request| request.action);
        }
        None
    }

    fn spawn_worker(self: &Arc<Self>, task: DownloadTask, rate: Option<u64>) {
        let cancel = Arc::new(AtomicBool::new(false));
        let pause = Arc::new(AtomicBool::new(false));
        self.cancels.lock().unwrap().insert(task.id.clone(), cancel.clone());
        self.pause_flags.lock().unwrap().insert(task.id.clone(), pause.clone());

        let mgr = Arc::clone(self);
        let use_direct = task.badge == "DIRECT RUST";
        tokio::spawn(async move {
            let id = task.id.clone();
            let worker_manager = Arc::clone(&mgr);
            let worker = tokio::spawn(async move {
                if use_direct {
                    run_direct(worker_manager, task, cancel, pause, rate).await;
                } else {
                    run_media(worker_manager, task, cancel, pause, rate).await;
                }
            });
            if worker.await.is_err() {
                mgr.update_task(&id, |task| {
                    task.state = "error".into();
                    task.status = "Download worker stopped unexpectedly".into();
                });
            }
            mgr.start_hash_check(&id, true);
            {
                let _dispatch = mgr.dispatch_lock.lock().unwrap();
                mgr.cancels.lock().unwrap().remove(&id);
                mgr.pause_flags.lock().unwrap().remove(&id);
                mgr.scheduler.lock().unwrap().held.remove(&id);
            }
            mgr.dispatch();
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn captured_files_wait_for_a_choice_and_are_downloaded_only_on_start() {
        let folder = std::env::temp_dir().join(format!("addm-confirmation-{}", Uuid::new_v4()));
        let settings = AppSettings {
            download_dir: folder.to_string_lossy().into_owned(),
            ..Default::default()
        };
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let url = format!("http://{}/file", listener.local_addr().unwrap());
        let server = tokio::spawn(async {
            axum::serve(listener, axum::Router::new().route("/file", axum::routing::get(|| async { "test file" })))
                .await.unwrap();
        });
        let manager = Arc::new(DownloadManager::open(&folder, settings.clone()).unwrap());
        let client = reqwest::Client::builder().no_proxy().build().unwrap();
        let mut ids = Vec::new();
        for name in ["later.bin", "cancel.bin", "start.bin"] {
            let request = DownloadRequest {
                url: url.clone(),
                title: name.into(),
                filename_hint: Some(name.into()),
                mode: "Direct File (8x)".into(),
                ..Default::default()
            };
            let response = client.get(&url).send().await.unwrap();
            ids.push(manager.enqueue_captured_download(request, response, None).await.unwrap());
        }
        assert!(manager.queue_state().tasks.is_empty());
        assert!(manager.take_window_request());
        manager.clear_finished();
        let pending = manager.pending_captured_download().unwrap();
        assert_eq!(pending.id, ids[0]);
        assert_eq!(pending.resume_total, Some(9));

        manager.resolve_captured_download(&ids[0], &folder, CapturedDownloadDecision::Later).unwrap();
        manager.resolve_captured_download(&ids[1], &folder, CapturedDownloadDecision::Cancel).unwrap();
        assert!(manager.queue_state().tasks.iter().any(|task| task.id == ids[0] && task.state == "paused"));
        assert_eq!(manager.pending_captured_download().unwrap().id, ids[2]);

        // Reopening the queue keeps an unanswered prompt, even though its live response is gone.
        drop(manager);
        let manager = Arc::new(DownloadManager::open(&folder, settings).unwrap());
        assert_eq!(manager.pending_captured_download().unwrap().id, ids[2]);
        let chosen = folder.join("chosen");
        std::fs::create_dir(&chosen).unwrap();
        manager.resolve_captured_download(&ids[2], &chosen, CapturedDownloadDecision::Start).unwrap();
        tokio::time::timeout(std::time::Duration::from_secs(8), async {
            loop {
                if manager.queue_state().tasks.iter().any(|task| task.id == ids[2] && task.state == "done") {
                    break;
                }
                tokio::time::sleep(std::time::Duration::from_millis(20)).await;
            }
        }).await.unwrap();
        assert_eq!(std::fs::read(chosen.join("start.bin")).unwrap(), b"test file");
        let notices = manager.take_download_notices();
        assert_eq!(notices.len(), 1);
        assert_eq!(notices[0].id, ids[2]);
        assert!(notices[0].popup);
        assert_eq!(notices[0].file, Some(chosen.join("start.bin")));
        assert!(manager.take_download_notices().is_empty());
        let queue = manager.queue_state();
        let completed = queue.tasks.iter().find(|task| task.id == ids[2]).unwrap();
        assert_eq!(completed.final_size_bytes, Some(9));
        assert!(!folder.join("later.bin").exists());
        assert!(!folder.join("cancel.bin").exists());
        assert!(manager.pending_captured_download().is_none());
        drop(manager);
        server.abort();
        let _ = std::fs::remove_dir_all(folder);
    }
}
