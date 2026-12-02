use eframe::egui::{self, Align, FontId, Layout, Margin, RichText, Sense, Shape, Stroke, Vec2};

use crate::browser_session::CookieBrowser;
use crate::categories::{valid_component, Category};
use crate::extension_detect::{
    copy_extension_path, detect_extensions, open_browser_extensions_setup, open_extension_folder,
    ExtensionReport,
};
use crate::manager::DownloadManager;
use crate::models::{AppLanguage, AppSettings, AppTheme, MAX_SPEED_LIMIT_KIB};
use crate::network_settings::{self, ProxyMode};
use crate::ui::arabic::{localize_quality, shape_arabic, tr};
use crate::ui::theme::{
    apply_theme, ghost_button, mix, paint_icon, palette, segmented, status_dot, with_alpha, Icon,
    Palette,
};

#[derive(Clone, Copy, Default, PartialEq, Eq)]
enum SettingsSection {
    #[default]
    General,
    Downloads,
    Queue,
    Connections,
}

const RAIL_WIDTH: f32 = 236.0;
const PAIR_MIN_WIDTH: f32 = 1120.0;

#[derive(Clone, Copy)]
struct SectionInfo {
    section: SettingsSection,
    icon: Icon,
    en: &'static str,
    ar: &'static str,
    desc_en: &'static str,
    desc_ar: &'static str,
}

const SECTIONS: [SectionInfo; 4] = [
    SectionInfo {
        section: SettingsSection::General,
        icon: Icon::Grid,
        en: "General",
        ar: "عام",
        desc_en: "Language, theme & startup",
        desc_ar: "اللغة والمظهر وبدء التشغيل",
    },
    SectionInfo {
        section: SettingsSection::Downloads,
        icon: Icon::Download,
        en: "Downloads",
        ar: "التحميلات",
        desc_en: "Destination, speed & media",
        desc_ar: "مكان الحفظ والسرعة والوسائط",
    },
    SectionInfo {
        section: SettingsSection::Queue,
        icon: Icon::Clock,
        en: "Queue & history",
        ar: "القائمة والسجل",
        desc_en: "Schedules & retention",
        desc_ar: "الجدولة والاحتفاظ بالسجل",
    },
    SectionInfo {
        section: SettingsSection::Connections,
        icon: Icon::Globe,
        en: "Connections",
        ar: "الاتصالات",
        desc_en: "Network & browser bridge",
        desc_ar: "الشبكة وجسر المتصفح",
    },
];

fn section_info(section: SettingsSection) -> SectionInfo {
    SECTIONS
        .iter()
        .copied()
        .find(|info| info.section == section)
        .unwrap_or(SECTIONS[0])
}

pub fn render_settings_view(
    ctx: &egui::Context,
    ui: &mut egui::Ui,
    p: Palette,
    settings: &mut AppSettings,
    manager: &DownloadManager,
    ext_report: &mut ExtensionReport,
    open_wizard: &mut bool,
) -> bool {
    let lang = settings.language;
    ui.data_mut(|data| data.insert_temp(egui::Id::new("settings_language"), lang));
    ui.spacing_mut().scroll = egui::style::ScrollStyle::solid();

    let saved_id = egui::Id::new("settings_saved_at");
    let now = ui.input(|i| i.time);
    settings_heading(ui, p, lang, now, saved_id);
    ui.add_space(4.0);

    let section_id = egui::Id::new("settings_section");
    let mut section: SettingsSection = ui.data(|data| data.get_temp(section_id).unwrap_or_default());
    let wide = ui.available_width() >= 900.0;
    let mut changed = false;
    let mut rescan = false;

    if wide {
        ui.add_space(2.0);
        let height = ui.available_height().max(220.0);
        let rtl = lang == AppLanguage::Arabic;
        let order = if rtl {
            Layout::right_to_left(Align::Min)
        } else {
            Layout::left_to_right(Align::Min)
        };
        ui.with_layout(order, |ui| {
            settings_rail(ui, p, lang, &mut section, height);
            ui.add_space(20.0);
            let content_width = ui.available_width();
            ui.allocate_ui_with_layout(
                egui::vec2(content_width, height),
                Layout::top_down(if lang == AppLanguage::Arabic {
                    Align::Max
                } else {
                    Align::Min
                }),
                |ui| {
                    ui.set_width(content_width);
                    egui::ScrollArea::vertical()
                        .id_salt(("settings_scroll", section as u8))
                        .auto_shrink([false, false])
                        .show(ui, |ui| {
                            ui.set_width(ui.available_width());
                            ui.spacing_mut().item_spacing.y = 8.0;
                            section_intro(ui, p, lang, section);
                            changed |= settings_body(
                                ctx,
                                ui,
                                p,
                                settings,
                                manager,
                                ext_report,
                                open_wizard,
                                section,
                                &mut rescan,
                            );
                            ui.add_space(8.0);
                        });
                },
            );
        });
    } else {
        settings_tabs(ui, p, lang, &mut section);
        ui.add_space(8.0);
        egui::ScrollArea::vertical()
            .id_salt(("settings_scroll", section as u8))
            .auto_shrink([false, false])
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.spacing_mut().item_spacing.y = 8.0;
                section_intro(ui, p, lang, section);
                changed |= settings_body(
                    ctx,
                    ui,
                    p,
                    settings,
                    manager,
                    ext_report,
                    open_wizard,
                    section,
                    &mut rescan,
                );
                ui.add_space(8.0);
            });
    }
    ui.data_mut(|data| data.insert_temp(section_id, section));

    if rescan {
        *ext_report = detect_extensions();
    }
    // Persisting is debounced by the caller (see `AdDmApp::settings_dirty`), so dragging a
    // slider or typing in a field does not write the settings file on every frame/keystroke.
    if changed {
        let t = ui.input(|i| i.time);
        ui.data_mut(|d| d.insert_temp(saved_id, t));
        ui.ctx().request_repaint();
    }
    changed
}

fn settings_heading(
    ui: &mut egui::Ui,
    p: Palette,
    lang: AppLanguage,
    now: f64,
    saved_id: egui::Id,
) {
    let rtl = lang == AppLanguage::Arabic;
    let align = if rtl { Align::Max } else { Align::Min };
    super::reading_row(ui, lang, 48.0, true, |ui| {
        ui.with_layout(Layout::top_down(align), |ui| {
            ui.spacing_mut().item_spacing.y = 2.0;
            ui.label(
                RichText::new(tr(lang, "Settings", "الإعدادات"))
                    .size(25.0)
                    .strong()
                    .color(p.text),
            );
            ui.label(
                RichText::new(tr(
                    lang,
                    "Shape AD-DM around the way you work.",
                    "اضبط AD-DM ليطابق طريقة عملك.",
                ))
                .size(12.5)
                .color(p.muted),
            );
        });
        let trailing = if rtl {
            Layout::left_to_right(Align::Center)
        } else {
            Layout::right_to_left(Align::Center)
        };
        ui.with_layout(trailing, |ui| {
            let saved_at: Option<f64> = ui.data(|d| d.get_temp(saved_id));
            let Some(at) = saved_at else { return };
            let age = (now - at) as f32;
            if age >= 2.2 {
                return;
            }
            let fade = if age < 1.4 {
                1.0
            } else {
                1.0 - (age - 1.4) / 0.8
            };
            let a = (fade.clamp(0.0, 1.0) * 255.0) as u8;
            egui::Frame::none()
                .fill(with_alpha(p.success, (a as f32 * 0.10) as u8))
                .rounding(20.0)
                .inner_margin(Margin::symmetric(10.0, 5.0))
                .show(ui, |ui| {
                    ui.spacing_mut().item_spacing.x = 6.0;
                    status_dot(ui, with_alpha(p.success, a));
                    ui.label(
                        RichText::new(tr(lang, "Saved", "تم الحفظ"))
                            .size(12.0)
                            .color(with_alpha(p.success, a)),
                    );
                });
            ui.ctx().request_repaint();
        });
    });
}

fn settings_rail(
    ui: &mut egui::Ui,
    p: Palette,
    lang: AppLanguage,
    section: &mut SettingsSection,
    height: f32,
) {
    let align = if lang == AppLanguage::Arabic {
        Align::Max
    } else {
        Align::Min
    };
    let (rect, _) = ui.allocate_exact_size(egui::vec2(RAIL_WIDTH, height), Sense::hover());
    ui.painter().rect_filled(rect, 14.0, p.card);
    let inner = rect.shrink2(Vec2::new(10.0, 14.0));
    let mut rail = ui.new_child(
        egui::UiBuilder::new()
            .max_rect(inner)
            .layout(Layout::top_down(align)),
    );
    rail.set_width(inner.width());
    rail.spacing_mut().item_spacing.y = 4.0;
    rail.add_space(4.0);
    rail.label(
        RichText::new(tr(lang, "SECTIONS", "الأقسام"))
            .size(10.5)
            .color(with_alpha(p.muted, 190))
            .strong(),
    );
    rail.add_space(6.0);
    for info in SECTIONS {
        if rail_item(&mut rail, p, lang, info, *section == info.section) {
            *section = info.section;
        }
    }

    let hint = tr(
        lang,
        "Changes save automatically.",
        "تُحفظ التغييرات تلقائياً.",
    );
    let used = rail.min_rect().height();
    let free = (inner.height() - used - 34.0).max(8.0);
    rail.add_space(free);
    rail.scope(|ui| {
        ui.set_width(ui.available_width());
        egui::Frame::none()
            .fill(with_alpha(p.muted, 12))
            .rounding(9.0)
            .inner_margin(Margin::symmetric(9.0, 8.0))
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.spacing_mut().item_spacing.x = 6.0;
                super::reading_row(ui, lang, 16.0, true, |ui| {
                    status_dot(ui, p.success);
                    ui.label(RichText::new(hint).size(11.5).color(p.muted));
                });
            });
    });
}

fn rail_item(
    ui: &mut egui::Ui,
    p: Palette,
    lang: AppLanguage,
    info: SectionInfo,
    selected: bool,
) -> bool {
    let rtl = lang == AppLanguage::Arabic;
    let align = if rtl { Align::Max } else { Align::Min };
    let width = ui.available_width();
    let (rect, resp) = ui.allocate_exact_size(egui::vec2(width, 54.0), Sense::click());
    resp.widget_info(|| {
        egui::WidgetInfo::selected(
            egui::WidgetType::SelectableLabel,
            true,
            selected,
            tr(lang, info.en, info.ar),
        )
    });
    if resp.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    let t = ui
        .ctx()
        .animate_bool_with_time(resp.id.with("selected"), selected, 0.15);
    let hover = ui
        .ctx()
        .animate_bool_with_time(resp.id.with("hover"), resp.hovered() || resp.has_focus(), 0.12);
    let fill = mix(p.card, p.accent, 0.055 * hover.max(t));
    ui.painter().rect_filled(rect, 10.0, fill);

    let inner = rect.shrink2(Vec2::new(12.0, 7.0));
    let mut item = ui.new_child(
        egui::UiBuilder::new()
            .max_rect(inner)
            .layout(super::reading_order(lang)),
    );
    item.spacing_mut().item_spacing.x = 10.0;
    let (icon_rect, _) = item.allocate_exact_size(Vec2::splat(18.0), Sense::hover());
    let icon_tint = mix(p.muted, p.accent, t.max(hover * 0.6));
    item.painter().rect_filled(
        icon_rect.expand(5.0),
        7.0,
        with_alpha(icon_tint, (20.0 + 26.0 * t) as u8),
    );
    paint_icon(item.painter(), info.icon, icon_rect.center(), 6.5, icon_tint);
    item.with_layout(Layout::top_down(align), |ui| {
        ui.spacing_mut().item_spacing.y = 1.0;
        ui.label(
            RichText::new(tr(lang, info.en, info.ar))
                .size(13.5)
                .strong()
                .color(mix(p.muted, p.text, t.max(0.35))),
        );
        ui.label(
            RichText::new(tr(lang, info.desc_en, info.desc_ar))
                .size(11.0)
                .color(with_alpha(p.muted, 210)),
        );
    });

    if selected {
        let x = if rtl {
            rect.right() - 2.0
        } else {
            rect.left() + 2.0
        };
        let bar = egui::Rect::from_min_max(
            egui::pos2(x - 1.5, rect.top() + 12.0),
            egui::pos2(x + 1.5, rect.bottom() - 12.0),
        );
        ui.painter().rect_filled(bar, 1.5, p.accent);
    }
    resp.clicked()
}

fn settings_tabs(ui: &mut egui::Ui, p: Palette, lang: AppLanguage, section: &mut SettingsSection) {
    super::reading_row(ui, lang, 36.0, true, |ui| {
        ui.spacing_mut().item_spacing.x = 6.0;
        for info in SECTIONS {
            let selected = *section == info.section;
            if pill_tab(ui, p, &tr(lang, info.en, info.ar), selected) {
                *section = info.section;
            }
        }
    });
}

fn pill_tab(ui: &mut egui::Ui, p: Palette, label: &str, selected: bool) -> bool {
    let font = FontId::proportional(13.0);
    let width = ui
        .painter()
        .layout_no_wrap(label.to_owned(), font.clone(), p.text)
        .size()
        .x
        + 30.0;
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(width, 32.0), Sense::click());
    resp.widget_info(|| {
        egui::WidgetInfo::selected(egui::WidgetType::SelectableLabel, true, selected, label)
    });
    let hover = ui
        .ctx()
        .animate_bool_with_time(resp.id.with("hover"), resp.hovered() || resp.has_focus(), 0.12);
    let fill = if selected {
        with_alpha(p.accent, 30)
    } else {
        mix(p.card, p.text, 0.05 * hover)
    };
    ui.painter().rect_filled(rect, 9.0, fill);
    if selected {
        ui.painter()
            .rect_stroke(rect, 9.0, Stroke::new(1.0_f32, with_alpha(p.accent, 130)));
    }
    ui.painter().text(
        rect.center(),
        egui::Align2::CENTER_CENTER,
        label,
        font,
        if selected {
            p.text
        } else {
            mix(p.muted, p.text, hover * 0.6)
        },
    );
    if resp.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    resp.clicked()
}

fn section_intro(ui: &mut egui::Ui, p: Palette, lang: AppLanguage, section: SettingsSection) {
    let info = section_info(section);
    super::reading_row(ui, lang, 26.0, false, |ui| {
        let (rect, _) = ui.allocate_exact_size(Vec2::splat(20.0), Sense::hover());
        paint_icon(ui.painter(), info.icon, rect.center(), 6.0, p.accent);
        ui.add_space(8.0);
        ui.label(
            RichText::new(tr(lang, info.en, info.ar))
                .size(18.0)
                .strong()
                .color(p.text),
        );
    });
    ui.add_space(4.0);
}

fn settings_body(
    ctx: &egui::Context,
    ui: &mut egui::Ui,
    p: Palette,
    settings: &mut AppSettings,
    manager: &DownloadManager,
    ext_report: &mut ExtensionReport,
    open_wizard: &mut bool,
    section: SettingsSection,
    rescan: &mut bool,
) -> bool {
    let lang = settings.language;
    let pair = ui.available_width() >= PAIR_MIN_WIDTH;
    let mut changed = false;

    match section {
        SettingsSection::General => {
            if pair {
                super::columns(ui, lang, 16.0, |left, right| {
                    changed |= appearance_group(left, p, lang, settings, ctx);
                    #[cfg(windows)]
                    {
                        changed |= startup_settings(right, p, lang, settings);
                    }
                    #[cfg(not(windows))]
                    let _ = right;
                });
            } else {
                changed |= appearance_group(ui, p, lang, settings, ctx);
                ui.add_space(10.0);
                #[cfg(windows)]
                {
                    changed |= startup_settings(ui, p, lang, settings);
                }
            }
        }
        SettingsSection::Downloads => {
            if pair {
                super::columns(ui, lang, 16.0, |left, right| {
                    changed |= save_group(left, p, lang, settings, manager);
                    changed |= transfer_group(right, p, lang, settings);
                });
                ui.add_space(10.0);
                super::columns(ui, lang, 16.0, |left, right| {
                    changed |= media_group(left, p, lang, settings);
                    #[cfg(windows)]
                    {
                        changed |= ytdlp_group(ctx, right, p, lang);
                    }
                    #[cfg(not(windows))]
                    let _ = right;
                });
            } else {
                changed |= save_group(ui, p, lang, settings, manager);
                ui.add_space(10.0);
                changed |= transfer_group(ui, p, lang, settings);
                ui.add_space(10.0);
                changed |= media_group(ui, p, lang, settings);
                ui.add_space(10.0);
                #[cfg(windows)]
                {
                    changed |= ytdlp_group(ctx, ui, p, lang);
                    ui.add_space(10.0);
                }
            }
            if settings.auto_categorize {
                ui.add_space(2.0);
                changed |= category_group(ui, p, lang, settings);
            }
        }
        SettingsSection::Queue => {
            if pair {
                super::columns(ui, lang, 16.0, |left, right| {
                    changed |= schedule_settings(left, p, lang, &mut settings.schedule);
                    changed |= history_group(right, p, lang, settings);
                });
            } else {
                changed |= schedule_settings(ui, p, lang, &mut settings.schedule);
                ui.add_space(10.0);
                changed |= history_group(ui, p, lang, settings);
            }
        }
        SettingsSection::Connections => {
            let live_ext = manager.get_live_extension();
            if pair {
                super::columns(ui, lang, 16.0, |left, right| {
                    changed |= network_settings(left, p, lang, settings);
                    changed |= browser_group(
                        right,
                        p,
                        lang,
                        settings,
                        ext_report,
                        open_wizard,
                        rescan,
                        &live_ext,
                    );
                });
            } else {
                changed |= network_settings(ui, p, lang, settings);
                ui.add_space(10.0);
                changed |= browser_group(
                    ui,
                    p,
                    lang,
                    settings,
                    ext_report,
                    open_wizard,
                    rescan,
                    &live_ext,
                );
            }
        }
    }
    changed
}

fn appearance_group(
    ui: &mut egui::Ui,
    p: Palette,
    lang: AppLanguage,
    settings: &mut AppSettings,
    ctx: &egui::Context,
) -> bool {
    let mut changed = false;
    group(
        ui,
        p,
        Icon::Grid,
        &tr(lang, "Appearance", "المظهر"),
        |ui| {
            row(ui, p, &tr(lang, "Language", "اللغة"), "", false, |ui| {
                ui.allocate_ui_with_layout(
                    Vec2::new(220.0, 38.0),
                    Layout::left_to_right(Align::Center),
                    |ui| {
                        let mut value = settings.language;
                        segmented(
                            ui,
                            p,
                            &mut value,
                            &[
                                (AppLanguage::English, "English".to_string()),
                                (AppLanguage::Arabic, shape_arabic("العربية")),
                            ],
                        );
                        if value != settings.language {
                            settings.language = value;
                            changed = true;
                        }
                    },
                );
            });

            ui.add_space(8.0);
            super::reading_row(ui, lang, 22.0, false, |ui| {
                ui.label(
                    RichText::new(tr(lang, "Color theme", "نمط الألوان"))
                        .size(13.5)
                        .strong()
                        .color(p.text),
                );
            });
            ui.add_space(4.0);
            super::reading_row(ui, lang, 116.0, true, |ui| {
                ui.spacing_mut().item_spacing = Vec2::new(12.0, 8.0);
                for (theme_val, en, ar) in [
                    (AppTheme::OledBlack, "Dark", "داكن"),
                    (AppTheme::OledRed, "Black & red", "أسود بلمسات حمراء"),
                    (AppTheme::LightFluent, "Light", "فاتح"),
                ] {
                    let label = tr(lang, en, ar);
                    let picked = ui
                        .allocate_ui_with_layout(
                            Vec2::new(150.0, 116.0),
                            Layout::top_down(Align::Center),
                            |ui| theme_tile(ui, p, theme_val, &label, settings.theme == theme_val),
                        )
                        .inner;
                    if picked {
                        settings.theme = theme_val;
                        apply_theme(ctx, theme_val);
                        changed = true;
                    }
                }
            });
            ui.add_space(5.0);
        },
    );
    changed
}

fn save_group(
    ui: &mut egui::Ui,
    p: Palette,
    lang: AppLanguage,
    settings: &mut AppSettings,
    manager: &DownloadManager,
) -> bool {
    let mut changed = false;
    group(
        ui,
        p,
        Icon::Folder,
        &tr(lang, "Save location", "مكان الحفظ"),
        |ui| {
            row(
                ui,
                p,
                &tr(lang, "Save folder", "مجلد الحفظ"),
                &tr(
                    lang,
                    "New downloads are saved here.",
                    "يتم حفظ التحميلات الجديدة هنا.",
                ),
                false,
                |ui| {
                    if ghost_button(ui, p, &tr(lang, "Browse", "استعراض"), Vec2::new(90.0, 30.0), true)
                        .clicked()
                    {
                        settings.download_dir = manager.browse_folder();
                        changed = true;
                    }
                    egui::Frame::none()
                        .fill(p.input_bg)
                        .rounding(6.0)
                        .inner_margin(Margin::symmetric(10.0, 6.0))
                        .show(ui, |ui| {
                            ui.set_width(190.0);
                            ui.add(
                                egui::Label::new(
                                    RichText::new(&settings.download_dir)
                                        .size(12.5)
                                        .color(p.text),
                                )
                                .wrap_mode(egui::TextWrapMode::Truncate),
                            );
                        });
                },
            );

            row(
                ui,
                p,
                &tr(lang, "Categorize downloads", "تصنيف التحميلات"),
                &tr(
                    lang,
                    "Save new downloads in subfolders by file type.",
                    "احفظ التحميلات الجديدة في مجلدات فرعية حسب نوع الملف.",
                ),
                true,
                |ui| changed |= toggle(ui, p, &mut settings.auto_categorize),
            );
        },
    );
    changed
}

fn category_group(
    ui: &mut egui::Ui,
    p: Palette,
    lang: AppLanguage,
    settings: &mut AppSettings,
) -> bool {
    let mut changed = false;
    group(
        ui,
        p,
        Icon::Folder,
        &tr(lang, "Category folders", "مجلدات التصنيف"),
        |ui| {
            for category in Category::ALL {
                let (en, ar) = category.labels();
                let name = &mut settings.category_names[category as usize];
                let hint = if valid_component(name.trim()) {
                    String::new()
                } else {
                    tr(
                        lang,
                        "Using the default folder until the name is valid.",
                        "يُستخدم المجلد الافتراضي حتى يصبح الاسم صالحاً.",
                    )
                };
                row(ui, p, &tr(lang, en, ar), &hint, false, |ui| {
                    changed |= ui
                        .add(
                            egui::TextEdit::singleline(name)
                                .id_salt(("download_category", category as usize))
                                .desired_width(160.0),
                        )
                        .changed();
                });
            }
        },
    );
    changed
}

fn transfer_group(
    ui: &mut egui::Ui,
    p: Palette,
    lang: AppLanguage,
    settings: &mut AppSettings,
) -> bool {
    let mut changed = false;
    group(
        ui,
        p,
        Icon::Bolt,
        &tr(lang, "Speed & connections", "السرعة والاتصالات"),
        |ui| {
            row(
                ui,
                p,
                &tr(lang, "Concurrent downloads", "التحميلات المتزامنة"),
                &tr(
                    lang,
                    "Maximum number of downloads running at once.",
                    "الحد الأقصى للتحميلات التي تعمل في الوقت نفسه.",
                ),
                false,
                |ui| {
                    ui.spacing_mut().slider_width = 150.0;
                    changed |= ui
                        .add(egui::Slider::new(&mut settings.max_concurrent, 1..=8))
                        .changed();
                },
            );

            row(
                ui,
                p,
                &tr(lang, "Parallel fragments", "الاتصالات المتوازية"),
                &tr(
                    lang,
                    "More fragments can speed up large files but use more bandwidth.",
                    "زيادة العدد تسرّع الملفات الكبيرة وتستهلك سرعة نت أعلى.",
                ),
                false,
                |ui| {
                    ui.spacing_mut().slider_width = 150.0;
                    if ui
                        .add(egui::Slider::new(
                            &mut settings.concurrent_fragments,
                            2..=16,
                        ))
                        .changed()
                    {
                        changed = true;
                    }
                },
            );

            row(
                ui,
                p,
                &tr(lang, "Enable global speed limit", "تفعيل حد السرعة العام"),
                &tr(
                    lang,
                    "Applies when downloads start or resume.",
                    "يُطبّق عند بدء التحميلات أو استئنافها.",
                ),
                false,
                |ui| changed |= toggle(ui, p, &mut settings.speed_limit_enabled),
            );

            row(
                ui,
                p,
                &tr(
                    lang,
                    "Global speed limit (KB/s)",
                    "حد السرعة العام (كيلوبايت/ث)",
                ),
                &tr(
                    lang,
                    "Shared across download slots. Enter 0 for unlimited.",
                    "يُقسّم على خانات التحميل. أدخل 0 لسرعة غير محدودة.",
                ),
                true,
                |ui| {
                    changed |= ui
                        .add(
                            egui::DragValue::new(&mut settings.speed_limit_kib)
                                .range(0..=MAX_SPEED_LIMIT_KIB),
                        )
                        .changed();
                },
            );
        },
    );
    changed
}

fn media_group(
    ui: &mut egui::Ui,
    p: Palette,
    lang: AppLanguage,
    settings: &mut AppSettings,
) -> bool {
    let mut changed = false;
    group(
        ui,
        p,
        Icon::Video,
        &tr(lang, "Media & alerts", "الوسائط والتنبيهات"),
        |ui| {
            row(
                ui,
                p,
                &tr(lang, "Default video quality", "جودة الفيديو الافتراضية"),
                &tr(
                    lang,
                    "Used when you paste a video link.",
                    "تُستخدم تلقائياً عند لصق رابط فيديو.",
                ),
                false,
                |ui| {
                    egui::ComboBox::from_id_salt("set_qual_cb")
                        .width(150.0)
                        .selected_text(localize_quality(lang, &settings.default_quality))
                        .show_ui(ui, |ui| {
                            for opt in
                                ["Best Available", "2160p (4K)", "1440p", "1080p", "720p"]
                            {
                                if ui
                                    .selectable_value(
                                        &mut settings.default_quality,
                                        opt.to_string(),
                                        localize_quality(lang, opt),
                                    )
                                    .clicked()
                                {
                                    changed = true;
                                }
                            }
                        });
                },
            );

            row(
                ui,
                p,
                &tr(lang, "AD-DM notifications", "إشعارات AD-DM"),
                &tr(
                    lang,
                    "Show short notifications inside the app.",
                    "اعرض إشعارات مختصرة داخل التطبيق.",
                ),
                false,
                |ui| changed |= toggle(ui, p, &mut settings.download_notifications),
            );

            row(
                ui,
                p,
                &tr(lang, "Download completion window", "نافذة اكتمال التنزيل"),
                &tr(
                    lang,
                    "Show the completed file with options to open it or its folder.",
                    "اعرض الملف المكتمل مع خيارات لفتحه أو فتح مجلد الحفظ.",
                ),
                false,
                |ui| changed |= toggle(ui, p, &mut settings.download_completion_popup),
            );

            row(
                ui,
                p,
                &tr(lang, "MP3 bitrate", "جودة الصوت المضغوط"),
                &tr(
                    lang,
                    "Audio quality when saving as MP3.",
                    "جودة الصوت عند تنزيله بصيغة إم بي ٣.",
                ),
                !cfg!(windows),
                |ui| {
                    ui.allocate_ui(Vec2::new(230.0, 36.0), |ui| {
                        let options = ["128K", "192K", "320K"];
                        let mut idx = options
                            .iter()
                            .position(|b| *b == settings.audio_bitrate)
                            .unwrap_or(1);
                        let before = idx;
                        segmented(
                            ui,
                            p,
                            &mut idx,
                            &[
                                (0usize, options[0].to_string()),
                                (1usize, options[1].to_string()),
                                (2usize, options[2].to_string()),
                            ],
                        );
                        if idx != before {
                            settings.audio_bitrate = options[idx].to_string();
                            changed = true;
                        }
                    });
                },
            );

            #[cfg(windows)]
            row(
                ui,
                p,
                &tr(lang, "After downloads finish", "بعد اكتمال التحميلات"),
                &tr(
                    lang,
                    "Default action when the queue finishes successfully.",
                    "الإجراء الافتراضي عند اكتمال قائمة التحميل بنجاح.",
                ),
                true,
                |ui| {
                    let before = settings.after_completion;
                    egui::ComboBox::from_id_salt("default_completion_action")
                        .selected_text(super::completion_ui::action_label(lang, before))
                        .show_ui(ui, |ui| {
                            for action in crate::models::CompletionAction::ALL {
                                ui.selectable_value(
                                    &mut settings.after_completion,
                                    action,
                                    super::completion_ui::action_label(lang, action),
                                );
                            }
                        });
                    changed |= before != settings.after_completion;
                },
            );
        },
    );
    changed
}

#[cfg(windows)]
fn ytdlp_group(
    ctx: &egui::Context,
    ui: &mut egui::Ui,
    p: Palette,
    lang: AppLanguage,
) -> bool {
    let updater = crate::ytdlp_update::Updater::get(ctx);
    let state = updater.snapshot();
    let hint = ytdlp_status(lang, &state);
    let can_update = !state.status.busy();
    group(
        ui,
        p,
        Icon::Program,
        &tr(lang, "Media engine", "محرّك الوسائط"),
        |ui| {
            row(
                ui,
                p,
                &tr(lang, "yt-dlp", "أداة تنزيل الوسائط"),
                &hint,
                true,
                |ui| {
                    if ghost_button(
                        ui,
                        p,
                        &tr(
                            lang,
                            "Update yt-dlp",
                            "تحديث أداة تنزيل الوسائط",
                        ),
                        Vec2::new(124.0, 30.0),
                        can_update,
                    )
                    .clicked()
                        && can_update
                    {
                        updater.start(ctx);
                    }
                },
            );
        },
    );
    false
}

fn history_group(
    ui: &mut egui::Ui,
    p: Palette,
    lang: AppLanguage,
    settings: &mut AppSettings,
) -> bool {
    let mut changed = false;
    group(
        ui,
        p,
        Icon::Clock,
        &tr(lang, "Download history", "سجل التحميلات"),
        |ui| {
            row(
                ui,
                p,
                &tr(lang, "Maximum history records", "الحد الأقصى لسجلات التحميل"),
                &tr(
                    lang,
                    "Older records are removed when the limit is reached.",
                    "تُزال السجلات الأقدم عند بلوغ الحد.",
                ),
                true,
                |ui| {
                    let draft_id = egui::Id::new("history_limit_draft");
                    let mut draft = ui
                        .data(|data| data.get_temp::<u32>(draft_id))
                        .unwrap_or(settings.history_limit);
                    let apply = ghost_button(
                        ui,
                        p,
                        &tr(lang, "Apply", "تطبيق"),
                        Vec2::new(76.0, 30.0),
                        draft != settings.history_limit,
                    )
                    .clicked();
                    ui.add(
                        egui::DragValue::new(&mut draft)
                            .range(1..=crate::models::MAX_HISTORY_LIMIT),
                    );
                    if apply && draft != settings.history_limit {
                        settings.history_limit = draft;
                        changed = true;
                    }
                    ui.data_mut(|data| data.insert_temp(draft_id, draft));
                },
            );
        },
    );
    changed
}

fn browser_group(
    ui: &mut egui::Ui,
    p: Palette,
    lang: AppLanguage,
    settings: &mut AppSettings,
    ext_report: &mut ExtensionReport,
    open_wizard: &mut bool,
    rescan: &mut bool,
    live_ext: &Option<(String, String)>,
) -> bool {
    let mut changed = false;
    let ext_dir = ext_report.ext_dir.clone();
    group(
        ui,
        p,
        Icon::Globe,
        &tr(lang, "Browser & automation", "المتصفح والأتمتة"),
        |ui| {
            row(
                ui,
                p,
                &tr(lang, "Browser cookies for media", "ملفات تعريف الارتباط للوسائط"),
                &tr(
                    lang,
                    "Let yt-dlp use your chosen browser’s signed-in session.",
                    "اسمح لأداة تنزيل الوسائط باستخدام جلسة تسجيل الدخول في المتصفح المحدد.",
                ),
                false,
                |ui| {
                    let before = settings.cookies_from_browser;
                    egui::ComboBox::from_id_salt("media_cookie_browser")
                        .width(140.0)
                        .selected_text(cookie_browser_label(lang, before))
                        .show_ui(ui, |ui| {
                            for browser in CookieBrowser::ALL {
                                ui.selectable_value(
                                    &mut settings.cookies_from_browser,
                                    browser,
                                    cookie_browser_label(lang, browser),
                                );
                            }
                        });
                    changed |= settings.cookies_from_browser != before;
                },
            );
            row(
                ui,
                p,
                &tr(lang, "Detect copied links", "التقاط الروابط المنسوخة"),
                &tr(
                    lang,
                    "Offer to download video links (YouTube, TikTok, X, Facebook) when you copy them.",
                    "اعرض التحميل تلقائياً عند نسخ رابط فيديو (يوتيوب، تيك توك، إكس، فيسبوك).",
                ),
                false,
                |ui| {
                    if toggle(ui, p, &mut settings.clipboard_monitor) {
                        changed = true;
                    }
                },
            );

            row(
                ui,
                p,
                &tr(lang, "Confirm browser downloads", "تأكيد التنزيلات من المتصفح"),
                &tr(
                    lang,
                    "Review the file and save location before adding it to the queue.",
                    "راجع الملف ومكان حفظه قبل إضافته إلى قائمة التنزيلات.",
                ),
                false,
                |ui| {
                    changed |= toggle(ui, p, &mut settings.confirm_browser_downloads);
                },
            );

            row(
                ui,
                p,
                &tr(lang, "Local bridge", "الاتصال المحلي"),
                &tr(
                    lang,
                    "The browser extension talks to AD-DM through this address.",
                    "إضافة المتصفح تتصل بالبرنامج من خلال هذا العنوان.",
                ),
                false,
                |ui| {
                    ui.label(
                        RichText::new("127.0.0.1:47890")
                            .font(FontId::monospace(12.5))
                            .color(p.muted),
                    );
                    status_dot(ui, p.success);
                },
            );

            if let Some((browser_name, ver)) = live_ext {
                let en = format!("Extension active via {} (v{})", browser_name, ver);
                let ar = format!(
                    "الإضافة متصلة عبر {}، الإصدار {}",
                    crate::ui::arabic::arabic_browser_name(browser_name),
                    ver
                );
                row(ui, p, &tr(lang, &en, &ar), "", false, |ui| {
                    status_dot(ui, p.success);
                });
            }

            for browser in &ext_report.browsers {
                if !browser.browser_found {
                    continue;
                }
                let is_live = live_ext
                    .as_ref()
                    .map(|(b, _)| b.eq_ignore_ascii_case(browser.name))
                    .unwrap_or(false);
                let installed = browser.installed || is_live;
                let enabled = (browser.installed && browser.enabled) || is_live;
                let (dot, en, ar) = if installed && enabled {
                    (p.success, "Installed & enabled", "مثبتة ومفعّلة")
                } else if installed {
                    (p.accent, "Installed, disabled in browser", "مثبتة لكن معطّلة")
                } else {
                    (p.muted, "Not installed", "غير مثبتة")
                };
                row(
                    ui,
                    p,
                    &crate::ui::arabic::browser_label(lang, browser.name),
                    &tr(lang, en, ar),
                    false,
                    |ui| {
                        if !installed
                            && ghost_button(
                                ui,
                                p,
                                &tr(lang, "Connect", "ربط"),
                                Vec2::new(90.0, 30.0),
                                true,
                            )
                            .on_hover_text(browser.extensions_url)
                            .clicked()
                        {
                            let _ = copy_extension_path(ext_dir.as_deref());
                            let _ = open_browser_extensions_setup(browser, lang);
                            *open_wizard = true;
                        }
                        status_dot(ui, dot);
                    },
                );
            }

            ui.add_space(12.0);
            super::reading_row(ui, lang, 34.0, true, |ui| {
                ui.spacing_mut().item_spacing = Vec2::new(8.0, 8.0);
                let size = Vec2::new(124.0, 32.0);
                if ghost_button(ui, p, &tr(lang, "Setup guide", "دليل الربط"), size, true).clicked() {
                    *open_wizard = true;
                }
                if ghost_button(ui, p, &tr(lang, "Re-check", "إعادة الفحص"), size, true).clicked() {
                    *rescan = true;
                }
                if ghost_button(ui, p, &tr(lang, "Copy path", "نسخ المسار"), size, true).clicked() {
                    let _ = copy_extension_path(ext_dir.as_deref());
                }
                if ghost_button(ui, p, &tr(lang, "Open folder", "فتح المجلد"), size, true).clicked() {
                    open_extension_folder(ext_dir.as_deref());
                }
            });
            ui.add_space(14.0);
        },
    );
    changed
}

fn schedule_settings(
    ui: &mut egui::Ui,
    p: Palette,
    lang: AppLanguage,
    schedule: &mut crate::scheduler::QueueSchedule,
) -> bool {
    let before = *schedule;
    group(
        ui,
        p,
        Icon::Clock,
        &tr(lang, "Queue schedule", "جدول التحميل"),
        |ui| {
            row(
                ui,
                p,
                &tr(lang, "Run on a schedule", "التشغيل وفق جدول"),
                &tr(
                    lang,
                    "Times use your computer’s local clock.",
                    "تتبع المواعيد الساعة المحلية لجهازك.",
                ),
                !schedule.enabled,
                |ui| {
                    toggle(ui, p, &mut schedule.enabled);
                },
            );
            if !schedule.enabled {
                return;
            }

            row(
                ui,
                p,
                &tr(lang, "Start time", "وقت البدء"),
                "",
                false,
                |ui| {
                    ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                        time_control(ui, lang, &mut schedule.start_minute);
                    });
                },
            );
            row(
                ui,
                p,
                &tr(lang, "Set a stop time", "تحديد وقت الإيقاف"),
                &tr(
                    lang,
                    "Unfinished downloads resume in the next window.",
                    "تُستأنف التحميلات غير المكتملة في الفترة التالية.",
                ),
                false,
                |ui| {
                    let mut has_stop = schedule.stop_minute.is_some();
                    if toggle(ui, p, &mut has_stop) {
                        schedule.stop_minute =
                            has_stop.then(|| (schedule.start_minute + 60) % 1440);
                    }
                    if let Some(stop) = &mut schedule.stop_minute {
                        ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                            time_control(ui, lang, stop);
                        });
                    }
                },
            );
            let hint = if schedule.valid() {
                tr(
                    lang,
                    "Overnight windows follow the day they start.",
                    "تتبع الفترات الممتدة بعد منتصف الليل يوم بدئها.",
                )
            } else {
                tr(
                    lang,
                    "Select a day and use different start and stop times.",
                    "اختر يوماً واجعل وقت البدء مختلفاً عن وقت الإيقاف.",
                )
            };
            row(
                ui,
                p,
                &tr(lang, "Start on", "أيام البدء"),
                &hint,
                true,
                |ui| {
                    ui.allocate_ui_with_layout(
                        Vec2::new(252.0, 0.0),
                        Layout::left_to_right(Align::Center),
                        |ui| {
                            super::reading_row(ui, lang, 34.0, true, |ui| {
                                for (day, (en, ar)) in schedule.weekdays.iter_mut().zip([
                                    ("Mon", "الاثنين"),
                                    ("Tue", "الثلاثاء"),
                                    ("Wed", "الأربعاء"),
                                    ("Thu", "الخميس"),
                                    ("Fri", "الجمعة"),
                                    ("Sat", "السبت"),
                                    ("Sun", "الأحد"),
                                ]) {
                                    ui.checkbox(day, tr(lang, en, ar));
                                }
                            });
                        },
                    );
                },
            );
        },
    );
    *schedule != before
}

#[cfg(windows)]
fn startup_settings(
    ui: &mut egui::Ui,
    p: Palette,
    lang: AppLanguage,
    settings: &mut AppSettings,
) -> bool {
    let mut changed = false;
    let error_id = egui::Id::new("start_with_windows_error");
    group(
        ui,
        p,
        Icon::Sliders,
        &tr(lang, "Startup", "بدء التشغيل"),
        |ui| {
            let error = ui.data(|data| data.get_temp::<bool>(error_id).unwrap_or(false));
            let hint = if error {
                tr(
                    lang,
                    "Could not change the Windows startup registration.",
                    "تعذّر تغيير تسجيل بدء التشغيل في ويندوز.",
                )
            } else {
                tr(
                    lang,
                    "Launch AD-DM when you sign in to Windows.",
                    "شغّل التطبيق تلقائيًا عند تسجيل الدخول إلى ويندوز.",
                )
            };
            row(
                ui,
                p,
                &tr(lang, "Start with Windows", "التشغيل عند تسجيل الدخول"),
                &hint,
                false,
                |ui| {
                    let mut value = settings.start_with_windows;
                    if toggle(ui, p, &mut value) {
                        let result = crate::startup::set_registered(value);
                        if result.is_ok() {
                            settings.start_with_windows = value;
                            changed = true;
                        }
                        ui.data_mut(|data| data.insert_temp(error_id, result.is_err()));
                        ui.ctx().request_repaint();
                    }
                },
            );
            row(
                ui,
                p,
                &tr(
                    lang,
                    "Start minimized to tray",
                    "البدء في منطقة الإشعارات",
                ),
                &tr(
                    lang,
                    "Open AD-DM from its tray icon after launch.",
                    "افتح التطبيق من أيقونته بجوار الساعة.",
                ),
                true,
                |ui| changed |= toggle(ui, p, &mut settings.start_minimized_to_tray),
            );
        },
    );
    changed
}

fn time_control(ui: &mut egui::Ui, lang: AppLanguage, minute_of_day: &mut u16) {
    let mut hour = (*minute_of_day / 60).min(23);
    let mut minute = *minute_of_day % 60;
    let hour_changed = ui
        .add(
            egui::DragValue::new(&mut hour)
                .range(0..=23)
                .custom_formatter(|n, _| format!("{n:02.0}")),
        )
        .on_hover_text(tr(lang, "Hour (24-hour clock)", "الساعة بنظام 24 ساعة"))
        .changed();
    ui.label(tr(lang, ":", ":"));
    let minute_changed = ui
        .add(
            egui::DragValue::new(&mut minute)
                .range(0..=59)
                .custom_formatter(|n, _| format!("{n:02.0}")),
        )
        .on_hover_text(tr(lang, "Minute", "الدقيقة"))
        .changed();
    if hour_changed || minute_changed {
        *minute_of_day = hour * 60 + minute;
    }
}

fn network_settings(
    ui: &mut egui::Ui,
    p: Palette,
    lang: AppLanguage,
    settings: &mut AppSettings,
) -> bool {
    let mut changed = false;
    group(
        ui,
        p,
        Icon::Globe,
        &tr(lang, "Network", "الشبكة"),
        |ui| {
            let proxy = &mut settings.proxy;
            row(
                ui,
                p,
                &tr(lang, "Proxy", "الخادم الوكيل"),
                &tr(
                    lang,
                    "Applies to new direct and media transfers.",
                    "يُطبّق على التحميلات المباشرة وتحميلات الوسائط الجديدة.",
                ),
                false,
                |ui| {
                    let before = proxy.mode;
                    egui::ComboBox::from_id_salt("network_proxy_mode")
                        .width(140.0)
                        .selected_text(proxy_mode_label(lang, proxy.mode))
                        .show_ui(ui, |ui| {
                            for mode in ProxyMode::ALL {
                                ui.selectable_value(
                                    &mut proxy.mode,
                                    mode,
                                    proxy_mode_label(lang, mode),
                                );
                            }
                        });
                    changed |= before != proxy.mode;
                },
            );
            if proxy.mode.manual() {
                row(
                    ui,
                    p,
                    &tr(lang, "Proxy host and port", "عنوان الخادم الوكيل والمنفذ"),
                    &tr(
                        lang,
                        "Enter the host name or IP address and port.",
                        "أدخل اسم المضيف أو عنوان الشبكة ورقم المنفذ.",
                    ),
                    false,
                    |ui| {
                        changed |= ui
                            .add(egui::DragValue::new(&mut proxy.port).range(1..=u16::MAX))
                            .changed();
                        changed |= ui
                            .add(
                                egui::TextEdit::singleline(&mut proxy.host)
                                    .desired_width(150.0)
                                    .char_limit(255),
                            )
                            .changed();
                    },
                );
                row(
                    ui,
                    p,
                    &tr(lang, "Proxy username", "اسم مستخدم الخادم الوكيل"),
                    &tr(lang, "Optional", "اختياري"),
                    false,
                    |ui| {
                        changed |= ui
                            .add(
                                egui::TextEdit::singleline(&mut proxy.username)
                                    .desired_width(210.0)
                                    .char_limit(255),
                            )
                            .changed();
                    },
                );
                row(
                    ui,
                    p,
                    &tr(lang, "Proxy password", "كلمة مرور الخادم الوكيل"),
                    &tr(lang, "Optional", "اختياري"),
                    false,
                    |ui| {
                        changed |= ui
                            .add(
                                egui::TextEdit::singleline(&mut proxy.password)
                                    .password(true)
                                    .desired_width(210.0)
                                    .char_limit(255),
                            )
                            .changed();
                    },
                );
            }
            let valid = network_settings::user_agent(&settings.custom_user_agent).is_ok();
            let hint = if valid {
                tr(
                    lang,
                    "Leave blank to use the default User-Agent.",
                    "اتركه فارغاً لاستخدام وكيل المستخدم الافتراضي.",
                )
            } else {
                tr(
                    lang,
                    "Enter a valid single-line User-Agent.",
                    "أدخل قيمة صالحة من سطر واحد لوكيل المستخدم.",
                )
            };
            row(
                ui,
                p,
                &tr(lang, "Custom User-Agent", "وكيل مستخدم مخصص"),
                &hint,
                true,
                |ui| {
                    changed |= ui
                        .add(
                            egui::TextEdit::singleline(&mut settings.custom_user_agent)
                                .desired_width(210.0)
                                .char_limit(1024),
                        )
                        .changed();
                },
            );
        },
    );
    changed
}

fn proxy_mode_label(lang: AppLanguage, mode: ProxyMode) -> String {
    match mode {
        ProxyMode::None => tr(lang, "None", "بدون وكيل"),
        ProxyMode::System => tr(lang, "System", "النظام"),
        ProxyMode::Http => tr(lang, "HTTP", "HTTP"),
        ProxyMode::Socks5 => tr(lang, "SOCKS5", "SOCKS5"),
    }
}

fn cookie_browser_label(lang: AppLanguage, browser: CookieBrowser) -> String {
    match browser {
        CookieBrowser::None => tr(lang, "None", "بدون متصفح"),
        CookieBrowser::Chrome => tr(lang, "Chrome", "كروم"),
        CookieBrowser::Edge => tr(lang, "Edge", "إيدج"),
        CookieBrowser::Brave => tr(lang, "Brave", "بريف"),
        CookieBrowser::Firefox => tr(lang, "Firefox", "فايرفوكس"),
    }
}

#[cfg(windows)]
fn ytdlp_status(lang: AppLanguage, state: &crate::ytdlp_update::UpdateState) -> String {
    use crate::ytdlp_update::UpdateStatus;

    let status = match state.status {
        UpdateStatus::CheckingVersion => tr(
            lang,
            "Reading installed version…",
            "جارٍ قراءة الإصدار المثبّت…",
        ),
        UpdateStatus::Ready => String::new(),
        UpdateStatus::Missing => tr(lang, "yt-dlp was not found.", "لم يُعثر على أداة تنزيل الوسائط."),
        UpdateStatus::CheckingRelease => tr(
            lang,
            "Checking the latest release…",
            "جارٍ التحقق من أحدث إصدار…",
        ),
        UpdateStatus::Downloading { received, total } => {
            let progress = match total {
                Some(total) if total > 0 => format!("{}%", received * 100 / total),
                _ => crate::config::format_bytes(received),
            };
            tr(
                lang,
                &format!("Downloading… {progress}"),
                &format!("جارٍ التنزيل… {progress}"),
            )
        }
        UpdateStatus::Verifying => tr(
            lang,
            "Verifying the download…",
            "جارٍ التحقق من الملف المنزّل…",
        ),
        UpdateStatus::UpToDate => tr(lang, "Already up to date.", "الإصدار محدّث بالفعل."),
        UpdateStatus::Updated => tr(lang, "Update installed.", "تم تثبيت التحديث."),
        UpdateStatus::Failed => tr(
            lang,
            "Could not update yt-dlp. Try again.",
            "تعذّر تحديث أداة تنزيل الوسائط. حاول مجدداً.",
        ),
    };
    match (&state.version, status.is_empty()) {
        (Some(version), true) => tr(
            lang,
            &format!("Version {version}"),
            &format!("الإصدار {version}"),
        ),
        (Some(version), false) => format!(
            "{}  ·  {status}",
            tr(
                lang,
                &format!("Version {version}"),
                &format!("الإصدار {version}")
            )
        ),
        (None, _) => status,
    }
}

/// Group heading above a flat card that holds the rows.
fn group(ui: &mut egui::Ui, p: Palette, icon: Icon, title: &str, body: impl FnOnce(&mut egui::Ui)) {
    let lang = ui.data(|data| {
        data.get_temp::<AppLanguage>(egui::Id::new("settings_language"))
            .unwrap_or_default()
    });
    egui::Frame::none()
        .fill(p.card)
        .rounding(10.0)
        .inner_margin(Margin::symmetric(18.0, 12.0))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.spacing_mut().item_spacing.y = 0.0;
            super::reading_row(ui, lang, 28.0, false, |ui| {
                ui.spacing_mut().item_spacing.x = 8.0;
                let (rect, _) = ui.allocate_exact_size(Vec2::splat(17.0), Sense::hover());
                paint_icon(ui.painter(), icon, rect.center(), 6.5, p.muted);
                ui.label(RichText::new(title).size(15.0).strong().color(p.text));
            });
            ui.add_space(5.0);
            ui.separator();
            body(ui);
        });
}

/// Align the label and its control with the screen’s reading direction.
fn row(
    ui: &mut egui::Ui,
    p: Palette,
    title: &str,
    hint: &str,
    last: bool,
    control: impl FnOnce(&mut egui::Ui),
) {
    let bg_idx = ui.painter().add(Shape::Noop);
    let top = ui.cursor().top();
    ui.add_space(8.0);
    let lang = ui.data(|data| {
        data.get_temp::<AppLanguage>(egui::Id::new("settings_language"))
            .unwrap_or_default()
    });
    let rtl = lang == AppLanguage::Arabic;
    super::reading_row(ui, lang, 32.0, false, |ui| {
        let text_width = ui.available_width() * 0.48;
        ui.allocate_ui_with_layout(
            Vec2::new(text_width, 0.0),
            Layout::top_down(if rtl { Align::Max } else { Align::Min }),
            |ui| {
                ui.spacing_mut().item_spacing.y = 2.0;
                ui.label(RichText::new(title).size(13.5).color(p.text));
                if !hint.is_empty() {
                    ui.label(RichText::new(hint).size(12.0).color(p.muted));
                }
            },
        );
        ui.with_layout(
            if rtl { Layout::left_to_right(Align::Center) } else { Layout::right_to_left(Align::Center) }
                .with_main_wrap(true),
            control,
        );
    });
    ui.add_space(8.0);
    {
        let full = ui.available_rect_before_wrap();
        let rect = egui::Rect::from_min_max(
            egui::pos2(full.left() - 8.0, top),
            egui::pos2(full.right() + 8.0, full.top()),
        );
        let hovered = ui.rect_contains_pointer(rect);
        let t = ui
            .ctx()
            .animate_bool_with_time(ui.id().with(("row_hover", title)), hovered, 0.15);
        ui.painter().set(
            bg_idx,
            Shape::rect_filled(rect, 6.0, with_alpha(p.muted, (16.0 * t) as u8)),
        );
    }
    if !last {
        let r = ui.available_rect_before_wrap();
        ui.painter().hline(
            r.x_range(),
            r.top(),
            Stroke::new(1.0_f32, with_alpha(p.card_border, 160)),
        );
    }
}

/// Flat on/off switch. Returns true when toggled this frame.
fn toggle(ui: &mut egui::Ui, p: Palette, on: &mut bool) -> bool {
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(40.0, 22.0), Sense::click());
    let mut changed = false;
    if resp.clicked() {
        *on = !*on;
        changed = true;
    }
    if resp.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    let t = ui.ctx().animate_bool_with_time(resp.id, *on, 0.12);
    let painter = ui.painter();
    let off = mix(p.card, p.text, if resp.hovered() || resp.has_focus() { 0.27 } else { 0.19 });
    painter.rect_filled(rect, 11.0, mix(off, p.accent_btn, t));
    let x = rect.left() + 11.0 + (rect.width() - 22.0) * t;
    painter.circle_filled(
        egui::pos2(x, rect.center().y),
        6.0,
        mix(p.muted, egui::Color32::WHITE, t),
    );
    changed
}

fn theme_tile(ui: &mut egui::Ui, p: Palette, theme: AppTheme, label: &str, selected: bool) -> bool {
    let tp = palette(theme);
    ui.spacing_mut().item_spacing.y = 5.0;
    let (rect, resp) = ui.allocate_exact_size(egui::vec2(148.0, 92.0), Sense::click());
    resp.widget_info(|| egui::WidgetInfo::selected(
        egui::WidgetType::SelectableLabel, true, selected, label));
    let painter = ui.painter();

    let hovered = resp.hovered() || resp.has_focus();
    let hover = ui.ctx().animate_bool_with_time(resp.id.with("hover"), hovered, 0.12);
    painter.rect_filled(rect, 8.0, mix(tp.bg, tp.text, 0.07 * hover));

    let nav = egui::Rect::from_min_size(rect.min + egui::vec2(1.0, 1.0), egui::vec2(rect.width() - 2.0, 18.0));
    painter.rect_filled(nav, 6.0, tp.sidebar);
    painter.rect_filled(egui::Rect::from_min_size(nav.min + egui::vec2(7.0, 5.0), egui::vec2(9.0, 9.0)), 2.0, tp.accent_btn);
    for offset in [23.0, 41.0, 58.0] {
        let tab = egui::Rect::from_min_size(nav.min + egui::vec2(offset, 8.0), egui::vec2(12.0, 3.0));
        painter.rect_filled(tab, 1.5, tp.muted);
    }
    painter.rect_filled(egui::Rect::from_min_size(rect.min + egui::vec2(8.0, 25.0), egui::vec2(38.0, 6.0)), 2.0, tp.accent_btn);
    let inspector = egui::Rect::from_min_max(rect.min + egui::vec2(97.0, 37.0), rect.max - egui::vec2(8.0, 8.0));
    painter.rect_filled(inspector, 4.0, tp.card);
    painter.rect_filled(egui::Rect::from_min_size(inspector.min + egui::vec2(6.0, 9.0), egui::vec2(22.0, 3.0)), 1.5, tp.muted);
    painter.rect_filled(egui::Rect::from_min_size(inspector.min + egui::vec2(6.0, 22.0), egui::vec2(27.0, 3.0)), 1.5, tp.success);

    for i in 0..2 {
        let top = rect.top() + 37.0 + i as f32 * 26.0;
        let card = egui::Rect::from_min_max(
            egui::pos2(rect.left() + 8.0, top),
            egui::pos2(rect.left() + 91.0, top + 21.0),
        );
        painter.rect_filled(card, 5.0, tp.card);
        painter.rect_filled(
            egui::Rect::from_min_size(
                egui::pos2(card.left() + 6.0, card.top() + 7.0),
                egui::vec2(34.0, 4.0),
            ),
            2.0,
            with_alpha(tp.text, 150),
        );
        let track = egui::Rect::from_min_size(
            egui::pos2(card.left() + 6.0, card.bottom() - 6.0),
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

    let t_sel = ui.ctx().animate_bool_with_time(resp.id, selected, 0.15);
    if t_sel > 0.02 {
        let c = egui::pos2(rect.right() - 12.0, rect.top() + 12.0);
        painter.circle_filled(c, 8.0 * t_sel, p.accent_btn);
        if t_sel > 0.7 {
            let st = Stroke::new(1.6_f32, egui::Color32::WHITE);
            painter.add(Shape::line(
                vec![
                    egui::pos2(c.x - 3.2, c.y + 0.2),
                    egui::pos2(c.x - 0.8, c.y + 2.6),
                    egui::pos2(c.x + 3.4, c.y - 2.4),
                ],
                st,
            ));
        }
    }

    if resp.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    ui.label(
        RichText::new(label)
            .size(12.5)
            .color(if selected { p.text } else { p.muted }),
    );
    resp.clicked()
}
