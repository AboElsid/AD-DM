use std::sync::Arc;

use eframe::egui;

use crate::{
    manager::DownloadManager,
    models::{AppLanguage, DownloadTask},
    ui::arabic::tr,
};

#[derive(Clone, Copy)]
pub(super) enum TaskAction {
    Toggle,
    Open,
    Folder,
    CopyLink,
}

impl TaskAction {
    pub(super) const ALL: [Self; 4] = [Self::Toggle, Self::Open, Self::Folder, Self::CopyLink];

    pub(super) fn available(self, task: &DownloadTask) -> bool {
        match self {
            Self::Toggle => matches!(
                task.state.as_str(),
                "queued" | "running" | "paused" | "error"
            ),
            Self::Open => task.state == "done" && !task.file_path.is_empty(),
            Self::Folder => !task.save_dir.is_empty() || !task.file_path.is_empty(),
            Self::CopyLink => !task.url.is_empty(),
        }
    }

    fn shortcut(self) -> egui::KeyboardShortcut {
        use egui::{Key, Modifiers};
        let (modifiers, key) = match self {
            Self::Toggle => (Modifiers::NONE, Key::Space),
            Self::Open => (Modifiers::NONE, Key::Enter),
            Self::Folder => (Modifiers::CTRL, Key::Enter),
            Self::CopyLink => (Modifiers::CTRL, Key::C),
        };
        egui::KeyboardShortcut::new(modifiers, key)
    }

    pub(super) fn consume(self, input: &mut egui::InputState) -> bool {
        let shortcut = self.shortcut();
        let position = input.events.iter().position(|event| match event {
            egui::Event::Copy => matches!(self, Self::CopyLink),
            egui::Event::Key {
                key,
                pressed: true,
                repeat: false,
                modifiers,
                ..
            } => *key == shortcut.logical_key && modifiers.matches_exact(shortcut.modifiers),
            _ => false,
        });
        if let Some(position) = position {
            input.events.remove(position);
            true
        } else {
            false
        }
    }

    pub(super) fn shortcut_label(self, _lang: AppLanguage) -> String {
        match self {
            Self::Toggle => "Space",
            Self::Open => "Enter",
            Self::Folder => "Ctrl+Enter",
            Self::CopyLink => "Ctrl+C",
        }
        .to_owned()
    }

    pub(super) fn label(self, lang: AppLanguage, task: &DownloadTask) -> String {
        match self {
            Self::Toggle if matches!(task.state.as_str(), "queued" | "running") => {
                tr(lang, "Pause", "إيقاف مؤقت")
            }
            Self::Toggle => tr(lang, "Resume", "استئناف"),
            Self::Open => tr(lang, "Open file", "فتح الملف"),
            Self::Folder => tr(lang, "Open folder", "فتح المجلد"),
            Self::CopyLink => tr(lang, "Copy download link", "نسخ رابط التنزيل"),
        }
    }

    pub(super) fn run(
        self,
        ctx: &egui::Context,
        task: &DownloadTask,
        manager: &Arc<DownloadManager>,
        rt: &tokio::runtime::Handle,
    ) {
        match self {
            Self::Toggle if matches!(task.state.as_str(), "queued" | "running") => {
                manager.pause_task(&task.id)
            }
            Self::Toggle => {
                let _runtime = rt.enter();
                manager.resume_selected(&std::collections::HashSet::from([task.id.clone()]));
            }
            Self::Open => {
                let _ = super::super::open_saved_path(std::path::Path::new(&task.file_path), false);
            }
            Self::Folder => {
                let dir = std::path::Path::new(&task.file_path)
                    .parent()
                    .filter(|path| !path.as_os_str().is_empty())
                    .unwrap_or_else(|| std::path::Path::new(&task.save_dir));
                let _ = super::super::open_saved_path(dir, true);
            }
            Self::CopyLink => ctx.copy_text(task.url.clone()),
        }
    }
}
