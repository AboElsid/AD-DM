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
use task_row::{render_details, render_list};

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
    grabber: grabber::SiteGrabber,
    import_requested: bool,
}

impl QueueView {
    pub(crate) fn take_import_request(&mut self) -> bool {
        std::mem::take(&mut self.import_requested)
    }

    pub(super) fn show_added(&mut self, id: Option<String>) {
        self.show_all();
        self.selected.clear();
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
    let mut open_composer = false;
    let rtl = lang == AppLanguage::Arabic;
    super::reading_row(ui, lang, 34.0, false, |ui| {
        ui.label(
            RichText::new(tr(lang, "Downloads", "التحميلات"))
                .size(25.0)
                .strong()
                .color(p.text),
        );
    });
    ui.add_space(2.0);
    super::reading_row(ui, lang, 36.0, false, |ui| {
        open_composer = gradient_button(
            ui,
            p,
            &tr(lang, "+ New download", "+ تحميل جديد"),
            Vec2::new(148.0, 36.0),
        )
        .on_hover_text(tr(lang, "New download (Ctrl+N)", "تحميل جديد (Ctrl+N)"))
        .clicked();
        let search = ui.add(
            egui::TextEdit::singleline(&mut view.query)
                .id_salt("queue_search")
                .desired_width((ui.available_width() - 200.0).clamp(120.0, 280.0))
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
        if speed > 0 && ui.available_width() > 94.0 {
            ui.label(
                RichText::new(format!("{}/s", format_bytes(speed)))
                    .monospace()
                    .small()
                    .color(p.muted),
            );
        }
    });
    ui.add_space(9.0);

    let (workspace, _) = ui.allocate_exact_size(ui.available_size(), egui::Sense::hover());
    let (queue, inspector) = workspace_panes(workspace, rtl);
    let align = if rtl {
        egui::Align::Max
    } else {
        egui::Align::Min
    };
    for panel in [queue, inspector] {
        ui.painter().rect_filled(panel, 10.0, p.card);
        ui.painter()
            .rect_stroke(panel.shrink(0.5), 10.0, Stroke::new(1.0_f32, p.card_border));
    }
    let queue_inner = queue.shrink(14.0);
    let mut list_ui = ui.new_child(
        egui::UiBuilder::new()
            .id_salt("master_queue")
            .max_rect(queue_inner)
            .layout(egui::Layout::top_down(align)),
    );
    list_ui.set_clip_rect(ui.clip_rect().intersect(queue_inner));
    list_ui.spacing_mut().item_spacing.y = 7.0;
    super::reading_row(&mut list_ui, lang, 32.0, true, |ui| {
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
            let label = RichText::new(label).color(if selected { p.text } else { p.muted });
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
        super::reading_row(&mut list_ui, lang, 28.0, true, |ui| {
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
                &format!("ملفات محددة: {count}"),
            ));
            if ghost_button(
                ui,
                p,
                &tr(lang, "Pause", "إيقاف مؤقت"),
                Vec2::new(86.0, 28.0),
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
                Vec2::new(86.0, 28.0),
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
        });
    }
    if !visible
        .iter()
        .any(|task| Some(&task.id) == view.detail.as_ref())
    {
        view.detail = visible
            .iter()
            .find(|task| task.state == "running")
            .or_else(|| visible.first())
            .map(|task| task.id.clone());
    }
    if visible.is_empty() {
        render_empty(&mut list_ui, p, lang, tasks.is_empty());
    } else {
        render_list(&mut list_ui, p, lang, &visible, view, manager);
    }

    let inspector_inner = inspector.shrink(16.0);
    let mut detail_ui = ui.new_child(
        egui::UiBuilder::new()
            .id_salt("detail_panel")
            .max_rect(inspector_inner)
            .layout(egui::Layout::top_down(align)),
    );
    detail_ui.set_clip_rect(ui.clip_rect().intersect(inspector_inner));
    detail_ui.label(
        RichText::new(tr(lang, "Download details", "تفاصيل التحميل"))
            .size(16.0)
            .strong()
            .color(p.text),
    );
    detail_ui.spacing_mut().item_spacing.y = 9.0;
    detail_ui.separator();
    if let Some(task) = visible
        .iter()
        .find(|task| Some(&task.id) == view.detail.as_ref())
    {
        egui::ScrollArea::vertical()
            .id_salt((&task.id, "inspector_scroll"))
            .auto_shrink([false, false])
            .show(&mut detail_ui, |ui| {
                render_details(ui, p, lang, task, &mut view.detail, manager, rt)
            });
    } else {
        detail_ui.label(
            RichText::new(tr(
                lang,
                "Select a download to see its details.",
                "اختَر تحميلًا لعرض تفاصيله.",
            ))
            .color(p.muted),
        );
    }
    if view.grabber.show(ui.ctx(), p, lang, manager, rt) {
        view.show_all();
    }
    open_composer
}

fn workspace_panes(rect: egui::Rect, rtl: bool) -> (egui::Rect, egui::Rect) {
    let gap = 18.0;
    if rect.width() < 740.0 {
        let split = rect.top() + (rect.height() - gap) * 0.56;
        return (
            egui::Rect::from_min_max(rect.min, egui::pos2(rect.right(), split)),
            egui::Rect::from_min_max(egui::pos2(rect.left(), split + gap), rect.max),
        );
    }
    let detail_width = (rect.width() * 0.34).clamp(280.0, 425.0);
    let split = if rtl {
        rect.left() + detail_width
    } else {
        rect.right() - detail_width
    };
    if rtl {
        (
            egui::Rect::from_min_max(egui::pos2(split + gap, rect.top()), rect.max),
            egui::Rect::from_min_max(rect.min, egui::pos2(split, rect.bottom())),
        )
    } else {
        (
            egui::Rect::from_min_max(rect.min, egui::pos2(split - gap, rect.bottom())),
            egui::Rect::from_min_max(egui::pos2(split, rect.top()), rect.max),
        )
    }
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

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn split_workspace_mirrors_for_arabic_and_stacks_at_narrow_widths() {
        let wide = egui::Rect::from_min_size(egui::Pos2::ZERO, Vec2::new(804.0, 450.0));
        let (list, panel) = workspace_panes(wide, false);
        let (rtl_list, rtl_panel) = workspace_panes(wide, true);
        assert!(list.right() < panel.left());
        assert!(rtl_panel.right() < rtl_list.left());
        assert_eq!(list.width(), rtl_list.width());
        let narrow = egui::Rect::from_min_size(egui::Pos2::ZERO, Vec2::new(550.0, 450.0));
        let (list, panel) = workspace_panes(narrow, true);
        assert!(list.bottom() < panel.top());
        assert_eq!(list.width(), panel.width());
    }
}
