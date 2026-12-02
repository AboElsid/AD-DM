use std::sync::Arc;

use eframe::egui::{self, RichText, Vec2};

use super::{
    task_action::TaskAction,
    task_row::{file_size, format_eta},
};
use crate::{
    config::format_bytes,
    manager::DownloadManager,
    models::{AppLanguage, DownloadTask},
    ui::{
        arabic::{localize_status, tr},
        theme::{ghost_button, gradient_button, Palette},
    },
};

pub(super) const COLLAPSED_HEIGHT: f32 = 210.0;
const EXPANDED_HEIGHT: f32 = 280.0;
const DETAILS_HEIGHT: f32 = 64.0;
const DETAILS_VERTICAL_PADDING: f32 = 6.0;

pub(super) fn render(
    ui: &mut egui::Ui,
    p: Palette,
    lang: AppLanguage,
    task: &DownloadTask,
    manager: &Arc<DownloadManager>,
    rt: &tokio::runtime::Handle,
) {
    let rtl = lang == AppLanguage::Arabic;
    let align = if rtl {
        egui::Align::Max
    } else {
        egui::Align::Min
    };
    let active = matches!(task.state.as_str(), "running" | "queued");
    let fraction = if task.progress.is_finite() {
        task.progress.clamp(0.0, 1.0) as f32
    } else {
        0.0
    };
    let total = if task.state == "done" {
        file_size(ui, task)
    } else {
        task.transfer_total_bytes.or(task.resume_total)
    };
    let downloaded = if task.state == "done" {
        total
    } else {
        task.transferred_bytes
    };
    let size = match (downloaded, total) {
        (Some(bytes), Some(total)) => format!("{} / {}", format_bytes(bytes), format_bytes(total)),
        (Some(bytes), None) => format_bytes(bytes),
        (None, _) => "—".into(),
    };
    let remaining = match task.eta_seconds {
        Some(seconds @ 0..=59) => tr(lang, &format!("{seconds} sec"), &format!("{seconds} ثانية")),
        Some(seconds) => format_eta(seconds),
        None => "—".into(),
    };
    let unknown = total.is_none() && fraction == 0.0 && task.state == "running";
    let percent = if unknown {
        "—".into()
    } else {
        format!("{}%", (fraction * 100.0).floor())
    };
    let (status, color) = match task.state.as_str() {
        "running" if fraction >= 1.0 => (tr(lang, "Finalizing", "جارٍ الإنهاء"), p.accent),
        "running" => (tr(lang, "Downloading", "قيد التحميل"), p.accent),
        "queued" => (tr(lang, "Waiting", "في الانتظار"), p.muted),
        "paused" => (tr(lang, "Paused", "متوقف مؤقتًا"), p.warning),
        "done" => (tr(lang, "Completed", "مكتمل"), p.success),
        _ => (localize_status(lang, &task.status), p.danger),
    };

    ui.with_layout(egui::Layout::top_down(align), |ui| {
        summary(ui, p, lang, &status, &percent, size, remaining, color);

        ui.add_space(6.0);
        progress_bar(ui, p, rtl, (!unknown).then_some(fraction), color);
        ui.add_space(10.0);
        let (controls, _) =
            ui.allocate_exact_size(Vec2::new(ui.available_width(), 34.0), egui::Sense::hover());
        let details_width = 166.0;
        let mut actions_rect = controls;
        let mut details_rect = controls;
        if rtl {
            details_rect.min.x = controls.right() - details_width;
            actions_rect.max.x = details_rect.left();
        } else {
            details_rect.max.x = controls.left() + details_width;
            actions_rect.min.x = details_rect.right();
        }
        let actions_order = if rtl {
            AppLanguage::English
        } else {
            AppLanguage::Arabic
        };
        let mut actions = ui.new_child(
            egui::UiBuilder::new()
                .max_rect(actions_rect)
                .layout(crate::ui::reading_order(actions_order)),
        );
        {
            let ui = &mut actions;
            let action = if TaskAction::Open.available(task) {
                TaskAction::Open
            } else {
                TaskAction::Toggle
            };
            if action.available(task)
                && gradient_button(ui, p, &action.label(lang, task), Vec2::new(110.0, 32.0))
                    .clicked()
            {
                action.run(ui.ctx(), task, manager, rt);
            }
            if active
                && ghost_button(
                    ui,
                    p,
                    &tr(lang, "Cancel download", "إلغاء التحميل"),
                    Vec2::new(105.0, 32.0),
                    true,
                )
                .clicked()
            {
                manager.cancel_task(&task.id);
            }
        }

        let mut disclosure = ui.new_child(
            egui::UiBuilder::new()
                .max_rect(details_rect)
                .layout(crate::ui::reading_order(lang)),
        );
        if details_toggle(&mut disclosure, p, lang) {
            ui.add_space(8.0);
            connection_details(ui, p, lang, task);
        }
    });
}

fn summary(
    ui: &mut egui::Ui,
    p: Palette,
    lang: AppLanguage,
    status: &str,
    percent: &str,
    size: String,
    remaining: String,
    color: egui::Color32,
) {
    let align = if lang == AppLanguage::Arabic {
        egui::Align::Max
    } else {
        egui::Align::Min
    };
    let (row, _) =
        ui.allocate_exact_size(Vec2::new(ui.available_width(), 50.0), egui::Sense::hover());
    let rtl = lang == AppLanguage::Arabic;
    let mut edge = if rtl { row.right() } else { row.left() };
    let mut cell = |fraction: f32, top: f32| {
        let width = row.width() * fraction;
        let left = if rtl { edge - width } else { edge };
        edge += if rtl { -width } else { width };
        let rect = egui::Rect::from_min_max(
            egui::pos2(left, row.top() + top),
            egui::pos2(left + width, row.bottom()),
        );
        ui.new_child(
            egui::UiBuilder::new()
                .max_rect(rect)
                .layout(egui::Layout::top_down(align)),
        )
    };
    let mut progress = cell(0.25, 1.0);
    progress.spacing_mut().item_spacing.y = 1.0;
    progress.label(RichText::new(percent).heading().color(color).strong());
    progress
        .add(egui::Label::new(RichText::new(status).small().color(p.muted)).truncate())
        .on_hover_text(status);
    metric(
        &mut cell(0.43, 6.0),
        p,
        align,
        tr(lang, "Downloaded", "تم تنزيله"),
        size,
    );
    metric(
        &mut cell(0.32, 6.0),
        p,
        align,
        tr(lang, "Time left", "الوقت المتبقي"),
        remaining,
    );
}

fn metric(
    ui: &mut egui::Ui,
    p: Palette,
    align: egui::Align,
    label: String,
    value: String,
) -> egui::Rect {
    ui.with_layout(egui::Layout::top_down(align), |ui| {
        ui.spacing_mut().item_spacing.y = 2.0;
        ui.label(RichText::new(label).small().color(p.muted));
        ui.add(
            egui::Label::new(
                RichText::new(&value)
                    .text_style(egui::TextStyle::Body)
                    .strong()
                    .color(p.text),
            )
            .truncate(),
        )
        .on_hover_text(value);
    })
    .response
    .rect
}

fn progress_bar(
    ui: &mut egui::Ui,
    p: Palette,
    rtl: bool,
    fraction: Option<f32>,
    color: egui::Color32,
) {
    let (track, _) =
        ui.allocate_exact_size(Vec2::new(ui.available_width(), 5.0), egui::Sense::hover());
    ui.painter().rect_filled(track, 1.0, p.card_hover);
    if let Some(fraction) = fraction.filter(|value| *value > 0.0) {
        let mut fill = track;
        if rtl {
            fill.min.x = track.right() - track.width() * fraction;
        } else {
            fill.max.x = track.left() + track.width() * fraction;
        }
        ui.painter().rect_filled(fill, 1.0, color);
    } else if fraction.is_none() && ui.is_rect_visible(track) {
        let phase = ui.input(|input| (input.time / 1.6).fract()) as f32;
        let offset = if rtl { 1.0 - phase } else { phase };
        let width = track.width() * 0.22;
        let left = track.left() - width + offset * (track.width() + width);
        let fill = egui::Rect::from_min_size(
            egui::pos2(left, track.top()),
            Vec2::new(width, track.height()),
        );
        ui.painter()
            .with_clip_rect(track)
            .rect_filled(fill, 1.0, color);
        ui.ctx()
            .request_repaint_after(std::time::Duration::from_millis(32));
    }
}

fn details_toggle(ui: &mut egui::Ui, p: Palette, lang: AppLanguage) -> bool {
    let id = ui.id().with("connection_details");
    let open = ui.data(|data| data.get_temp::<bool>(id).unwrap_or(false));
    let rtl = lang == AppLanguage::Arabic;
    let mut next_open = open;
    {
        let (label, arrow) = (
            tr(lang, "Connection details", "تفاصيل الاتصالات"),
            if open { -1.0 } else { 1.0 },
        );
        let response = ui.add(
            egui::Button::new(
                RichText::new(label)
                    .text_style(egui::TextStyle::Button)
                    .color(p.text),
            )
            .min_size(Vec2::new(154.0, 28.0))
            .frame(false),
        );
        let x = if rtl {
            response.rect.right() - 8.0
        } else {
            response.rect.left() + 8.0
        };
        let y = response.rect.center().y;
        ui.painter().add(egui::Shape::line(
            vec![
                egui::pos2(x - 3.0, y - arrow),
                egui::pos2(x, y + 2.0 * arrow),
                egui::pos2(x + 3.0, y - arrow),
            ],
            egui::Stroke::new(1.25_f32, p.muted),
        ));
        if response.clicked() {
            next_open = !open;
            ui.data_mut(|data| data.insert_temp(id, next_open));
            if ui.ctx().viewport_id() != egui::ViewportId::ROOT {
                if let Some(size) =
                    ui.input(|input| input.viewport().inner_rect.map(|rect| rect.size()))
                {
                    let height = if next_open {
                        EXPANDED_HEIGHT
                    } else {
                        COLLAPSED_HEIGHT
                    };
                    ui.ctx()
                        .send_viewport_cmd(egui::ViewportCommand::InnerSize(Vec2::new(
                            size.x, height,
                        )));
                }
            }
        }
    }
    next_open
}

fn connection_details(ui: &mut egui::Ui, p: Palette, lang: AppLanguage, task: &DownloadTask) {
    let speed = task
        .speed_bytes_per_sec
        .map_or_else(|| "—".into(), |speed| format!("{}/s", format_bytes(speed)));
    let url = reqwest::Url::parse(&task.url).ok();
    let source = url.as_ref().and_then(reqwest::Url::host_str).unwrap_or("—");
    let protocol = url
        .as_ref()
        .map_or_else(|| "—".into(), |url| url.scheme().to_ascii_uppercase());
    let source = if url.is_some() {
        format!("{source} · {protocol}")
    } else {
        source.to_owned()
    };
    connection_metrics(ui, p, lang, speed, source);
}

fn connection_metrics(
    ui: &mut egui::Ui,
    p: Palette,
    lang: AppLanguage,
    speed: String,
    source: String,
) -> [egui::Rect; 2] {
    let rtl = lang == AppLanguage::Arabic;
    let align = if rtl {
        egui::Align::Max
    } else {
        egui::Align::Min
    };
    let (panel, _) = ui.allocate_exact_size(
        Vec2::new(ui.available_width(), DETAILS_HEIGHT),
        egui::Sense::hover(),
    );
    ui.painter().rect_filled(panel, 0.0, p.sidebar);
    let content = panel.shrink2(Vec2::new(12.0, DETAILS_VERTICAL_PADDING));
    let split = if rtl {
        content.right() - content.width() * 0.36
    } else {
        content.left() + content.width() * 0.36
    };
    let mut speed_rect = content;
    let mut source_rect = content;
    if rtl {
        speed_rect.min.x = split;
        source_rect.max.x = split - 8.0;
    } else {
        speed_rect.max.x = split;
        source_rect.min.x = split + 8.0;
    }
    let mut speed_ui = ui.new_child(
        egui::UiBuilder::new()
            .max_rect(speed_rect)
            .layout(egui::Layout::top_down(align)),
    );
    speed_ui.set_clip_rect(ui.clip_rect().intersect(speed_rect));
    speed_ui.spacing_mut().item_spacing.y = 2.0;
    speed_ui.label(
        RichText::new(tr(lang, "Speed", "السرعة"))
            .small()
            .color(p.muted),
    );
    speed_ui.label(RichText::new(speed).size(18.0).strong().color(p.text));

    let mut source_ui = ui.new_child(
        egui::UiBuilder::new()
            .max_rect(source_rect)
            .layout(egui::Layout::top_down(align)),
    );
    source_ui.set_clip_rect(ui.clip_rect().intersect(source_rect));
    let source_bounds = metric(
        &mut source_ui,
        p,
        align,
        tr(lang, "Source", "المصدر"),
        source,
    );
    [speed_ui.min_rect(), source_bounds]
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ui::reading_row;

    #[test]
    fn metrics_fit_on_one_line_in_both_reading_directions() {
        let ctx = egui::Context::default();
        crate::ui::arabic::install_arabic_font(&ctx);
        let theme = crate::models::AppTheme::OledRed;
        crate::ui::theme::apply_theme(&ctx, theme);
        let p = crate::ui::theme::palette(theme);

        for lang in [AppLanguage::Arabic, AppLanguage::English] {
            let rtl = lang == AppLanguage::Arabic;
            let align = if rtl {
                egui::Align::Max
            } else {
                egui::Align::Min
            };
            let _ = ctx.run(
                egui::RawInput {
                    screen_rect: Some(egui::Rect::from_min_size(
                        egui::Pos2::ZERO,
                        Vec2::new(460.0, 246.0),
                    )),
                    ..Default::default()
                },
                |ctx| {
                    egui::CentralPanel::default()
                        .frame(egui::Frame::none().inner_margin(20.0))
                        .show(ctx, |ui| {
                            let top = ui.next_widget_position().y;
                            summary(
                                ui,
                                p,
                                lang,
                                &tr(lang, "Downloading", "قيد التحميل"),
                                "23%",
                                "21.9 MB / 95.4 MB".into(),
                                "33 sec".into(),
                                p.accent,
                            );
                            assert!(ui.next_widget_position().y - top <= 60.0);
                            let start = ui.next_widget_position().y;
                            let [speed, source] = connection_metrics(
                                ui,
                                p,
                                lang,
                                "1.4 MB/s".into(),
                                "examplefile.com · HTTPS".into(),
                            );
                            assert_eq!(speed.top(), source.top());
                            assert!(
                                speed.bottom().max(source.bottom())
                                    <= start + DETAILS_HEIGHT - DETAILS_VERTICAL_PADDING
                            );
                            reading_row(ui, lang, 54.0, true, |ui| {
                                ui.spacing_mut().item_spacing.x = 20.0;
                                let percent = ui.label(RichText::new("23%").size(32.0)).rect;
                                let size = metric(
                                    ui,
                                    p,
                                    align,
                                    tr(lang, "Downloaded", "تم تنزيله"),
                                    "21.9 MB / 95.4 MB".into(),
                                );
                                let remaining = metric(
                                    ui,
                                    p,
                                    align,
                                    tr(lang, "Time left", "الوقت المتبقي"),
                                    "33 sec".into(),
                                );
                                assert!(
                                    size.top() < percent.center().y
                                        && remaining.top() < percent.center().y
                                );
                                if rtl {
                                    assert!(
                                        remaining.right() <= size.left()
                                            && size.right() <= percent.left()
                                    );
                                } else {
                                    assert!(
                                        percent.right() <= size.left()
                                            && size.right() <= remaining.left()
                                    );
                                }
                            });
                        });
                },
            );
        }
    }
}
