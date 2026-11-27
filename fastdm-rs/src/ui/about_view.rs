use eframe::egui::{self, RichText};

use crate::models::AppLanguage;
use crate::ui::arabic::tr;
use crate::ui::theme::{card_frame, paint_logo, status_dot, Palette};

pub fn render_about_view(ui: &mut egui::Ui, p: Palette, lang: AppLanguage) {
    ui.horizontal(|ui| {
        paint_logo(ui, p.accent, 44.0);
        ui.add_space(10.0);
        ui.vertical(|ui| {
            ui.label(RichText::new("AD-DM").size(22.0).strong().color(p.text));
            ui.label(
                RichText::new("DR.AD  •  AD Studio")
                    .size(13.5)
                    .strong()
                    .color(p.accent),
            );
            ui.label(
                RichText::new(tr(lang, "Version 4.0  •  Open Source", "الإصدار 4.0  •  مفتوح المصدر"))
                    .size(11.5)
                    .color(p.muted),
            );
        });
    });

    ui.add_space(18.0);

    card_frame(p).show(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.label(
            RichText::new(tr(lang, "Privacy & Security", "الخصوصية والأمان"))
                .size(15.0)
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
                ui.label(RichText::new(tr(lang, en, ar)).size(13.0).color(p.text));
            });
            ui.add_space(6.0);
        }
    });

    ui.add_space(12.0);

    card_frame(p).show(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.label(
            RichText::new(tr(lang, "Core Stack", "التقنيات المستخدمة"))
                .size(15.0)
                .strong()
                .color(p.text),
        );
        ui.add_space(6.0);
        ui.label(
            RichText::new("Rust  •  eframe / egui (GPU)  •  Tokio  •  Axum  •  yt-dlp  •  FFmpeg")
                .size(12.5)
                .color(p.muted),
        );
    });
}
