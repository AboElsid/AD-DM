use std::sync::Arc;

use eframe::egui::{self, FontId, RichText, Stroke, Vec2};

use crate::config::format_bytes;
use crate::file_integrity::{HashMatch, HashStatus};
use crate::manager::DownloadManager;
use crate::models::{AppLanguage, DownloadPriority, DownloadTask};
use crate::ui::arabic::{localize_status, shape_arabic, tr};
use crate::ui::theme::{gradient_rect, ghost_button, paint_icon, with_alpha, Icon, Palette};

use super::{Filter, QueueView};

const ROW_HEIGHT: f32 = 48.0;
const PICK: f32 = 30.0;
const ICON: f32 = 40.0;
const STATUS: f32 = 118.0;
const PROGRESS: f32 = 170.0;
const SPEED: f32 = 100.0;
const ETA: f32 = 70.0;

pub(super) fn render_table(
    ui: &mut egui::Ui,
    p: Palette,
    lang: AppLanguage,
    tasks: &[&DownloadTask],
    view: &mut QueueView,
    manager: &DownloadManager,
) {
    egui::Frame::none()
        .fill(p.card)
        .stroke(Stroke::new(1.0_f32, p.card_border))
        .rounding(10.0)
        .inner_margin(egui::Margin::same(10.0))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            let gaps = ui.spacing().item_spacing.x * 6.0;
            let name_width =
                (ui.available_width() - PICK - ICON - STATUS - PROGRESS - SPEED - ETA - gaps - 18.0)
                    .max(148.0);
            ui.horizontal(|ui| {
                let mut checked =
                    !tasks.is_empty() && tasks.iter().all(|task| view.selected.contains(&task.id));
                if ui
                    .add_enabled_ui(!tasks.is_empty(), |ui| {
                        ui.add_sized([PICK, 24.0], egui::Checkbox::without_text(&mut checked))
                            .on_hover_text(tr(lang, "Select visible downloads", "تحديد التحميلات الظاهرة"))
                    })
                    .inner
                    .changed()
                {
                    for task in tasks {
                        if checked {
                            view.selected.insert(task.id.clone());
                        } else {
                            view.selected.remove(&task.id);
                        }
                    }
                }
                ui.allocate_exact_size(Vec2::new(ICON, 24.0), egui::Sense::hover());
                name_cell(
                    ui,
                    name_width,
                    24.0,
                    RichText::new(tr(lang, "File name", "اسم الملف")).small().strong().color(p.muted),
                    false,
                );
                heading(ui, p, STATUS, tr(lang, "Status", "الحالة"));
                heading(ui, p, PROGRESS, tr(lang, "Progress", "التقدّم"));
                heading(ui, p, SPEED, tr(lang, "Speed", "السرعة"));
                heading(ui, p, ETA, tr(lang, "Remaining", "المتبقي"));
            });
            ui.add_space(2.0);
            let y = ui.cursor().top();
            ui.painter().hline(
                ui.max_rect().x_range(),
                y,
                Stroke::new(1.0_f32, p.card_border),
            );
            ui.add_space(6.0);

            if tasks.is_empty() {
                ui.vertical_centered(|ui| {
                    ui.add_space(46.0);
                    let message = if view.filter == Filter::All && view.query.is_empty() {
                        tr(lang, "Your download queue is empty.", "طابور التحميل فاضي.")
                    } else {
                        tr(lang, "No downloads match this view.", "مفيش تحميلات مطابقة.")
                    };
                    ui.label(RichText::new(message).color(p.muted));
                    ui.add_space(46.0);
                });
                return;
            }

            egui::ScrollArea::vertical()
                .auto_shrink([false, false])
                .show_rows(ui, ROW_HEIGHT, tasks.len(), |ui, rows| {
                    for index in rows {
                        ui.push_id(&tasks[index].id, |ui| {
                            let row = task_row(ui, p, lang, tasks[index], view, name_width);
                            if tasks[index].state == "queued" {
                                queue_drop(ui, p, &row, tasks[index], manager);
                            }
                        });
                    }
                });
        });
}

fn heading(ui: &mut egui::Ui, p: Palette, width: f32, text: String) {
    ui.add_sized(
        [width, 24.0],
        egui::Label::new(RichText::new(text).small().strong().color(p.muted)).truncate(),
    );
}

fn kind_icon(title: &str) -> Icon {
    let ext = title.rsplit_once('.').map(|(_, e)| e.to_ascii_lowercase()).unwrap_or_default();
    match ext.as_str() {
        "mp4" | "mkv" | "webm" | "mov" | "avi" | "m4v" => Icon::Video,
        "mp3" | "m4a" | "wav" | "flac" | "opus" | "aac" | "ogg" => Icon::Audio,
        _ => Icon::File,
    }
}

fn task_row(
    ui: &mut egui::Ui,
    p: Palette,
    lang: AppLanguage,
    task: &DownloadTask,
    view: &mut QueueView,
    name_width: f32,
) -> egui::Response {
    let mut checked = view.selected.contains(&task.id);
    let focused = view.detail.as_ref() == Some(&task.id);
    let fill = if checked || focused { p.nav_active } else { p.card };
    egui::Frame::none().fill(fill).rounding(8.0).show(ui, |ui| {
        ui.horizontal(|ui| {
            if ui
                .add_sized([PICK, ROW_HEIGHT], egui::Checkbox::without_text(&mut checked))
                .changed()
            {
                if checked {
                    view.selected.insert(task.id.clone());
                } else {
                    view.selected.remove(&task.id);
                }
            }

            let waiting = task.state == "queued";
            let sense = if waiting { egui::Sense::drag() } else { egui::Sense::hover() };
            let (tile, grip) = ui.allocate_exact_size(Vec2::new(ICON, ROW_HEIGHT), sense);
            let box_rect = egui::Rect::from_center_size(tile.center(), Vec2::splat(32.0));
            ui.painter().rect_filled(box_rect, 8.0, with_alpha(p.accent, 28));
            if waiting {
                grip.dnd_set_drag_payload(QueueDrag { id: task.id.clone(), priority: task.priority });
                let hint = tr(lang, "Drag to reorder within this priority", "اسحب لإعادة الترتيب ضمن هذه الأولوية");
                grip.on_hover_text(format!("{} · {hint}", priority_label(lang, task.priority)));
                paint_icon(ui.painter(), Icon::Grip, box_rect.center(), 7.5,
                    if task.priority == DownloadPriority::High { p.accent } else { p.muted });
            } else {
                paint_icon(ui.painter(), kind_icon(&task.title), box_rect.center(), 7.5, p.accent);
            }

            let title = if task.title == "Fetching..." {
                tr(lang, "Getting file name…", "جاري جلب اسم الملف…")
            } else {
                display_title(&task.title)
            };
            let link = RichText::new(&title).size(14.0).color(if focused { p.accent } else { p.text });
            if name_cell(ui, name_width, ROW_HEIGHT, link, true)
                .on_hover_text(title)
                .clicked()
            {
                view.detail = if focused { None } else { Some(task.id.clone()) };
            }

            let (state, color) = match task.state.as_str() {
                "running"
                    if task.status.starts_with("Finalizing media") || task.status.starts_with("Merging") =>
                {
                    (tr(lang, "Preparing", "جاري التجهيز"), p.accent)
                }
                "running" => (tr(lang, "Downloading", "قيد التحميل"), p.accent),
                "queued" => (tr(lang, "Waiting", "في الانتظار"), p.muted),
                "done" => (tr(lang, "Completed", "مكتمل"), p.success),
                "paused" => (tr(lang, "Paused", "متوقف"), p.muted),
                "expired" => (tr(lang, "Link expired", "انتهت صلاحية الرابط"), p.danger),
                _ => (tr(lang, "Needs attention", "يحتاج مراجعة"), p.danger),
            };
            status_pill(ui, state, color);

            let progress = if task.state == "done" { 1.0 } else { task.progress as f32 };
            progress_bar(ui, p, progress.clamp(0.0, 1.0), task.state == "done");

            let speed = task.speed_bytes_per_sec.map(|speed| format!("{}/s", format_bytes(speed)));
            let eta = task.eta_seconds.map(format_eta);
            cell(
                ui,
                SPEED,
                RichText::new(speed.as_deref().unwrap_or("—")).monospace().size(12.5).color(p.muted),
            );
            cell(
                ui,
                ETA,
                RichText::new(eta.as_deref().unwrap_or("—")).monospace().size(12.5).color(p.muted),
            );
        });
    }).response
}

struct QueueDrag {
    id: String,
    priority: DownloadPriority,
}

fn queue_drop(
    ui: &egui::Ui,
    p: Palette,
    row: &egui::Response,
    task: &DownloadTask,
    manager: &DownloadManager,
) {
    let Some(drag) = row.dnd_hover_payload::<QueueDrag>() else { return };
    if drag.id == task.id || drag.priority != task.priority {
        return;
    }
    let after = ui.ctx().pointer_interact_pos().is_some_and(|pointer| pointer.y >= row.rect.center().y);
    let y = if after { row.rect.bottom() } else { row.rect.top() };
    ui.painter().hline(row.rect.x_range(), y, Stroke::new(2.0_f32, p.accent));
    if let Some(drag) = row.dnd_release_payload::<QueueDrag>() {
        manager.move_queued_task(&drag.id, &task.id, after);
    }
}

fn priority_label(lang: AppLanguage, priority: DownloadPriority) -> String {
    match priority {
        DownloadPriority::High => tr(lang, "High", "عالية"),
        DownloadPriority::Normal => tr(lang, "Normal", "عادية"),
        DownloadPriority::Low => tr(lang, "Low", "منخفضة"),
    }
}

fn status_pill(ui: &mut egui::Ui, text: String, color: egui::Color32) {
    let (rect, _) = ui.allocate_exact_size(Vec2::new(STATUS, ROW_HEIGHT), egui::Sense::hover());
    let g = ui.painter().layout_no_wrap(text, FontId::proportional(12.0), color);
    let w = (g.size().x + 22.0).min(STATUS - 4.0);
    let pill = egui::Rect::from_min_size(
        egui::pos2(rect.left(), rect.center().y - 12.0),
        Vec2::new(w, 24.0),
    );
    ui.painter().rect_filled(pill, 6.0, with_alpha(color, 28));
    ui.painter().circle_filled(egui::pos2(pill.left() + 10.0, pill.center().y), 3.0, color);
    let pos = egui::pos2(pill.left() + 19.0, pill.center().y - g.size().y / 2.0);
    ui.painter().galley(pos, g, color);
}

fn progress_bar(ui: &mut egui::Ui, p: Palette, progress: f32, done: bool) {
    let (rect, _) = ui.allocate_exact_size(Vec2::new(PROGRESS, ROW_HEIGHT), egui::Sense::hover());
    let bar = egui::Rect::from_min_size(
        egui::pos2(rect.left(), rect.center().y - 3.0),
        Vec2::new(PROGRESS - 48.0, 6.0),
    );
    ui.painter().rect_filled(bar, 3.0, with_alpha(p.muted, 40));
    if progress > 0.0 {
        let fill = egui::Rect::from_min_size(bar.min, Vec2::new((bar.width() * progress).max(6.0), 6.0));
        if done {
            ui.painter().rect_filled(fill, 3.0, p.success);
        } else {
            gradient_rect(ui.painter(), fill, 3.0, p.accent, p.accent2);
        }
    }
    ui.painter().text(
        egui::pos2(rect.right() - 2.0, rect.center().y),
        egui::Align2::RIGHT_CENTER,
        format!("{:.0}%", progress * 100.0),
        FontId::monospace(12.0),
        p.muted,
    );
}

fn name_cell(
    ui: &mut egui::Ui,
    width: f32,
    height: f32,
    text: RichText,
    clickable: bool,
) -> egui::Response {
    let (rect, _) = ui.allocate_exact_size(egui::vec2(width, height), egui::Sense::hover());
    let mut cell = ui.new_child(
        egui::UiBuilder::new()
            .max_rect(rect)
            .layout(egui::Layout::left_to_right(egui::Align::Center)),
    );
    cell.set_clip_rect(ui.clip_rect().intersect(rect));
    let label = egui::Label::new(text).truncate();
    if clickable {
        cell.add(label.sense(egui::Sense::click()))
            .on_hover_cursor(egui::CursorIcon::PointingHand)
    } else {
        cell.add(label)
    }
}

fn display_title(title: &str) -> String {
    match title.rsplit_once('.') {
        Some((stem, ext))
            if !stem.is_empty()
                && !ext.is_empty()
                && ext.len() <= 8
                && ext.bytes().all(|byte| byte.is_ascii_alphanumeric()) =>
        {
            format!("{}.{}", shape_arabic(stem), ext)
        }
        _ => shape_arabic(title),
    }
}

fn cell(ui: &mut egui::Ui, width: f32, text: RichText) {
    ui.add_sized([width, ROW_HEIGHT], egui::Label::new(text).truncate());
}

fn format_eta(seconds: u64) -> String {
    if seconds >= 3600 {
        format!(
            "{}:{:02}:{:02}",
            seconds / 3600,
            (seconds / 60) % 60,
            seconds % 60
        )
    } else {
        format!("{}:{:02}", seconds / 60, seconds % 60)
    }
}

pub(super) fn render_details(
    ui: &mut egui::Ui,
    p: Palette,
    lang: AppLanguage,
    task: &DownloadTask,
    detail: &mut Option<String>,
    manager: &Arc<DownloadManager>,
    rt: &tokio::runtime::Handle,
) {
    let ctx = ui.ctx().clone();
    let mut open = true;
    let title = if task.title == "Fetching..." {
        tr(lang, "Getting file name…", "جاري جلب اسم الملف…")
    } else {
        display_title(&task.title)
    };
    egui::Window::new(RichText::new(tr(lang, "Download details", "تفاصيل التحميل")).size(15.0).strong())
        .id(egui::Id::new("task_details_window"))
        .open(&mut open)
        .collapsible(false)
        .resizable(false)
        .anchor(egui::Align2::CENTER_CENTER, Vec2::ZERO)
        .frame(
            egui::Frame::window(&ctx.style())
                .fill(p.card)
                .stroke(Stroke::new(1.0_f32, p.card_border))
                .rounding(10.0)
                .inner_margin(egui::Margin::same(20.0)),
        )
        .show(&ctx, |ui| {
            ui.set_width(540.0);
            ui.add(egui::Label::new(RichText::new(&title).size(16.0).strong().color(p.text)).truncate());
            ui.label(RichText::new(localize_status(lang, &task.status)).color(
                if task.state == "error" { p.danger } else { p.muted },
            ));
            ui.add_space(6.0);

            // progress
            let progress = if task.state == "done" { 1.0 } else { (task.progress as f32).clamp(0.0, 1.0) };
            let (rect, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 8.0), egui::Sense::hover());
            ui.painter().rect_filled(rect, 4.0, with_alpha(p.muted, 40));
            if progress > 0.0 {
                let fill = egui::Rect::from_min_size(rect.min, Vec2::new((rect.width() * progress).max(8.0), 8.0));
                let col = if task.state == "done" { p.success } else { p.accent };
                ui.painter().rect_filled(fill, 4.0, col);
            }
            ui.add_space(2.0);
            let speed = task.speed_bytes_per_sec.map(|s| format!("{}/s", format_bytes(s)));
            let eta = task.eta_seconds.map(format_eta);
            ui.horizontal(|ui| {
                ui.label(RichText::new(format!("{:.0}%", progress * 100.0)).monospace().color(p.text));
                ui.label(RichText::new("•").color(p.muted));
                ui.label(RichText::new(speed.as_deref().unwrap_or("—")).monospace().color(p.muted));
                ui.label(RichText::new("•").color(p.muted));
                ui.label(RichText::new(eta.as_deref().unwrap_or("—")).monospace().color(p.muted));
            });
            ui.add_space(8.0);

            for (label, value) in [
                (tr(lang, "Source", "المصدر"), &task.url),
                (tr(lang, "Folder", "المجلد"), &task.save_dir),
            ] {
                ui.label(RichText::new(label).size(12.0).color(p.muted));
                ui.add(egui::Label::new(RichText::new(value).color(p.text)).truncate())
                    .on_hover_text(value);
                ui.add_space(2.0);
            }
            ui.add_space(8.0);

            if task.state == "expired" {
                if let Some(page_url) = crate::link_refresh::web_url(&task.page_url) {
                    ui.hyperlink_to(tr(lang, "Open the original page", "فتح الصفحة الأصلية"), page_url.as_str());
                }
                let draft_id = ui.id().with((&task.id, "replacement_link"));
                let (mut text, mut rejected): (String, bool) = ui.data(|data| {
                    data.get_temp(draft_id).unwrap_or_default()
                });
                ui.horizontal(|ui| {
                    if ui.add(egui::TextEdit::singleline(&mut text).id_salt(draft_id)
                        .desired_width(300.0)
                        .hint_text(tr(lang, "Paste a fresh link", "ألصق رابطاً جديداً"))).changed()
                    {
                        rejected = false;
                    }
                    let can_resume = !text.trim().is_empty();
                    if ghost_button(ui, p, &tr(lang, "Resume with link", "استئناف بهذا الرابط"),
                        Vec2::new(145.0, 30.0), can_resume).clicked() && can_resume
                    {
                        let _guard = rt.enter();
                        rejected = !manager.refresh_link(&task.id, text.trim(), None);
                        if !rejected {
                            text.clear();
                        }
                    }
                });
                if rejected {
                    ui.label(tr(lang, "Use a fresh link for the same file.", "استخدم رابطاً جديداً للملف نفسه."));
                }
                ui.data_mut(|data| data.insert_temp(draft_id, (text, rejected)));
                ui.add_space(8.0);
            }

            if task.state != "done" {
                ui.horizontal(|ui| {
                    ui.label(tr(lang, "Queue priority", "أولوية التحميل"));
                    let mut priority = task.priority;
                    egui::ComboBox::from_id_salt((&task.id, "queue_priority"))
                        .selected_text(priority_label(lang, priority))
                        .show_ui(ui, |ui| {
                            for option in DownloadPriority::ALL {
                                ui.selectable_value(&mut priority, option, priority_label(lang, option));
                            }
                        });
                    if priority != task.priority {
                        manager.set_task_priority(&task.id, priority);
                    }
                });
                ui.horizontal_wrapped(|ui| {
                    ui.label(tr(lang, "Task speed limit (KB/s)", "حد سرعة التحميل (كيلوبايت/ث)"));
                    let mut limit = task.speed_limit_kib;
                    if ui.add(egui::DragValue::new(&mut limit)
                        .range(0..=crate::models::MAX_SPEED_LIMIT_KIB)).changed()
                    {
                        manager.set_task_speed_limit(&task.id, limit);
                    }
                });
                ui.label(RichText::new(tr(
                    lang,
                    "Enter 0 to use the global limit. Changes apply on start or resume.",
                    "أدخل 0 لاستخدام الحد العام. تُطبّق التغييرات عند البدء أو الاستئناف.",
                )).size(12.0).color(p.muted));
                ui.add_space(8.0);
            }
            integrity_details(ui, p, lang, task, manager, rt);
            ui.horizontal_wrapped(|ui| {
                let sz = Vec2::new(122.0, 32.0);
                if ghost_button(ui, p, &tr(lang, "Copy link", "نسخ الرابط"), sz, true).clicked() {
                    ui.ctx().copy_text(task.url.clone());
                }
                if ghost_button(ui, p, &tr(lang, "Open folder", "فتح المجلد"), sz, true).clicked() {
                    let _ = std::process::Command::new("explorer").arg(&task.save_dir).spawn();
                }
                if task.state == "done"
                    && std::path::Path::new(&task.file_path).is_file()
                    && ghost_button(ui, p, &tr(lang, "Open file", "فتح الملف"), sz, true).clicked()
                {
                    let _ = std::process::Command::new("explorer").arg(&task.file_path).spawn();
                }
                if matches!(task.state.as_str(), "running" | "queued") {
                    if ghost_button(ui, p, &tr(lang, "Cancel", "إلغاء"), sz, true).clicked() {
                        manager.cancel_task(&task.id);
                    }
                } else if ghost_button(ui, p, &tr(lang, "Remove from queue", "إزالة من الطابور"), Vec2::new(160.0, 32.0), true)
                    .clicked()
                {
                    manager.remove_task(&task.id);
                    *detail = None;
                }
            });
        });
    if !open {
        *detail = None;
    }
}

fn integrity_details(
    ui: &mut egui::Ui,
    p: Palette,
    lang: AppLanguage,
    task: &DownloadTask,
    manager: &Arc<DownloadManager>,
    rt: &tokio::runtime::Handle,
) {
    let integrity = &task.integrity;
    egui::CollapsingHeader::new(tr(lang, "File integrity", "سلامة الملف"))
        .id_salt((&task.id, "file_integrity"))
        .show(ui, |ui| {
            let mut sha256 = integrity.expected_sha256.clone();
            let mut md5 = integrity.expected_md5.clone();
            let computed = integrity.computed.as_ref();
            let sha_changed = hash_row(
                ui, p, lang, tr(lang, "Expected SHA-256", "بصمة SHA-256 المتوقعة"),
                &mut sha256, integrity.sha256_match(), computed.map(|hashes| hashes.sha256.as_str()),
            );
            let md5_changed = hash_row(
                ui, p, lang, tr(lang, "Expected MD5", "بصمة MD5 المتوقعة"),
                &mut md5, integrity.md5_match(), computed.map(|hashes| hashes.md5.as_str()),
            );
            if sha_changed || md5_changed {
                let _guard = rt.enter();
                manager.set_expected_hashes(&task.id, sha256, md5);
            }
            if task.state == "done" {
                let checking = integrity.status.is_checking();
                if checking {
                    ui.label(tr(lang, "Calculating hashes…", "جارٍ حساب البصمات…"));
                } else if integrity.status == HashStatus::Failed {
                    ui.colored_label(p.danger, tr(lang, "Could not read the saved file.", "تعذّرت قراءة الملف المحفوظ."));
                }
                let can_check = !checking && !task.file_path.is_empty();
                if ghost_button(ui, p, &tr(lang, "Check file", "فحص الملف"),
                    Vec2::new(104.0, 28.0), can_check).clicked() && can_check
                {
                    let _guard = rt.enter();
                    manager.check_file_integrity(&task.id);
                }
            }
        });
    ui.add_space(8.0);
}

fn hash_row(
    ui: &mut egui::Ui,
    p: Palette,
    lang: AppLanguage,
    label: String,
    expected: &mut String,
    comparison: HashMatch,
    computed: Option<&str>,
) -> bool {
    let mut changed = false;
    ui.horizontal_wrapped(|ui| {
        ui.label(label);
        changed = ui.add(egui::TextEdit::singleline(expected).font(egui::TextStyle::Monospace)
            .desired_width(220.0).char_limit(80)).changed();
        let result = match comparison {
            HashMatch::NoExpected => None,
            HashMatch::Invalid => Some((tr(lang, "Invalid hash", "بصمة غير صالحة"), p.danger)),
            HashMatch::Pending => Some((tr(lang, "Awaiting check", "في انتظار الفحص"), p.muted)),
            HashMatch::Match => Some((tr(lang, "Match", "متطابقة"), p.success)),
            HashMatch::Mismatch => Some((tr(lang, "Mismatch", "غير متطابقة"), p.danger)),
        };
        if let Some((text, color)) = result {
            ui.colored_label(color, text);
        }
    });
    if let Some(value) = computed {
        ui.horizontal_wrapped(|ui| {
            ui.add(egui::Label::new(RichText::new(value).monospace().size(11.5)).truncate())
                .on_hover_text(value);
            if ghost_button(ui, p, &tr(lang, "Copy hash", "نسخ البصمة"), Vec2::new(97.0, 26.0), true).clicked() {
                ui.ctx().copy_text(value.to_owned());
            }
        });
    }
    changed
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn file_names_reserve_the_same_width_in_every_row() {
        let ctx = egui::Context::default();
        let _ = ctx.run(egui::RawInput::default(), |ctx| {
            egui::CentralPanel::default().show(ctx, |ui| {
                let mut next_columns = Vec::new();
                for name in ["a.zip", "Lecture recording.mp4", "ملفات الجلسة.zip"] {
                    ui.horizontal(|ui| {
                        name_cell(
                            ui,
                            240.0,
                            ROW_HEIGHT,
                            RichText::new(display_title(name)),
                            true,
                        );
                        next_columns.push(ui.cursor().left());
                    });
                }
                assert!(next_columns.windows(2).all(|pair| pair[0] == pair[1]));
            });
        });
    }

    #[test]
    fn arabic_file_names_keep_the_extension_readable() {
        let title = display_title("ملفات الجلسة.zip");
        assert!(title.ends_with(".zip"));
        assert!(title
            .chars()
            .any(|ch| ('\u{fe70}'..='\u{feff}').contains(&ch)));
        assert_eq!(
            display_title("Lecture recording.mp4"),
            "Lecture recording.mp4"
        );
    }
}
