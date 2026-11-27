use eframe::egui::{self, Color32, RichText, Stroke};

use crate::extension_detect::{
    copy_extension_path, detect_extensions, open_browser_extensions_setup, open_extension_folder,
    ExtensionReport,
};
use crate::manager::DownloadManager;
use crate::models::{AppLanguage, AppSettings, AppTheme};
use crate::ui::arabic::tr;
use crate::ui::theme::{apply_theme, card_frame, palette, status_dot, with_alpha, Palette};

pub fn render_settings_view(
    ctx: &egui::Context,
    ui: &mut egui::Ui,
    p: Palette,
    settings: &mut AppSettings,
    manager: &DownloadManager,
    ext_report: &mut ExtensionReport,
    open_wizard: &mut bool,
) {
    let lang = settings.language;
    ui.label(RichText::new(tr(lang, "Settings", "الإعدادات")).size(22.0).strong().color(p.text));
    ui.add_space(10.0);

    let tab_id = egui::Id::new("ad_dm_settings_tab");
    let mut active_sec: u8 = ui.data_mut(|d| d.get_temp(tab_id).unwrap_or(0));

    ui.horizontal(|ui| {
        for (idx, en, ar) in [
            (0u8, "Appearance", "المظهر واللغة"),
            (1u8, "Downloads", "التحميلات"),
            (2u8, "Browser & Automation", "المتصفح والأتمتة"),
        ] {
            if chip(ui, p, &tr(lang, en, ar), active_sec == idx) {
                active_sec = idx;
                ui.data_mut(|d| d.insert_temp(tab_id, active_sec));
            }
        }
    });

    ui.add_space(14.0);

    let mut changed = false;

    egui::ScrollArea::vertical().show(ui, |ui| {
        if active_sec == 0 {
        section_card(
            ui,
            p,
            &tr(settings.language, "Appearance & Language", "المظهر واللغة"),
            &tr(settings.language, "Pick the look and language that suit you.", "اختر الثيم واللغة المناسبة لك."),
            |ui| {
                ui.horizontal(|ui| {
                    for (lang_val, label) in [
                        (AppLanguage::English, "English".to_string()),
                        (AppLanguage::Arabic, crate::ui::arabic::shape_arabic("العربية")),
                    ] {
                        if chip(ui, p, &label, settings.language == lang_val) {
                            settings.language = lang_val;
                            changed = true;
                        }
                    }
                });
                ui.add_space(10.0);
                ui.horizontal_wrapped(|ui| {
                for (theme_val, label) in [
                    (AppTheme::OledBlack, "OLED Black"),
                    (AppTheme::OledRed, "OLED Red"),
                    (AppTheme::LightFluent, "Light Fluent"),
                ] {
                    if theme_tile(ui, p, theme_val, label, settings.theme == theme_val) {
                        settings.theme = theme_val;
                        apply_theme(ctx, theme_val);
                        changed = true;
                    }
                }
            });
        });

        } else if active_sec == 1 {
        section_card(
            ui,
            p,
            &tr(lang, "Downloads", "التحميلات"),
            &tr(lang, "Where files go and how fast they download.", "مكان حفظ الملفات وسرعة التحميل."),
            |ui| {
                row_title(ui, p, &tr(lang, "Save folder", "مجلد الحفظ"), &tr(lang, "New downloads are saved here.", "يتم حفظ التحميلات الجديدة هنا."));
                ui.horizontal(|ui| {
                    let w = (ui.available_width() - 110.0).max(150.0);
                    egui::Frame::none()
                        .fill(p.input_bg)
                        .stroke(Stroke::new(1.0_f32, p.card_border))
                        .rounding(7.0)
                        .inner_margin(egui::Margin::symmetric(10.0, 7.0))
                        .show(ui, |ui| {
                            ui.set_width(w - 22.0);
                            ui.add(
                                egui::Label::new(RichText::new(&settings.download_dir).color(p.text))
                                    .wrap_mode(egui::TextWrapMode::Truncate),
                            );
                        });
                    if ui.button(tr(lang, "Browse", "استعراض")).clicked() {
                        settings.download_dir = manager.browse_folder();
                        changed = true;
                    }
                });

                divider(ui);

                row_title(ui, p, &tr(lang, "Default video quality", "جودة الفيديو الافتراضية"), &tr(lang, "Used when you paste a video link.", "تُستخدم تلقائياً عند لصق رابط فيديو."));
            egui::ComboBox::from_id_salt("set_qual_cb")
                .selected_text(crate::ui::arabic::localize_quality(lang, &settings.default_quality))
                .show_ui(ui, |ui| {
                    for opt in ["Best Available", "2160p (4K)", "1440p", "1080p", "720p"] {
                        let lbl = crate::ui::arabic::localize_quality(lang, opt);
                        if ui
                            .selectable_value(&mut settings.default_quality, opt.to_string(), lbl)
                            .clicked()
                        {
                            changed = true;
                        }
                    }
                });

            divider(ui);

            row_title(
                ui,
                p,
                &tr(lang, "Parallel fragments", "الاتصالات المتوازية"),
                &tr(
                    lang,
                    "More fragments can speed up large files, but use more bandwidth.",
                    "زيادة العدد تسرّع تحميل الملفات الكبيرة وتستهلك سرعة نت أعلى.",
                ),
            );
            if ui
                .add(egui::Slider::new(&mut settings.concurrent_fragments, 2..=16))
                .changed()
            {
                changed = true;
            }

            divider(ui);

            row_title(ui, p, &tr(lang, "MP3 bitrate", "جودة صوت MP3"), &tr(lang, "Audio quality when saving as MP3.", "جودة الصوت عند التحميل بصيغة MP3."));
            ui.horizontal(|ui| {
                for br in ["128K", "192K", "320K"] {
                    if chip(ui, p, br, settings.audio_bitrate == br) {
                        settings.audio_bitrate = br.to_string();
                        changed = true;
                    }
                }
            });
        });

        } else {
        section_card(
            ui,
            p,
            &tr(lang, "Automation", "الأتمتة والربط"),
            &tr(lang, "Save time with clipboard and browser integration.", "وفّر وقتك مع مراقبة الحافظة وإضافة المتصفح."),
            |ui| {
                if ui
                    .checkbox(
                        &mut settings.clipboard_monitor,
                        tr(
                            lang,
                            "Detect copied video links (YouTube, TikTok, X, Facebook)",
                            "التقاط روابط الفيديو المنسوخة تلقائياً (يوتيوب، تيك توك، X، فيسبوك)",
                        ),
                    )
                    .changed()
                {
                    changed = true;
                }

                divider(ui);

                row_title(
                    ui,
                    p,
                    &tr(lang, "Browser extension", "إضافة المتصفح"),
                    &tr(lang, "Send downloads from Chrome, Edge, or Brave to AD-DM.", "أرسل التحميلات مباشرة من Chrome أو Edge أو Brave إلى AD-DM."),
                );
                ui.horizontal(|ui| {
                    status_dot(ui, p.success);
                    ui.label(
                        RichText::new(tr(lang, "Listening on http://127.0.0.1:47890", "متصل ويعمل على البورت 47890"))
                            .size(12.5)
                            .color(p.text),
                    );
                });
                ui.add_space(6.0);

                let live_ext = manager.get_live_extension();
                let ext_dir = ext_report.ext_dir.clone();
                let mut rescan = false;

                if let Some((browser_name, ver)) = &live_ext {
                    ui.horizontal(|ui| {
                        status_dot(ui, p.success);
                        let en_live = format!("Extension active via {} (v{})", browser_name, ver);
                        let ar_live = format!("الإضافة متصلة ونشطة في {} (v{})", browser_name, ver);
                        ui.label(
                            RichText::new(tr(lang, &en_live, &ar_live))
                                .size(12.5)
                                .strong()
                                .color(p.success),
                        );
                    });
                    ui.add_space(4.0);
                }

                for browser in &ext_report.browsers {
                    if !browser.browser_found {
                        continue;
                    }
                    let is_live_match = live_ext
                        .as_ref()
                        .map(|(b, _)| b.eq_ignore_ascii_case(browser.name))
                        .unwrap_or(false);
                    let installed = browser.installed || is_live_match;
                    let enabled = (browser.installed && browser.enabled) || is_live_match;
                    ui.horizontal(|ui| {
                        let (dot_color, en_status, ar_status) = if installed && enabled {
                            (p.success, "Installed & enabled", "مثبتة ومفعّلة")
                        } else if installed {
                            (p.accent, "Installed (disabled)", "مثبتة (معطّلة)")
                        } else {
                            (p.muted, "Not installed", "غير مثبتة")
                        };
                        status_dot(ui, dot_color);
                        let en_line = format!("{}: {}", browser.name, en_status);
                        let ar_line = format!("{}: {}", browser.name, ar_status);
                        ui.label(
                            RichText::new(tr(lang, &en_line, &ar_line))
                                .size(12.5)
                                .color(p.text),
                        );
                        if !installed {
                            let en_btn = format!("Connect {}", browser.name);
                            let ar_btn = format!("ربط {}", browser.name);
                            if ui.small_button(tr(lang, &en_btn, &ar_btn)).clicked() {
                                let _ = open_browser_extensions_setup(browser, ext_dir.as_deref());
                                *open_wizard = true;
                            }
                        }
                    });
                }

                ui.add_space(6.0);
                ui.horizontal_wrapped(|ui| {
                    if ui.button(tr(lang, "Setup guide", "دليل الربط السريع")).clicked() {
                        *open_wizard = true;
                    }
                    if ui.button(tr(lang, "Re-check", "إعادة فحص")).clicked() {
                        rescan = true;
                    }
                    if ui.button(tr(lang, "Copy path", "نسخ المسار")).clicked() {
                        let _ = copy_extension_path(ext_dir.as_deref());
                    }
                    if ui.button(tr(lang, "Open folder", "فتح المجلد")).clicked() {
                        open_extension_folder(ext_dir.as_deref());
                    }
                });
                if rescan {
                    *ext_report = detect_extensions();
                }
            },
        );
        }
    });

    if changed {
        manager.save_settings(settings.clone());
    }
}

fn section_card(
    ui: &mut egui::Ui,
    p: Palette,
    title: &str,
    subtitle: &str,
    body: impl FnOnce(&mut egui::Ui),
) {
    card_frame(p).show(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.label(RichText::new(title).size(15.0).strong().color(p.text));
        ui.label(RichText::new(subtitle).size(12.0).color(p.muted));
        ui.add_space(12.0);
        body(ui);
    });
}

fn row_title(ui: &mut egui::Ui, p: Palette, title: &str, hint: &str) {
    ui.label(RichText::new(title).size(13.5).strong().color(p.text));
    ui.label(RichText::new(hint).size(12.0).color(p.muted));
    ui.add_space(4.0);
}

fn divider(ui: &mut egui::Ui) {
    ui.add_space(8.0);
    ui.separator();
    ui.add_space(8.0);
}

fn chip(ui: &mut egui::Ui, p: Palette, label: &str, selected: bool) -> bool {
    let (fill, stroke, color) = if selected {
        (with_alpha(p.accent, 30), Stroke::new(1.0_f32, p.accent), p.accent)
    } else {
        (Color32::TRANSPARENT, Stroke::new(1.0_f32, p.card_border), p.muted)
    };
    ui.add(
        egui::Button::new(RichText::new(label).size(12.5).color(color))
            .fill(fill)
            .stroke(stroke)
            .rounding(16.0),
    )
    .clicked()
}

fn theme_tile(ui: &mut egui::Ui, p: Palette, theme: AppTheme, label: &str, selected: bool) -> bool {
    let tp = palette(theme);
    let mut clicked = false;

    ui.vertical(|ui| {
        ui.spacing_mut().item_spacing.y = 5.0;
        let (rect, resp) = ui.allocate_exact_size(egui::vec2(148.0, 92.0), egui::Sense::click());
        let painter = ui.painter();

        painter.rect_filled(rect, 9.0, tp.bg);

        let side = egui::Rect::from_min_max(
            egui::pos2(rect.left() + 1.0, rect.top() + 1.0),
            egui::pos2(rect.left() + 38.0, rect.bottom() - 1.0),
        );
        painter.rect_filled(
            side,
            egui::Rounding { nw: 8.0, ne: 0.0, sw: 8.0, se: 0.0 },
            tp.sidebar,
        );
        for i in 0..3 {
            let y = side.top() + 22.0 + i as f32 * 12.0;
            let w = if i == 0 { 22.0 } else { 16.0 };
            let col = if i == 0 { tp.accent } else { with_alpha(tp.muted, 90) };
            painter.rect_filled(
                egui::Rect::from_min_size(egui::pos2(side.left() + 8.0, y), egui::vec2(w, 4.0)),
                2.0,
                col,
            );
        }
        painter.rect_filled(
            egui::Rect::from_min_size(egui::pos2(side.left() + 8.0, side.top() + 7.0), egui::vec2(10.0, 10.0)),
            3.0,
            tp.accent_btn,
        );

        for i in 0..2 {
            let top = rect.top() + 14.0 + i as f32 * 36.0;
            let card = egui::Rect::from_min_max(
                egui::pos2(rect.left() + 46.0, top),
                egui::pos2(rect.right() - 8.0, top + 30.0),
            );
            painter.rect_filled(card, 5.0, tp.card);
            painter.rect_stroke(card, 5.0, Stroke::new(1.0_f32, tp.card_border));
            painter.rect_filled(
                egui::Rect::from_min_size(egui::pos2(card.left() + 6.0, card.top() + 7.0), egui::vec2(34.0, 4.0)),
                2.0,
                with_alpha(tp.text, 150),
            );
            let track = egui::Rect::from_min_size(
                egui::pos2(card.left() + 6.0, card.bottom() - 11.0),
                egui::vec2(card.width() - 12.0, 4.0),
            );
            painter.rect_filled(track, 2.0, with_alpha(tp.muted, 50));
            let fill_w = track.width() * if i == 0 { 0.65 } else { 1.0 };
            painter.rect_filled(
                egui::Rect::from_min_size(track.min, egui::vec2(fill_w, 4.0)),
                2.0,
                if i == 0 { tp.accent } else { tp.success },
            );
        }

        let (w, c) = if selected {
            (2.0_f32, p.accent)
        } else if resp.hovered() {
            (1.5_f32, with_alpha(p.accent, 130))
        } else {
            (1.0_f32, p.card_border)
        };
        painter.rect_stroke(rect, 9.0, Stroke::new(w, c));

        if resp.hovered() {
            ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
        }
        if resp.clicked() {
            clicked = true;
        }

        ui.label(
            RichText::new(label)
                .size(12.0)
                .strong()
                .color(if selected { p.accent } else { p.muted }),
        );
    });

    ui.add_space(6.0);
    clicked
}
