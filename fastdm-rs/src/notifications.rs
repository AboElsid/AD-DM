use std::path::{Path, PathBuf};

use notify_rust::Notification;

use crate::models::{AppLanguage, DownloadTask};
use crate::ui::arabic::tr;

pub fn show(task: &DownloadTask, lang: AppLanguage) {
    let summary = if task.state == "done" {
        tr(lang, "AD-DM download complete", "اكتمل التحميل في AD-DM")
    } else {
        tr(lang, "AD-DM download needs attention", "تحميل في AD-DM يحتاج إلى المراجعة")
    };
    let title = tr(lang, &task.title, &task.title);
    let folder = Path::new(&task.file_path)
        .parent()
        .filter(|path| !path.as_os_str().is_empty())
        .unwrap_or_else(|| Path::new(&task.save_dir))
        .to_owned();
    let _ = std::thread::Builder::new().name("download-toast".into()).spawn(move || {
        let result = Notification::new()
            .summary(&summary)
            .body(&title)
            .action("folder", &tr(lang, "Open folder", "فتح المجلد"))
            .show();
        match result {
            Ok(handle) => handle.wait_for_action(|action| {
                if matches!(action, "folder" | "default") {
                    open_folder(folder);
                }
            }),
            Err(error) => eprintln!("Could not show Windows notification: {error}"),
        }
    });
}

fn open_folder(path: PathBuf) {
    if path.is_dir() {
        let _ = std::process::Command::new("explorer.exe").arg(path).spawn();
    }
}
