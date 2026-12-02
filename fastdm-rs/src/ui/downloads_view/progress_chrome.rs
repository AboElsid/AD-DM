use eframe::egui::{self, RichText, Stroke, Vec2};

use crate::{
    models::AppLanguage,
    ui::{
        reading_order,
        theme::{paint_logo, Palette},
        topbar::{win_btn, WinBtn},
    },
};

pub(super) fn show(ctx: &egui::Context, p: Palette, lang: AppLanguage, filename: &str) {
    let rtl = lang == AppLanguage::Arabic;
    egui::TopBottomPanel::top("progress_titlebar")
        .exact_height(40.0)
        .frame(egui::Frame::none().fill(p.sidebar))
        .show(ctx, |ui| {
            let rect = ui.max_rect();
            let mut label_rect = rect;
            let mut control_rect = rect;
            if rtl {
                label_rect.min.x += 92.0;
                control_rect.max.x = label_rect.left();
            } else {
                label_rect.max.x -= 92.0;
                control_rect.min.x = label_rect.right();
            }
            let drag = ui.interact(
                label_rect,
                ui.id().with("drag"),
                egui::Sense::click_and_drag(),
            );
            if drag.drag_started_by(egui::PointerButton::Primary) {
                ctx.send_viewport_cmd(egui::ViewportCommand::StartDrag);
            }
            {
                let mut title_ui = ui.new_child(
                    egui::UiBuilder::new()
                        .max_rect(label_rect)
                        .layout(reading_order(lang)),
                );
                let ui = &mut title_ui;
                ui.add_space(12.0);
                paint_logo(ui, p.accent_btn, 21.0);
                ui.label(RichText::new("AD-DM").size(16.0).strong().color(p.text));
                ui.add_space(6.0);
                ui.add(
                    egui::Label::new(
                        RichText::new(filename)
                            .text_style(egui::TextStyle::Body)
                            .color(p.muted),
                    )
                    .truncate(),
                )
                .on_hover_text(filename);
            }

            let controls_layout = if rtl {
                egui::Layout::left_to_right(egui::Align::Center)
            } else {
                egui::Layout::right_to_left(egui::Align::Center)
            };
            let mut controls = ui.new_child(
                egui::UiBuilder::new()
                    .max_rect(control_rect)
                    .layout(controls_layout),
            );
            controls.spacing_mut().item_spacing = Vec2::ZERO;
            if win_btn(&mut controls, p, lang, WinBtn::Close) {
                ctx.send_viewport_cmd(egui::ViewportCommand::Close);
            }
            if win_btn(&mut controls, p, lang, WinBtn::Minimize) {
                ctx.send_viewport_cmd(egui::ViewportCommand::Minimized(true));
            }
            ui.painter().hline(
                rect.x_range(),
                rect.bottom() - 0.5,
                Stroke::new(1.0_f32, p.card_border),
            );
        });
}
