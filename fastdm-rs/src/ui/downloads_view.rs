use std::collections::HashSet;
use std::sync::Arc;

use eframe::egui::{self, Margin, RichText, Stroke, Vec2};

use crate::config::format_bytes;
use crate::manager::DownloadManager;
use crate::models::{AppLanguage, DownloadTask};
use crate::ui::arabic::tr;
use crate::ui::theme::{ghost_button, gradient_button, paint_icon, with_alpha, Icon, Palette};

mod composer;
mod grabber;
mod task_row;

pub use composer::ComposerState;
pub(crate) use task_row::display_title;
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

    let speed = tasks
        .iter()
        .filter_map(|task| task.speed_bytes_per_sec)
        .sum::<u64>();
    let mut open_composer = false;
    ui.horizontal_wrapped(|ui| {
        ui.label(
            RichText::new(tr(lang, "Downloads", "التحميلات"))
                .size(25.0)
                .strong()
                .color(p.text),
        );
        if speed > 0 {
            ui.label(
                RichText::new(format!("{}/s", format_bytes(speed)))
                    .monospace()
                    .small()
                    .color(p.muted),
            );
        }
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            open_composer = gradient_button(
                ui,
                p,
                &tr(lang, "+ New download", "+ تحميل جديد"),
                Vec2::new(150.0, 35.0),
            )
            .clicked();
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
    ui.add_space(9.0);

    egui::Frame::none()
        .fill(p.card)
        .stroke(Stroke::new(1.0_f32, p.card_border))
        .rounding(8.0)
        .inner_margin(Margin::symmetric(12.0, 8.0))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal_wrapped(|ui| {
                for filter in [
                    Filter::All,
                    Filter::Running,
                    Filter::Waiting,
                    Filter::Done,
                    Filter::Review,
                ] {
                    let count = tasks.iter().filter(|task| filter.matches(task)).count();
                    let label = format!("{}  {}", filter.label(lang), count);
                    let selected = view.filter == filter;
                    let label = RichText::new(label).color(if selected { p.text } else { p.muted });
                    if ui.selectable_label(selected, label).clicked() && !selected {
                        view.filter = filter;
                        view.selected.clear();
                        view.detail = None;
                    }
                }
            });
            ui.separator();
            ui.horizontal_wrapped(|ui| {
                ui.add(
                    egui::TextEdit::singleline(&mut view.query)
                        .desired_width(220.0)
                        .hint_text(tr(lang, "Search downloads", "البحث في التحميلات")),
                );
                if !view.query.is_empty()
                    && ui
                        .small_button(tr(lang, "Clear search", "مسح البحث"))
                        .clicked()
                {
                    view.query.clear();
                }
                if !view.selected.is_empty() {
                    ui.separator();
                    let selected = |task: &&DownloadTask| view.selected.contains(&task.id);
                    let can_pause = tasks
                        .iter()
                        .filter(selected)
                        .any(|task| matches!(task.state.as_str(), "running" | "queued"));
                    let can_resume = tasks
                        .iter()
                        .filter(selected)
                        .any(|task| matches!(task.state.as_str(), "paused" | "error"));
                    let count = view.selected.len();
                    ui.label(tr(
                        lang,
                        &format!("{count} selected"),
                        &format!("المحدد: {count}"),
                    ));
                    if ghost_button(
                        ui,
                        p,
                        &tr(lang, "Pause", "إيقاف مؤقت"),
                        Vec2::new(88.0, 30.0),
                        can_pause,
                    )
                    .clicked()
                    {
                        manager.pause_selected(&view.selected);
                    }
                    if ghost_button(
                        ui,
                        p,
                        &tr(lang, "Resume", "استئناف"),
                        Vec2::new(88.0, 30.0),
                        can_resume,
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
                }
            });
        });
    ui.add_space(10.0);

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

fn render_empty(ui: &mut egui::Ui, p: Palette, lang: AppLanguage, empty_queue: bool) {
    egui::Frame::none()
        .fill(p.card)
        .stroke(Stroke::new(1.0_f32, p.card_border))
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
