use eframe::egui::{self, Color32, FontId, Margin, RichText, Stroke, Vec2};

use crate::models::AppLanguage;
use crate::ui::arabic::tr;
use crate::ui::theme::{paint_icon, paint_logo, with_alpha, Icon, Palette};
use crate::ui::NavTab;

#[allow(clippy::too_many_arguments)]
pub fn render_topbar(
    ctx: &egui::Context,
    p: Palette,
    lang: AppLanguage,
    active_tab: &mut NavTab,
    total_cnt: usize,
    active_cnt: usize,
    done_cnt: usize,
    overall: f32,
    on_open_dir: &mut bool,
) {
    egui::TopBottomPanel::top("fastdm_topbar")
        .exact_height(50.0)
        .frame(egui::Frame::none().fill(p.sidebar).inner_margin(Margin::same(0.0)))
        .show(ctx, |ui| {
            let bar = ui.max_rect();

            let drag_resp = ui.interact(bar, egui::Id::new("topbar_drag"), egui::Sense::click_and_drag());
            if drag_resp.drag_started_by(egui::PointerButton::Primary) {
                ctx.send_viewport_cmd(egui::ViewportCommand::StartDrag);
            }
            if drag_resp.double_clicked() {
                let is_max = ctx.input(|i| i.viewport().maximized.unwrap_or(false));
                ctx.send_viewport_cmd(egui::ViewportCommand::Maximized(!is_max));
            }

            ui.horizontal_centered(|ui| {
                ui.add_space(16.0);
                paint_logo(ui, p.accent_btn, 20.0);
                ui.add_space(4.0);
                ui.label(RichText::new("AD-DM").size(13.5).strong().color(with_alpha(p.text, 210)));
                ui.add_space(14.0);
                let sep_x = ui.cursor().left();
                ui.painter().line_segment(
                    [egui::pos2(sep_x, bar.center().y - 9.0), egui::pos2(sep_x, bar.center().y + 9.0)],
                    Stroke::new(1.0_f32, p.card_border),
                );
                ui.add_space(14.0);

                if tab(ui, p, &tr(lang, "All", "الكل"), total_cnt, *active_tab == NavTab::All, false) {
                    *active_tab = NavTab::All;
                }
                if tab(ui, p, &tr(lang, "Active", "النشط"), active_cnt, *active_tab == NavTab::Active, active_cnt > 0) {
                    *active_tab = NavTab::Active;
                }
                if tab(ui, p, &tr(lang, "Completed", "المكتمل"), done_cnt, *active_tab == NavTab::Completed, false) {
                    *active_tab = NavTab::Completed;
                }

                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.add_space(10.0);
                    ui.spacing_mut().item_spacing.x = 2.0;

                    if win_btn(ui, p, WinBtn::Close) {
                        ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                    }
                    if win_btn(ui, p, WinBtn::Maximize) {
                        let is_max = ctx.input(|i| i.viewport().maximized.unwrap_or(false));
                        ctx.send_viewport_cmd(egui::ViewportCommand::Maximized(!is_max));
                    }
                    if win_btn(ui, p, WinBtn::Minimize) {
                        ctx.send_viewport_cmd(egui::ViewportCommand::Minimized(true));
                    }

                    ui.add_space(10.0);
                    if top_icon(ui, p, Icon::Info, &tr(lang, "About", "عن البرنامج"), *active_tab == NavTab::About) {
                        *active_tab = NavTab::About;
                    }
                    if top_icon(ui, p, Icon::Sliders, &tr(lang, "Settings", "الإعدادات"), *active_tab == NavTab::Settings) {
                        *active_tab = NavTab::Settings;
                    }
                    if top_icon(ui, p, Icon::Folder, &tr(lang, "Open downloads folder", "فتح مجلد التحميلات"), false) {
                        *on_open_dir = true;
                    }
                });
            });

            let painter = ui.painter();
            painter.hline(bar.x_range(), bar.bottom() - 0.5, Stroke::new(1.0_f32, p.card_border));
            if overall > 0.0 {
                let w = bar.width() * overall.clamp(0.0, 1.0);
                painter.rect_filled(
                    egui::Rect::from_min_size(egui::pos2(bar.left(), bar.bottom() - 2.0), Vec2::new(w, 2.0)),
                    0.0,
                    p.accent,
                );
            }
        });
}

fn tab(ui: &mut egui::Ui, p: Palette, label: &str, count: usize, selected: bool, hot: bool) -> bool {
    let font = FontId::proportional(13.5);
    let small = FontId::proportional(11.5);
    let lw = ui.painter().layout_no_wrap(label.to_string(), font.clone(), p.text).size().x;
    let cg = ui.painter().layout_no_wrap(count.to_string(), small.clone(), p.text);
    let cw = (cg.size().x + 12.0).max(22.0);
    let w = 16.0 + lw + 8.0 + cw + 12.0;

    let (rect, resp) = ui.allocate_exact_size(Vec2::new(w, 36.0), egui::Sense::click());
    let hovered = resp.hovered();
    let painter = ui.painter();

    if selected {
        painter.rect_filled(rect, 10.0, p.nav_active);
    } else if hovered {
        painter.rect_filled(rect, 10.0, with_alpha(p.nav_active, 140));
    }

    let text_color = if selected || hovered { p.text } else { p.muted };
    painter.text(
        egui::pos2(rect.left() + 16.0, rect.center().y),
        egui::Align2::LEFT_CENTER,
        label,
        font,
        text_color,
    );

    let (pill_fill, pill_text) = if hot {
        (p.accent, Color32::from_rgb(24, 20, 10))
    } else if selected {
        (with_alpha(p.accent, 40), p.accent)
    } else {
        (with_alpha(p.muted, 34), p.muted)
    };
    let pill = egui::Rect::from_center_size(
        egui::pos2(rect.left() + 16.0 + lw + 8.0 + cw / 2.0, rect.center().y),
        Vec2::new(cw, 20.0),
    );
    painter.rect_filled(pill, 10.0, pill_fill);
    painter.text(pill.center(), egui::Align2::CENTER_CENTER, count.to_string(), small, pill_text);

    if hovered {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    resp.clicked()
}

fn top_icon(ui: &mut egui::Ui, p: Palette, icon: Icon, tip: &str, selected: bool) -> bool {
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(36.0, 36.0), egui::Sense::click());
    let hovered = resp.hovered();
    let painter = ui.painter();
    if selected {
        painter.rect_filled(rect, 10.0, p.nav_active);
    } else if hovered {
        painter.rect_filled(rect, 10.0, with_alpha(p.nav_active, 140));
    }
    let col = if selected { p.accent } else if hovered { p.text } else { p.muted };
    paint_icon(painter, icon, rect.center(), 8.0, col);
    if hovered {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    let clicked = resp.clicked();
    resp.on_hover_text(tip);
    clicked
}

enum WinBtn {
    Minimize,
    Maximize,
    Close,
}

fn win_btn(ui: &mut egui::Ui, p: Palette, kind: WinBtn) -> bool {
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(38.0, 32.0), egui::Sense::click());
    let hovered = resp.hovered();
    let painter = ui.painter();

    if hovered {
        let bg = match kind {
            WinBtn::Close => Color32::from_rgb(196, 43, 28),
            _ => with_alpha(p.nav_active, 200),
        };
        painter.rect_filled(rect, 7.0, bg);
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }

    let col = if hovered && matches!(kind, WinBtn::Close) {
        Color32::WHITE
    } else if hovered {
        p.text
    } else {
        p.muted
    };
    let c = rect.center();
    let st = Stroke::new(1.4_f32, col);

    match kind {
        WinBtn::Minimize => {
            painter.line_segment([egui::pos2(c.x - 5.0, c.y), egui::pos2(c.x + 5.0, c.y)], st);
        }
        WinBtn::Maximize => {
            painter.rect_stroke(egui::Rect::from_center_size(c, Vec2::splat(9.5)), 1.5, st);
        }
        WinBtn::Close => {
            painter.line_segment([egui::pos2(c.x - 4.5, c.y - 4.5), egui::pos2(c.x + 4.5, c.y + 4.5)], st);
            painter.line_segment([egui::pos2(c.x + 4.5, c.y - 4.5), egui::pos2(c.x - 4.5, c.y + 4.5)], st);
        }
    }

    resp.clicked()
}
