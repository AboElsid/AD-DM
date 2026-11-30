use std::sync::Arc;

use eframe::egui::{self, FontId, RichText, Stroke, Vec2};

use crate::config::format_bytes;
use crate::file_integrity::{HashMatch, HashStatus};
use crate::manager::DownloadManager;
use crate::models::{AppLanguage, DownloadPriority, DownloadTask};
use crate::ui::arabic::{localize_status, shape_arabic, tr};
use crate::ui::theme::{ghost_button, gradient_button, mix, paint_icon, Icon, Palette};

use super::QueueView;

const ROW_HEIGHT: f32 = 61.0;
const PICK: f32 = 26.0;
const ICON: f32 = 32.0;
const PROGRESS: f32 = 104.0;

pub(super) fn render_list(
    ui: &mut egui::Ui,
    p: Palette,
    lang: AppLanguage,
    tasks: &[&DownloadTask],
    view: &mut QueueView,
    manager: &DownloadManager,
) {
    super::super::reading_row(ui, lang, 30.0, false, |ui| {
        let mut all = tasks.iter().all(|task| view.selected.contains(&task.id));
        if ui
            .checkbox(
                &mut all,
                tr(lang, "Select visible files", "تحديد الملفات المعروضة"),
            )
            .changed()
        {
            for task in tasks {
                if all {
                    view.selected.insert(task.id.clone());
                } else {
                    view.selected.remove(&task.id);
                }
            }
        }
    });
    ui.separator();
    let name_width = (ui.available_width() - PICK - ICON - PROGRESS - 56.0).max(36.0);
    egui::ScrollArea::vertical()
        .auto_shrink([false, false])
        .show_rows(ui, ROW_HEIGHT + 1.0, tasks.len(), |ui, rows| {
            for index in rows {
                ui.push_id(&tasks[index].id, |ui| {
                    let row = task_row(ui, p, lang, tasks[index], view, name_width);
                    if tasks[index].state == "queued" {
                        queue_drop(ui, p, &row, tasks[index], manager);
                    }
                });
            }
        });
}

fn kind_icon(title: &str) -> Icon {
    let ext = title
        .rsplit_once('.')
        .map(|(_, e)| e.to_ascii_lowercase())
        .unwrap_or_default();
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
    let fill = if focused {
        mix(p.card_hover, p.accent, 0.09)
    } else if checked {
        p.nav_active
    } else {
        p.card
    };
    egui::Frame::none()
        .fill(fill)
        .stroke(Stroke::new(
            0.5_f32,
            if focused {
                mix(p.card_border, p.accent, 0.45)
            } else {
                p.card_border
            },
        ))
        .inner_margin(egui::Margin::symmetric(8.0, 0.0))
        .rounding(8.0)
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            super::super::reading_row(ui, lang, ROW_HEIGHT, false, |ui| {
                ui.spacing_mut().item_spacing.x = 7.0;
                if ui
                    .add_sized(
                        [PICK, ROW_HEIGHT],
                        egui::Checkbox::without_text(&mut checked),
                    )
                    .changed()
                {
                    if checked {
                        view.selected.insert(task.id.clone());
                    } else {
                        view.selected.remove(&task.id);
                    }
                }

                let waiting = task.state == "queued";
                let sense = if waiting {
                    egui::Sense::drag()
                } else {
                    egui::Sense::click()
                };
                let (tile, grip) = ui.allocate_exact_size(Vec2::new(ICON, ROW_HEIGHT), sense);
                let box_rect = egui::Rect::from_center_size(tile.center(), Vec2::splat(28.0));
                ui.painter()
                    .rect_filled(box_rect, 8.0, mix(p.card, p.accent, 0.20));
                if waiting {
                    grip.dnd_set_drag_payload(QueueDrag {
                        id: task.id.clone(),
                        priority: task.priority,
                    });
                    let hint = tr(
                        lang,
                        "Drag to reorder within this priority",
                        "اسحب لإعادة الترتيب ضمن هذه الأولوية",
                    );
                    grip.on_hover_text(format!("{} · {hint}", priority_label(lang, task.priority)));
                    paint_icon(
                        ui.painter(),
                        Icon::Grip,
                        box_rect.center(),
                        7.5,
                        if task.priority == DownloadPriority::High {
                            p.accent
                        } else {
                            p.muted
                        },
                    );
                } else {
                    if grip
                        .on_hover_cursor(egui::CursorIcon::PointingHand)
                        .clicked()
                    {
                        view.detail = Some(task.id.clone());
                    }
                    paint_icon(
                        ui.painter(),
                        kind_icon(&task.title),
                        box_rect.center(),
                        7.5,
                        p.accent,
                    );
                }

                let title = if task.title == "Fetching..." {
                    tr(lang, "Getting file name…", "جارٍ تحديد اسم الملف…")
                } else {
                    display_title(&task.title)
                };
                let (state, color) = match task.state.as_str() {
                    "running"
                        if task.status.starts_with("Finalizing media")
                            || task.status.starts_with("Merging") =>
                    {
                        (tr(lang, "Preparing", "جارٍ تجهيز الملف"), p.accent)
                    }
                    "running" => (tr(lang, "Downloading", "قيد التحميل"), p.accent),
                    "queued" => (tr(lang, "Waiting", "في الانتظار"), p.muted),
                    "done" => (tr(lang, "Completed", "مكتمل"), p.success),
                    "paused" => (tr(lang, "Paused", "متوقف مؤقتًا"), p.muted),
                    "expired" => (tr(lang, "Link expired", "انتهت صلاحية الرابط"), p.danger),
                    _ => (tr(lang, "Needs attention", "بحاجة إلى مراجعة"), p.danger),
                };
                let (text_rect, _) =
                    ui.allocate_exact_size(Vec2::new(name_width, ROW_HEIGHT), egui::Sense::hover());
                let response = ui.interact(
                    text_rect,
                    ui.id().with("view_details"),
                    egui::Sense::click(),
                );
                response.widget_info(|| {
                    egui::WidgetInfo::selected(
                        egui::WidgetType::SelectableLabel,
                        true,
                        focused,
                        &title,
                    )
                });
                if response
                    .on_hover_text(&title)
                    .on_hover_cursor(egui::CursorIcon::PointingHand)
                    .clicked()
                {
                    view.detail = Some(task.id.clone());
                }
                let align = if lang == AppLanguage::Arabic {
                    egui::Align::Max
                } else {
                    egui::Align::Min
                };
                let mut name_ui = ui.new_child(
                    egui::UiBuilder::new()
                        .max_rect(text_rect.shrink2(Vec2::new(0.0, 9.0)))
                        .layout(egui::Layout::top_down(align)),
                );
                name_ui.set_clip_rect(ui.clip_rect().intersect(text_rect));
                name_ui.spacing_mut().item_spacing.y = 3.0;
                name_ui.add(
                    egui::Label::new(RichText::new(title).size(14.5).strong().color(p.text))
                        .truncate(),
                );
                super::super::reading_row(&mut name_ui, lang, 16.0, false, |ui| {
                    ui.add(egui::Label::new(RichText::new(state).small().color(color)).truncate());
                    if let Some(speed) = task.speed_bytes_per_sec {
                        ui.add(
                            egui::Label::new(
                                RichText::new(format!("{}/s", format_bytes(speed)))
                                    .small()
                                    .color(p.muted),
                            )
                            .truncate(),
                        );
                    }
                });

                let progress = if task.state == "done" {
                    1.0
                } else {
                    (task.progress as f32).clamp(0.0, 1.0)
                };
                if task.state == "running" || progress > 0.0 {
                    if progress_bar(ui, p, lang, progress, task.state == "done")
                        .on_hover_cursor(egui::CursorIcon::PointingHand)
                        .clicked()
                    {
                        view.detail = Some(task.id.clone());
                    }
                }
            });
        })
        .response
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
    let Some(drag) = row.dnd_hover_payload::<QueueDrag>() else {
        return;
    };
    if drag.id == task.id || drag.priority != task.priority {
        return;
    }
    let after = ui
        .ctx()
        .pointer_interact_pos()
        .is_some_and(|pointer| pointer.y >= row.rect.center().y);
    let y = if after {
        row.rect.bottom()
    } else {
        row.rect.top()
    };
    ui.painter()
        .hline(row.rect.x_range(), y, Stroke::new(2.0_f32, p.accent));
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

fn progress_bar(
    ui: &mut egui::Ui,
    p: Palette,
    lang: AppLanguage,
    progress: f32,
    done: bool,
) -> egui::Response {
    let (rect, response) =
        ui.allocate_exact_size(Vec2::new(PROGRESS, ROW_HEIGHT), egui::Sense::click());
    let rtl = lang == AppLanguage::Arabic;
    let (bar_left, label_x, label_align) = if rtl {
        (
            rect.left() + 48.0,
            rect.left() + 2.0,
            egui::Align2::LEFT_CENTER,
        )
    } else {
        (rect.left(), rect.right() - 2.0, egui::Align2::RIGHT_CENTER)
    };
    let bar = egui::Rect::from_min_size(
        egui::pos2(bar_left, rect.center().y - 3.0),
        Vec2::new(PROGRESS - 48.0, 6.0),
    );
    paint_progress(ui, p, lang, bar, progress, done);
    ui.painter().text(
        egui::pos2(label_x, rect.center().y),
        label_align,
        format!("{:.0}%", progress * 100.0),
        FontId::monospace(12.0),
        p.muted,
    );
    response
}

fn paint_progress(
    ui: &egui::Ui,
    p: Palette,
    lang: AppLanguage,
    bar: egui::Rect,
    progress: f32,
    done: bool,
) {
    ui.painter()
        .rect_filled(bar, 3.0, mix(p.card, p.muted, 0.30));
    if progress > 0.0 {
        let width = bar.width() * progress;
        let left = if lang == AppLanguage::Arabic {
            bar.right() - width
        } else {
            bar.left()
        };
        let fill =
            egui::Rect::from_min_size(egui::pos2(left, bar.top()), Vec2::new(width, bar.height()));
        ui.painter()
            .rect_filled(fill, 3.0, if done { p.success } else { p.accent });
    }
}

pub(crate) fn display_title(title: &str) -> String {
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
    let align = if lang == AppLanguage::Arabic {
        egui::Align::Max
    } else {
        egui::Align::Min
    };
    ui.with_layout(egui::Layout::top_down(align), |ui| {
        let title = if task.title == "Fetching..." {
            tr(lang, "Getting file name…", "جارٍ جلب اسم الملف…")
        } else {
            display_title(&task.title)
        };
        ui.add(egui::Label::new(RichText::new(title).size(21.0).strong().color(p.text)).wrap());
        ui.add(
            egui::Label::new(
                RichText::new(localize_status(lang, &task.status))
                    .size(12.0)
                    .color(if matches!(task.state.as_str(), "error" | "expired") {
                        p.danger
                    } else {
                        p.muted
                    }),
            )
            .wrap(),
        );
        let progress = if task.state == "done" {
            1.0
        } else {
            (task.progress as f32).clamp(0.0, 1.0)
        };
        if task.state == "running" || progress > 0.0 {
            let done = task.state == "done";
            super::super::reading_row(ui, lang, 19.0, false, |ui| {
                ui.label(
                    RichText::new(format!("{:.0}%", progress * 100.0))
                        .monospace()
                        .color(if done { p.success } else { p.text }),
                );
                let (bar, response) = ui.allocate_exact_size(
                    Vec2::new(ui.available_width().max(0.0), 7.0),
                    egui::Sense::hover(),
                );
                response.widget_info(|| {
                    egui::WidgetInfo::labeled(
                        egui::WidgetType::ProgressIndicator,
                        true,
                        format!("{:.0}%", progress * 100.0),
                    )
                });
                paint_progress(ui, p, lang, bar, progress, done);
            });
        }
        if let Some(speed) = task.speed_bytes_per_sec {
            detail_value(
                ui,
                p,
                lang,
                tr(lang, "Speed", "السرعة"),
                format!("{}/s", format_bytes(speed)),
            );
        }
        if let Some(eta) = task.eta_seconds {
            detail_value(
                ui,
                p,
                lang,
                tr(lang, "Time remaining", "الوقت المتبقي"),
                format_eta(eta),
            );
        }
        if let Some(total) = task.resume_total.filter(|total| *total > 0) {
            detail_value(
                ui,
                p,
                lang,
                tr(lang, "File size", "حجم الملف"),
                format_bytes(total),
            );
        }
        ui.add_space(5.0);
        super::super::reading_row(ui, lang, 36.0, true, |ui| {
            let primary = match task.state.as_str() {
                "queued" | "running" => Some((tr(lang, "Pause", "إيقاف مؤقت"), "pause")),
                "paused" | "error" => Some((tr(lang, "Resume", "استئناف"), "resume")),
                "done" if !task.file_path.is_empty() => {
                    Some((tr(lang, "Open file", "فتح الملف"), "open"))
                }
                _ => None,
            };
            if let Some((label, action)) = primary {
                let size = Vec2::new(108.0, 36.0);
                let action_button = if action == "open" {
                    ui.add(
                        egui::Button::new(RichText::new(label).strong().color(p.text))
                            .min_size(size)
                            .fill(p.nav_active)
                            .stroke(Stroke::new(1.0_f32, p.card_border)),
                    )
                } else {
                    gradient_button(ui, p, &label, size)
                };
                if action_button.clicked() {
                    match action {
                        "pause" => manager.pause_task(&task.id),
                        "resume" => {
                            let _runtime = rt.enter();
                            manager.resume_selected(&std::collections::HashSet::from([task
                                .id
                                .clone()]));
                        }
                        _ => {
                            let _ = super::super::open_saved_path(
                                std::path::Path::new(&task.file_path),
                                false,
                            );
                        }
                    }
                }
            }
            if ghost_button(
                ui,
                p,
                &tr(lang, "Open folder", "فتح المجلد"),
                Vec2::new(110.0, 36.0),
                true,
            )
            .clicked()
            {
                let dir = std::path::Path::new(&task.file_path)
                    .parent()
                    .filter(|path| !path.as_os_str().is_empty())
                    .unwrap_or_else(|| std::path::Path::new(&task.save_dir));
                let _ = super::super::open_saved_path(dir, true);
            }
        });
        if task.state == "expired" {
            if let Some(page_url) = crate::link_refresh::web_url(&task.page_url) {
                ui.hyperlink_to(
                    tr(lang, "Open the original page", "فتح الصفحة الأصلية"),
                    page_url.as_str(),
                );
            }
            let draft_id = ui.id().with((&task.id, "replacement_link"));
            let (mut text, mut rejected): (String, bool) =
                ui.data(|data| data.get_temp(draft_id).unwrap_or_default());
            super::super::reading_row(ui, lang, 34.0, true, |ui| {
                if ui
                    .add(
                        egui::TextEdit::singleline(&mut text)
                            .id_salt(draft_id)
                            .desired_width((ui.available_width() - 155.0).max(70.0))
                            .hint_text(tr(lang, "Paste a fresh link", "ألصق رابطاً جديداً")),
                    )
                    .changed()
                {
                    rejected = false;
                }
                let can_resume = !text.trim().is_empty();
                if ghost_button(
                    ui,
                    p,
                    &tr(lang, "Resume with link", "استئناف بهذا الرابط"),
                    Vec2::new(145.0, 30.0),
                    can_resume,
                )
                .clicked()
                    && can_resume
                {
                    let _guard = rt.enter();
                    rejected = !manager.refresh_link(&task.id, text.trim(), None);
                    if !rejected {
                        text.clear();
                    }
                }
            });
            if rejected {
                ui.label(tr(
                    lang,
                    "Use a fresh link for the same file.",
                    "استخدم رابطاً جديداً للملف نفسه.",
                ));
            }
            ui.data_mut(|data| data.insert_temp(draft_id, (text, rejected)));
            ui.add_space(8.0);
        }
        ui.separator();
        let options_id = ui.make_persistent_id((&task.id, "task_advanced"));
        let mut options = egui::collapsing_header::CollapsingState::load_with_default_open(
            ui.ctx(),
            options_id,
            false,
        );
        super::super::reading_row(ui, lang, 32.0, false, |ui| {
            let label = if options.is_open() {
                tr(lang, "Hide extra options", "إخفاء الخيارات الإضافية")
            } else {
                tr(lang, "More options", "خيارات إضافية")
            };
            if ui.button(label).clicked() {
                options.toggle(ui);
            }
        });
        options.show_body_unindented(ui, |ui| {
            if task.state != "done" {
                super::super::reading_row(ui, lang, 34.0, true, |ui| {
                    ui.label(tr(lang, "Queue priority", "أولوية التحميل"));
                    let mut priority = task.priority;
                    egui::ComboBox::from_id_salt((&task.id, "queue_priority"))
                        .selected_text(priority_label(lang, priority))
                        .show_ui(ui, |ui| {
                            for option in DownloadPriority::ALL {
                                ui.selectable_value(
                                    &mut priority,
                                    option,
                                    priority_label(lang, option),
                                );
                            }
                        });
                    if priority != task.priority {
                        manager.set_task_priority(&task.id, priority);
                    }
                });
                super::super::reading_row(ui, lang, 34.0, true, |ui| {
                    ui.label(tr(
                        lang,
                        "Task speed limit (KB/s)",
                        "حد سرعة التحميل (كيلوبايت/ث)",
                    ));
                    let mut limit = task.speed_limit_kib;
                    if ui
                        .add(
                            egui::DragValue::new(&mut limit)
                                .range(0..=crate::models::MAX_SPEED_LIMIT_KIB),
                        )
                        .changed()
                    {
                        manager.set_task_speed_limit(&task.id, limit);
                    }
                });
                ui.label(
                    RichText::new(tr(
                        lang,
                        "Enter 0 to use the global limit. Changes apply on start or resume.",
                        "أدخل 0 لاستخدام الحد العام. تُطبّق التغييرات عند البدء أو الاستئناف.",
                    ))
                    .size(12.0)
                    .color(p.muted),
                );
            }
            integrity_details(ui, p, lang, task, manager, rt);
            super::super::reading_row(ui, lang, 34.0, true, |ui| {
                if ui.button(tr(lang, "Copy link", "نسخ الرابط")).clicked() {
                    ui.ctx().copy_text(task.url.clone());
                }
                if matches!(task.state.as_str(), "running" | "queued") {
                    if ui
                        .button(tr(lang, "Cancel download", "إلغاء التحميل"))
                        .clicked()
                    {
                        manager.cancel_task(&task.id);
                    }
                } else if ui
                    .button(tr(lang, "Remove from queue", "إزالة من قائمة التحميلات"))
                    .clicked()
                {
                    manager.remove_task(&task.id);
                    *detail = None;
                }
            });
        });
    });
}

fn detail_value(ui: &mut egui::Ui, p: Palette, lang: AppLanguage, label: String, value: String) {
    super::super::reading_row(ui, lang, 20.0, false, |ui| {
        ui.label(RichText::new(label).color(p.muted));
        ui.label(RichText::new(value).monospace().color(p.text));
    });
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
                ui,
                p,
                lang,
                tr(lang, "Expected SHA-256", "بصمة SHA-256 المتوقعة"),
                &mut sha256,
                integrity.sha256_match(),
                computed.map(|hashes| hashes.sha256.as_str()),
            );
            let md5_changed = hash_row(
                ui,
                p,
                lang,
                tr(lang, "Expected MD5", "بصمة MD5 المتوقعة"),
                &mut md5,
                integrity.md5_match(),
                computed.map(|hashes| hashes.md5.as_str()),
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
                    ui.colored_label(
                        p.danger,
                        tr(
                            lang,
                            "Could not read the saved file.",
                            "تعذّرت قراءة الملف المحفوظ.",
                        ),
                    );
                }
                let can_check = !checking && !task.file_path.is_empty();
                if ghost_button(
                    ui,
                    p,
                    &tr(lang, "Check file", "فحص الملف"),
                    Vec2::new(104.0, 28.0),
                    can_check,
                )
                .clicked()
                    && can_check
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
    super::super::reading_row(ui, lang, 34.0, true, |ui| {
        ui.label(label);
        changed = ui
            .add(
                egui::TextEdit::singleline(expected)
                    .font(egui::TextStyle::Monospace)
                    .desired_width(220.0)
                    .char_limit(80),
            )
            .changed();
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
        super::super::reading_row(ui, lang, 34.0, true, |ui| {
            ui.add(egui::Label::new(RichText::new(value).monospace().size(11.5)).truncate())
                .on_hover_text(value);
            if ghost_button(
                ui,
                p,
                &tr(lang, "Copy hash", "نسخ البصمة"),
                Vec2::new(97.0, 26.0),
                true,
            )
            .clicked()
            {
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
    fn clicking_an_arabic_queue_row_selects_its_details() {
        let ctx = egui::Context::default();
        let mut view = QueueView::default();
        let task: DownloadTask = serde_json::from_value(serde_json::json!({
            "id": "row", "url": "https://example.test/file", "title": "File.zip",
            "badge": "DIRECT", "state": "paused", "progress": 0.5,
            "status": "Paused", "save_dir": ""
        }))
        .unwrap();
        let p = crate::ui::theme::palette(crate::models::AppTheme::LightFluent);
        let mut row = egui::Rect::NOTHING;
        let mut frame = |events| {
            let _ = ctx.run(
                egui::RawInput {
                    screen_rect: Some(egui::Rect::from_min_size(
                        egui::Pos2::ZERO,
                        Vec2::new(640.0, 240.0),
                    )),
                    events,
                    ..Default::default()
                },
                |ctx| {
                    egui::CentralPanel::default().show(ctx, |ui| {
                        row = task_row(ui, p, AppLanguage::Arabic, &task, &mut view, 370.0).rect;
                    });
                },
            );
            row
        };
        let pos = frame(vec![]).center();
        let event = |pressed| egui::Event::PointerButton {
            pos,
            button: egui::PointerButton::Primary,
            pressed,
            modifiers: egui::Modifiers::NONE,
        };
        frame(vec![egui::Event::PointerMoved(pos)]);
        frame(vec![event(true)]);
        frame(vec![event(false)]);
        assert_eq!(view.detail.as_deref(), Some("row"));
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
