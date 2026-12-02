use std::collections::HashSet;
use std::sync::Arc;

use eframe::egui::{self, Margin, RichText, Vec2};

use crate::config::format_bytes;
use crate::manager::DownloadManager;
use crate::models::{AppLanguage, DownloadTask};
use crate::ui::arabic::tr;
use crate::ui::theme::{ghost_button, gradient_button, paint_icon, with_alpha, Icon, Palette};

mod composer;
mod grabber;
mod progress_chrome;
mod progress_panel;
pub(super) mod progress_window;
mod task_action;
mod task_row;

pub use composer::ComposerState;
use task_row::render_list;
pub(crate) use task_row::{display_title, file_icon, file_size};

#[derive(Clone, Copy, Default, PartialEq, Eq)]
enum Filter {
    #[default]
    All,
    Running,
    Waiting,
    Paused,
    Done,
    Review,
}

impl Filter {
    fn matches(self, task: &DownloadTask) -> bool {
        match self {
            Self::All => true,
            Self::Running => task.state == "running",
            Self::Waiting => task.state == "queued",
            Self::Paused => task.state == "paused",
            Self::Done => task.state == "done",
            Self::Review => matches!(task.state.as_str(), "error" | "expired"),
        }
    }

    fn label(self, lang: AppLanguage) -> String {
        match self {
            Self::All => tr(lang, "All", "الكل"),
            Self::Running => tr(lang, "Downloading", "قيد التحميل"),
            Self::Waiting => tr(lang, "Waiting", "في الانتظار"),
            Self::Paused => tr(lang, "Paused", "متوقف"),
            Self::Done => tr(lang, "Completed", "مكتمل"),
            Self::Review => tr(lang, "Needs attention", "بحاجة إلى مراجعة"),
        }
    }
}

#[derive(Default)]
pub struct QueueView {
    filter: Filter,
    query: String,
    selected: HashSet<String>,
    detail: Option<String>,
    pub(super) progress_windows: progress_window::ProgressWindows,
    task_menu: Option<(String, egui::Pos2)>,
    pub(super) actions_blocked: bool,
    grabber: grabber::SiteGrabber,
    import_requested: bool,
    /// Task whose "Retry" button was pressed this frame; handled by `render_list`.
    retry_request: Option<String>,
    /// Rolling throughput samples for the live pulse band.
    speed_samples: Vec<f32>,
    sample_at: f64,
    smoothed_speed: f32,
}

impl QueueView {
    pub(crate) fn take_import_request(&mut self) -> bool {
        std::mem::take(&mut self.import_requested)
    }

    pub(super) fn show_added(&mut self, id: Option<String>) {
        self.show_all();
        self.selected.clear();
        self.task_menu = None;
        self.detail = id;
    }

    pub fn show_all(&mut self) {
        self.filter = Filter::All;
        self.query.clear();
    }
}

pub fn render_downloads_view(
    ui: &mut egui::Ui,
    p: Palette,
    lang: AppLanguage,
    view: &mut QueueView,
    tasks: &[DownloadTask],
    manager: &Arc<DownloadManager>,
    rt: &tokio::runtime::Handle,
) -> bool {
    view.selected
        .retain(|id| tasks.iter().any(|task| task.id == *id));

    let speed = tasks
        .iter()
        .filter_map(|task| task.speed_bytes_per_sec)
        .sum::<u64>();
    let now = ui.input(|i| i.time);
    if now - view.sample_at >= 0.22 {
        view.sample_at = now;
        view.speed_samples.push(speed as f32);
        if view.speed_samples.len() > 96 {
            view.speed_samples.remove(0);
        }
    }
    view.smoothed_speed += (speed as f32 - view.smoothed_speed) * 0.35;
    let mut open_composer = false;
    let rtl = lang == AppLanguage::Arabic;
    let align = if rtl {
        egui::Align::Max
    } else {
        egui::Align::Min
    };
    // Let the queue follow the window width. The shell already keeps the workspace
    // centered and padded on very wide screens, so no extra fixed cap is needed here.
    let bounds = ui.available_rect_before_wrap();
    let mut content = ui.new_child(
        egui::UiBuilder::new()
            .id_salt("downloads_content")
            .max_rect(bounds)
            .layout(egui::Layout::top_down(align)),
    );
    content.spacing_mut().item_spacing.y = 5.0;
    let ui = &mut content;
    super::reading_row(ui, lang, 36.0, true, |ui| {
        ui.label(
            RichText::new(tr(lang, "Downloads", "التحميلات"))
                .size(23.0)
                .strong()
                .color(p.text),
        );
        ui.add_space(10.0);
        open_composer = gradient_button(
            ui,
            p,
            &tr(lang, "+ New download", "+ تحميل جديد"),
            Vec2::new(128.0, 34.0),
        )
        .on_hover_text(tr(lang, "New download (Ctrl+N)", "تنزيل جديد"))
        .clicked();
        let search = ui.add(
            egui::TextEdit::singleline(&mut view.query)
                .id_salt("queue_search")
                .desired_width((ui.available_width() - 164.0).clamp(90.0, 255.0))
                .min_size(Vec2::new(0.0, 34.0))
                .vertical_align(egui::Align::Center)
                .hint_text(tr(lang, "Search downloads", "البحث في التحميلات"))
                .horizontal_align(if rtl {
                    egui::Align::Max
                } else {
                    egui::Align::Min
                }),
        );
        if ui.input_mut(|input| {
            input.consume_shortcut(&egui::KeyboardShortcut::new(
                egui::Modifiers::COMMAND,
                egui::Key::F,
            ))
        }) {
            search.request_focus();
        }
        if !view.query.is_empty()
            && ui
                .small_button(tr(lang, "Clear search", "مسح البحث"))
                .clicked()
        {
            view.query.clear();
        }
        // Pin the utilities to the trailing edge. This keeps the header using the
        // whole width as it grows, while the primary actions stay by the title.
        let utilities = if rtl {
            egui::Layout::left_to_right(egui::Align::Center)
        } else {
            egui::Layout::right_to_left(egui::Align::Center)
        };
        ui.with_layout(utilities, |ui| {
            if speed > 0 && ui.available_width() > 94.0 {
                ui.label(
                    RichText::new(format!("{}/s", format_bytes(speed)))
                        .monospace()
                        .small()
                        .color(p.muted),
                );
            }
            ui.menu_button(tr(lang, "Tools", "الأدوات"), |ui| {
                if ui
                    .button(tr(lang, "Import links", "استيراد الروابط"))
                    .clicked()
                {
                    view.import_requested = true;
                    ui.close_menu();
                }
                if ui
                    .button(tr(lang, "Site grabber", "التقاط روابط الموقع"))
                    .clicked()
                {
                    view.grabber.open();
                    ui.close_menu();
                }
                if ui
                    .add_enabled(
                        tasks.iter().any(|task| task.state == "done"),
                        egui::Button::new(tr(lang, "Clear completed", "مسح المكتمل")),
                    )
                    .clicked()
                {
                    manager.clear_completed();
                    ui.close_menu();
                }
                #[cfg(windows)]
                {
                    ui.separator();
                    super::completion_ui::queue_action_picker(ui, lang, manager);
                }
            });
        });
    });
    ui.add_space(6.0);

    if !tasks.is_empty() {
        pulse_band(ui, p, lang, view, tasks, now);
        ui.add_space(6.0);
    }

    egui::Frame::none()
        .fill(p.card)
        .rounding(10.0)
        .inner_margin(Margin::same(10.0))
        .show(ui, |list_ui| {
            list_ui.set_width(list_ui.available_width());
            list_ui.spacing_mut().item_spacing.y = 4.0;
            super::reading_row(list_ui, lang, 30.0, true, |ui| {
                ui.spacing_mut().item_spacing.x = 4.0;
                ui.spacing_mut().button_padding.x = 9.0;
                for filter in [
                    Filter::All,
                    Filter::Running,
                    Filter::Waiting,
                    Filter::Paused,
                    Filter::Done,
                    Filter::Review,
                ] {
                    let count = tasks.iter().filter(|task| filter.matches(task)).count();
                    let selected = view.filter == filter;
                    let name = filter.label(lang);
                    let label = if rtl {
                        format!("{count}  {name}")
                    } else {
                        format!("{name}  {count}")
                    };
                    let label = if selected {
                        RichText::new(label).strong().color(p.text)
                    } else if count == 0 {
                        RichText::new(label).color(with_alpha(p.muted, 110))
                    } else {
                        RichText::new(label).color(p.muted)
                    };
                    if ui.selectable_label(selected, label).clicked() && !selected {
                        view.filter = filter;
                        view.selected.clear();
                    }
                }
            });
            let query = view.query.trim().to_lowercase();
            let visible: Vec<_> = tasks
                .iter()
                .filter(|task| {
                    view.filter.matches(task)
                        && (query.is_empty() || task.title.to_lowercase().contains(&query))
                })
                .collect();
            view.selected
                .retain(|id| visible.iter().any(|task| &task.id == id));
            if !view.selected.is_empty() {
                super::reading_row(list_ui, lang, 28.0, true, |ui| {
                    task_row::square_checkboxes(ui, p);
                    let mut all = view.selected.len() == visible.len();
                    if ui
                        .checkbox(&mut all, tr(lang, "Select all", "تحديد الكل"))
                        .changed()
                    {
                        if all {
                            view.selected
                                .extend(visible.iter().map(|task| task.id.clone()));
                        } else {
                            view.selected.clear();
                            return;
                        }
                    }
                    let selected = |task: &&DownloadTask| view.selected.contains(&task.id);
                    let can_pause = visible
                        .iter()
                        .copied()
                        .filter(selected)
                        .any(|task| matches!(task.state.as_str(), "running" | "queued"));
                    let can_resume = visible
                        .iter()
                        .copied()
                        .filter(selected)
                        .any(|task| matches!(task.state.as_str(), "paused" | "error"));
                    let count = view.selected.len();
                    ui.label(tr(
                        lang,
                        &format!("{count} selected"),
                        &format!("ملفات محددة: {count}"),
                    ));
                    if can_pause
                        && ghost_button(
                            ui,
                            p,
                            &tr(lang, "Pause", "إيقاف مؤقت"),
                            Vec2::new(86.0, 28.0),
                            true,
                        )
                        .clicked()
                    {
                        manager.pause_selected(&view.selected);
                    }
                    if can_resume
                        && ghost_button(
                            ui,
                            p,
                            &tr(lang, "Resume", "استئناف"),
                            Vec2::new(86.0, 28.0),
                            true,
                        )
                        .clicked()
                    {
                        let _guard = rt.enter();
                        manager.resume_selected(&view.selected);
                    }
                    if ui
                        .small_button(tr(lang, "Deselect", "إلغاء التحديد"))
                        .clicked()
                    {
                        view.selected.clear();
                    }
                });
            }
            if !visible
                .iter()
                .any(|task| Some(&task.id) == view.detail.as_ref())
            {
                view.detail = None;
            }
            if visible.is_empty() {
                view.task_menu = None;
                render_empty(list_ui, p, lang, tasks.is_empty());
            } else {
                render_list(list_ui, p, lang, &visible, view, manager, rt);
            }
        });

    if view.grabber.show(ui.ctx(), p, lang, manager, rt) {
        view.show_all();
    }
    open_composer
}

/// A slim live band: current throughput on the reading edge and a sparkline of
/// the last few seconds on the other side. It gives the queue a pulse at a glance.
fn pulse_band(
    ui: &mut egui::Ui,
    p: Palette,
    lang: AppLanguage,
    view: &QueueView,
    tasks: &[DownloadTask],
    now: f64,
) {
    let rtl = lang == AppLanguage::Arabic;
    let align = if rtl { egui::Align::Max } else { egui::Align::Min };
    let height = 88.0;
    let (rect, _) =
        ui.allocate_exact_size(egui::vec2(ui.available_width(), height), egui::Sense::hover());
    let painter = ui.painter_at(rect);
    painter.rect_filled(rect, 12.0, p.card);

    let pad = 16.0;
    // The value block keeps a fixed width on the reading edge; the sparkline
    // stretches across whatever space is left, so the band feels alive at any
    // window size instead of leaving a dead gap in the middle.
    let text_width = 300.0_f32.min((rect.width() - 2.0 * pad - 120.0).max(160.0));
    let chart = if rtl {
        egui::Rect::from_min_max(
            egui::pos2(rect.left() + pad, rect.top() + 16.0),
            egui::pos2(rect.right() - pad - text_width - 16.0, rect.bottom() - 14.0),
        )
    } else {
        egui::Rect::from_min_max(
            egui::pos2(rect.left() + pad + text_width + 16.0, rect.top() + 16.0),
            egui::pos2(rect.right() - pad, rect.bottom() - 14.0),
        )
    };
    let text_rect = if rtl {
        egui::Rect::from_min_max(
            egui::pos2(chart.right() + 16.0, rect.top() + 12.0),
            egui::pos2(rect.right() - pad, rect.bottom() - 10.0),
        )
    } else {
        egui::Rect::from_min_max(
            egui::pos2(rect.left() + pad, rect.top() + 12.0),
            egui::pos2(chart.left() - 16.0, rect.bottom() - 10.0),
        )
    };

    draw_sparkline(&painter, p, chart, &view.speed_samples, now);

    let mut body = ui.new_child(
        egui::UiBuilder::new()
            .max_rect(text_rect)
            .layout(egui::Layout::top_down(align)),
    );
    body.set_width(text_rect.width());
    body.spacing_mut().item_spacing.y = 1.0;

    let active = tasks.iter().any(|task| task.state == "running");
    let pulse = ((now as f32 * 2.6).sin() * 0.5 + 0.5).clamp(0.0, 1.0);
    super::reading_row(&mut body, lang, 15.0, false, |ui| {
        ui.spacing_mut().item_spacing.x = 6.0;
        let (dot, _) = ui.allocate_exact_size(Vec2::splat(12.0), egui::Sense::hover());
        let alpha = if active {
            (110.0 + 120.0 * pulse) as u8
        } else {
            120
        };
        ui.painter()
            .circle_filled(dot.center(), 3.0, with_alpha(p.success, alpha));
        ui.label(
            RichText::new(tr(lang, "LIVE THROUGHPUT", "السرعة الآن"))
                .size(9.5)
                .strong()
                .color(with_alpha(p.muted, 210)),
        );
    });
    super::reading_row(&mut body, lang, 26.0, false, |ui| {
        ui.label(
            RichText::new(format_bytes(view.smoothed_speed.max(0.0) as u64))
                .size(21.0)
                .monospace()
                .strong()
                .color(p.text),
        );
        ui.label(RichText::new("/s").size(11.0).color(p.muted));
    });

    let mut parts: Vec<String> = Vec::new();
    for (state, en, ar) in [
        ("running", "downloading", "قيد التحميل"),
        ("queued", "waiting", "في الانتظار"),
        ("paused", "paused", "متوقف"),
        ("done", "done", "مكتمل"),
    ] {
        let count = tasks.iter().filter(|task| task.state == state).count();
        if count > 0 {
            parts.push(format!("{count} {}", tr(lang, en, ar)));
        }
    }
    if parts.is_empty() {
        parts.push(tr(lang, "idle", "خامل"));
    }
    body.add(
        egui::Label::new(RichText::new(parts.join("  ·  ")).size(11.5).color(p.muted))
            .truncate(),
    );
}

fn draw_sparkline(
    painter: &egui::Painter,
    p: Palette,
    rect: egui::Rect,
    samples: &[f32],
    now: f64,
) {
    painter.hline(
        rect.x_range(),
        rect.bottom(),
        egui::Stroke::new(1.0_f32, with_alpha(p.card_border, 120)),
    );
    if samples.len() < 2 {
        return;
    }
    let peak = samples.iter().copied().fold(0.0_f32, f32::max);
    if peak < 1.0 {
        // Nothing has transferred yet: a quiet dotted midline reads better than
        // a flat line sitting on the baseline like a stray border.
        let y = rect.center().y;
        let stroke = egui::Stroke::new(1.4_f32, with_alpha(p.muted, 70));
        let mut x = rect.left();
        while x < rect.right() {
            let end = (x + 5.0).min(rect.right());
            painter.line_segment([egui::pos2(x, y), egui::pos2(end, y)], stroke);
            x += 11.0;
        }
        return;
    }
    let peak = peak * 1.08;
    let step = rect.width() / (samples.len() - 1) as f32;
    let at = |index: usize, value: f32| {
        egui::pos2(
            rect.left() + index as f32 * step,
            rect.bottom() - (value / peak).clamp(0.0, 1.0) * rect.height(),
        )
    };
    let points: Vec<egui::Pos2> = samples
        .iter()
        .enumerate()
        .map(|(index, value)| at(index, *value))
        .collect();

    let fill = with_alpha(p.accent, 32);
    for index in 0..samples.len() - 1 {
        let a = points[index];
        let b = points[index + 1];
        painter.add(egui::Shape::convex_polygon(
            vec![
                a,
                b,
                egui::pos2(b.x, rect.bottom()),
                egui::pos2(a.x, rect.bottom()),
            ],
            fill,
            egui::Stroke::NONE,
        ));
    }
    painter.add(egui::Shape::line(
        points.clone(),
        egui::Stroke::new(5.0_f32, with_alpha(p.accent, 24)),
    ));
    painter.add(egui::Shape::line(
        points.clone(),
        egui::Stroke::new(1.8_f32, p.accent),
    ));
    if let Some(last) = points.last() {
        let pulse = ((now as f32 * 2.6).sin() * 0.5 + 0.5).clamp(0.0, 1.0);
        painter.circle_filled(
            *last,
            6.0,
            with_alpha(p.accent, (18.0 + 22.0 * pulse) as u8),
        );
        painter.circle_filled(*last, 2.5, p.accent);
    }
}

fn render_empty(ui: &mut egui::Ui, p: Palette, lang: AppLanguage, empty_queue: bool) {
    egui::Frame::none()
        .fill(p.card)
        .rounding(8.0)
        .inner_margin(Margin::symmetric(16.0, 26.0))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.vertical_centered(|ui| {
                let (tile, _) = ui.allocate_exact_size(Vec2::splat(44.0), egui::Sense::hover());
                ui.painter()
                    .rect_filled(tile, 8.0, with_alpha(p.accent, 24));
                paint_icon(
                    ui.painter(),
                    if empty_queue {
                        Icon::File
                    } else {
                        Icon::Search
                    },
                    tile.center(),
                    11.0,
                    p.accent,
                );
                let (title, hint) = if empty_queue {
                    (
                        tr(lang, "No downloads yet", "لا توجد تحميلات بعد"),
                        tr(
                            lang,
                            "Add a file or video link to start your queue.",
                            "أضف رابط ملف أو فيديو لبدء التحميل.",
                        ),
                    )
                } else {
                    (
                        tr(lang, "No matching downloads", "لا توجد تحميلات مطابقة"),
                        tr(
                            lang,
                            "Change the filter or clear the search.",
                            "غيّر التصفية أو امسح البحث.",
                        ),
                    )
                };
                ui.label(RichText::new(title).size(17.0).strong().color(p.text));
                ui.label(RichText::new(hint).small().color(p.muted));
            });
        });
}
