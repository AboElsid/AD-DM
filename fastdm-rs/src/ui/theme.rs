use std::f32::consts::FRAC_PI_2;

use eframe::egui::{
    self, Color32, FontId, Frame, Margin, Response, Rounding, Sense, Stroke, TextStyle, Vec2,
};

use crate::models::AppTheme;

#[derive(Clone, Copy)]
pub struct Palette {
    pub bg: Color32,
    pub sidebar: Color32,
    pub card: Color32,
    pub card_hover: Color32,
    pub card_border: Color32,
    pub input_bg: Color32,
    pub text: Color32,
    pub muted: Color32,
    pub accent: Color32,
    /// Secondary accent retained for existing surfaces.
    pub accent2: Color32,
    pub accent_btn: Color32,
    pub success: Color32,
    pub danger: Color32,
    pub warning: Color32,
    pub nav_active: Color32,
}

pub fn palette(theme: AppTheme) -> Palette {
    match theme {
        // Fluent dark
        AppTheme::OledBlack => Palette {
            bg: Color32::from_rgb(28, 28, 30),
            sidebar: Color32::from_rgb(32, 32, 34),
            card: Color32::from_rgb(40, 40, 43),
            card_hover: Color32::from_rgb(50, 50, 54),
            card_border: Color32::from_rgb(46, 46, 50),
            input_bg: Color32::from_rgb(36, 36, 39),
            text: Color32::from_rgb(244, 244, 245),
            muted: Color32::from_rgb(158, 158, 166),
            accent: Color32::from_rgb(38, 132, 235),
            accent2: Color32::from_rgb(38, 132, 235),
            accent_btn: Color32::from_rgb(0, 110, 205),
            success: Color32::from_rgb(76, 194, 120),
            danger: Color32::from_rgb(240, 100, 100),
            warning: Color32::from_rgb(240, 176, 72),
            nav_active: Color32::from_rgb(56, 56, 61),
        },
        // True black
        AppTheme::OledRed => Palette {
            bg: Color32::from_rgb(16, 17, 19),
            sidebar: Color32::from_rgb(22, 23, 26),
            card: Color32::from_rgb(24, 25, 28),
            card_hover: Color32::from_rgb(34, 35, 39),
            card_border: Color32::from_rgb(36, 37, 41),
            input_bg: Color32::from_rgb(31, 32, 35),
            text: Color32::from_rgb(244, 244, 244),
            muted: Color32::from_rgb(173, 174, 180),
            accent: Color32::from_rgb(243, 109, 109),
            accent2: Color32::from_rgb(235, 92, 92),
            accent_btn: Color32::from_rgb(176, 42, 49),
            success: Color32::from_rgb(76, 194, 120),
            danger: Color32::from_rgb(255, 110, 110),
            warning: Color32::from_rgb(245, 178, 66),
            nav_active: Color32::from_rgb(40, 40, 40),
        },
        // Fluent light
        AppTheme::LightFluent => Palette {
            bg: Color32::from_rgb(243, 243, 243),
            sidebar: Color32::from_rgb(235, 235, 237),
            card: Color32::from_rgb(255, 255, 255),
            card_hover: Color32::from_rgb(247, 247, 248),
            card_border: Color32::from_rgb(233, 233, 236),
            input_bg: Color32::from_rgb(234, 234, 238),
            text: Color32::from_rgb(26, 26, 28),
            muted: Color32::from_rgb(100, 100, 108),
            accent: Color32::from_rgb(0, 103, 192),
            accent2: Color32::from_rgb(0, 103, 192),
            accent_btn: Color32::from_rgb(0, 103, 192),
            success: Color32::from_rgb(15, 123, 15),
            danger: Color32::from_rgb(196, 43, 28),
            warning: Color32::from_rgb(168, 98, 0),
            nav_active: Color32::from_rgb(222, 222, 226),
        },
    }
}

pub fn apply_theme(ctx: &egui::Context, theme: AppTheme) {
    let p = palette(theme);
    let light = theme == AppTheme::LightFluent;

    let mut visuals = if light { egui::Visuals::light() } else { egui::Visuals::dark() };
    visuals.window_fill = p.card;
    visuals.panel_fill = p.bg;
    visuals.faint_bg_color = p.card;
    visuals.extreme_bg_color = p.input_bg;
    visuals.window_rounding = Rounding::same(10.0);
    visuals.window_stroke = Stroke::NONE;
    visuals.window_shadow = egui::epaint::Shadow {
        offset: egui::vec2(0.0, 5.0),
        blur: 16.0,
        spread: 0.0,
        color: Color32::from_black_alpha(if light { 22 } else { 65 }),
    };
    visuals.popup_shadow = visuals.window_shadow;
    visuals.hyperlink_color = p.accent;
    visuals.slider_trailing_fill = true;

    let r = Rounding::same(8.0);
    let inactive_fill = mix(p.card, p.text, if light { 0.07 } else { 0.10 });

    visuals.widgets.noninteractive.bg_fill = p.card;
    visuals.widgets.noninteractive.weak_bg_fill = p.card;
    visuals.widgets.noninteractive.bg_stroke = Stroke::NONE;
    visuals.widgets.noninteractive.fg_stroke = Stroke::new(1.0_f32, p.text);
    visuals.widgets.noninteractive.rounding = r;

    visuals.widgets.inactive.bg_fill = inactive_fill;
    visuals.widgets.inactive.weak_bg_fill = p.card_hover;
    visuals.widgets.inactive.bg_stroke = Stroke::NONE;
    visuals.widgets.inactive.fg_stroke = Stroke::new(1.0_f32, p.text);
    visuals.widgets.inactive.rounding = r;

    visuals.widgets.hovered.bg_fill = mix(inactive_fill, p.text, 0.07);
    visuals.widgets.hovered.weak_bg_fill = mix(p.card, p.text, 0.10);
    visuals.widgets.hovered.bg_stroke = Stroke::NONE;
    visuals.widgets.hovered.expansion = 0.0;
    visuals.widgets.hovered.fg_stroke = Stroke::new(1.0_f32, p.text);
    visuals.widgets.hovered.rounding = r;

    visuals.widgets.active.bg_fill = mix(inactive_fill, p.text, 0.15);
    visuals.widgets.active.weak_bg_fill = mix(p.card, p.text, 0.15);
    visuals.widgets.active.bg_stroke = Stroke::NONE;
    visuals.widgets.active.expansion = 0.0;
    visuals.widgets.active.fg_stroke = Stroke::new(1.0_f32, p.text);
    visuals.widgets.active.rounding = r;

    visuals.widgets.open.bg_fill = p.card_hover;
    visuals.widgets.open.weak_bg_fill = p.card_hover;
    visuals.widgets.open.bg_stroke = Stroke::NONE;
    visuals.widgets.open.rounding = r;

    visuals.selection.bg_fill = mix(p.card_hover, p.accent, 0.12);
    visuals.selection.stroke = Stroke::new(0.0_f32, p.text);

    let mut style = (*ctx.style()).clone();
    style.visuals = visuals;
    style.spacing.item_spacing = egui::vec2(10.0, 10.0);
    style.spacing.button_padding = egui::vec2(14.0, 7.0);
    style.spacing.interact_size = egui::vec2(40.0, 32.0);
    style.spacing.slider_width = 220.0;
    style.text_styles.insert(TextStyle::Body, FontId::proportional(14.0));
    style.text_styles.insert(TextStyle::Button, FontId::proportional(13.5));
    style.text_styles.insert(TextStyle::Small, FontId::proportional(12.0));
    style.text_styles.insert(TextStyle::Heading, FontId::proportional(24.0));
    ctx.set_style(style);
}

pub fn with_alpha(c: Color32, a: u8) -> Color32 {
    Color32::from_rgba_unmultiplied(c.r(), c.g(), c.b(), a)
}

/// Linear blend between two colors (works with premultiplied alpha).
pub fn mix(a: Color32, b: Color32, t: f32) -> Color32 {
    let t = t.clamp(0.0, 1.0);
    let l = |x: u8, y: u8| (x as f32 + (y as f32 - x as f32) * t).round() as u8;
    Color32::from_rgba_premultiplied(l(a.r(), b.r()), l(a.g(), b.g()), l(a.b(), b.b()), l(a.a(), b.a()))
}

pub fn card_frame(p: Palette) -> Frame {
    Frame::none()
        .fill(p.card)
        .rounding(10.0)
        .inner_margin(Margin::same(16.0))
}

/// Widen a fixed-size button when its (possibly Arabic) label is wider than the box.
fn fit_label(ui: &egui::Ui, text: &str, font_size: f32, size: Vec2) -> Vec2 {
    let width = ui
        .painter()
        .layout_no_wrap(text.to_owned(), FontId::proportional(font_size), Color32::WHITE)
        .size()
        .x;
    Vec2::new(size.x.max(width + 28.0), size.y)
}

/// Primary action with a solid accent fill.
pub fn gradient_button(ui: &mut egui::Ui, p: Palette, text: &str, size: Vec2) -> Response {
    let size = fit_label(ui, text, 13.5, size);
    let (rect, response) = ui.allocate_exact_size(size, Sense::click());
    response.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Button, true, text));
    let hover = ui.ctx().animate_bool_with_time(response.id, response.hovered() || response.has_focus(), 0.12);
    let painter = ui.painter().with_clip_rect(rect);
    painter.rect_filled(rect, 8.0, mix(p.accent_btn, Color32::BLACK, 0.20 * hover));
    painter.text(rect.center(), egui::Align2::CENTER_CENTER, text, FontId::proportional(13.5), Color32::WHITE);
    response.on_hover_cursor(egui::CursorIcon::PointingHand)
}

/// Secondary action with a neutral fill.
pub fn ghost_button(ui: &mut egui::Ui, p: Palette, text: &str, size: Vec2, enabled: bool) -> Response {
    let size = fit_label(ui, text, 13.0, size);
    let sense = if enabled { Sense::click() } else { Sense::hover() };
    let (rect, resp) = ui.allocate_exact_size(size, sense);
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Button, enabled, text));
    let hovered = resp.hovered() && enabled;
    let active = hovered || resp.has_focus();
    let t = ui.ctx().animate_bool_with_time(resp.id, active, 0.12);
    let fill = if enabled { mix(p.card, p.text, 0.07 + 0.08 * t) } else { p.card };
    ui.painter().rect_filled(rect, 8.0, fill);
    let col = if enabled { p.text } else { with_alpha(p.muted, 120) };
    ui.painter().text(rect.center(), egui::Align2::CENTER_CENTER, text, FontId::proportional(13.0), col);
    if hovered {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    resp
}

// ───────────────────────── small widgets ─────────────────────────

pub fn status_dot(ui: &mut egui::Ui, color: Color32) {
    let (rect, _) = ui.allocate_exact_size(egui::vec2(14.0, 14.0), Sense::hover());
    ui.painter().circle_filled(rect.center(), 3.5, color);
}

pub fn paint_logo(ui: &mut egui::Ui, fill: Color32, size: f32) {
    let (rect, _) = ui.allocate_exact_size(egui::vec2(size, size), Sense::hover());
    let painter = ui.painter();
    let r = size * 0.22;
    painter.rect_filled(rect, r, fill);

    let c = rect.center();
    let s = size / 32.0;
    let pt = |dx: f32, dy: f32| egui::pos2(c.x + dx * s, c.y + dy * s);
    let w = Stroke::new((2.6_f32 * s).max(1.5_f32), Color32::WHITE);
    painter.line_segment([pt(0.0, -8.0), pt(0.0, 4.5)], w);
    painter.line_segment([pt(-6.0, -1.5), pt(0.0, 5.0)], w);
    painter.line_segment([pt(6.0, -1.5), pt(0.0, 5.0)], w);
    painter.line_segment([pt(-7.0, 10.0), pt(7.0, 10.0)], w);
}

#[allow(dead_code)]
#[derive(Clone, Copy, PartialEq)]
pub enum Icon {
    Grid,
    Bolt,
    Check,
    Sliders,
    Info,
    Folder,
    Search,
    Globe,
    Copy,
    Close,
    Trash,
    Video,
    Audio,
    File,
    Download,
    Document,
    Archive,
    Program,
    Image,
    Pause,
    Clock,
    Grip,
    Plus,
}

pub fn paint_icon(painter: &egui::Painter, icon: Icon, c: egui::Pos2, r: f32, color: Color32) {
    let st = Stroke::new((r * 0.17).max(1.3_f32), color);
    let pt = |x: f32, y: f32| egui::pos2(c.x + x * r, c.y + y * r);
    let sq = |x: f32, y: f32, s: f32| egui::Rect::from_min_size(pt(x, y), egui::vec2(s * r, s * r));
    match icon {
        Icon::Grid => {
            for (x, y) in [(-0.95_f32, -0.95_f32), (0.1, -0.95), (-0.95, 0.1), (0.1, 0.1)] {
                painter.rect_stroke(sq(x, y, 0.85), 2.0, st);
            }
        }
        Icon::Bolt => {
            painter.add(egui::Shape::closed_line(
                vec![pt(0.25, -1.0), pt(-0.6, 0.15), pt(0.0, 0.15), pt(-0.25, 1.0), pt(0.6, -0.2), pt(0.0, -0.2)],
                st,
            ));
        }
        Icon::Check => {
            painter.circle_stroke(c, r, st);
            painter.add(egui::Shape::line(vec![pt(-0.45, 0.0), pt(-0.1, 0.4), pt(0.5, -0.35)], st));
        }
        Icon::Sliders => {
            for (y, k) in [(-0.6_f32, -0.35_f32), (0.0, 0.4), (0.6, -0.1)] {
                painter.line_segment([pt(-1.0, y), pt(k - 0.3, y)], st);
                painter.line_segment([pt(k + 0.3, y), pt(1.0, y)], st);
                painter.circle_stroke(pt(k, y), 0.28 * r, st);
            }
        }
        Icon::Info => {
            painter.circle_stroke(c, r, st);
            painter.line_segment([pt(0.0, -0.05), pt(0.0, 0.5)], st);
            painter.circle_filled(pt(0.0, -0.42), (r * 0.11).max(1.1_f32), color);
        }
        Icon::Clock => {
            painter.circle_stroke(c, r, st);
            painter.line_segment([pt(0.0, -0.55), c], st);
            painter.line_segment([c, pt(0.4, 0.2)], st);
        }
        Icon::Download => {
            painter.line_segment([pt(0.0, -0.95), pt(0.0, 0.25)], st);
            painter.add(egui::Shape::line(
                vec![pt(-0.55, -0.25), pt(0.0, 0.3), pt(0.55, -0.25)],
                st,
            ));
            painter.add(egui::Shape::line(
                vec![pt(-0.85, 0.7), pt(-0.85, 0.95), pt(0.85, 0.95), pt(0.85, 0.7)],
                st,
            ));
        }
        Icon::Grip => {
            for x in [-0.38, 0.38] {
                for y in [-0.70, 0.0, 0.70] {
                    painter.circle_filled(pt(x, y), 1.35, color);
                }
            }
        }
        Icon::Folder => {
            painter.add(egui::Shape::closed_line(
                vec![pt(-1.0, -0.6), pt(-0.35, -0.6), pt(-0.1, -0.3), pt(1.0, -0.3), pt(1.0, 0.7), pt(-1.0, 0.7)],
                st,
            ));
        }
        Icon::Search => {
            painter.circle_stroke(pt(-0.2, -0.2), 0.65 * r, st);
            painter.line_segment([pt(0.28, 0.28), pt(0.95, 0.95)], st);
        }
        Icon::Globe => {
            painter.circle_stroke(c, r, st);
            painter.line_segment([pt(-1.0, 0.0), pt(1.0, 0.0)], st);
            let pts: Vec<egui::Pos2> = (0..=24)
                .map(|i| {
                    let t = std::f32::consts::TAU * i as f32 / 24.0;
                    pt(0.45 * t.cos(), t.sin())
                })
                .collect();
            painter.add(egui::Shape::line(pts, st));
        }
        Icon::Copy => {
            painter.rect_stroke(sq(-0.9, -0.9, 1.15), 2.0, st);
            painter.rect_stroke(sq(-0.25, -0.25, 1.15), 2.0, st);
        }
        Icon::Close => {
            painter.line_segment([pt(-0.7, -0.7), pt(0.7, 0.7)], st);
            painter.line_segment([pt(-0.7, 0.7), pt(0.7, -0.7)], st);
        }
        Icon::Trash => {
            painter.line_segment([pt(-0.85, -0.55), pt(0.85, -0.55)], st);
            painter.add(egui::Shape::line(
                vec![pt(-0.3, -0.55), pt(-0.3, -0.9), pt(0.3, -0.9), pt(0.3, -0.55)],
                st,
            ));
            painter.add(egui::Shape::closed_line(
                vec![pt(-0.6, -0.4), pt(0.6, -0.4), pt(0.5, 0.9), pt(-0.5, 0.9)],
                st,
            ));
        }
        Icon::Video => {
            painter.add(egui::Shape::convex_polygon(
                vec![pt(-0.45, -0.75), pt(0.8, 0.0), pt(-0.45, 0.75)],
                color,
                Stroke::NONE,
            ));
        }
        Icon::Audio => {
            let bar = Stroke::new((r * 0.24).max(2.0_f32), color);
            for (x, h) in [(-0.75_f32, 0.35_f32), (-0.25, 0.8), (0.25, 0.55), (0.75, 0.9)] {
                painter.line_segment([pt(x, -h), pt(x, h)], bar);
            }
        }
        Icon::Document => {
            painter.add(egui::Shape::closed_line(
                vec![pt(-0.65, -0.95), pt(0.23, -0.95), pt(0.68, -0.45),
                    pt(0.68, 0.95), pt(-0.65, 0.95)],
                st,
            ));
            for y in [0.05, 0.48] {
                painter.line_segment([pt(-0.33, y), pt(0.37, y)], st);
            }
        }
        Icon::Archive => {
            painter.rect_stroke(egui::Rect::from_min_max(pt(-0.77, -0.66), pt(0.77, 0.82)), 2.0, st);
            painter.line_segment([pt(-0.94, -0.32), pt(0.94, -0.32)], st);
            painter.line_segment([pt(-0.2, 0.03), pt(0.2, 0.03)], st);
        }
        Icon::Program => {
            painter.rect_stroke(egui::Rect::from_min_max(pt(-0.90, -0.78), pt(0.90, 0.78)), 2.0, st);
            painter.line_segment([pt(-0.90, -0.28), pt(0.90, -0.28)], st);
            painter.add(egui::Shape::line(
                vec![pt(-0.42, -0.01), pt(-0.15, 0.24), pt(-0.42, 0.49)],
                st,
            ));
            painter.line_segment([pt(0.13, 0.49), pt(0.48, 0.49)], st);
        }
        Icon::Image => {
            painter.rect_stroke(egui::Rect::from_min_max(pt(-0.93, -0.76), pt(0.93, 0.76)), 2.0, st);
            painter.circle_filled(pt(0.42, -0.32), r * 0.15, color);
            painter.add(egui::Shape::line(
                vec![pt(-0.83, 0.54), pt(-0.31, -0.05), pt(0.15, 0.42), pt(0.42, 0.15), pt(0.83, 0.54)],
                st,
            ));
        }
        Icon::File => {
            painter.line_segment([pt(0.0, -0.9), pt(0.0, 0.3)], st);
            painter.line_segment([pt(-0.55, -0.25), pt(0.0, 0.35)], st);
            painter.line_segment([pt(0.55, -0.25), pt(0.0, 0.35)], st);
            painter.line_segment([pt(-0.9, 0.85), pt(0.9, 0.85)], st);
        }
        Icon::Pause => {
            let bar = Stroke::new((r * 0.32).max(2.2_f32), color);
            painter.line_segment([pt(-0.38, -0.7), pt(-0.38, 0.7)], bar);
            painter.line_segment([pt(0.38, -0.7), pt(0.38, 0.7)], bar);
        }
        Icon::Plus => {
            painter.line_segment([pt(-0.8, 0.0), pt(0.8, 0.0)], st);
            painter.line_segment([pt(0.0, -0.8), pt(0.0, 0.8)], st);
        }
    }
}

#[allow(dead_code)]
pub fn icon_button(ui: &mut egui::Ui, p: Palette, icon: Icon, tip: &str, hover_color: Color32) -> bool {
    let (rect, resp) = ui.allocate_exact_size(egui::vec2(32.0, 32.0), Sense::click());
    let hovered = resp.hovered();
    if hovered {
        ui.painter().rect_filled(rect, 10.0, with_alpha(hover_color, 30));
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    let col = if hovered { hover_color } else { p.muted };
    paint_icon(ui.painter(), icon, rect.center(), 7.5, col);
    let clicked = resp.clicked();
    resp.on_hover_text(tip);
    clicked
}

#[allow(dead_code)]
pub fn paint_ring(
    painter: &egui::Painter,
    center: egui::Pos2,
    radius: f32,
    thickness: f32,
    progress: f32,
    track: Color32,
    color: Color32,
) {
    painter.circle_stroke(center, radius, Stroke::new(thickness, track));
    let prog = progress.clamp(0.0, 1.0);
    if prog > 0.0 {
        let steps = ((64.0 * prog).ceil() as usize).max(2);
        let start = -FRAC_PI_2;
        let sweep = std::f32::consts::TAU * prog;
        let pts: Vec<egui::Pos2> = (0..=steps)
            .map(|i| {
                let a = start + sweep * (i as f32 / steps as f32);
                egui::pos2(center.x + radius * a.cos(), center.y + radius * a.sin())
            })
            .collect();
        painter.add(egui::Shape::line(pts, Stroke::new(thickness, color)));
    }
}

/// Text color that reads well on the accent gradient.
pub fn on_accent(_p: Palette) -> Color32 {
    Color32::WHITE
}

/// Segmented control: equal-width options in a rounded track, selected one lit.
pub fn segmented<T: PartialEq + Copy>(ui: &mut egui::Ui, p: Palette, value: &mut T, items: &[(T, String)]) {
    Frame::none()
        .fill(p.input_bg)
        .rounding(8.0)
        .inner_margin(Margin::same(3.0))
        .show(ui, |ui| {
            ui.spacing_mut().item_spacing.x = 4.0;
            let n = items.len().max(1) as f32;
            let w = ((ui.available_width() - 4.0 * (n - 1.0)) / n).max(40.0);
            ui.horizontal(|ui| {
                for (v, label) in items {
                    let (rect, resp) = ui.allocate_exact_size(Vec2::new(w, 32.0), Sense::click());
                    let selected = *value == *v;
                    let hovered = resp.hovered();
                    if selected {
                        ui.painter().rect_filled(rect, 6.0, p.accent_btn);
                    } else if hovered {
                        ui.painter().rect_filled(rect, 6.0, with_alpha(p.muted, 26));
                    }
                    let col = if selected { on_accent(p) } else if hovered { p.text } else { p.muted };
                    ui.painter().text(
                        rect.center(),
                        egui::Align2::CENTER_CENTER,
                        label,
                        FontId::proportional(13.0),
                        col,
                    );
                    if hovered {
                        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                    }
                    if resp.clicked() {
                        *value = *v;
                    }
                }
            });
        });
}
