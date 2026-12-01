use eframe::egui::{self, Align, Layout, Margin, RichText};

use crate::models::AppLanguage;
use crate::ui::arabic::tr;
use crate::ui::theme::{card_frame, paint_logo, status_dot, Palette};

pub(super) fn scroll_page<R>(
    ui: &mut egui::Ui,
    body: impl FnOnce(&mut egui::Ui) -> R,
) -> egui::scroll_area::ScrollAreaOutput<R> {
    ui.spacing_mut().scroll = egui::style::ScrollStyle::solid();
    egui::ScrollArea::vertical()
        .id_salt("about_page_scroll")
        .auto_shrink([false, false])
        .show(ui, body)
}

pub(super) fn render_about_view(
    ui: &mut egui::Ui,
    p: Palette,
    lang: AppLanguage,
    updates: impl FnOnce(&mut egui::Ui) -> bool,
) -> bool {
    let available = ui.available_width();
    let width = if available >= 860.0 {
        available.min(940.0)
    } else {
        available.min(720.0)
    };
    ui.with_layout(Layout::top_down(Align::Center), |ui| {
        ui.allocate_ui_with_layout(egui::vec2(width, 0.0), Layout::top_down(Align::Min), |ui| {
            about_content(ui, p, lang, updates)
        })
        .inner
    })
    .inner
}

fn about_content(
    ui: &mut egui::Ui,
    p: Palette,
    lang: AppLanguage,
    updates: impl FnOnce(&mut egui::Ui) -> bool,
) -> bool {
    let width = ui.available_width();
    if width >= 860.0 {
        return ui
            .with_layout(super::reading_order(lang).with_cross_align(Align::Min), |ui| {
                let gap = 16.0;
                let identity_width = 380.0;
                let details_width = width - identity_width - gap - 2.0 * ui.spacing().item_spacing.x;
                let restart = ui
                    .allocate_ui_with_layout(
                        egui::vec2(identity_width, 0.0),
                        Layout::top_down(Align::Min),
                        |ui| about_card(ui, p, lang, updates),
                    )
                    .inner;
                ui.add_space(gap);
                ui.allocate_ui_with_layout(
                    egui::vec2(details_width, 0.0),
                    Layout::top_down(Align::Min),
                    |ui| detail_cards(ui, p, lang),
                );
                restart
            })
            .inner;
    }

    let restart = about_card(ui, p, lang, updates);
    ui.add_space(6.0);
    detail_cards(ui, p, lang);
    restart
}

fn detail_cards(ui: &mut egui::Ui, p: Palette, lang: AppLanguage) {
    card_frame(p).show(ui, |ui| {
        ui.set_width(ui.available_width());
        super::reading_row(ui, lang, 22.0, false, |ui| {
            ui.label(
                RichText::new(tr(lang, "Privacy & Security", "الخصوصية والأمان"))
                    .size(16.0)
                    .strong()
                    .color(p.text),
            );
        });
        ui.spacing_mut().item_spacing.y = 5.0;
        for (en, ar) in [
            (
                "Zero telemetry — no analytics, no tracking, and no accounts.",
                "بلا إعلانات أو تتبّع، ولا حاجة إلى حساب.",
            ),
            (
                "Local-only bridge — the browser extension talks strictly to 127.0.0.1:47890.",
                "تتصل إضافة المتصفح بالتطبيق على جهازك فقط.",
            ),
            (
                "Open source — clean native Rust codebase with resumable downloads.",
                "مفتوح المصدر ويدعم استئناف التنزيلات.",
            ),
        ] {
            super::reading_row(ui, lang, 18.0, false, |ui| {
                status_dot(ui, p.success);
                ui.add(
                    egui::Label::new(RichText::new(tr(lang, en, ar)).size(13.5).color(p.text))
                        .wrap(),
                );
            });
        }
    });

    ui.add_space(6.0);

    card_frame(p).show(ui, |ui| {
        ui.set_width(ui.available_width());
        super::reading_row(ui, lang, 22.0, false, |ui| {
            ui.label(
                RichText::new(tr(lang, "Core Stack", "التقنيات المستخدمة"))
                    .size(16.0)
                    .strong()
                    .color(p.text),
            );
        });
        super::reading_row(ui, lang, 18.0, false, |ui| {
            ui.add(
                egui::Label::new(
                    RichText::new(
                        tr(lang, "Rust • eframe / egui • Tokio • Axum • yt-dlp • FFmpeg", "رَست، إي فريم، إي غوي، توكيو، أكسوم، واي تي دي إل بي، إف إف إمبيغ"),
                    )
                    .size(13.0)
                    .color(p.muted),
                )
                .wrap(),
            );
        });
    });
}

fn about_card<R>(
    ui: &mut egui::Ui,
    p: Palette,
    lang: AppLanguage,
    updates: impl FnOnce(&mut egui::Ui) -> R,
) -> R {
    card_frame(p)
        .inner_margin(Margin::symmetric(20.0, 14.0))
        .show(ui, |ui| {
            let width = ui.available_width();
            ui.set_width(width);
            if width < 590.0 {
                app_identity(ui, p, lang);
                ui.add_space(12.0);
                return updates(ui);
            }

            super::reading_row(ui, lang, 66.0, false, |ui| {
                ui.allocate_ui_with_layout(
                    egui::vec2(204.0, 66.0),
                    Layout::top_down(Align::Min),
                    |ui| {
                        ui.set_width(204.0);
                        app_identity(ui, p, lang);
                    },
                );
                ui.add_space(18.0);
                ui.allocate_ui_with_layout(
                    egui::vec2(344.0, 66.0),
                    Layout::top_down(Align::Min),
                    |ui| {
                        ui.set_width(344.0);
                        updates(ui)
                    },
                )
                .inner
            })
            .inner
        })
        .inner
}

fn app_identity(ui: &mut egui::Ui, p: Palette, lang: AppLanguage) {
    let align = if lang == AppLanguage::Arabic {
        Align::Max
    } else {
        Align::Min
    };
    super::reading_row(ui, lang, 64.0, false, |ui| {
        paint_logo(ui, p.accent, 56.0);
        ui.add_space(10.0);
        ui.with_layout(Layout::top_down(align), |ui| {
            ui.spacing_mut().item_spacing.y = 3.0;
            ui.label(RichText::new("AD-DM").size(24.0).strong().color(p.text));
            ui.label(
                RichText::new(tr(lang, "DR.AD • AD Studio", "دكتور إيه دي، إيه دي ستوديو"))
                    .size(14.0)
                    .strong()
                    .color(p.accent),
            );
            ui.label(
                RichText::new(tr(
                    lang,
                    concat!("Version ", env!("CARGO_PKG_VERSION")),
                    concat!("الإصدار ", env!("CARGO_PKG_VERSION")),
                ))
                .size(12.0)
                .color(p.muted),
            );
        });
    });
}

#[cfg(windows)]
pub(super) fn render_updates(
    ui: &mut egui::Ui,
    p: Palette,
    lang: AppLanguage,
    updater: &crate::app_update::Updater,
    manager: &crate::manager::DownloadManager,
) -> bool {
    use crate::app_update::{Status, RELEASES};
    use crate::ui::theme::gradient_button;

    let status = updater.status();
    let (description, action) = match &status {
        Status::Checking => (tr(lang, "Checking GitHub…", "جارٍ البحث عن تحديث…"), None),
        Status::Current => (
            tr(
                lang,
                "You're using the latest version.",
                "أنت تستخدم أحدث إصدار.",
            ),
            Some(tr(lang, "Check for updates", "البحث عن تحديث")),
        ),
        Status::Available(offer) => (
            tr(
                lang,
                &format!("AD-DM {} is available.", offer.version),
                &format!("الإصدار {} متاح الآن.", offer.version),
            ),
            Some(tr(lang, "Download update", "تنزيل التحديث")),
        ),
        Status::Downloading { received, total } => (
            tr(
                lang,
                &format!("Downloading update · {}%", received * 100 / total),
                &format!("جارٍ تنزيل التحديث · {}%", received * 100 / total),
            ),
            None,
        ),
        Status::Ready(_) => (
            tr(
                lang,
                "The update is ready to install.",
                "التحديث جاهز للتثبيت.",
            ),
            Some(tr(lang, "Restart and update", "إعادة التشغيل والتحديث")),
        ),
        Status::Failed => (
            tr(
                lang,
                "Could not check or download the update.",
                "تعذّر البحث عن التحديث أو تنزيله.",
            ),
            Some(tr(lang, "Try again", "إعادة المحاولة")),
        ),
    };
    super::reading_row(ui, lang, 26.0, false, |ui| {
        ui.label(RichText::new(description).color(p.muted));
    });
    let notice_id = ui.make_persistent_id("app_update_notice");
    let was_busy: Option<bool> = ui.data(|data| data.get_temp(notice_id));
    let mut restart = false;
    super::reading_row(ui, lang, 36.0, true, |ui| {
        if let Some(label) = action {
            let width = ui.available_width().min(174.0);
            if gradient_button(ui, p, &label, egui::vec2(width, 36.0)).clicked() {
                match status {
                    Status::Available(_) => updater.download(ui.ctx()),
                    Status::Ready(_) => {
                        let notice = match updater.install(manager) {
                            Ok(true) => {
                                restart = true;
                                None
                            }
                            Ok(false) => Some(true),
                            Err(error) => {
                                eprintln!("AD-DM update: {error:#}");
                                Some(false)
                            }
                        };
                        if let Some(notice) = notice {
                            ui.data_mut(|data| data.insert_temp(notice_id, notice));
                        }
                    }
                    _ => updater.check(ui.ctx()),
                }
            }
        }
        ui.hyperlink_to(tr(lang, "GitHub releases", "الإصدارات على غيت هَب"), RELEASES);
    });
    if let (Status::Ready(_), Some(busy)) = (status, was_busy) {
        super::reading_row(ui, lang, 26.0, false, |ui| {
            ui.label(if busy {
                tr(
                    lang,
                    "Wait for active downloads to finish or pause them, then try again.",
                    "أوقف التحميلات الجارية مؤقتًا أو انتظر اكتمالها ثم أعد المحاولة.",
                )
            } else {
                tr(
                    lang,
                    "Could not start the installer. You can get the update from GitHub.",
                    "تعذّر بدء التحديث. يمكنك تنزيل الإصدار من صفحة الإصدارات.",
                )
            });
        });
    }
    restart
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn update_controls_follow_the_app_identity_in_both_reading_directions() {
        let p = crate::ui::theme::palette(crate::models::AppTheme::OledRed);
        let positions = |width, lang| {
            let ctx = egui::Context::default();
            crate::ui::arabic::install_arabic_font(&ctx);
            let output = ctx.run(
                egui::RawInput {
                    screen_rect: Some(egui::Rect::from_min_size(
                        egui::Pos2::ZERO,
                        egui::vec2(width, 300.0),
                    )),
                    ..Default::default()
                },
                |ctx| {
                    egui::CentralPanel::default().show(ctx, |ui| {
                        about_card(ui, p, lang, |ui| {
                            super::super::reading_row(ui, lang, 32.0, false, |ui| {
                                ui.label("Update control");
                            });
                        });
                    });
                },
            );
            let find = |label: &str| {
                output
                    .shapes
                    .iter()
                    .find_map(|shape| match &shape.shape {
                        egui::Shape::Text(text) if text.galley.text() == label => Some(text.pos),
                        _ => None,
                    })
                    .unwrap()
            };
            (find("AD-DM"), find("Update control"))
        };
        let (identity, updates) = positions(840.0, AppLanguage::Arabic);
        assert!(
            updates.x < identity.x
                && identity.x - updates.x < 350.0
                && (updates.y - identity.y).abs() < 32.0,
            "identity {identity:?}, updates {updates:?}"
        );
        let (identity, updates) = positions(840.0, AppLanguage::English);
        assert!(updates.x > identity.x && (updates.y - identity.y).abs() < 32.0);
        let (identity, updates) = positions(620.0, AppLanguage::Arabic);
        assert!(updates.y > identity.y + 50.0);
    }

    #[test]
    fn about_cards_follow_reading_order_and_stack_in_narrow_windows() {
        let p = crate::ui::theme::palette(crate::models::AppTheme::OledRed);
        for lang in [AppLanguage::Arabic, AppLanguage::English] {
            for width in [1080.0, 640.0] {
                let ctx = egui::Context::default();
                crate::ui::arabic::install_arabic_font(&ctx);
                let output = ctx.run(
                    egui::RawInput {
                        screen_rect: Some(egui::Rect::from_min_size(
                            egui::Pos2::ZERO,
                            egui::vec2(width, 600.0),
                        )),
                        ..Default::default()
                    },
                    |ctx| {
                        egui::CentralPanel::default().show(ctx, |ui| {
                            assert!(render_about_view(ui, p, lang, |_| true));
                        });
                    },
                );
                let find = |label: &str| {
                    output.shapes.iter().find_map(|shape| match &shape.shape {
                        egui::Shape::Text(text) if text.galley.text() == label => Some(text.pos),
                        _ => None,
                    }).unwrap()
                };
                let identity = find("AD-DM");
                let privacy = find(&tr(lang, "Privacy & Security", "الخصوصية والأمان"));
                if width > 860.0 {
                    assert!((identity.y - privacy.y).abs() < 20.0, "{identity:?}, {privacy:?}");
                    assert_eq!(identity.x > privacy.x, lang == AppLanguage::Arabic);
                } else {
                    assert!(identity.y < privacy.y);
                }
            }
        }
    }

    #[test]
    fn mouse_wheel_reaches_about_footer_in_a_short_window() {
        let ctx = egui::Context::default();
        crate::ui::arabic::install_arabic_font(&ctx);
        let p = crate::ui::theme::palette(crate::models::AppTheme::OledRed);
        let pointer = egui::pos2(400.0, 200.0);
        let frame = |events| {
            let mut measured = None;
            let _ = ctx.run(
                egui::RawInput {
                    screen_rect: Some(egui::Rect::from_min_size(
                        egui::Pos2::ZERO,
                        egui::vec2(840.0, 220.0),
                    )),
                    events,
                    ..Default::default()
                },
                |ctx| {
                    egui::CentralPanel::default().show(ctx, |ui| {
                        let out = scroll_page(ui, |ui| {
                            render_about_view(ui, p, AppLanguage::Arabic, |ui| {
                                ui.label("Update available");
                                false
                            });
                            ui.min_rect().bottom()
                        });
                        measured = Some((
                            out.state.offset.y,
                            out.content_size.y,
                            out.inner_rect,
                            out.inner,
                        ));
                    });
                },
            );
            measured.unwrap()
        };
        let initial = frame(vec![egui::Event::PointerMoved(pointer)]);
        assert!(initial.1 > initial.2.height());
        assert!(initial.3 > initial.2.bottom());

        for _ in 0..6 {
            frame(vec![egui::Event::MouseWheel {
                unit: egui::MouseWheelUnit::Point,
                delta: egui::vec2(0.0, -400.0),
                modifiers: egui::Modifiers::NONE,
            }]);
        }
        let scrolled = frame(vec![]);
        assert!(scrolled.0 > 0.0, "Mouse wheel did not scroll the page");
        assert!(
            scrolled.3 <= scrolled.2.bottom() + 1.0,
            "Footer is still clipped"
        );
    }
}
