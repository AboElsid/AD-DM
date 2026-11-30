use eframe::egui::{self, Color32, FontId, Margin, RichText, Stroke, Vec2};

use crate::models::AppLanguage;
use crate::ui::arabic::tr;
use crate::ui::theme::{paint_icon, paint_logo, with_alpha, Icon, Palette};

/// Native window controls and queue progress.
pub fn render_titlebar(
    ctx: &egui::Context,
    p: Palette,
    overall: f32,
    speed_text: &str,
    lang: AppLanguage,
    schedule: Option<bool>,
) {
    egui::TopBottomPanel::top("addm_titlebar")
        .exact_height(40.0)
        .frame(
            egui::Frame::none()
                .fill(p.sidebar)
                .inner_margin(Margin::same(0.0)),
        )
        .show(ctx, |ui| {
            let bar = ui.max_rect();

            let drag = ui.interact(
                bar,
                egui::Id::new("titlebar_drag"),
                egui::Sense::click_and_drag(),
            );
            if drag.drag_started_by(egui::PointerButton::Primary) {
                ctx.send_viewport_cmd(egui::ViewportCommand::StartDrag);
            }
            if drag.double_clicked() {
                let is_max = ctx.input(|i| i.viewport().maximized.unwrap_or(false));
                ctx.send_viewport_cmd(egui::ViewportCommand::Maximized(!is_max));
            }

            ui.horizontal_centered(|ui| {
                ui.add_space(14.0);
                paint_logo(ui, p.accent, 20.0);
                ui.add_space(2.0);
                ui.label(RichText::new("AD-DM").size(13.5).strong().color(p.text));
                ui.label(RichText::new("4.0").size(11.0).color(p.muted));

                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.spacing_mut().item_spacing.x = 0.0;
                    if win_btn(ui, p, lang, WinBtn::Close) {
                        ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                    }
                    if win_btn(ui, p, lang, WinBtn::Maximize) {
                        let is_max = ctx.input(|i| i.viewport().maximized.unwrap_or(false));
                        ctx.send_viewport_cmd(egui::ViewportCommand::Maximized(!is_max));
                    }
                    if win_btn(ui, p, lang, WinBtn::Minimize) {
                        ctx.send_viewport_cmd(egui::ViewportCommand::Minimized(true));
                    }
                    ui.add_space(14.0);
                    if let Some(open) = schedule {
                        let (rect, response) =
                            ui.allocate_exact_size(Vec2::splat(22.0), egui::Sense::hover());
                        paint_icon(
                            ui.painter(),
                            Icon::Clock,
                            rect.center(),
                            7.0,
                            if open { p.accent } else { p.muted },
                        );
                        let hint = if open {
                            tr(
                                lang,
                                "Scheduled queue can run now",
                                "يمكن تشغيل قائمة التحميل المجدولة الآن",
                            )
                        } else {
                            tr(lang, "Waiting for schedule", "في انتظار الموعد المجدول")
                        };
                        response.on_hover_text(hint);
                        ui.add_space(8.0);
                    }
                    if overall > 0.0 {
                        ui.label(
                            RichText::new(format!(
                                "{}  ·  {:.0}%",
                                speed_text,
                                overall.clamp(0.0, 1.0) * 100.0
                            ))
                            .font(FontId::monospace(12.0))
                            .color(p.accent),
                        );
                    }
                });
            });

            let painter = ui.painter();
            painter.hline(
                bar.x_range(),
                bar.bottom() - 0.5,
                Stroke::new(1.0_f32, p.card_border),
            );
            if overall > 0.0 {
                let w = (bar.width() * overall.clamp(0.0, 1.0)).max(6.0);
                painter.rect_filled(
                    egui::Rect::from_min_size(
                        egui::pos2(bar.left(), bar.bottom() - 2.5),
                        Vec2::new(w, 2.5),
                    ),
                    1.2,
                    p.accent2,
                );
            }
        });
}

enum WinBtn {
    Minimize,
    Maximize,
    Close,
}

fn win_btn(ui: &mut egui::Ui, p: Palette, lang: AppLanguage, kind: WinBtn) -> bool {
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(46.0, 40.0), egui::Sense::click());
    let hovered = resp.hovered();
    let painter = ui.painter();

    if hovered {
        let bg = match kind {
            WinBtn::Close => Color32::from_rgb(196, 43, 28),
            _ => with_alpha(p.muted, 40),
        };
        painter.rect_filled(rect, 0.0, bg);
    }

    let col = if hovered && matches!(kind, WinBtn::Close) {
        Color32::WHITE
    } else if hovered {
        p.text
    } else {
        p.muted
    };
    let c = rect.center();
    let st = Stroke::new(1.3_f32, col);
    match kind {
        WinBtn::Minimize => {
            painter.line_segment([egui::pos2(c.x - 5.0, c.y), egui::pos2(c.x + 5.0, c.y)], st);
        }
        WinBtn::Maximize => {
            painter.rect_stroke(egui::Rect::from_center_size(c, Vec2::splat(9.5)), 2.0, st);
        }
        WinBtn::Close => {
            painter.line_segment(
                [
                    egui::pos2(c.x - 4.5, c.y - 4.5),
                    egui::pos2(c.x + 4.5, c.y + 4.5),
                ],
                st,
            );
            painter.line_segment(
                [
                    egui::pos2(c.x + 4.5, c.y - 4.5),
                    egui::pos2(c.x - 4.5, c.y + 4.5),
                ],
                st,
            );
        }
    }
    let name = match kind {
        WinBtn::Close => tr(lang, "Close", "إغلاق"),
        WinBtn::Maximize if ui.input(|input| input.viewport().maximized.unwrap_or(false)) => {
            tr(lang, "Restore", "استعادة")
        }
        WinBtn::Maximize => tr(lang, "Maximize", "تكبير"),
        WinBtn::Minimize => tr(lang, "Minimize", "تصغير"),
    };
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Button, true, &name));
    resp.on_hover_text(name).clicked()
}
