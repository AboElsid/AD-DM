use std::{path::PathBuf, sync::Arc};

use eframe::egui::{self, Align, Align2, Layout, RichText};

use crate::{
    categories::Category,
    config::format_bytes,
    manager::{CapturedDownloadDecision, DownloadManager},
    models::AppLanguage,
    ui::{
        arabic::tr,
        theme::{ghost_button, gradient_button, paint_icon, with_alpha, Palette},
    },
};

#[derive(Default)]
pub(super) struct CapturedDownloadDialog {
    id: String,
    folder: PathBuf,
    failed: bool,
    show_source: bool,
}

impl CapturedDownloadDialog {
    pub(super) fn show(
        &mut self,
        ctx: &egui::Context,
        p: Palette,
        lang: AppLanguage,
        manager: &Arc<DownloadManager>,
    ) -> Option<String> {
        let Some(task) = manager.pending_captured_download() else {
            *self = Self::default();
            return None;
        };
        if self.id != task.id {
            self.id = task.id.clone();
            self.folder = PathBuf::from(&task.save_dir);
            self.failed = false;
            self.show_source = false;
        }
        let backdrop = ctx.screen_rect();
        egui::Area::new(egui::Id::new("captured_download_backdrop"))
            .order(egui::Order::Middle)
            .fixed_pos(backdrop.min)
            .movable(false)
            .show(ctx, |ui| {
                let (rect, _) =
                    ui.allocate_exact_size(backdrop.size(), egui::Sense::click_and_drag());
                ui.painter()
                    .rect_filled(rect, 0.0, egui::Color32::from_black_alpha(178));
            });

        let mut decision = ctx
            .input_mut(|input| input.consume_key(egui::Modifiers::NONE, egui::Key::Escape))
            .then_some(CapturedDownloadDecision::Cancel);
        let title = tr(lang, "Download this file", "تنزيل هذا الملف");
        egui::Window::new(title.clone())
            .id(egui::Id::new("captured_download_confirmation"))
            .order(egui::Order::Foreground)
            .anchor(Align2::CENTER_CENTER, egui::Vec2::ZERO)
            .title_bar(false)
            .movable(false)
            .resizable(false)
            .frame(
                egui::Frame::none()
                    .fill(p.card)
                    .rounding(16.0)
                    .inner_margin(egui::Margin::same(22.0)),
            )
            .show(ctx, |ui| {
                ui.set_width((ctx.screen_rect().width() - 56.0).clamp(260.0, 488.0));
                let align = if lang == AppLanguage::Arabic {
                    Align::Max
                } else {
                    Align::Min
                };
                ui.with_layout(Layout::top_down(align), |ui| {
                    let filename = task.filename_hint.as_deref().unwrap_or(&task.title);
                    let category = Category::from_filename(filename);
                    let (en, ar) = category.labels();
                    let size = match task.resume_total {
                        Some(bytes) if lang == AppLanguage::Arabic => arabic_size(bytes),
                        Some(bytes) => format_bytes(bytes),
                        None => tr(lang, "Size unknown", "الحجم غير معروف"),
                    };
                    super::reading_row(ui, lang, 78.0, false, |ui| {
                        let (icon_rect, _) =
                            ui.allocate_exact_size(egui::Vec2::splat(50.0), egui::Sense::hover());
                        ui.painter().circle_filled(
                            icon_rect.center(),
                            25.0,
                            with_alpha(p.accent, 24),
                        );
                        paint_icon(
                            ui.painter(),
                            super::downloads_view::file_icon(&task),
                            icon_rect.center(),
                            11.0,
                            p.accent,
                        );
                        ui.with_layout(Layout::top_down(align), |ui| {
                            ui.spacing_mut().item_spacing.y = 2.0;
                            ui.label(RichText::new(&title).size(13.0).color(p.muted));
                            ui.add(
                                egui::Label::new(
                                    RichText::new(crate::ui::arabic::shape_arabic(filename))
                                        .size(21.0)
                                        .strong()
                                        .color(p.text),
                                )
                                .truncate(),
                            )
                            .on_hover_text(filename);
                            super::reading_row(ui, lang, 20.0, false, |ui| {
                                ui.label(RichText::new(tr(lang, en, ar)).size(12.5).color(p.muted));
                                ui.label(RichText::new("·").color(p.muted));
                                ui.label(RichText::new(size).size(12.5).color(p.muted));
                            });
                        });
                    });

                    ui.add_space(4.0);
                    ui.label(
                        RichText::new(tr(lang, "Save in", "مجلد الحفظ"))
                            .size(12.5)
                            .color(p.muted),
                    );
                    super::reading_row(ui, lang, 36.0, false, |ui| {
                        let change_width = 86.0;
                        let path_width =
                            ui.available_width() - change_width - ui.spacing().item_spacing.x;
                        ui.allocate_ui_with_layout(
                            egui::vec2(path_width, 34.0),
                            Layout::top_down(Align::Min),
                            |ui| {
                                ui.set_width(path_width);
                                readonly(ui, p, &self.folder.to_string_lossy());
                            },
                        );
                        if ghost_button(
                            ui,
                            p,
                            &tr(lang, "Change", "تغيير"),
                            egui::vec2(change_width, 34.0),
                            true,
                        )
                        .clicked()
                        {
                            if let Some(folder) = rfd::FileDialog::new()
                                .set_directory(&self.folder)
                                .pick_folder()
                            {
                                self.folder = folder;
                                self.failed = false;
                            }
                        }
                    });

                    let source_label = if self.show_source {
                        tr(lang, "Hide source", "إخفاء المصدر")
                    } else {
                        tr(lang, "Source details", "تفاصيل المصدر")
                    };
                    if ui
                        .add(
                            egui::Button::new(RichText::new(source_label).color(p.accent))
                                .frame(false),
                        )
                        .clicked()
                    {
                        self.show_source = !self.show_source;
                    }
                    if self.show_source {
                        readonly(ui, p, &task.url);
                    }
                    if self.failed {
                        ui.colored_label(
                            p.danger,
                            tr(
                                lang,
                                "Could not save the download choice. Check the folder and try again.",
                                "تعذّر حفظ اختيار التنزيل. تحقّق من المجلد وحاول مرة أخرى.",
                            ),
                        );
                    }
                    ui.add_space(4.0);
                    let opposite = if lang == AppLanguage::Arabic {
                        Layout::left_to_right(Align::Center)
                    } else {
                        Layout::right_to_left(Align::Center)
                    };
                    ui.allocate_ui_with_layout(
                        egui::vec2(ui.available_width(), 38.0),
                        opposite,
                        |ui| {
                            if ui
                                .add_sized(
                                    egui::vec2(68.0, 38.0),
                                    egui::Button::new(tr(lang, "Cancel", "إلغاء")).frame(false),
                                )
                                .clicked()
                            {
                                decision = Some(CapturedDownloadDecision::Cancel);
                            }
                            super::reading_row(ui, lang, 38.0, true, |ui| {
                                if gradient_button(
                                    ui,
                                    p,
                                    &tr(lang, "Start download", "بدء التنزيل"),
                                    egui::vec2(136.0, 38.0),
                                )
                                .clicked()
                                {
                                    decision = Some(CapturedDownloadDecision::Start);
                                }
                                if ui
                                    .add(
                                        egui::Button::new(tr(
                                            lang,
                                            "Download later",
                                            "التنزيل لاحقًا",
                                        ))
                                        .frame(false),
                                    )
                                    .clicked()
                                {
                                    decision = Some(CapturedDownloadDecision::Later);
                                }
                            });
                        },
                    );
                });
            });
        let decision = decision?;
        let cancelled = matches!(decision, CapturedDownloadDecision::Cancel);
        if !cancelled && !self.folder.is_dir() {
            self.failed = true;
            return None;
        }
        match manager.resolve_captured_download(&task.id, &self.folder, decision) {
            Ok(true) if !cancelled => Some(task.id),
            Ok(_) => None,
            Err(error) => {
                eprintln!("Could not resolve captured download: {error}");
                self.failed = true;
                None
            }
        }
    }
}

fn readonly(ui: &mut egui::Ui, p: Palette, mut value: &str) {
    egui::Frame::none()
        .fill(p.input_bg)
        .rounding(6.0)
        .inner_margin(egui::Margin::symmetric(8.0, 4.0))
        .show(ui, |ui| {
            ui.add(
                egui::TextEdit::singleline(&mut value)
                    .frame(false)
                    .desired_width(ui.available_width()),
            );
        });
}

fn arabic_size(bytes: u64) -> String {
    let (divisor, unit) = match bytes {
        0..=1023 => (1, "بايت"),
        1024..=1048575 => (1024, "كيلوبايت"),
        1048576..=1073741823 => (1048576, "ميجابايت"),
        _ => (1073741824, "جيجابايت"),
    };
    let amount = if divisor == 1 || bytes % divisor == 0 {
        (bytes / divisor).to_string()
    } else {
        format!("{:.1}", bytes as f64 / divisor as f64)
    };
    crate::ui::arabic::shape_arabic(&format!("{amount} {unit}"))
}
