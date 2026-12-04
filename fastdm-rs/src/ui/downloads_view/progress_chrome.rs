use eframe::egui::{self, RichText, Stroke, Vec2};

use crate::{
    models::AppLanguage,
    ui::{
        reading_order,
        theme::{paint_logo, Palette},
        topbar::{win_btn, WinBtn},
    },
};

pub(super) fn show(ctx: &egui::Context, p: Palette, lang: AppLanguage, filename: &str) -> bool {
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
            let close = win_btn(&mut controls, p, lang, WinBtn::Close);
            if win_btn(&mut controls, p, lang, WinBtn::Minimize) {
                ctx.send_viewport_cmd(egui::ViewportCommand::Minimized(true));
            }
            ui.painter().hline(
                rect.x_range(),
                rect.bottom() - 0.5,
                Stroke::new(1.0_f32, p.card_border),
            );
            close
        })
        .inner
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn close_button_reports_dismissal_in_both_languages() {
        let p = crate::ui::theme::palette(crate::models::AppTheme::OledRed);
        let size = egui::vec2(560.0, 210.0);
        for (lang, x) in [(AppLanguage::English, 537.0), (AppLanguage::Arabic, 23.0)] {
            let ctx = egui::Context::default();
            let mut close = false;
            let position = egui::pos2(x, 20.0);
            let mut frame = |events| {
                let _ = ctx.run(
                    egui::RawInput {
                        screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, size)),
                        events,
                        ..Default::default()
                    },
                    |ctx| close = show(ctx, p, lang, "completed.zip"),
                );
                close
            };

            assert!(!frame(vec![egui::Event::PointerMoved(position)]));
            let button = |pressed| egui::Event::PointerButton {
                pos: position,
                button: egui::PointerButton::Primary,
                pressed,
                modifiers: egui::Modifiers::NONE,
            };
            assert!(!frame(vec![button(true)]));
            assert!(frame(vec![button(false)]));
        }
    }
}
