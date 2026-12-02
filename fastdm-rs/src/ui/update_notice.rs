use std::time::{Duration, Instant};

use eframe::egui::{self, Align, Align2, Layout, RichText};

use crate::{
    app_update::Status,
    models::AppLanguage,
    ui::{
        arabic::tr,
        reading_row,
        theme::{card_frame, Palette},
    },
};

#[derive(Default)]
pub(super) struct UpdateNotice {
    version: String,
    shown_at: Option<Instant>,
}

impl UpdateNotice {
    pub(super) fn show(
        &mut self,
        ctx: &egui::Context,
        p: Palette,
        lang: AppLanguage,
        status: Status,
    ) -> bool {
        let Status::Available(offer) = status else {
            self.shown_at = None;
            return false;
        };
        if self.version != offer.version {
            self.version = offer.version;
            self.shown_at = Some(Instant::now());
        }
        let Some(shown_at) = self.shown_at else {
            return false;
        };
        if shown_at.elapsed() >= Duration::from_secs(12) {
            self.shown_at = None;
            return false;
        }
        let rtl = lang == AppLanguage::Arabic;
        let (anchor, offset, align) = if rtl {
            (Align2::LEFT_TOP, 18.0, Align::Max)
        } else {
            (Align2::RIGHT_TOP, -18.0, Align::Min)
        };
        let mut view = false;
        let mut dismiss = false;
        egui::Area::new(egui::Id::new("app_update_notice_toast"))
            .order(egui::Order::Foreground)
            .movable(false)
            .anchor(anchor, egui::vec2(offset, 68.0))
            .show(ctx, |ui| {
                card_frame(p).show(ui, |ui| {
                    ui.set_width(242.0);
                    ui.with_layout(Layout::top_down(align), |ui| {
                        ui.label(
                            RichText::new(tr(lang, "Update available", "فيه تحديث جديد"))
                                .strong()
                                .color(p.text),
                        );
                        ui.label(RichText::new(format!("AD-DM {}", self.version)).color(p.muted));
                        reading_row(ui, lang, 32.0, false, |ui| {
                            view = ui.button(tr(lang, "View update", "عرض التحديث")).clicked();
                            dismiss = ui
                                .add(egui::Button::new(tr(lang, "Dismiss", "إخفاء")).frame(false))
                                .clicked();
                        });
                    });
                });
            });
        if view || dismiss {
            self.shown_at = None;
        }
        view
    }

    pub(super) fn hide(&mut self, status: Status) {
        self.shown_at = None;
        if let Status::Available(offer) = status {
            self.version = offer.version;
        }
    }
}
