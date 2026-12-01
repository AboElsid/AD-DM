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
    manager: &Arc<DownloadManager>,
    rt: &tokio::runtime::Handle,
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
    let mut keyboard_target = None;
    if view.actions_blocked {
        view.task_menu = None;
    }
    let name_width = (ui.available_width() - PICK - ICON - PROGRESS - 56.0).max(36.0);
    egui::ScrollArea::vertical()
        .auto_shrink([false, false])
        .show_rows(ui, ROW_HEIGHT + 1.0, tasks.len(), |ui, rows| {
            for index in rows {
                ui.push_id(&tasks[index].id, |ui| {
                    let task = tasks[index];
                    let (row, checkbox, title) = task_row(ui, p, lang, task, view, name_width);
                    handle_row_pointer(ui, &row, checkbox, &task.id, view, &title);
                    if title.has_focus() {
                        keyboard_target = Some(task);
                    }
                    if tasks[index].state == "queued" {
                        queue_drop(ui, p, &row, tasks[index], manager);
                    }
                });
            }
        });
    if !view.actions_blocked {
        if let Some(task) = keyboard_target {
            for action in TaskAction::ALL {
                if action.available(task) && ui.input_mut(|input| action.consume(input)) {
                    action.run(ui.ctx(), task, manager, rt);
                    view.task_menu = None;
                    break;
                }
            }
        }
    }
    if let Some((id, position)) = view.task_menu.clone() {
        if let Some(task) = tasks.iter().find(|task| task.id == id) {
            let menu = egui::Area::new(ui.make_persistent_id("download_row_menu"))
                .order(egui::Order::Foreground)
                .fixed_pos(position)
                .movable(false)
                .show(ui.ctx(), |ui| {
                    egui::Frame::popup(ui.style())
                        .show(ui, |ui| {
                            let align = if lang == AppLanguage::Arabic {
                                egui::Align::Max
                            } else {
                                egui::Align::Min
                            };
                            let mut chosen = None;
                            ui.with_layout(egui::Layout::top_down(align), |ui| {
                                ui.set_min_width(220.0);
                                for action in TaskAction::ALL {
                                    if action.available(task)
                                        && ui
                                            .add(
                                                egui::Button::new(action.label(lang, task))
                                                    .shortcut_text(action.shortcut_label(lang))
                                                    .frame(false),
                                            )
                                            .clicked()
                                    {
                                        chosen = Some(action);
                                    }
                                }
                            });
                            chosen
                        })
                        .inner
                });
            let dismissed = ui.input_mut(|input| {
                input.consume_key(egui::Modifiers::NONE, egui::Key::Escape)
                    || (input.pointer.any_pressed()
                        && input
                            .pointer
                            .interact_pos()
                            .is_some_and(|point| !menu.response.rect.contains(point)))
            });
            if let Some(action) = menu.inner {
                action.run(ui.ctx(), task, manager, rt);
                view.task_menu = None;
            } else if dismissed {
                view.task_menu = None;
            }
        } else {
            view.task_menu = None;
        }
    }
}

fn handle_row_pointer(
    ui: &egui::Ui,
    row: &egui::Response,
    checkbox: egui::Rect,
    id: &str,
    view: &mut QueueView,
    title: &egui::Response,
) {
    if view.actions_blocked {
        return;
    }
    let Some(point) = ui.ctx().pointer_interact_pos() else {
        return;
    };
    if !row.rect.contains(point)
        || !ui.clip_rect().contains(point)
        || ui.ctx().layer_id_at(point) != Some(row.layer_id)
    {
        return;
    }
    let Some((secondary, batch)) = ui.input(|input| {
        if input.pointer.button_clicked(egui::PointerButton::Secondary) {
            Some((true, false))
        } else if input.pointer.button_clicked(egui::PointerButton::Primary)
            && !checkbox.contains(point)
        {
            Some((false, input.modifiers.ctrl || input.modifiers.command))
        } else {
            None
        }
    }) else {
        return;
    };
    title.request_focus();
    view.detail = Some(id.to_owned());
    if secondary {
        view.task_menu = Some((id.to_owned(), point));
    } else if batch && !view.selected.remove(id) {
        view.selected.insert(id.to_owned());
    }
}

#[derive(Clone, Copy)]
enum TaskAction {
    Toggle,
    Open,
    Folder,
    CopyLink,
}

impl TaskAction {
    const ALL: [Self; 4] = [Self::Toggle, Self::Open, Self::Folder, Self::CopyLink];

    fn available(self, task: &DownloadTask) -> bool {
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

    fn consume(self, input: &mut egui::InputState) -> bool {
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

    fn shortcut_label(self, lang: AppLanguage) -> String {
        match self {
            Self::Toggle => tr(lang, "Space", "مسافة"),
            Self::Open => tr(lang, "Enter", "إدخال"),
            Self::Folder => tr(lang, "Ctrl+Enter", "تحكم + إدخال"),
            Self::CopyLink => tr(lang, "Ctrl+C", "تحكم + سي"),
        }
    }

    fn label(self, lang: AppLanguage, task: &DownloadTask) -> String {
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

    fn run(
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
) -> (egui::Response, egui::Rect, egui::Response) {
    let mut checked = view.selected.contains(&task.id);
    let focused = view.detail.as_ref() == Some(&task.id);
    let fill = if focused {
        mix(p.card_hover, p.accent, 0.12)
    } else if checked {
        p.nav_active
    } else {
        p.card
    };
    let mut checkbox_rect = egui::Rect::NOTHING;
    let row = egui::Frame::none()
        .fill(fill)
        .inner_margin(egui::Margin::symmetric(8.0, 0.0))
        .rounding(8.0)
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            super::super::reading_row(ui, lang, ROW_HEIGHT, false, |ui| {
                ui.spacing_mut().item_spacing.x = 7.0;
                let checkbox_size = egui::vec2(PICK, ROW_HEIGHT);
                let show_checkbox = checked
                    || ui.rect_contains_pointer(ui.available_rect_before_wrap())
                    || ui.input(|input| input.modifiers.ctrl || input.modifiers.command);
                if show_checkbox {
                    let checkbox =
                        ui.add_sized(checkbox_size, egui::Checkbox::without_text(&mut checked));
                    checkbox_rect = checkbox.rect;
                    if checkbox.changed() {
                        if checked {
                            view.selected.insert(task.id.clone());
                        } else {
                            view.selected.remove(&task.id);
                        }
                    }
                } else {
                    (checkbox_rect, _) =
                        ui.allocate_exact_size(checkbox_size, egui::Sense::hover());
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
                let response = response
                    .on_hover_text(&title)
                    .on_hover_cursor(egui::CursorIcon::PointingHand);
                if response.clicked() {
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
                response
            })
            .inner
        });
    (row.response, checkbox_rect, row.inner)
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
            let primary = if TaskAction::Toggle.available(task) {
                Some(TaskAction::Toggle)
            } else if TaskAction::Open.available(task) {
                Some(TaskAction::Open)
            } else {
                None
            };
            if let Some(action) = primary {
                let button_size = Vec2::new(108.0, 36.0);
                let button = if matches!(action, TaskAction::Open) {
                    ui.add(
                        egui::Button::new(
                            RichText::new(action.label(lang, task))
                                .strong()
                                .color(p.text),
                        )
                        .min_size(button_size),
                    )
                } else {
                    gradient_button(ui, p, &action.label(lang, task), button_size)
                };
                if button.clicked() {
                    action.run(ui.ctx(), task, manager, rt);
                }
            }
            if ghost_button(
                ui,
                p,
                &TaskAction::Folder.label(lang, task),
                Vec2::new(110.0, 36.0),
                TaskAction::Folder.available(task),
            )
            .clicked()
            {
                TaskAction::Folder.run(ui.ctx(), task, manager, rt);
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
                tr(lang, "Expected SHA-256", "بصمة شا ٢٥٦ المتوقعة"),
                &mut sha256,
                integrity.sha256_match(),
                computed.map(|hashes| hashes.sha256.as_str()),
            );
            let md5_changed = hash_row(
                ui,
                p,
                lang,
                tr(lang, "Expected MD5", "بصمة إم دي ٥ المتوقعة"),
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
    fn regular_row_click_focuses_details_and_explicit_actions_toggle_batch_selection() {
        let ctx = egui::Context::default();
        ctx.enable_accesskit();
        let mut view = QueueView::default();
        let task: DownloadTask = serde_json::from_value(serde_json::json!({
            "id": "row", "url": "https://example.test/file", "title": "File.zip",
            "badge": "DIRECT", "state": "paused", "progress": 0.5,
            "status": "Paused", "save_dir": ""
        }))
        .unwrap();
        let p = crate::ui::theme::palette(crate::models::AppTheme::LightFluent);
        let mut row = egui::Rect::NOTHING;
        let mut checkbox_rect = egui::Rect::NOTHING;
        let mut frame = |events: Vec<egui::Event>| {
            let modifiers = events
                .iter()
                .find_map(|event| match event {
                    egui::Event::PointerButton { modifiers, .. } => Some(*modifiers),
                    _ => None,
                })
                .unwrap_or_default();
            let output = ctx.run(
                egui::RawInput {
                    screen_rect: Some(egui::Rect::from_min_size(
                        egui::Pos2::ZERO,
                        Vec2::new(640.0, 240.0),
                    )),
                    events,
                    modifiers,
                    ..Default::default()
                },
                |ctx| {
                    egui::CentralPanel::default().show(ctx, |ui| {
                        let (response, checkbox, title) =
                            task_row(ui, p, AppLanguage::Arabic, &task, &mut view, 370.0);
                        row = response.rect;
                        checkbox_rect = checkbox;
                        handle_row_pointer(ui, &response, checkbox, &task.id, &mut view, &title);
                    });
                },
            );
            if let Some(tree) = output.platform_output.accesskit_update {
                assert!(
                    tree.nodes.iter().any(|(id, _)| *id == tree.focus),
                    "Windows accessibility focus must reference a real widget"
                );
            }
            (row, checkbox_rect, view.selected.contains("row"))
        };
        let (row, checkbox, _) = frame(vec![]);
        let pos = row.center();
        let event = |pos, button, pressed, modifiers| egui::Event::PointerButton {
            pos,
            button,
            pressed,
            modifiers,
        };
        let click = |frame: &mut dyn FnMut(Vec<egui::Event>) -> (egui::Rect, egui::Rect, bool),
                     point,
                     button,
                     modifiers| {
            frame(vec![egui::Event::PointerMoved(point)]);
            frame(vec![event(point, button, true, modifiers)]);
            frame(vec![event(point, button, false, modifiers)]).2
        };
        let primary = egui::PointerButton::Primary;
        let secondary = egui::PointerButton::Secondary;
        let no_modifiers = egui::Modifiers::NONE;
        let ctrl = egui::Modifiers::CTRL;
        assert!(!click(&mut frame, pos, primary, no_modifiers));
        assert!(click(&mut frame, pos, primary, ctrl));
        assert!(click(&mut frame, pos, primary, no_modifiers));
        assert!(click(&mut frame, pos, secondary, no_modifiers));
        assert!(!click(&mut frame, pos, primary, ctrl));
        assert!(click(&mut frame, checkbox.center(), primary, no_modifiers));
        assert_eq!(view.detail.as_deref(), Some("row"));
        assert_eq!(view.task_menu, Some(("row".into(), pos)));
    }

    #[test]
    fn shortcuts_distinguish_folder_from_file_and_consume_native_copy() {
        let ctx = egui::Context::default();
        let _ = ctx.run(
            egui::RawInput {
                events: vec![
                    egui::Event::Key {
                        key: egui::Key::Enter,
                        physical_key: None,
                        pressed: true,
                        repeat: false,
                        modifiers: egui::Modifiers::CTRL,
                    },
                    egui::Event::Copy,
                ],
                ..Default::default()
            },
            |ctx| {
                ctx.input_mut(|input| {
                    assert!(!TaskAction::Open.consume(input));
                    assert!(TaskAction::Folder.consume(input));
                    assert!(TaskAction::CopyLink.consume(input));
                    assert!(!TaskAction::CopyLink.consume(input));
                })
            },
        );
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
