use eframe::egui::{self, Color32, FontId, Frame, Margin, Rounding, Stroke, TextStyle};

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
    pub accent_btn: Color32,
    pub success: Color32,
    pub danger: Color32,
    pub nav_active: Color32,
}

pub fn palette(theme: AppTheme) -> Palette {
    match theme {
        AppTheme::OledBlack => Palette {
            bg: Color32::from_rgb(8, 8, 10),
            sidebar: Color32::from_rgb(3, 3, 5),
            card: Color32::from_rgb(18, 18, 22),
            card_hover: Color32::from_rgb(26, 26, 32),
            card_border: Color32::from_rgb(36, 36, 44),
            input_bg: Color32::from_rgb(4, 4, 6),
            text: Color32::WHITE,
            muted: Color32::from_rgb(140, 140, 152),
            accent: Color32::from_rgb(56, 189, 248),
            accent_btn: Color32::from_rgb(2, 132, 199),
            success: Color32::from_rgb(74, 222, 128),
            danger: Color32::from_rgb(248, 113, 113),
            nav_active: Color32::from_rgb(26, 26, 32),
        },
        AppTheme::OledRed => Palette {
            bg: Color32::from_rgb(8, 6, 7),
            sidebar: Color32::from_rgb(4, 2, 3),
            card: Color32::from_rgb(20, 14, 16),
            card_hover: Color32::from_rgb(30, 20, 23),
            card_border: Color32::from_rgb(48, 28, 34),
            input_bg: Color32::from_rgb(5, 3, 4),
            text: Color32::WHITE,
            muted: Color32::from_rgb(156, 136, 142),
            accent: Color32::from_rgb(255, 59, 92),
            accent_btn: Color32::from_rgb(220, 38, 68),
            success: Color32::from_rgb(74, 222, 128),
            danger: Color32::from_rgb(255, 92, 112),
            nav_active: Color32::from_rgb(34, 18, 22),
        },
        AppTheme::LightFluent => Palette {
            bg: Color32::from_rgb(243, 243, 243),
            sidebar: Color32::from_rgb(234, 234, 236),
            card: Color32::from_rgb(253, 253, 253),
            card_hover: Color32::from_rgb(246, 246, 248),
            card_border: Color32::from_rgb(222, 222, 226),
            input_bg: Color32::WHITE,
            text: Color32::from_rgb(24, 24, 24),
            muted: Color32::from_rgb(104, 104, 110),
            accent: Color32::from_rgb(0, 103, 192),
            accent_btn: Color32::from_rgb(0, 103, 192),
            success: Color32::from_rgb(15, 123, 15),
            danger: Color32::from_rgb(196, 43, 28),
            nav_active: Color32::from_rgb(222, 222, 226),
        },
    }
}

pub fn apply_theme(ctx: &egui::Context, theme: AppTheme) {
    let p = palette(theme);
    let light = theme == AppTheme::LightFluent;

    let mut visuals = if light {
        egui::Visuals::light()
    } else {
        egui::Visuals::dark()
    };
    visuals.window_fill = p.bg;
    visuals.panel_fill = p.bg;
    visuals.faint_bg_color = p.card;
    visuals.extreme_bg_color = p.input_bg;
    visuals.window_rounding = Rounding::same(10.0);
    visuals.window_stroke = Stroke::new(1.0_f32, p.card_border);
    visuals.hyperlink_color = p.accent;

    let r = Rounding::same(7.0);

    visuals.widgets.noninteractive.bg_fill = p.card;
    visuals.widgets.noninteractive.weak_bg_fill = p.card;
    visuals.widgets.noninteractive.bg_stroke = Stroke::new(1.0_f32, p.card_border);
    visuals.widgets.noninteractive.fg_stroke = Stroke::new(1.0_f32, p.text);
    visuals.widgets.noninteractive.rounding = r;

    visuals.slider_trailing_fill = true;

    let inactive_fill = if light { p.card } else { Color32::from_rgb(44, 44, 52) };
    let inactive_stroke = if light { p.card_border } else { with_alpha(p.muted, 145) };

    visuals.widgets.inactive.bg_fill = inactive_fill;
    visuals.widgets.inactive.weak_bg_fill = p.card;
    visuals.widgets.inactive.bg_stroke = Stroke::new(1.0_f32, inactive_stroke);
    visuals.widgets.inactive.fg_stroke = Stroke::new(1.0_f32, p.text);
    visuals.widgets.inactive.rounding = r;

    visuals.widgets.hovered.bg_fill = p.card_hover;
    visuals.widgets.hovered.weak_bg_fill = p.card_hover;
    visuals.widgets.hovered.bg_stroke = Stroke::new(1.0_f32, with_alpha(p.accent, 130));
    visuals.widgets.hovered.fg_stroke = Stroke::new(1.0_f32, p.text);
    visuals.widgets.hovered.rounding = r;

    visuals.widgets.active.bg_fill = p.accent_btn;
    visuals.widgets.active.weak_bg_fill = p.accent_btn;
    visuals.widgets.active.bg_stroke = Stroke::new(1.0_f32, p.accent);
    visuals.widgets.active.fg_stroke = Stroke::new(1.0_f32, Color32::WHITE);
    visuals.widgets.active.rounding = r;

    visuals.widgets.open.bg_fill = p.card_hover;
    visuals.widgets.open.weak_bg_fill = p.card_hover;
    visuals.widgets.open.bg_stroke = Stroke::new(1.0_f32, p.card_border);
    visuals.widgets.open.rounding = r;

    visuals.selection.bg_fill = p.accent_btn;
    visuals.selection.stroke = Stroke::new(1.0_f32, Color32::WHITE);

    let mut style = (*ctx.style()).clone();
    style.visuals = visuals;
    style.spacing.item_spacing = egui::vec2(8.0, 8.0);
    style.spacing.button_padding = egui::vec2(12.0, 6.0);
    style.spacing.interact_size = egui::vec2(40.0, 30.0);
    style.spacing.slider_width = 220.0;
    style.text_styles.insert(TextStyle::Body, FontId::proportional(13.5));
    style.text_styles.insert(TextStyle::Button, FontId::proportional(13.0));
    style.text_styles.insert(TextStyle::Small, FontId::proportional(11.5));
    style.text_styles.insert(TextStyle::Heading, FontId::proportional(22.0));
    ctx.set_style(style);
}

pub fn with_alpha(c: Color32, a: u8) -> Color32 {
    Color32::from_rgba_unmultiplied(c.r(), c.g(), c.b(), a)
}

pub fn card_frame(p: Palette) -> Frame {
    Frame::none()
        .fill(p.card)
        .stroke(Stroke::new(1.0_f32, p.card_border))
        .rounding(10.0)
        .inner_margin(Margin::same(16.0))
}

pub fn status_dot(ui: &mut egui::Ui, color: Color32) {
    let (rect, _) = ui.allocate_exact_size(egui::vec2(14.0, 14.0), egui::Sense::hover());
    ui.painter().circle_filled(rect.center(), 6.5, with_alpha(color, 48));
    ui.painter().circle_filled(rect.center(), 3.5, color);
}

pub fn paint_logo(ui: &mut egui::Ui, fill: Color32, size: f32) {
    let (rect, _) = ui.allocate_exact_size(egui::vec2(size, size), egui::Sense::hover());
    let painter = ui.painter();
    let r = size * 0.26;
    let dark_bg = Color32::from_rgb(
        (fill.r() as f32 * 0.28) as u8,
        (fill.g() as f32 * 0.28) as u8,
        (fill.b() as f32 * 0.28) as u8,
    );
    painter.rect_filled(rect, r, dark_bg);
    painter.rect_stroke(rect, r, Stroke::new(1.0_f32, with_alpha(fill, 175)));

    let c = rect.center();
    let s = size / 32.0;
    let pt = |dx: f32, dy: f32| egui::pos2(c.x + dx * s, c.y + dy * s);

    let accent_st = Stroke::new((2.0_f32 * s).max(1.3_f32), fill);
    painter.line_segment([pt(-5.5, -5.5), pt(0.0, 0.0)], accent_st);
    painter.line_segment([pt(5.5, -5.5), pt(0.0, 0.0)], accent_st);

    let white_st = Stroke::new((2.3_f32 * s).max(1.5_f32), Color32::WHITE);
    painter.line_segment([pt(-6.5, 0.5), pt(0.0, 6.8)], white_st);
    painter.line_segment([pt(6.5, 0.5), pt(0.0, 6.8)], white_st);

    painter.line_segment([pt(-6.0, 10.2), pt(6.0, 10.2)], white_st);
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
    Pause,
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
    }
}

#[allow(dead_code)]
pub fn icon_button(ui: &mut egui::Ui, p: Palette, icon: Icon, tip: &str, hover_color: Color32) -> bool {
    let (rect, resp) = ui.allocate_exact_size(egui::vec2(30.0, 30.0), egui::Sense::click());
    let hovered = resp.hovered();
    if hovered {
        ui.painter().rect_filled(rect, 8.0, with_alpha(hover_color, 30));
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
        let start = -std::f32::consts::FRAC_PI_2;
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
