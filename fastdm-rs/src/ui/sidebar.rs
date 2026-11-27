use eframe::egui::{self, Color32, FontId, Margin, RichText, Stroke, Vec2};

use crate::ui::theme::{paint_logo, status_dot, with_alpha, Palette};
use crate::ui::NavTab;

pub fn render_sidebar(
    ctx: &egui::Context,
    p: Palette,
    active_tab: &mut NavTab,
    total_cnt: usize,
    active_cnt: usize,
    done_cnt: usize,
    download_dir: &str,
    on_open_dir: &mut bool,
) {
    egui::SidePanel::left("fastdm_sidebar")
        .resizable(false)
        .exact_width(232.0)
        .frame(
            egui::Frame::none()
                .fill(p.sidebar)
                .inner_margin(Margin::symmetric(12.0, 16.0))
                .stroke(Stroke::new(1.0_f32, p.card_border)),
        )
        .show(ctx, |ui| {
            ui.horizontal(|ui| {
                ui.add_space(4.0);
                paint_logo(ui, p.accent_btn, 38.0);
                ui.vertical(|ui| {
                    ui.spacing_mut().item_spacing.y = 1.0;
                    ui.label(RichText::new("AD-DM").size(18.0).strong().color(p.text));
                    ui.label(RichText::new("Version 4.0").size(11.5).color(p.muted));
                });
            });

            ui.add_space(24.0);
            section_label(ui, p, "Downloads");

            nav_item(ui, p, "All downloads", Some(total_cnt), *active_tab == NavTab::All, || {
                *active_tab = NavTab::All;
            });
            nav_item(ui, p, "Active", Some(active_cnt), *active_tab == NavTab::Active, || {
                *active_tab = NavTab::Active;
            });
            nav_item(ui, p, "Completed", Some(done_cnt), *active_tab == NavTab::Completed, || {
                *active_tab = NavTab::Completed;
            });

            ui.add_space(18.0);
            section_label(ui, p, "Application");

            nav_item(ui, p, "Settings", None, *active_tab == NavTab::Settings, || {
                *active_tab = NavTab::Settings;
            });
            nav_item(ui, p, "About", None, *active_tab == NavTab::About, || {
                *active_tab = NavTab::About;
            });

            ui.with_layout(egui::Layout::bottom_up(egui::Align::LEFT), |ui| {
                let w = ui.available_width();

                if ui
                    .add_sized(
                        [w, 34.0],
                        egui::Button::new(RichText::new("Open downloads folder").size(12.5).color(p.text))
                            .fill(p.card)
                            .stroke(Stroke::new(1.0_f32, p.card_border))
                            .rounding(7.0),
                    )
                    .clicked()
                {
                    *on_open_dir = true;
                }

                ui.add_space(4.0);

                let count = download_dir.chars().count();
                let short_dir = if count > 30 {
                    let tail: String = download_dir.chars().skip(count - 27).collect();
                    format!("...{}", tail)
                } else {
                    download_dir.to_string()
                };
                ui.label(RichText::new(short_dir).size(11.5).color(p.muted));
                ui.label(RichText::new("Saving to").size(11.5).color(p.muted));

                ui.add_space(10.0);

                egui::Frame::none()
                    .fill(with_alpha(p.success, 20))
                    .stroke(Stroke::new(1.0_f32, with_alpha(p.success, 60)))
                    .rounding(8.0)
                    .inner_margin(Margin::symmetric(10.0, 8.0))
                    .show(ui, |ui| {
                        ui.set_width(w - 22.0);
                        ui.horizontal(|ui| {
                            status_dot(ui, p.success);
                            ui.vertical(|ui| {
                                ui.spacing_mut().item_spacing.y = 0.0;
                                ui.label(RichText::new("Browser bridge on").size(12.0).strong().color(p.text));
                                ui.label(RichText::new("Port 47890").size(11.0).color(p.muted));
                            });
                        });
                    });
            });
        });
}

fn section_label(ui: &mut egui::Ui, p: Palette, text: &str) {
    ui.horizontal(|ui| {
        ui.add_space(6.0);
        ui.label(RichText::new(text).size(11.5).strong().color(p.muted));
    });
    ui.add_space(2.0);
}

fn nav_item<F: FnOnce()>(
    ui: &mut egui::Ui,
    p: Palette,
    label: &str,
    badge: Option<usize>,
    selected: bool,
    on_click: F,
) {
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 36.0), egui::Sense::click());
    let hovered = resp.hovered();
    let painter = ui.painter();

    if selected {
        painter.rect_filled(rect, 8.0, p.nav_active);
        let bar = egui::Rect::from_min_size(
            egui::pos2(rect.left() + 1.5, rect.center().y - 9.0),
            Vec2::new(3.5, 18.0),
        );
        painter.rect_filled(bar, 2.0, p.accent);
    } else if hovered {
        painter.rect_filled(rect, 8.0, with_alpha(p.nav_active, 150));
    }

    let text_color = if selected || hovered { p.text } else { p.muted };
    painter.text(
        egui::pos2(rect.left() + 16.0, rect.center().y),
        egui::Align2::LEFT_CENTER,
        label,
        FontId::proportional(13.5),
        text_color,
    );

    if let Some(n) = badge {
        let (pill_fill, pill_text) = if selected {
            (p.accent_btn, Color32::WHITE)
        } else {
            (with_alpha(p.muted, 38), p.muted)
        };
        let galley = painter.layout_no_wrap(n.to_string(), FontId::proportional(11.5), pill_text);
        let w = (galley.size().x + 14.0).max(24.0);
        let pill = egui::Rect::from_center_size(
            egui::pos2(rect.right() - 12.0 - w / 2.0, rect.center().y),
            Vec2::new(w, 20.0),
        );
        painter.rect_filled(pill, 10.0, pill_fill);
        let pos = egui::pos2(
            pill.center().x - galley.size().x / 2.0,
            pill.center().y - galley.size().y / 2.0,
        );
        painter.galley(pos, galley, pill_text);
    }

    if hovered {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    if resp.clicked() {
        on_click();
    }
    ui.add_space(2.0);
}
