use eframe::egui::{self, Margin, RichText, Shape, Stroke};

use crate::models::AppLanguage;
use crate::ui::arabic::tr;
use crate::ui::theme::{card_frame, gradient_shape, paint_logo, status_dot, Palette};

pub fn render_about_view(ui: &mut egui::Ui, p: Palette, lang: AppLanguage) {
    let bg_idx = ui.painter().add(Shape::Noop);
    let hero = egui::Frame::none()
        .inner_margin(Margin::symmetric(28.0, 26.0))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal(|ui| {
                paint_logo(ui, p.accent, 56.0);
                ui.add_space(14.0);
                ui.vertical(|ui| {
                    ui.spacing_mut().item_spacing.y = 3.0;
                    ui.label(RichText::new("AD-DM").size(24.0).strong().color(p.text));
                    ui.label(RichText::new("DR.AD  •  AD Studio").size(14.0).strong().color(p.accent));
                    ui.label(
                        RichText::new(tr(lang, "Version 4.0  •  Open Source", "الإصدار 4.0  •  مفتوح المصدر"))
                            .size(12.0)
                            .color(p.muted),
                    );
                });
            });
        });
    let rect = hero.response.rect;
    ui.painter().set(
        bg_idx,
        gradient_shape(rect, 10.0, p.card, p.card),
    );
    ui.painter().rect_stroke(rect, 10.0, Stroke::new(1.0_f32, p.card_border));

    ui.add_space(16.0);

    card_frame(p).show(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.label(
            RichText::new(tr(lang, "Privacy & Security", "الخصوصية والأمان"))
                .size(16.0)
                .strong()
                .color(p.text),
        );
        ui.add_space(10.0);
        for (en, ar) in [
            (
                "Zero telemetry — no analytics, no tracking, and no accounts.",
                "بدون أي تتبع — لا إعلانات، لا جمع بيانات، ولا حسابات مطلوبة.",
            ),
            (
                "Local-only bridge — the browser extension talks strictly to 127.0.0.1:47890.",
                "اتصال محلي فقط — إضافة المتصفح تتواصل مع جهازك فقط على 127.0.0.1:47890.",
            ),
            (
                "Open source — clean native Rust codebase with resumable downloads.",
                "مفتوح المصدر — مبني بالكامل بلغة Rust مع حفظ واستكمال التحميلات.",
            ),
        ] {
            ui.horizontal(|ui| {
                status_dot(ui, p.success);
                ui.label(RichText::new(tr(lang, en, ar)).size(13.5).color(p.text));
            });
            ui.add_space(4.0);
        }
    });

    ui.add_space(12.0);

    card_frame(p).show(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.label(
            RichText::new(tr(lang, "Core Stack", "التقنيات المستخدمة"))
                .size(16.0)
                .strong()
                .color(p.text),
        );
        ui.add_space(6.0);
        ui.label(
            RichText::new("Rust  •  eframe / egui (GPU)  •  Tokio  •  Axum  •  yt-dlp  •  FFmpeg")
                .size(13.0)
                .color(p.muted),
        );
    });
}
