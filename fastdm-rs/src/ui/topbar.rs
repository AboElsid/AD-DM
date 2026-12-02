use eframe::egui::{self, Color32, FontId, Margin, RichText, Stroke, Vec2};

use crate::models::AppLanguage;
use crate::ui::arabic::tr;
use crate::ui::theme::{paint_icon, paint_logo, with_alpha, Icon, Palette};
use crate::ui::NavTab;

pub(super) struct TopBarActions {
    pub open_folder: bool,
    pub extension_setup: bool,
}

pub(super) fn render_titlebar(
    ctx: &egui::Context,
    p: Palette,
    lang: AppLanguage,
    active: &mut NavTab,
    schedule: Option<bool>,
    busy: bool,
) -> TopBarActions {
    let mut actions = TopBarActions {
        open_folder: false,
        extension_setup: false,
    };
    let rtl = lang == AppLanguage::Arabic;
    egui::TopBottomPanel::top("addm_titlebar")
        .exact_height(53.0)
        .frame(
            egui::Frame::none()
                .fill(p.sidebar)
                .inner_margin(Margin::ZERO),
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
                toggle_maximize(ctx);
            }
            ui.with_layout(super::reading_order(lang), |ui| {
                ui.add_space(14.0);
                let activity = ctx.animate_bool_with_time(
                    egui::Id::new("addm_titlebar_activity"),
                    busy,
                    0.7,
                );
                if *active != NavTab::About && activity > 0.01 {
                    let center = ui.next_widget_position() + Vec2::splat(12.0);
                    for (radius, alpha) in [(30.0_f32, 9.0_f32), (21.0, 13.0), (13.0, 18.0)] {
                        ui.painter().circle_filled(
                            center,
                            radius,
                            with_alpha(p.accent, (alpha * activity) as u8),
                        );
                    }
                    ctx.request_repaint_after(std::time::Duration::from_millis(120));
                }
                paint_logo(ui, p.accent_btn, 24.0);
                ui.label(RichText::new("AD-DM").size(16.0).strong().color(p.text));
                ui.add_space(12.0);
                for (tab, en, ar) in [
                    (NavTab::All, "Downloads", "التحميلات"),
                    (NavTab::History, "History", "السجل"),
                    (NavTab::Settings, "Settings", "الإعدادات"),
                ] {
                    let label = tr(lang, en, ar);
                    if nav_tab(ui, p, &label, *active == tab) {
                        *active = tab;
                    }
                }
                ui.menu_button(tr(lang, "More", "المزيد"), |ui| {
                    if ui
                        .button(tr(lang, "Open downloads folder", "فتح مجلد التحميلات"))
                        .clicked()
                    {
                        actions.open_folder = true;
                        ui.close_menu();
                    }
                    if ui
                        .button(tr(lang, "Browser extension", "إضافة المتصفح"))
                        .clicked()
                    {
                        actions.extension_setup = true;
                        ui.close_menu();
                    }
                    if ui.button(tr(lang, "About & updates", "عن البرنامج والتحديثات")).clicked() {
                        *active = NavTab::About;
                        ui.close_menu();
                    }
                });

                let controls = if rtl {
                    egui::Layout::left_to_right(egui::Align::Center)
                } else {
                    egui::Layout::right_to_left(egui::Align::Center)
                };
                ui.with_layout(controls, |ui| {
                    ui.spacing_mut().item_spacing.x = 0.0;
                    if win_btn(ui, p, lang, WinBtn::Close) {
                        ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                    }
                    if win_btn(ui, p, lang, WinBtn::Maximize) {
                        toggle_maximize(ctx);
                    }
                    if win_btn(ui, p, lang, WinBtn::Minimize) {
                        ctx.send_viewport_cmd(egui::ViewportCommand::Minimized(true));
                    }
                    if let Some(open) = schedule {
                        let (rect, response) =
                            ui.allocate_exact_size(Vec2::splat(26.0), egui::Sense::hover());
                        paint_icon(
                            ui.painter(),
                            Icon::Clock,
                            rect.center(),
                            7.0,
                            if open { p.accent } else { p.muted },
                        );
                        response.on_hover_text(if open {
                            tr(
                                lang,
                                "Scheduled queue can run now",
                                "قائمة التحميل المجدولة متاحة الآن",
                            )
                        } else {
                            tr(lang, "Waiting for schedule", "في انتظار الموعد المجدول")
                        });
                    }
                });
            });
            if *active != NavTab::About {
                let activity = ctx.animate_bool_with_time(
                    egui::Id::new("addm_titlebar_activity"),
                    busy,
                    0.7,
                );
                let y = bar.bottom() - 1.5;
                let segments = 44;
                for index in 0..segments {
                    let a = index as f32 / segments as f32;
                    let b = (index + 1) as f32 / segments as f32;
                    let bell = (std::f32::consts::PI * (a + b) * 0.5).sin();
                    let alpha = (bell * (20.0 + 84.0 * activity)) as u8;
                    ui.painter().line_segment(
                        [
                            egui::pos2(bar.left() + bar.width() * a, y),
                            egui::pos2(bar.left() + bar.width() * b, y),
                        ],
                        Stroke::new(1.4_f32, with_alpha(p.accent, alpha)),
                    );
                }
            }
            ui.painter().hline(
                bar.x_range(),
                bar.bottom() - 0.5,
                Stroke::new(1.0_f32, p.card_border),
            );
        });
    actions
}

fn nav_tab(ui: &mut egui::Ui, p: Palette, label: &str, active: bool) -> bool {
    let font = FontId::proportional(14.0);
    let width = ui
        .painter()
        .layout_no_wrap(label.to_owned(), font.clone(), p.text)
        .size()
        .x
        + 24.0;
    let (rect, response) = ui.allocate_exact_size(Vec2::new(width, 49.0), egui::Sense::click());
    response.widget_info(|| {
        egui::WidgetInfo::selected(egui::WidgetType::SelectableLabel, true, active, label)
    });
    if response.hovered() || response.has_focus() {
        ui.painter()
            .rect_filled(rect.shrink2(Vec2::new(0.0, 5.0)), 6.0, p.card_hover);
    }
    ui.painter().text(
        rect.center(),
        egui::Align2::CENTER_CENTER,
        label,
        font,
        if active { p.text } else { p.muted },
    );
    if active {
        ui.painter().rect_filled(
            egui::Rect::from_center_size(
                egui::pos2(rect.center().x, rect.bottom()),
                Vec2::new(width - 10.0, 3.0),
            ),
            1.5,
            p.accent2,
        );
    }
    response
        .on_hover_cursor(egui::CursorIcon::PointingHand)
        .clicked()
}

fn toggle_maximize(ctx: &egui::Context) {
    let maximized = ctx.input(|input| input.viewport().maximized.unwrap_or(false));
    ctx.send_viewport_cmd(egui::ViewportCommand::Maximized(!maximized));
}

pub(super) enum WinBtn {
    Minimize,
    Maximize,
    Close,
}

pub(super) fn win_btn(ui: &mut egui::Ui, p: Palette, lang: AppLanguage, kind: WinBtn) -> bool {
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
