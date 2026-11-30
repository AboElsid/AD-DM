use eframe::egui::{self, FontId, Margin, Stroke, Vec2};

use crate::models::AppLanguage;
use crate::ui::arabic::tr;
use crate::ui::theme::{mix, paint_icon, Icon, Palette};
use crate::ui::NavTab;

pub fn render_rail(
    ctx: &egui::Context,
    p: Palette,
    lang: AppLanguage,
    active_tab: &mut NavTab,
    active_cnt: usize,
    on_open_dir: &mut bool,
) {
    let expanded = ctx.available_rect().width() >= 950.0;
    let width = if expanded { 172.0 } else { 72.0 };
    let rtl = lang == AppLanguage::Arabic;
    let panel = if rtl {
        egui::SidePanel::right("addm_rail")
    } else {
        egui::SidePanel::left("addm_rail")
    };
    panel
        .resizable(false)
        .exact_width(width)
        .frame(
            egui::Frame::none()
                .fill(p.sidebar)
                .inner_margin(Margin::symmetric(8.0, 14.0))
                .stroke(Stroke::new(1.0_f32, p.card_border)),
        )
        .show(ctx, |ui| {
            ui.spacing_mut().item_spacing.y = 5.0;
            for (tab, icon, en, ar) in [
                (NavTab::All, Icon::Grid, "Downloads", "التحميلات"),
                (NavTab::History, Icon::Clock, "History", "السجل"),
                (NavTab::Settings, Icon::Sliders, "Settings", "الإعدادات"),
                (NavTab::About, Icon::Info, "About", "عن البرنامج"),
            ] {
                let mut label = tr(lang, en, ar);
                if tab == NavTab::All && active_cnt > 0 {
                    label = format!("{label}  {active_cnt}");
                }
                if rail_item(ui, p, icon, &label, *active_tab == tab, expanded, rtl) {
                    *active_tab = tab;
                }
            }
            ui.with_layout(egui::Layout::bottom_up(egui::Align::Min), |ui| {
                *on_open_dir = rail_item(
                    ui,
                    p,
                    Icon::Folder,
                    &tr(lang, "Open folder", "فتح المجلد"),
                    false,
                    expanded,
                    rtl,
                );
            });
        });
}

fn rail_item(
    ui: &mut egui::Ui,
    p: Palette,
    icon: Icon,
    label: &str,
    selected: bool,
    expanded: bool,
    rtl: bool,
) -> bool {
    let (rect, response) = ui.allocate_exact_size(
        Vec2::new(ui.available_width(), if expanded { 40.0 } else { 53.0 }),
        egui::Sense::click(),
    );
    response.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Button, true, label));
    let hover = ui
        .ctx()
        .animate_bool_with_time(response.id, response.hovered(), 0.12);
    let painter = ui.painter().with_clip_rect(rect);
    let background = if selected {
        p.nav_active
    } else {
        mix(p.sidebar, p.card_hover, hover)
    };
    painter.rect_filled(rect, 7.0, background);
    if selected {
        let x = if rtl {
            rect.right() - 2.0
        } else {
            rect.left() + 2.0
        };
        painter.rect_filled(
            egui::Rect::from_center_size(egui::pos2(x, rect.center().y), Vec2::new(3.0, 19.0)),
            1.5,
            p.accent,
        );
    }
    if response.has_focus() {
        painter.rect_stroke(rect.shrink(1.0), 6.0, Stroke::new(1.0_f32, p.accent));
    }
    let (icon_at, label_at, align) = if !expanded {
        (
            egui::pos2(rect.center().x, rect.top() + 17.0),
            egui::pos2(rect.center().x, rect.bottom() - 12.0),
            egui::Align2::CENTER_CENTER,
        )
    } else if rtl {
        (
            egui::pos2(rect.right() - 19.0, rect.center().y),
            egui::pos2(rect.right() - 37.0, rect.center().y),
            egui::Align2::RIGHT_CENTER,
        )
    } else {
        (
            egui::pos2(rect.left() + 19.0, rect.center().y),
            egui::pos2(rect.left() + 37.0, rect.center().y),
            egui::Align2::LEFT_CENTER,
        )
    };
    paint_icon(
        &painter,
        icon,
        icon_at,
        8.0,
        if selected { p.accent } else { p.muted },
    );
    painter.text(
        label_at,
        align,
        label,
        FontId::proportional(if expanded { 13.0 } else { 10.0 }),
        if response.hovered() || selected {
            p.text
        } else {
            p.muted
        },
    );
    response
        .on_hover_text(label)
        .on_hover_cursor(egui::CursorIcon::PointingHand)
        .clicked()
}
