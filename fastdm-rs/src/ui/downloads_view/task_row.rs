use std::sync::Arc;

use eframe::egui::{self, FontId, RichText, Stroke, Vec2};

use crate::categories::Category;
use crate::config::{format_bytes, url_filename};
use crate::file_integrity::{HashMatch, HashStatus};
use crate::manager::DownloadManager;
use crate::models::{AppLanguage, DownloadPriority, DownloadTask};
use crate::ui::arabic::{localize_status, shape_arabic, tr};
use crate::ui::theme::{ghost_button, gradient_button, mix, paint_icon, Icon, Palette};

use super::QueueView;

const ROW_HEIGHT: f32 = 52.0;
const ROW_INSET: f32 = 8.0;
const SIZE: f32 = 94.0;
const EXPAND: f32 = 20.0;
const CELL_GAP: f32 = 8.0;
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
    let selection_mode = !view.selected.is_empty();
    let selection_width = if selection_mode { PICK + CELL_GAP } else { 0.0 };
    let heading_width = name_width(ui.available_width(), selection_width);
    super::super::reading_row(ui, lang, 22.0, false, |ui| {
        ui.spacing_mut().item_spacing.x = CELL_GAP;
        ui.add_space(ROW_INSET + selection_width + ICON + CELL_GAP);
        column_heading(ui, p, heading_width, tr(lang, "File", "الملف"), false);
        column_heading(ui, p, SIZE, tr(lang, "File size", "حجم الملف"), true);
        column_heading(ui, p, PROGRESS, tr(lang, "Progress", "التقدّم"), true);
    });
    let mut keyboard_target = None;
    if view.actions_blocked {
        view.task_menu = None;
    }
    egui::ScrollArea::vertical()
        .id_salt("download_list")
        .auto_shrink([false, false])
        .show(ui, |ui| {
            let width = name_width(ui.available_width(), selection_width);
            // Keep off-screen rows at their normal height without creating their widgets.
            let stride = ROW_HEIGHT + ui.spacing().item_spacing.y;
            let first_y = ui.next_widget_position().y;
            let clip = ui.clip_rect();
            let mut row_y = first_y;
            let mut skipped = 0.0;
            for task in tasks {
                let expanded = view.detail.as_deref() == Some(&task.id);
                if !expanded && (row_y + stride < clip.top() || row_y > clip.bottom()) {
                    skipped += stride;
                    row_y += stride;
                    continue;
                }
                if skipped > 0.0 {
                    ui.add_space(skipped);
                    skipped = 0.0;
                }
                ui.push_id(&task.id, |ui| {
                    let (row, checkbox, title) =
                        task_row(ui, p, lang, task, view, width, selection_mode);
                    handle_row_pointer(ui, &row, checkbox, &task.id, view, &title);
                    if title.has_focus() {
                        keyboard_target = Some(*task);
                    }
                    if task.state == "queued" {
                        queue_drop(ui, p, &row, task, manager);
                    }
                    if view.detail.as_deref() == Some(&task.id) {
                        egui::Frame::none()
                            .fill(p.card_hover)
                            .rounding(8.0)
                            .inner_margin(egui::Margin::symmetric(16.0, 12.0))
                            .show(ui, |ui| {
                                ui.set_width(ui.available_width());
                                render_details(ui, p, lang, task, &mut view.detail, manager, rt);
                            });
                    }
                });
                row_y = ui.next_widget_position().y;
            }
            if skipped > 0.0 {
                ui.add_space(skipped);
            }
        });
    if let Some(id) = view.retry_request.take() {
        if let Some(task) = tasks.iter().find(|task| task.id == id) {
            TaskAction::Toggle.run(ui.ctx(), task, manager, rt);
        }
    }
    if !view.actions_blocked {
        if let Some(task) = keyboard_target {
            if ui.input_mut(|input| input.consume_key(egui::Modifiers::CTRL, egui::Key::Space)) {
                toggle_selection(view, &task.id);
            }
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
            let pivot = if lang == AppLanguage::Arabic {
                egui::Align2::RIGHT_TOP
            } else {
                egui::Align2::LEFT_TOP
            };
            let menu = egui::Area::new(ui.make_persistent_id("download_row_menu"))
                .order(egui::Order::Foreground)
                .pivot(pivot)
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
                            ui.set_width(226.0);
                            ui.with_layout(egui::Layout::top_down(align), |ui| {
                                let selection_label = if view.selected.contains(&id) {
                                    tr(lang, "Deselect file", "إلغاء تحديد الملف")
                                } else {
                                    tr(lang, "Select file", "تحديد الملف")
                                };
                                if ui
                                    .add(
                                        egui::Button::new(selection_label)
                                            .shortcut_text("Ctrl+Space")
                                            .frame(false),
                                    )
                                    .clicked()
                                {
                                    toggle_selection(view, &id);
                                    view.task_menu = None;
                                }
                                ui.separator();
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
    if view.actions_blocked || view.retry_request.as_deref() == Some(id) {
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
    if secondary {
        view.task_menu = Some((id.to_owned(), point));
    } else if batch {
        toggle_selection(view, id);
    } else {
        toggle_details(&mut view.detail, id);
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

    fn shortcut_label(self, _lang: AppLanguage) -> String {
        match self {
            Self::Toggle => "Space",
            Self::Open => "Enter",
            Self::Folder => "Ctrl+Enter",
            Self::CopyLink => "Ctrl+C",
        }
        .to_owned()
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

/// Checkbox boxes drawn square with a visible border (the global widget rounding
/// would otherwise turn these small boxes into circles).
pub(super) fn square_checkboxes(ui: &mut egui::Ui, p: Palette) {
    let widgets = &mut ui.visuals_mut().widgets;
    for style in [
        &mut widgets.inactive,
        &mut widgets.hovered,
        &mut widgets.active,
    ] {
        style.rounding = egui::Rounding::same(4.0);
        style.bg_stroke = Stroke::new(1.0_f32, p.muted);
    }
}

fn name_width(width: f32, selection_width: f32) -> f32 {
    (width - 2.0 * ROW_INSET - selection_width - ICON - SIZE - PROGRESS - EXPAND - 4.0 * CELL_GAP)
        .max(72.0)
}

fn column_heading(ui: &mut egui::Ui, p: Palette, width: f32, text: String, centered: bool) {
    let (rect, _) = ui.allocate_exact_size(Vec2::new(width, 22.0), egui::Sense::hover());
    let (position, align) = if centered {
        (rect.center(), egui::Align2::CENTER_CENTER)
    } else if ui.layout().prefer_right_to_left() {
        (rect.right_center(), egui::Align2::RIGHT_CENTER)
    } else {
        (rect.left_center(), egui::Align2::LEFT_CENTER)
    };
    ui.painter()
        .text(position, align, text, FontId::proportional(13.0), p.muted);
}

fn toggle_selection(view: &mut QueueView, id: &str) {
    if !view.selected.remove(id) {
        view.selected.insert(id.to_owned());
    }
}

fn toggle_details(detail: &mut Option<String>, id: &str) {
    *detail = (detail.as_deref() != Some(id)).then(|| id.to_owned());
}

pub(crate) fn file_icon(task: &DownloadTask) -> Icon {
    if task.mode == "Audio (MP3)" && !task.badge.starts_with("DIRECT") {
        return Icon::Audio;
    }
    let names = [
        task.file_path.as_str(),
        task.filename_hint.as_deref().unwrap_or_default(),
        &task.title,
        url_filename(&task.url),
    ];
    for name in names {
        match Category::from_filename(name) {
            Category::Video => return Icon::Video,
            Category::Audio => return Icon::Audio,
            Category::Compressed => return Icon::Archive,
            Category::Programs => return Icon::Program,
            Category::Documents => return Icon::Document,
            Category::Other => {}
        }
        let extension = std::path::Path::new(name)
            .extension()
            .and_then(|ext| ext.to_str());
        if let Some(extension) = extension {
            match extension.to_ascii_lowercase().as_str() {
                "jpg" | "jpeg" | "png" | "gif" | "webp" | "avif" | "svg" | "bmp" | "ico"
                | "heic" | "tif" | "tiff" => return Icon::Image,
                "bin" | "dat" => return Icon::Document,
                _ => {}
            }
        }
    }
    if task.badge.starts_with("MEDIA") || task.badge == "HLS / DASH" {
        Icon::Video
    } else {
        Icon::Document
    }
}

pub(crate) fn file_size(ui: &egui::Ui, task: &DownloadTask) -> Option<u64> {
    if task.state != "done" {
        return task.resume_total;
    }
    task.final_size_bytes
        .or_else(|| {
            if task.playlist || task.file_path.is_empty() {
                return None;
            }
            // Older saved downloads don't have a persisted size. Look it up once
            // when the row is first displayed.
            let id = egui::Id::new((&task.id, &task.file_path, "saved_size"));
            if let Some(size) = ui.data(|data| data.get_temp::<Option<u64>>(id)) {
                return size;
            }
            let size = std::fs::metadata(&task.file_path)
                .ok()
                .filter(|metadata| metadata.is_file())
                .map(|metadata| metadata.len());
            ui.data_mut(|data| data.insert_temp(id, size));
            size
        })
        .or(task.resume_total)
}

fn task_row(
    ui: &mut egui::Ui,
    p: Palette,
    lang: AppLanguage,
    task: &DownloadTask,
    view: &mut QueueView,
    name_width: f32,
    selection_mode: bool,
) -> (egui::Response, egui::Rect, egui::Response) {
    let checked = view.selected.contains(&task.id);
    let focused = view.detail.as_ref() == Some(&task.id);
    let fill = if focused {
        mix(p.card_hover, p.accent, 0.12)
    } else if checked {
        p.nav_active
    } else {
        mix(p.card, p.card_hover, 0.45)
    };
    let mut checkbox_rect = egui::Rect::NOTHING;
    let row = egui::Frame::none()
        .fill(fill)
        .inner_margin(egui::Margin::symmetric(ROW_INSET, 0.0))
        .rounding(8.0)
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            super::super::reading_row(ui, lang, ROW_HEIGHT, false, |ui| {
                ui.spacing_mut().item_spacing.x = CELL_GAP;
                if selection_mode {
                    square_checkboxes(ui, p);
                    let mut selected = checked;
                    let checkbox = ui.add_sized(
                        Vec2::new(PICK, ROW_HEIGHT),
                        egui::Checkbox::without_text(&mut selected),
                    );
                    checkbox_rect = checkbox.rect;
                    if checkbox.changed() {
                        toggle_selection(view, &task.id);
                    }
                }

                let waiting = task.state == "queued";
                let (tile, grip) = ui.allocate_exact_size(
                    Vec2::new(ICON, ROW_HEIGHT),
                    if waiting {
                        egui::Sense::drag()
                    } else {
                        egui::Sense::hover()
                    },
                );
                if waiting {
                    grip.dnd_set_drag_payload(QueueDrag {
                        id: task.id.clone(),
                        priority: task.priority,
                    });
                    let hint = tr(
                        lang,
                        "Drag to reorder within this priority",
                        "اسحب لإعادة الترتيب ضمن نفس الأولوية",
                    );
                    grip.on_hover_text(format!("{} · {hint}", priority_label(lang, task.priority)))
                        .on_hover_cursor(egui::CursorIcon::Grab);
                }
                let box_rect = egui::Rect::from_center_size(tile.center(), Vec2::splat(32.0));
                let icon = file_icon(task);
                let color = match icon {
                    Icon::Video | Icon::Program => p.accent,
                    Icon::Audio => p.success,
                    Icon::Archive => p.warning,
                    _ => p.text,
                };
                ui.painter()
                    .rect_filled(box_rect, 8.0, mix(p.card, color, 0.14));
                paint_icon(ui.painter(), icon, box_rect.center(), 8.0, color);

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
                    "paused" => (tr(lang, "Paused", "متوقف مؤقتًا"), p.warning),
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
                let response = response.on_hover_cursor(egui::CursorIcon::PointingHand);
                let align = if lang == AppLanguage::Arabic {
                    egui::Align::Max
                } else {
                    egui::Align::Min
                };
                let mut name_ui = ui.new_child(
                    egui::UiBuilder::new()
                        .max_rect(text_rect.shrink2(Vec2::new(0.0, 7.0)))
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
                    let mut extras = Vec::new();
                    if let Ok(url) = reqwest::Url::parse(&task.url) {
                        if let Some(host) = url.host_str() {
                            extras.push(host.strip_prefix("www.").unwrap_or(host).to_owned());
                        }
                    }
                    if let Some(speed) = task.speed_bytes_per_sec {
                        extras.push(format!("{}/s", format_bytes(speed)));
                    }
                    if task.state == "running" {
                        if let Some(eta) = task.eta_seconds {
                            extras.push(format_eta(eta));
                        }
                    }
                    for extra in extras {
                        ui.label(RichText::new("·").small().color(p.muted));
                        ui.add(
                            egui::Label::new(RichText::new(extra).small().color(p.muted))
                                .truncate(),
                        );
                    }
                });

                let (size_rect, size_response) =
                    ui.allocate_exact_size(Vec2::new(SIZE, ROW_HEIGHT), egui::Sense::hover());
                let size = file_size(ui, task);
                let size_text = size
                    .map(format_bytes)
                    .unwrap_or_else(|| tr(lang, "Unknown", "غير معروف"));
                ui.painter().text(
                    size_rect.center(),
                    egui::Align2::CENTER_CENTER,
                    &size_text,
                    if size.is_some() {
                        FontId::monospace(13.0)
                    } else {
                        FontId::proportional(12.0)
                    },
                    if size.is_some() { p.text } else { p.muted },
                );
                let size_label = format!("{} · {size_text}", tr(lang, "File size", "حجم الملف"));
                size_response.widget_info(|| {
                    egui::WidgetInfo::labeled(egui::WidgetType::Label, true, &size_label)
                });
                size_response.on_hover_text(size_label);

                let progress = if task.state == "done" {
                    1.0
                } else {
                    (task.progress as f32).clamp(0.0, 1.0)
                };
                if task.state == "error" {
                    if ghost_button(
                        ui,
                        p,
                        &tr(lang, "Retry", "إعادة المحاولة"),
                        Vec2::new(PROGRESS, 28.0),
                        !view.actions_blocked,
                    )
                    .clicked()
                    {
                        view.retry_request = Some(task.id.clone());
                    }
                } else {
                    progress_bar(ui, p, lang, progress, task.state == "done");
                }

                let (chevron, expand) =
                    ui.allocate_exact_size(Vec2::new(EXPAND, ROW_HEIGHT), egui::Sense::click());
                let label = if focused {
                    tr(lang, "Hide details", "إخفاء التفاصيل")
                } else {
                    tr(lang, "Show details", "عرض التفاصيل")
                };
                expand.widget_info(|| {
                    egui::WidgetInfo::labeled(egui::WidgetType::Button, true, &label)
                });
                if !view.actions_blocked
                    && expand.clicked()
                    && !expand.clicked_by(egui::PointerButton::Primary)
                {
                    toggle_details(&mut view.detail, &task.id);
                }
                expand
                    .on_hover_text(label)
                    .on_hover_cursor(egui::CursorIcon::PointingHand);
                let c = chevron.center();
                let points = if focused {
                    [
                        c + egui::vec2(-4.0, 2.0),
                        c + egui::vec2(0.0, -2.0),
                        c + egui::vec2(4.0, 2.0),
                    ]
                } else {
                    [
                        c + egui::vec2(-4.0, -2.0),
                        c + egui::vec2(0.0, 2.0),
                        c + egui::vec2(4.0, -2.0),
                    ]
                };
                ui.painter().add(egui::Shape::line(
                    points.to_vec(),
                    Stroke::new(1.5_f32, p.muted),
                ));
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
    let percent = format!("{:.0}%", progress * 100.0);
    response.widget_info(|| {
        egui::WidgetInfo::labeled(egui::WidgetType::ProgressIndicator, true, &percent)
    });
    ui.painter().text(
        egui::pos2(label_x, rect.center().y),
        label_align,
        percent,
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

fn render_details(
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
        ui.add(
            egui::Label::new(
                RichText::new(localize_status(lang, &task.status))
                    .size(12.0)
                    .color(match task.state.as_str() {
                        "error" | "expired" => p.danger,
                        "paused" => p.warning,
                        _ => p.muted,
                    }),
            )
            .wrap(),
        );
        let folder = std::path::Path::new(&task.file_path)
            .parent()
            .filter(|path| !path.as_os_str().is_empty())
            .map(|path| path.to_string_lossy().into_owned())
            .unwrap_or_else(|| task.save_dir.clone());
        if !folder.is_empty() {
            detail_text(ui, p, lang, tr(lang, "Saved in", "مجلد الحفظ"), &folder);
        }
        if !task.url.is_empty() {
            detail_text(ui, p, lang, tr(lang, "Source", "المصدر"), &task.url);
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
                        "حد سرعة التحميل (KB/s)",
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

fn detail_text(ui: &mut egui::Ui, p: Palette, lang: AppLanguage, label: String, value: &str) {
    super::super::reading_row(ui, lang, 20.0, false, |ui| {
        ui.label(RichText::new(label).color(p.muted));
        ui.add(egui::Label::new(RichText::new(value).small().color(p.text)).truncate())
            .on_hover_text(value);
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
    let id = ui.make_persistent_id("file_integrity");
    let mut section =
        egui::collapsing_header::CollapsingState::load_with_default_open(ui.ctx(), id, false);
    super::super::reading_row(ui, lang, 28.0, false, |ui| {
        let label = tr(lang, "Verify file integrity", "التحقّق من سلامة الملف");
        let arrow = if section.is_open() { "▴" } else { "▾" };
        let text = if lang == AppLanguage::Arabic {
            format!("{label}  {arrow}")
        } else {
            format!("{arrow}  {label}")
        };
        if ui.button(text).clicked() {
            section.toggle(ui);
        }
    });
    section.show_body_unindented(ui, |ui| {
        let mut sha256 = integrity.expected_sha256.clone();
        let mut md5 = integrity.expected_md5.clone();
        let computed = integrity.computed.as_ref();
        let sha_changed = hash_row(
            ui,
            p,
            lang,
            tr(lang, "Expected SHA-256", "قيمة SHA-256 المتوقعة"),
            &mut sha256,
            integrity.sha256_match(),
            computed.map(|hashes| hashes.sha256.as_str()),
        );
        let md5_changed = hash_row(
            ui,
            p,
            lang,
            tr(lang, "Expected MD5", "قيمة MD5 المتوقعة"),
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
            super::super::reading_row(ui, lang, 30.0, false, |ui| {
                if ghost_button(
                    ui,
                    p,
                    &tr(lang, "Verify file", "تحقّق من الملف"),
                    Vec2::new(104.0, 28.0),
                    can_check,
                )
                .clicked()
                {
                    let _guard = rt.enter();
                    manager.check_file_integrity(&task.id);
                }
            });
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
                        let selection_mode = !view.selected.is_empty();
                        let (response, checkbox, title) = task_row(
                            ui,
                            p,
                            AppLanguage::Arabic,
                            &task,
                            &mut view,
                            320.0,
                            selection_mode,
                        );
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
            (
                row,
                checkbox_rect,
                view.selected.contains("row"),
                view.detail.is_some(),
            )
        };
        let (row, checkbox, _, _) = frame(vec![]);
        assert_eq!(checkbox, egui::Rect::NOTHING);
        let pos = row.center();
        let event = |pos, button, pressed, modifiers| egui::Event::PointerButton {
            pos,
            button,
            pressed,
            modifiers,
        };
        let click =
            |frame: &mut dyn FnMut(Vec<egui::Event>) -> (egui::Rect, egui::Rect, bool, bool),
             point,
             button,
             modifiers| {
                frame(vec![egui::Event::PointerMoved(point)]);
                frame(vec![event(point, button, true, modifiers)]);
                let (_, _, selected, expanded) =
                    frame(vec![event(point, button, false, modifiers)]);
                (selected, expanded)
            };
        let primary = egui::PointerButton::Primary;
        let secondary = egui::PointerButton::Secondary;
        let no_modifiers = egui::Modifiers::NONE;
        let ctrl = egui::Modifiers::CTRL;
        assert_eq!(click(&mut frame, pos, primary, no_modifiers), (false, true));
        assert_eq!(click(&mut frame, pos, primary, ctrl), (true, true));
        assert_eq!(click(&mut frame, pos, primary, no_modifiers), (true, false));
        assert_eq!(
            click(&mut frame, pos, secondary, no_modifiers),
            (true, false)
        );
        let (_, checkbox, _, _) = frame(vec![]);
        assert!(checkbox.is_positive());
        assert_eq!(
            click(&mut frame, checkbox.center(), primary, no_modifiers),
            (false, false)
        );
        assert_eq!(frame(vec![]).1, egui::Rect::NOTHING);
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
