use eframe::egui::{self, FontId, Margin, Stroke, Vec2};

use crate::models::AppLanguage;
use crate::ui::arabic::tr;
use crate::ui::theme::{paint_icon, with_alpha, Icon, Palette};
use crate::ui::NavTab;

/// Narrow icon rail: big targets, tiny labels, one glowing selection.
pub fn render_rail(
    ctx: &egui::Context,
    p: Palette,
    lang: AppLanguage,
    active_tab: &mut NavTab,
    active_cnt: usize,
    on_open_dir: &mut bool,
) {
    egui::SidePanel::left("addm_rail")
        .resizable(false)
        .exact_width(84.0)
        .frame(
            egui::Frame::none()
                .fill(p.sidebar)
                .inner_margin(Margin::symmetric(10.0, 16.0))
                .stroke(Stroke::new(1.0_f32, p.card_border)),
        )
        .show(ctx, |ui| {
            ui.vertical_centered(|ui| {
                ui.spacing_mut().item_spacing.y = 8.0;
                let dl = tr(lang, "Downloads", "التحميلات");
                if rail_item(ui, p, Icon::Grid, &dl, Some(active_cnt), *active_tab == NavTab::All) {
                    *active_tab = NavTab::All;
                }
                let history = tr(lang, "History", "السجل");
                if rail_item(ui, p, Icon::Clock, &history, None, *active_tab == NavTab::History) {
                    *active_tab = NavTab::History;
                }
                let st = tr(lang, "Settings", "الإعدادات");
                if rail_item(ui, p, Icon::Sliders, &st, None, *active_tab == NavTab::Settings) {
                    *active_tab = NavTab::Settings;
                }
                let ab = tr(lang, "About", "عن البرنامج");
                if rail_item(ui, p, Icon::Info, &ab, None, *active_tab == NavTab::About) {
                    *active_tab = NavTab::About;
                }
            });
            ui.with_layout(egui::Layout::bottom_up(egui::Align::Center), |ui| {
                let fl = tr(lang, "Folder", "المجلد");
                if rail_item(ui, p, Icon::Folder, &fl, None, false) {
                    *on_open_dir = true;
                }
            });
        });
}

fn rail_item(ui: &mut egui::Ui, p: Palette, icon: Icon, label: &str, badge: Option<usize>, selected: bool) -> bool {
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(64.0, 60.0), egui::Sense::click());
    let hovered = resp.hovered();
    let painter = ui.painter();

    if selected {
        painter.rect_filled(rect, 8.0, p.nav_active);
        let bar = egui::Rect::from_min_size(egui::pos2(rect.left() - 6.0, rect.center().y - 11.0), Vec2::new(3.0, 22.0));
        painter.rect_filled(bar, 2.0, p.accent);
    } else if hovered {
        painter.rect_filled(rect, 8.0, with_alpha(p.muted, 24));
    }

    let col = if selected { p.text } else if hovered { p.text } else { p.muted };
    paint_icon(painter, icon, egui::pos2(rect.center().x, rect.top() + 22.0), 9.5, col);
    painter.text(
        egui::pos2(rect.center().x, rect.bottom() - 12.0),
        egui::Align2::CENTER_CENTER,
        label,
        FontId::proportional(10.5),
        col,
    );

    if let Some(n) = badge.filter(|n| *n > 0) {
        let c = egui::pos2(rect.right() - 11.0, rect.top() + 11.0);
        painter.circle_filled(c, 9.0, p.accent_btn);
        painter.text(c, egui::Align2::CENTER_CENTER, n.to_string(), FontId::proportional(10.0), egui::Color32::WHITE);
    }

    if hovered {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    resp.clicked()
}
