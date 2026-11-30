use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::SystemTime;

use eframe::egui::{self, RichText, Vec2};

use crate::manager::DownloadManager;
use crate::models::{AppLanguage, DownloadRequest, DownloadTask};
use crate::queue_store::HistoryEntry;
use crate::ui::arabic::tr;
use crate::ui::theme::{ghost_button, Palette};

#[derive(Default)]
pub struct HistoryView {
    query: String,
    revision: Option<u64>,
    entries: Vec<HistoryEntry>,
    notice: Option<Notice>,
    delete: Option<PendingDelete>,
}

#[derive(Clone, Copy)]
enum Notice {
    LoadFailed,
    OpenFailed,
    DeleteFailed,
    FileDeleted,
}

struct PendingDelete {
    path: PathBuf,
    size: u64,
    modified: Option<SystemTime>,
}

impl PendingDelete {
    fn new(path: &Path) -> Option<Self> {
        if path.as_os_str().is_empty() {
            return None;
        }
        let metadata = fs::symlink_metadata(path).ok()?;
        metadata.is_file().then(|| Self {
            path: path.to_owned(),
            size: metadata.len(),
            modified: metadata.modified().ok(),
        })
    }

    fn delete(self) -> std::io::Result<()> {
        let current = fs::symlink_metadata(&self.path)?;
        if !current.is_file()
            || self.size != current.len()
            || self.modified != current.modified().ok()
        {
            return Err(std::io::Error::other("File changed before deletion"));
        }
        fs::remove_file(self.path)
    }
}

impl HistoryView {
    pub fn show(
        &mut self,
        ui: &mut egui::Ui,
        p: Palette,
        lang: AppLanguage,
        manager: &Arc<DownloadManager>,
        rt: &tokio::runtime::Handle,
    ) -> bool {
        match manager.download_history(self.revision) {
            Ok(Some((revision, entries))) => {
                self.revision = Some(revision);
                self.entries = entries;
            }
            Ok(None) => {}
            Err(_) => self.notice = Some(Notice::LoadFailed),
        }
        super::reading_row(ui, lang, 34.0, false, |ui| {
            ui.label(
                RichText::new(tr(lang, "Download history", "سجل التحميلات"))
                    .size(25.0)
                    .strong()
                    .color(p.text),
            );
        });
        ui.add_space(2.0);
        super::reading_row(ui, lang, 36.0, false, |ui| {
            ui.add(
                egui::TextEdit::singleline(&mut self.query)
                    .desired_width(280.0)
                    .min_size(Vec2::new(0.0, 34.0))
                    .vertical_align(egui::Align::Center)
                    .horizontal_align(if lang == AppLanguage::Arabic {
                        egui::Align::Max
                    } else {
                        egui::Align::Min
                    })
                    .hint_text(tr(lang, "Search history", "البحث في السجل")),
            );
            if !self.query.is_empty()
                && ui
                    .small_button(tr(lang, "Clear search", "مسح البحث"))
                    .clicked()
            {
                self.query.clear();
            }
        });
        self.confirm_delete(ui.ctx(), p, lang);
        if let Some(notice) = self.notice {
            super::reading_row(ui, lang, 34.0, true, |ui| {
                let (message, color) = match notice {
                    Notice::LoadFailed => (
                        tr(
                            lang,
                            "Could not read download history.",
                            "تعذّرت قراءة سجل التحميلات.",
                        ),
                        p.danger,
                    ),
                    Notice::OpenFailed => (
                        tr(
                            lang,
                            "Could not open the saved path.",
                            "تعذّر فتح مسار الحفظ.",
                        ),
                        p.danger,
                    ),
                    Notice::DeleteFailed => (
                        tr(
                            lang,
                            "Could not delete the file. It may have moved or changed.",
                            "تعذّر حذف الملف. ربما نُقل أو تغيّر.",
                        ),
                        p.danger,
                    ),
                    Notice::FileDeleted => (tr(lang, "File deleted.", "تم حذف الملف."), p.success),
                };
                ui.colored_label(color, message);
                if ui.button(tr(lang, "Dismiss", "إخفاء")).clicked() {
                    self.notice = None;
                }
            });
        }
        ui.add_space(12.0);
        let query = self.query.trim().to_lowercase();
        let visible: Vec<_> = self
            .entries
            .iter()
            .filter(|entry| {
                let task = &entry.task;
                query.is_empty()
                    || task.title.to_lowercase().contains(&query)
                    || task.file_path.to_lowercase().contains(&query)
                    || task.url.to_lowercase().contains(&query)
            })
            .collect();
        if visible.is_empty() {
            let empty = if query.is_empty() {
                tr(
                    lang,
                    "Completed downloads will appear here.",
                    "ستظهر التحميلات المكتملة هنا.",
                )
            } else {
                tr(
                    lang,
                    "No downloads match your search.",
                    "لا توجد تحميلات تطابق البحث.",
                )
            };
            super::reading_row(ui, lang, 36.0, false, |ui| {
                ui.label(RichText::new(empty).color(p.muted));
            });
            return false;
        }
        let mut action = None;
        egui::ScrollArea::vertical()
            .id_salt("download_history")
            .auto_shrink([false, false])
            .show_rows(ui, 91.0, visible.len(), |ui, rows| {
                for index in rows {
                    let entry = visible[index];
                    ui.push_id(&entry.task.id, |ui| {
                        if let Some(chosen) = history_row(ui, p, lang, entry) {
                            action = Some((entry, chosen));
                        }
                    });
                }
            });
        let Some((entry, action)) = action else {
            return false;
        };
        let task = &entry.task;
        let file = Path::new(&task.file_path);
        match action {
            HistoryAction::OpenFile => {
                if !file.is_file() || super::open_saved_path(file, false).is_err() {
                    self.notice = Some(Notice::OpenFailed);
                }
            }
            HistoryAction::OpenFolder => {
                let folder = file
                    .parent()
                    .filter(|path| path.is_dir())
                    .unwrap_or_else(|| Path::new(&task.save_dir));
                if !folder.is_dir() || super::open_saved_path(folder, true).is_err() {
                    self.notice = Some(Notice::OpenFailed);
                }
            }
            HistoryAction::Redownload => {
                let _runtime = rt.enter();
                manager.enqueue(repeat_request(task));
                return true;
            }
            HistoryAction::Delete => {
                self.delete = PendingDelete::new(file);
                if self.delete.is_none() {
                    self.notice = Some(Notice::DeleteFailed);
                }
            }
        }
        false
    }

    fn confirm_delete(&mut self, ctx: &egui::Context, p: Palette, lang: AppLanguage) {
        let Some(pending) = &self.delete else { return };
        let mut open = true;
        let mut confirmed = false;
        let mut canceled = false;
        egui::Window::new(tr(lang, "Delete file from disk?", "حذف الملف من القرص؟"))
            .id(egui::Id::new("history_delete"))
            .open(&mut open)
            .collapsible(false)
            .resizable(false)
            .anchor(egui::Align2::CENTER_CENTER, Vec2::ZERO)
            .show(ctx, |ui| {
                ui.set_width(380.0);
                let path = pending.path.to_string_lossy();
                ui.add(egui::Label::new(path.as_ref()).truncate())
                    .on_hover_text(path.as_ref());
                super::reading_row(ui, lang, 34.0, false, |ui| {
                    canceled = ghost_button(
                        ui,
                        p,
                        &tr(lang, "Cancel", "إلغاء"),
                        Vec2::new(90.0, 30.0),
                        true,
                    )
                    .clicked();
                    confirmed = ui
                        .button(RichText::new(tr(lang, "Delete file", "حذف الملف")).color(p.danger))
                        .clicked();
                });
            });
        if confirmed {
            let pending = self.delete.take().expect("pending delete");
            self.notice = Some(if pending.delete().is_ok() {
                Notice::FileDeleted
            } else {
                Notice::DeleteFailed
            });
        } else if canceled || !open || ctx.input(|input| input.key_pressed(egui::Key::Escape)) {
            self.delete = None;
        }
    }
}

#[derive(Clone, Copy)]
enum HistoryAction {
    OpenFile,
    OpenFolder,
    Redownload,
    Delete,
}

fn history_row(
    ui: &mut egui::Ui,
    p: Palette,
    lang: AppLanguage,
    entry: &HistoryEntry,
) -> Option<HistoryAction> {
    let mut selected = None;
    let task = &entry.task;
    egui::Frame::none()
        .fill(p.card)
        .rounding(8.0)
        .stroke(egui::Stroke::new(1.0_f32, p.card_border))
        .inner_margin(egui::Margin::symmetric(11.0, 7.0))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.spacing_mut().item_spacing.y = 4.0;
            let title = super::downloads_view::display_title(&task.title);
            super::reading_row(ui, lang, 19.0, false, |ui| {
                ui.add(egui::Label::new(RichText::new(title).strong().color(p.text)).truncate())
                    .on_hover_text(&task.file_path);
            });
            let date = entry
                .completed_at
                .and_then(|time| chrono::DateTime::from_timestamp(time, 0))
                .map(|time| {
                    time.with_timezone(&chrono::Local)
                        .format("%Y-%m-%d %H:%M")
                        .to_string()
                })
                .unwrap_or_else(|| tr(lang, "Completion time unavailable", "وقت الاكتمال غير متاح"));
            super::reading_row(ui, lang, 16.0, false, |ui| {
                ui.label(RichText::new(date).small().color(p.muted));
            });
            super::reading_row(ui, lang, 34.0, true, |ui| {
                let has_file = !task.file_path.is_empty();
                if ghost_button(
                    ui,
                    p,
                    &tr(lang, "Open file", "فتح الملف"),
                    Vec2::new(100.0, 26.0),
                    has_file,
                )
                .clicked()
                {
                    selected = Some(HistoryAction::OpenFile);
                }
                if ghost_button(
                    ui,
                    p,
                    &tr(lang, "Re-download", "إعادة التحميل"),
                    Vec2::new(108.0, 26.0),
                    true,
                )
                .clicked()
                {
                    selected = Some(HistoryAction::Redownload);
                }
                ui.menu_button(tr(lang, "More", "المزيد"), |ui| {
                    if ui
                        .add_enabled(
                            has_file || !task.save_dir.is_empty(),
                            egui::Button::new(tr(lang, "Open folder", "فتح المجلد")),
                        )
                        .clicked()
                    {
                        selected = Some(HistoryAction::OpenFolder);
                        ui.close_menu();
                    }
                    if ui
                        .add_enabled(
                            has_file,
                            egui::Button::new(
                                RichText::new(tr(lang, "Delete from disk", "الحذف من القرص"))
                                    .color(p.danger),
                            ),
                        )
                        .clicked()
                    {
                        selected = Some(HistoryAction::Delete);
                        ui.close_menu();
                    }
                });
            });
        });
    selected
}

fn repeat_request(task: &DownloadTask) -> DownloadRequest {
    DownloadRequest {
        url: task.url.clone(),
        title: task.title.clone(),
        mode: task.mode.clone(),
        quality: task.quality.clone(),
        trim_start: task.trim_start.clone(),
        trim_end: task.trim_end.clone(),
        subtitles: task.subtitles,
        playlist: task.playlist,
        referer: task.referer.clone(),
        page_url: task.page_url.clone(),
        extension_origin: task.extension_origin.clone(),
        filename_hint: task.filename_hint.clone(),
        requires_browser_session: task.requires_browser_session,
        ..Default::default()
    }
}
