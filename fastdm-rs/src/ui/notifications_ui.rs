use std::collections::VecDeque;
use std::time::{Duration, Instant};

use eframe::egui::{self, Align, Align2, Layout, RichText};

use crate::models::AppLanguage;
use crate::notifications::{DownloadNotice, NOTICE_LIMIT};
use crate::ui::arabic::tr;
use crate::ui::downloads_view::display_title;
use crate::ui::theme::{card_frame, gradient_button, paint_icon, with_alpha, Icon, Palette};

#[derive(Default)]
pub(super) struct DownloadNotices {
    completions: VecDeque<DownloadNotice>,
    toasts: VecDeque<DownloadNotice>,
    toast_since: Option<Instant>,
    open_failed: bool,
}

impl DownloadNotices {
    pub(super) fn receive(&mut self, batch: VecDeque<DownloadNotice>) {
        for notice in batch {
            let queue = if notice.popup {
                &mut self.completions
            } else {
                &mut self.toasts
            };
            if queue.len() >= NOTICE_LIMIT {
                // Preserve the current item while it is visible.
                queue.remove(1);
            }
            queue.push_back(notice);
        }
    }

    pub(super) fn has_completion(&self) -> bool {
        !self.completions.is_empty()
    }

    pub(super) fn show(
        &mut self,
        ctx: &egui::Context,
        p: Palette,
        lang: AppLanguage,
    ) -> Option<String> {
        if let Some(notice) = self.completions.front() {
            let close = completion_window(ctx, p, lang, notice, &mut self.open_failed);
            if close {
                self.completions.pop_front();
                self.open_failed = false;
            }
            return None;
        }

        let toast = self.toasts.front()?;
        if self.toast_since.get_or_insert_with(Instant::now).elapsed() >= Duration::from_secs(7) {
            self.toasts.pop_front();
            self.toast_since = None;
            ctx.request_repaint();
            return None;
        }
        let mut show_download = false;
        let mut dismiss = false;
        let anchor = if lang == AppLanguage::Arabic {
            Align2::LEFT_BOTTOM
        } else {
            Align2::RIGHT_BOTTOM
        };
        let inset = if lang == AppLanguage::Arabic {
            18.0
        } else {
            -18.0
        };
        egui::Area::new(egui::Id::new("download_notification"))
            .order(egui::Order::Foreground)
            .movable(false)
            .anchor(anchor, egui::vec2(inset, -18.0))
            .show(ctx, |ui| {
                card_frame(p)
                    .shadow(ui.visuals().window_shadow)
                    .show(ui, |ui| {
                        ui.set_width(306.0_f32.min(ctx.screen_rect().width() - 48.0));
                        ui.with_layout(Layout::top_down(alignment(lang)), |ui| {
                            ui.label(RichText::new("AD-DM").size(12.0).color(p.muted));
                            let heading = if toast.completed {
                                tr(lang, "Download complete", "اكتمل التنزيل")
                            } else {
                                tr(lang, "Download needs attention", "التنزيل بحاجة إلى مراجعة")
                            };
                            ui.label(RichText::new(heading).strong().color(if toast.completed {
                                p.success
                            } else {
                                p.accent
                            }));
                            file_title(ui, toast);
                            super::reading_row(ui, lang, 32.0, true, |ui| {
                                show_download = ui
                                    .button(tr(lang, "View download", "عرض التنزيل"))
                                    .clicked();
                                dismiss = ui
                                    .add(
                                        egui::Button::new(tr(lang, "Dismiss", "إخفاء"))
                                            .frame(false),
                                    )
                                    .clicked();
                            });
                        });
                    });
            });
        if show_download || dismiss {
            let notice = self.toasts.pop_front();
            self.toast_since = None;
            return notice.filter(|_| show_download).map(|notice| notice.id);
        }
        None
    }
}

fn completion_window(
    ctx: &egui::Context,
    p: Palette,
    lang: AppLanguage,
    notice: &DownloadNotice,
    open_failed: &mut bool,
) -> bool {
    let mut close =
        ctx.input_mut(|input| input.consume_key(egui::Modifiers::NONE, egui::Key::Escape));
    let rect = ctx.screen_rect();
    egui::Area::new(egui::Id::new("download_complete_backdrop"))
        .order(egui::Order::Middle)
        .fixed_pos(rect.min)
        .movable(false)
        .show(ctx, |ui| {
            let (surface, _) = ui.allocate_exact_size(rect.size(), egui::Sense::click_and_drag());
            ui.painter()
                .rect_filled(surface, 0.0, egui::Color32::from_black_alpha(164));
        });
    let heading = tr(lang, "Download complete", "اكتمل التنزيل");
    egui::Window::new(heading.clone())
        .id(egui::Id::new("download_complete_window"))
        .anchor(Align2::CENTER_CENTER, egui::Vec2::ZERO)
        .order(egui::Order::Foreground)
        .title_bar(false)
        .movable(false)
        .resizable(false)
        .frame(card_frame(p).rounding(16.0))
        .show(ctx, |ui| {
            ui.set_width((rect.width() - 50.0).clamp(260.0, 458.0));
            ui.with_layout(Layout::top_down(alignment(lang)), |ui| {
                super::reading_row(ui, lang, 65.0, false, |ui| {
                    let (badge, _) =
                        ui.allocate_exact_size(egui::Vec2::splat(46.0), egui::Sense::hover());
                    ui.painter()
                        .circle_filled(badge.center(), 23.0, with_alpha(p.success, 32));
                    paint_icon(ui.painter(), Icon::Check, badge.center(), 11.0, p.success);
                    ui.with_layout(Layout::top_down(alignment(lang)), |ui| {
                        ui.label(RichText::new(heading).size(20.0).strong());
                        file_title(ui, notice);
                    });
                });
                if let Some(folder) = notice.file.as_deref().and_then(std::path::Path::parent) {
                    let path = folder.to_string_lossy();
                    ui.add(
                        egui::Label::new(RichText::new(path.as_ref()).color(p.muted)).truncate(),
                    )
                    .on_hover_text(path.as_ref());
                }
                if *open_failed {
                    ui.colored_label(
                        p.danger,
                        tr(
                            lang,
                            "Could not open the saved file or folder.",
                            "تعذّر فتح الملف المحفوظ أو مجلده.",
                        ),
                    );
                }
                ui.add_space(6.0);
                super::reading_row(ui, lang, 36.0, true, |ui| {
                    if let Some(file) = &notice.file {
                        if gradient_button(
                            ui,
                            p,
                            &tr(lang, "Open file", "فتح الملف"),
                            egui::vec2(112.0, 36.0),
                        )
                        .clicked()
                        {
                            close = super::open_saved_path(file, false).is_ok();
                            *open_failed = !close;
                        }
                        if ui.button(tr(lang, "Open folder", "فتح المجلد")).clicked() {
                            close = file
                                .parent()
                                .is_some_and(|path| super::open_saved_path(path, true).is_ok());
                            *open_failed = !close;
                        }
                    }
                    if ui
                        .add(egui::Button::new(tr(lang, "Close", "إغلاق")).frame(false))
                        .clicked()
                    {
                        close = true;
                    }
                });
            });
        });
    close
}

fn file_title(ui: &mut egui::Ui, notice: &DownloadNotice) {
    ui.add(egui::Label::new(RichText::new(display_title(&notice.title)).strong()).truncate())
        .on_hover_text(&notice.title);
}

fn alignment(lang: AppLanguage) -> Align {
    if lang == AppLanguage::Arabic {
        Align::Max
    } else {
        Align::Min
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shows_one_completion_at_a_time_and_escape_reveals_the_next() {
        let ctx = egui::Context::default();
        let palette = crate::ui::theme::palette(crate::models::AppTheme::OledRed);
        let mut notices = DownloadNotices::default();
        notices.receive(
            ["first.zip", "second.zip"]
                .into_iter()
                .map(|name| DownloadNotice {
                    id: name.into(),
                    title: name.into(),
                    file: Some(std::path::PathBuf::from(format!("Downloads/{name}"))),
                    completed: true,
                    popup: true,
                })
                .collect(),
        );
        let frame = |notices: &mut DownloadNotices, events| {
            ctx.run(
                egui::RawInput {
                    screen_rect: Some(egui::Rect::from_min_size(
                        egui::Pos2::ZERO,
                        egui::vec2(800.0, 540.0),
                    )),
                    events,
                    ..Default::default()
                },
                |ctx| {
                    assert!(notices.show(ctx, palette, AppLanguage::English).is_none());
                },
            )
        };
        frame(&mut notices, vec![]);
        let output = frame(&mut notices, vec![]);
        let renders = |title| {
            output.shapes.iter().any(|shape| {
                matches!(&shape.shape,
            egui::Shape::Text(text) if text.galley.text() == title)
            })
        };
        assert!(renders("first.zip"));
        assert!(!renders("second.zip"));
        assert!(renders("Open file"));
        assert!(renders("Open folder"));

        frame(
            &mut notices,
            vec![egui::Event::Key {
                key: egui::Key::Escape,
                physical_key: None,
                pressed: true,
                repeat: false,
                modifiers: egui::Modifiers::NONE,
            }],
        );
        assert_eq!(notices.completions.front().unwrap().title, "second.zip");
    }
}
