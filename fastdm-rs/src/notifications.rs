use std::path::{Path, PathBuf};

use crate::models::DownloadTask;

pub(crate) const NOTICE_LIMIT: usize = 16;

pub(crate) struct DownloadNotice {
    pub id: String,
    pub title: String,
    pub file: Option<PathBuf>,
    pub completed: bool,
    pub popup: bool,
}

impl DownloadNotice {
    pub(crate) fn for_transition(
        task: &DownloadTask,
        previous: &str,
        show_popup: bool,
        show_toast: bool,
    ) -> Option<Self> {
        if previous != "running" {
            return None;
        }
        let completed = match task.state.as_str() {
            "done" => true,
            "error" if task.status != "Cancelled" => false,
            "expired" => false,
            "paused" if !task.status.starts_with("Paused") => false,
            _ => return None,
        };
        let file =
            (completed && !task.file_path.is_empty()).then(|| PathBuf::from(&task.file_path));
        let popup = show_popup && file.is_some();
        if !popup && !show_toast {
            return None;
        }
        let title = file
            .as_deref()
            .and_then(Path::file_name)
            .and_then(|name| name.to_str())
            .unwrap_or(&task.title)
            .to_owned();
        Some(Self {
            id: task.id.clone(),
            title,
            file,
            completed,
            popup,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sends_one_notice_per_eligible_transition() {
        let mut task: DownloadTask = serde_json::from_value(serde_json::json!({
            "id": "fixture", "url": "https://example.test/file", "title": "Page title",
            "badge": "DIRECT RUST", "state": "done", "status": "Completed", "progress": 1.0,
            "save_dir": "Downloads", "file_path": "Downloads/file.zip"
        }))
        .unwrap();
        let notice = DownloadNotice::for_transition(&task, "running", true, false).unwrap();
        assert!(notice.popup);
        assert_eq!(notice.title, "file.zip");
        assert!(DownloadNotice::for_transition(&task, "done", true, true).is_none());
        assert!(DownloadNotice::for_transition(&task, "running", false, false).is_none());
        assert!(
            !DownloadNotice::for_transition(&task, "running", false, true)
                .unwrap()
                .popup
        );
        task.state = "error".into();
        task.status = "Cancelled".into();
        assert!(DownloadNotice::for_transition(&task, "running", true, true).is_none());
        task.status = "Connection lost".into();
        assert!(
            !DownloadNotice::for_transition(&task, "running", true, true)
                .unwrap()
                .completed
        );
        task.state = "paused".into();
        task.status = "Paused — click Resume anytime".into();
        assert!(DownloadNotice::for_transition(&task, "running", true, true).is_none());
    }
}
