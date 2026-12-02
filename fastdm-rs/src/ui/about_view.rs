use eframe::egui::{self, Align, Layout, Margin, RichText};

use crate::models::AppLanguage;
use crate::ui::arabic::tr;
use crate::ui::theme::{card_frame, paint_icon, paint_logo, with_alpha, Icon, Palette};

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
    ui.spacing_mut().item_spacing.y = 10.0;
    let restart = about_hero(ui, p, lang, updates);
    let wide = ui.available_width() >= 940.0;
    if wide {
        // Two independent stacks rather than strict rows: cards keep their
        // natural height, so a tall card never leaves a hole beside a short
        // one in the middle of the page.
        super::columns(ui, lang, 16.0, |left, right| {
            privacy_card(left, p, lang);
            left.add_space(10.0);
            shortcuts_card(left, p, lang);
            stack_card(right, p, lang);
            right.add_space(10.0);
            build_card(right, p, lang);
        });
    } else {
        privacy_card(ui, p, lang);
        ui.add_space(10.0);
        stack_card(ui, p, lang);
        ui.add_space(10.0);
        shortcuts_card(ui, p, lang);
        ui.add_space(10.0);
        build_card(ui, p, lang);
    }
    restart
}

fn card_title(ui: &mut egui::Ui, p: Palette, lang: AppLanguage, icon: Icon, title: &str) {
    super::reading_row(ui, lang, 24.0, false, |ui| {
        let (rect, _) = ui.allocate_exact_size(egui::Vec2::splat(18.0), egui::Sense::hover());
        ui.painter()
            .rect_filled(rect, 5.0, with_alpha(p.accent, 26));
        paint_icon(ui.painter(), icon, rect.center(), 5.5, p.accent);
        ui.add_space(8.0);
        ui.label(
            RichText::new(title)
                .size(15.5)
                .strong()
                .color(p.text),
        );
    });
}

fn privacy_card(ui: &mut egui::Ui, p: Palette, lang: AppLanguage) {
    card_frame(p).show(ui, |ui| {
        ui.set_width(ui.available_width());
        card_title(
            ui,
            p,
            lang,
            Icon::Check,
            &tr(lang, "Privacy & Security", "الخصوصية والأمان"),
        );
        ui.add_space(8.0);
        ui.spacing_mut().item_spacing.y = 8.0;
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
                "مفتوح المصدر ويدعم استئناف التحميلات.",
            ),
        ] {
            super::reading_row(ui, lang, 20.0, true, |ui| {
                let (dot, _) = ui.allocate_exact_size(egui::Vec2::splat(14.0), egui::Sense::hover());
                ui.painter().circle_filled(dot.center(), 3.0, p.success);
                ui.add(
                    egui::Label::new(RichText::new(tr(lang, en, ar)).size(13.0).color(p.text))
                        .wrap(),
                );
            });
        }
    });
}

fn stack_card(ui: &mut egui::Ui, p: Palette, lang: AppLanguage) {
    card_frame(p).show(ui, |ui| {
        ui.set_width(ui.available_width());
        card_title(
            ui,
            p,
            lang,
            Icon::Program,
            &tr(lang, "Core Stack", "التقنيات المستخدمة"),
        );
        ui.add_space(10.0);
        super::reading_row(ui, lang, 28.0, true, |ui| {
            ui.spacing_mut().item_spacing = egui::vec2(8.0, 8.0);
            for technology in ["Rust", "eframe / egui", "Tokio", "Axum", "yt-dlp", "FFmpeg"] {
                egui::Frame::none()
                    .fill(p.card_hover)
                    .rounding(6.0)
                    .inner_margin(Margin::symmetric(9.0, 4.0))
                    .show(ui, |ui| {
                        ui.label(
                            RichText::new(technology)
                                .monospace()
                                .size(12.0)
                                .color(p.text),
                        );
                    });
            }
        });
        ui.add_space(8.0);
        super::reading_row(ui, lang, 18.0, true, |ui| {
            ui.label(
                RichText::new(tr(
                    lang,
                    "Native rendering, no embedded browser.",
                    "واجهة أصلية دون متصفح مدمج.",
                ))
                .size(12.0)
                .color(p.muted),
            );
        });
    });
}

fn shortcuts_card(ui: &mut egui::Ui, p: Palette, lang: AppLanguage) {
    card_frame(p).show(ui, |ui| {
        ui.set_width(ui.available_width());
        card_title(
            ui,
            p,
            lang,
            Icon::Bolt,
            &tr(lang, "Shortcuts", "الاختصارات"),
        );
        ui.add_space(6.0);
        let items: [(&[&str], &str, &str); 6] = [
            (&["Ctrl", "N"], "New download", "تنزيل جديد"),
            (&["Ctrl", "F"], "Search downloads", "البحث في التحميلات"),
            (&["Space"], "Pause or resume", "إيقاف أو استئناف"),
            (&["Enter"], "Open file", "فتح الملف"),
            (&["Ctrl", "Enter"], "Show in folder", "إظهار في المجلد"),
            (&["Ctrl", "C"], "Copy link", "نسخ الرابط"),
        ];
        for (index, (keys, en, ar)) in items.iter().enumerate() {
            if index > 0 {
                let r = ui.available_rect_before_wrap();
                ui.painter().hline(
                    r.x_range(),
                    r.top() + 2.0,
                    egui::Stroke::new(1.0_f32, with_alpha(p.card_border, 140)),
                );
                ui.add_space(4.0);
            }
            super::reading_row(ui, lang, 26.0, false, |ui| {
                ui.label(RichText::new(tr(lang, en, ar)).size(12.5).color(p.text));
                let trailing = if lang == AppLanguage::Arabic {
                    egui::Layout::left_to_right(egui::Align::Center)
                } else {
                    egui::Layout::right_to_left(egui::Align::Center)
                };
                ui.with_layout(trailing, |ui| {
                    ui.spacing_mut().item_spacing.x = 4.0;
                    for key in keys.iter().rev() {
                        keycap(ui, p, key);
                    }
                });
            });
            ui.add_space(4.0);
        }
    });
}

fn keycap(ui: &mut egui::Ui, p: Palette, label: &str) {
    egui::Frame::none()
        .fill(p.input_bg)
        .stroke(egui::Stroke::new(1.0_f32, with_alpha(p.card_border, 170)))
        .rounding(5.0)
        .inner_margin(Margin::symmetric(6.0, 2.0))
        .show(ui, |ui| {
            ui.label(
                RichText::new(label)
                    .monospace()
                    .size(10.5)
                    .color(p.muted),
            );
        });
}

fn build_card(ui: &mut egui::Ui, p: Palette, lang: AppLanguage) {
    card_frame(p).show(ui, |ui| {
        ui.set_width(ui.available_width());
        card_title(
            ui,
            p,
            lang,
            Icon::Info,
            &tr(lang, "Build & system", "البناء والنظام"),
        );
        ui.add_space(6.0);
        let platform = match std::env::consts::OS {
            "windows" => "Windows",
            "macos" => "macOS",
            "linux" => "Linux",
            other => other,
        };
        let rows = [
            (
                tr(lang, "Version", "الإصدار"),
                env!("CARGO_PKG_VERSION").to_string(),
            ),
            (tr(lang, "Platform", "النظام"), platform.to_string()),
            (
                tr(lang, "Architecture", "المعمارية"),
                std::env::consts::ARCH.to_string(),
            ),
            (tr(lang, "Interface", "الواجهة"), "egui 0.29".to_string()),
        ];
        for (index, (label, value)) in rows.iter().enumerate() {
            if index > 0 {
                let r = ui.available_rect_before_wrap();
                ui.painter().hline(
                    r.x_range(),
                    r.top() + 2.0,
                    egui::Stroke::new(1.0_f32, with_alpha(p.card_border, 140)),
                );
                ui.add_space(4.0);
            }
            super::reading_row(ui, lang, 26.0, false, |ui| {
                ui.label(RichText::new(label).size(12.5).color(p.muted));
                let trailing = if lang == AppLanguage::Arabic {
                    egui::Layout::left_to_right(egui::Align::Center)
                } else {
                    egui::Layout::right_to_left(egui::Align::Center)
                };
                ui.with_layout(trailing, |ui| {
                    ui.label(
                        RichText::new(value)
                            .monospace()
                            .size(11.5)
                            .color(p.text),
                    );
                });
            });
            ui.add_space(4.0);
        }
    });
}

fn about_hero<R>(
    ui: &mut egui::Ui,
    p: Palette,
    lang: AppLanguage,
    updates: impl FnOnce(&mut egui::Ui) -> R,
) -> R {
    card_frame(p)
        .inner_margin(Margin::symmetric(22.0, 16.0))
        .show(ui, |ui| {
            let width = ui.available_width();
            ui.set_width(width);
            // A soft accent bloom behind the mark gives the identity a focal point
            // without adding another surface or image asset.
            let rtl = lang == AppLanguage::Arabic;
            let rect = ui.max_rect();
            let logo_x = if rtl {
                rect.right() - 34.0
            } else {
                rect.left() + 34.0
            };
            super::glow(
                ui.painter(),
                egui::pos2(logo_x, rect.top() + 36.0),
                108.0,
                p.accent,
            );

            if width < 760.0 {
                app_identity(ui, p, lang);
                ui.add_space(14.0);
                return updates(ui);
            }

            super::reading_row(ui, lang, 100.0, false, |ui| {
                let trailing_w = (width * 0.42).clamp(300.0, 460.0);
                let identity_w = (width - trailing_w - 28.0).max(260.0);
                ui.allocate_ui_with_layout(
                    egui::vec2(identity_w, 100.0),
                    Layout::top_down(if rtl { Align::Max } else { Align::Min }),
                    |ui| {
                        ui.set_width(identity_w);
                        app_identity(ui, p, lang);
                    },
                );
                ui.add_space(28.0);
                ui.allocate_ui_with_layout(
                    egui::vec2(trailing_w, 100.0),
                    Layout::top_down(if rtl { Align::Max } else { Align::Min }),
                    |ui| {
                        ui.set_width(trailing_w);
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
    super::reading_row(ui, lang, 88.0, false, |ui| {
        paint_logo(ui, p.accent_btn, 64.0);
        ui.add_space(14.0);
        ui.with_layout(Layout::top_down(align), |ui| {
            ui.spacing_mut().item_spacing.y = 3.0;
            super::reading_row(ui, lang, 32.0, false, |ui| {
                ui.spacing_mut().item_spacing.x = 8.0;
                ui.label(RichText::new("AD-DM").size(27.0).strong().color(p.text));
                egui::Frame::none()
                    .fill(with_alpha(p.accent, 22))
                    .rounding(20.0)
                    .inner_margin(Margin::symmetric(8.0, 1.0))
                    .show(ui, |ui| {
                        ui.label(
                            RichText::new(format!("v{}", env!("CARGO_PKG_VERSION")))
                                .size(10.5)
                                .color(p.muted),
                        );
                    });
            });
            ui.label(
                RichText::new("DR.AD · AD STUDIO")
                    .size(13.5)
                    .strong()
                    .color(p.accent),
            );
            ui.label(
                RichText::new(tr(
                    lang,
                    "Fast, native downloads for Windows.",
                    "تنزيلات سريعة وأصلية لنظام ويندوز.",
                ))
                .size(12.5)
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
        Status::Downloading { received, total } => {
            let percent = (received * 100).checked_div(*total).unwrap_or(0).min(100);
            (
                tr(
                    lang,
                    &format!("Downloading update · {percent}%"),
                    &format!("جارٍ تنزيل التحديث · {percent}%"),
                ),
                None,
            )
        }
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
        ui.hyperlink_to(tr(lang, "GitHub releases", "الإصدارات على GitHub"), RELEASES);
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
                        about_hero(ui, p, lang, |ui| {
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
                && identity.x - updates.x < 430.0
                && (updates.y - identity.y).abs() < 32.0,
            "identity {identity:?}, updates {updates:?}"
        );
        let (identity, updates) = positions(840.0, AppLanguage::English);
        assert!(updates.x > identity.x && (updates.y - identity.y).abs() < 32.0);
        let (identity, updates) = positions(620.0, AppLanguage::Arabic);
        assert!(updates.y > identity.y + 50.0);
    }

    #[test]
    fn about_sections_follow_the_same_order_at_each_width() {
        let p = crate::ui::theme::palette(crate::models::AppTheme::OledRed);
        for lang in [AppLanguage::Arabic, AppLanguage::English] {
            for width in [1080.0, 640.0] {
                let ctx = egui::Context::default();
                crate::ui::arabic::install_arabic_font(&ctx);
                let height = if width < 940.0 { 1400.0 } else { 900.0 };
                let output = ctx.run(
                    egui::RawInput {
                        screen_rect: Some(egui::Rect::from_min_size(
                            egui::Pos2::ZERO,
                            egui::vec2(width, height),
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
                    output
                        .shapes
                        .iter()
                        .find_map(|shape| match &shape.shape {
                            egui::Shape::Text(text) if text.galley.text() == label => {
                                Some(text.pos)
                            }
                            _ => None,
                        })
                        .unwrap_or_else(|| {
                            eprintln!("missing label: {label:?}");
                            panic!("missing label");
                        })
                };
                let identity = find("AD-DM");
                let privacy = find(&tr(lang, "Privacy & Security", "الخصوصية والأمان"));
                let stack = find(&tr(lang, "Core Stack", "التقنيات المستخدمة"));
                let shortcuts = find(&tr(lang, "Shortcuts", "الاختصارات"));
                let build = find(&tr(lang, "Build & system", "البناء والنظام"));
                let author = find("DR.AD · AD STUDIO");
                assert!(identity.y < author.y && author.y < privacy.y);
                assert!(privacy.y <= stack.y + 1.0);
                // Cards flow in two independent stacks, so each column keeps its
                // order while the columns themselves are free to drift by a few
                // pixels depending on how tall their first card is.
                assert!(shortcuts.y > privacy.y);
                assert!(build.y > stack.y);
                for technology in ["Rust", "eframe / egui", "Tokio", "Axum", "yt-dlp", "FFmpeg"] {
                    assert!(stack.y < find(technology).y);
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
