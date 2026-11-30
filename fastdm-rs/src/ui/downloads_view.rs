use std::collections::HashSet;
use std::sync::Arc;

use eframe::egui::{self, Color32, FontId, Margin, RichText, Shape, Stroke, Vec2};

use crate::config::format_bytes;
use crate::manager::DownloadManager;
use crate::models::{AppLanguage, DownloadTask};
use crate::ui::arabic::tr;
use crate::ui::theme::{
    gradient_button, gradient_rect, gradient_shape, ghost_button, paint_icon, with_alpha, Icon, Palette,
};

mod composer;
mod grabber;
mod task_row;

pub use composer::ComposerState;
use task_row::{render_details, render_table};

#[derive(Clone, Copy, Default, PartialEq, Eq)]
enum Filter {
    #[default]
    All,
    Running,
    Waiting,
    Done,
    Review,
}

impl Filter {
    fn matches(self, task: &DownloadTask) -> bool {
        match self {
            Self::All => true,
            Self::Running => task.state == "running",
            Self::Waiting => task.state == "queued",
            Self::Done => task.state == "done",
            Self::Review => matches!(task.state.as_str(), "paused" | "error" | "expired"),
        }
    }

    fn label(self, lang: AppLanguage) -> String {
        match self {
            Self::All => tr(lang, "All", "الكل"),
            Self::Running => tr(lang, "Downloading", "قيد التحميل"),
            Self::Waiting => tr(lang, "Waiting", "في الانتظار"),
            Self::Done => tr(lang, "Completed", "مكتمل"),
            Self::Review => tr(lang, "Needs attention", "يحتاج مراجعة"),
        }
    }
}

#[derive(Default)]
pub struct QueueView {
    filter: Filter,
    query: String,
    selected: HashSet<String>,
    detail: Option<String>,
    grabber: grabber::SiteGrabber,
    import_requested: bool,
}

impl QueueView {
    pub(crate) fn take_import_request(&mut self) -> bool {
        std::mem::take(&mut self.import_requested)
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

    let running = tasks.iter().filter(|t| t.state == "running").count();
    let waiting = tasks.iter().filter(|t| t.state == "queued").count();
    let done = tasks.iter().filter(|t| t.state == "done").count();
    let speed_sum = tasks.iter().filter_map(|t| t.speed_bytes_per_sec).sum::<u64>();

    let open_composer = render_hero(ui, p, lang, speed_sum, running, waiting, done);
    ui.add_space(16.0);

    // ── filter pills ──
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = Vec2::new(8.0, 8.0);
        for filter in [Filter::All, Filter::Running, Filter::Waiting, Filter::Done, Filter::Review] {
            let count = tasks.iter().filter(|task| filter.matches(task)).count();
            if pill(ui, p, &filter.label(lang), count, view.filter == filter) {
                view.filter = filter;
                view.selected.clear();
                view.detail = None;
            }
        }
    });
    ui.add_space(6.0);

    // ── search + bulk actions ──
    ui.horizontal_wrapped(|ui| {
        ui.add(
            egui::TextEdit::singleline(&mut view.query)
                .desired_width(260.0)
                .hint_text(tr(lang, "Search by file name", "بحث باسم الملف")),
        );
        let selected = |task: &&DownloadTask| view.selected.contains(&task.id);
        let can_pause = tasks
            .iter()
            .filter(selected)
            .any(|t| matches!(t.state.as_str(), "running" | "queued"));
        let can_resume = tasks
            .iter()
            .filter(selected)
            .any(|t| matches!(t.state.as_str(), "paused" | "error"));
        if ghost_button(ui, p, &tr(lang, "Pause selected", "إيقاف المحدد"), Vec2::new(130.0, 32.0), can_pause)
            .clicked()
            && can_pause
        {
            manager.pause_selected(&view.selected);
        }
        if ghost_button(ui, p, &tr(lang, "Resume selected", "استكمال المحدد"), Vec2::new(130.0, 32.0), can_resume)
            .clicked()
            && can_resume
        {
            let _guard = rt.enter();
            manager.resume_selected(&view.selected);
        }
        if ghost_button(ui, p, &tr(lang, "Clear completed", "مسح المكتمل"), Vec2::new(130.0, 32.0), done > 0)
            .clicked()
            && done > 0
        {
            manager.clear_completed();
        }
        #[cfg(windows)]
        super::completion_ui::queue_action_picker(ui, lang, manager);
        if ghost_button(ui, p, &tr(lang, "Site grabber", "التقاط روابط الموقع"), Vec2::new(120.0, 32.0), true).clicked() {
            view.grabber.open();
        }
        if ghost_button(ui, p, &tr(lang, "Import links", "استيراد الروابط"), Vec2::new(115.0, 32.0), true).clicked() {
            view.import_requested = true;
        }
    });
    ui.add_space(12.0);

    if let Some(task) = tasks
        .iter()
        .find(|task| Some(&task.id) == view.detail.as_ref())
    {
        render_details(ui, p, lang, task, &mut view.detail, manager, rt);
        ui.add_space(10.0);
    }

    let query = view.query.trim().to_lowercase();
    let visible: Vec<_> = tasks
        .iter()
        .filter(|task| {
            view.filter.matches(task)
                && (query.is_empty() || task.title.to_lowercase().contains(&query))
        })
        .collect();

    if visible.is_empty() {
        render_empty(ui, p, lang, tasks.is_empty());
    } else {
        render_table(ui, p, lang, &visible, view, manager);
    }
    if view.grabber.show(ui.ctx(), p, lang, manager, rt) {
        view.show_all();
    }
    open_composer
}

/// The one loud element: a big live speed readout on a gradient-lit card.
fn render_hero(
    ui: &mut egui::Ui,
    p: Palette,
    lang: AppLanguage,
    speed: u64,
    running: usize,
    waiting: usize,
    done: usize,
) -> bool {
    let mut open_composer = false;
    let bg_idx = ui.painter().add(Shape::Noop);

    let inner = egui::Frame::none()
        .inner_margin(Margin::symmetric(20.0, 16.0))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal(|ui| {
                ui.vertical(|ui| {
                    ui.spacing_mut().item_spacing.y = 4.0;
                    ui.label(
                        RichText::new(tr(lang, "Download speed", "سرعة التحميل"))
                            .size(12.5)
                            .color(p.muted),
                    );
                    let (num, unit) = if speed > 0 {
                        let s = format_bytes(speed);
                        match s.split_once(' ') {
                            Some((n, u)) => (n.to_string(), format!("{u}/s")),
                            None => (s, "/s".into()),
                        }
                    } else {
                        ("0".into(), "B/s".into())
                    };
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 6.0;
                        ui.label(
                            RichText::new(num)
                                .font(FontId::monospace(28.0))
                                .strong()
                                .color(if speed > 0 { p.text } else { p.muted }),
                        );
                        ui.add_space(2.0);
                        ui.label(RichText::new(unit).size(13.0).color(p.accent));
                    });
                    ui.add_space(4.0);
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 10.0;
                        stat_chip(ui, p, running, &tr(lang, "active", "نشط"), p.accent);
                        stat_chip(ui, p, waiting, &tr(lang, "waiting", "منتظر"), p.muted);
                        stat_chip(ui, p, done, &tr(lang, "done", "مكتمل"), p.success);
                    });
                });
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if gradient_button(
                        ui,
                        p,
                        &tr(lang, "+ New download", "+ تحميل جديد"),
                        Vec2::new(160.0, 38.0),
                    )
                    .clicked()
                    {
                        open_composer = true;
                    }
                });
            });
        });

    let rect = inner.response.rect;
    let glow_l = p.card;
    let glow_r = p.card;
    ui.painter().set(bg_idx, gradient_shape(rect, 10.0, glow_l, glow_r));
    ui.painter().rect_stroke(rect, 10.0, Stroke::new(1.0_f32, p.card_border));
    open_composer
}

fn stat_chip(ui: &mut egui::Ui, p: Palette, value: usize, label: &str, color: Color32) {
    egui::Frame::none()
        .fill(with_alpha(color, 26))
        .rounding(6.0)
        .inner_margin(Margin::symmetric(8.0, 3.0))
        .show(ui, |ui| {
            ui.spacing_mut().item_spacing.x = 6.0;
            ui.horizontal(|ui| {
                ui.label(RichText::new(value.to_string()).strong().size(13.0).color(color));
                ui.label(RichText::new(label).size(12.0).color(p.muted));
            });
        });
}

fn pill(ui: &mut egui::Ui, p: Palette, label: &str, count: usize, selected: bool) -> bool {
    let font = FontId::proportional(13.0);
    let lw = ui.painter().layout_no_wrap(label.to_string(), font.clone(), p.text).size().x;
    let cw = ui
        .painter()
        .layout_no_wrap(count.to_string(), FontId::proportional(11.0), p.text)
        .size()
        .x
        + 4.0;
    let w = 16.0 + lw + 10.0 + cw + 12.0;
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(w, 30.0), egui::Sense::click());
    let hovered = resp.hovered();
    let painter = ui.painter();

    let fg = if selected {
        Color32::WHITE
    } else if hovered {
        p.text
    } else {
        p.muted
    };
    if selected {
        gradient_rect(painter, rect, 6.0, p.accent, p.accent2);
    } else {
        painter.rect_filled(rect, 6.0, if hovered { p.card_hover } else { p.card });
        painter.rect_stroke(rect, 6.0, Stroke::new(1.0_f32, p.card_border));
    }
    painter.text(
        egui::pos2(rect.left() + 16.0, rect.center().y),
        egui::Align2::LEFT_CENTER,
        label,
        font,
        fg,
    );
    let cx = rect.left() + 16.0 + lw + 10.0 + cw / 2.0;
    painter.text(
        egui::pos2(cx, rect.center().y),
        egui::Align2::CENTER_CENTER,
        count.to_string(),
        FontId::proportional(11.0),
        if selected { with_alpha(fg, 200) } else { with_alpha(p.muted, 190) },
    );
    if hovered {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    resp.clicked()
}

fn render_empty(ui: &mut egui::Ui, p: Palette, lang: AppLanguage, nothing_at_all: bool) {
    ui.add_space(36.0);
    ui.vertical_centered(|ui| {
        let (rect, _) = ui.allocate_exact_size(Vec2::splat(72.0), egui::Sense::hover());
        ui.painter().circle_filled(rect.center(), 36.0, with_alpha(p.accent, 22));
        ui.painter().circle_stroke(rect.center(), 36.0, Stroke::new(1.0_f32, with_alpha(p.accent, 80)));
        paint_icon(ui.painter(), Icon::File, rect.center(), 15.0, p.accent);
        ui.add_space(8.0);
        let (title, hint) = if nothing_at_all {
            (
                tr(lang, "No downloads yet", "لسه مفيش تحميلات"),
                tr(
                    lang,
                    "Copy a video or file link and it shows up here, or press New download.",
                    "انسخ رابط فيديو أو ملف وهيظهر هنا، أو اضغط تحميل جديد.",
                ),
            )
        } else {
            (
                tr(lang, "Nothing matches", "مفيش نتائج"),
                tr(lang, "Try another filter or clear the search.", "جرّب فلتر تاني أو امسح البحث."),
            )
        };
        ui.label(RichText::new(title).size(17.0).strong().color(p.text));
        ui.label(RichText::new(hint).size(13.0).color(p.muted));
    });
}
