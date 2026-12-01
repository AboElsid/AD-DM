use std::time::{Duration, Instant};

use eframe::egui::{self, Margin};

use crate::extension_detect::{
    copy_extension_path, detect_extensions, open_browser_extensions_setup, open_extension_folder,
    ExtensionReport,
};
use crate::models::AppLanguage;
use crate::ui::arabic::tr;
use crate::ui::theme::{gradient_button, status_dot, with_alpha, Palette};

pub(super) fn render_extension_wizard(
    ctx: &egui::Context,
    p: Palette,
    lang: AppLanguage,
    ext_report: &mut ExtensionReport,
    live_ext: Option<&(String, String)>,
    open: &mut bool,
    copied_flash: &mut Option<Instant>,
) {
    let ext_connected = live_ext.is_some() || ext_report.any_installed();
    let ext_dir = ext_report.ext_dir.clone();

    egui::Window::new(tr(lang, "Connect Browser Extension", "ربط إضافة المتصفح"))
        .collapsible(false)
        .resizable(false)
        .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
        .fixed_size([480.0, 0.0])
        .frame(
            egui::Frame::window(&ctx.style())
                .fill(p.card)
                .rounding(10.0)
                .inner_margin(Margin::same(20.0)),
        )
        .open(open)
        .show(ctx, |ui| {
            if ext_connected {
                egui::Frame::none()
                    .fill(with_alpha(p.success, 24))
                    .rounding(10.0)
                    .inner_margin(Margin::symmetric(14.0, 12.0))
                    .show(ui, |ui| {
                        ui.set_width(ui.available_width());
                        ui.horizontal(|ui| {
                            status_dot(ui, p.success);
                            ui.add_space(6.0);
                            let msg = if let Some((browser, _)) = live_ext {
                                let en = format!("Connected to {} — you're all set!", browser);
                                let ar = format!("تم ربط الإضافة عبر {}.", crate::ui::arabic::arabic_browser_name(browser));
                                tr(lang, &en, &ar)
                            } else {
                                tr(
                                    lang,
                                    "Extension detected & active — you're all set!",
                                    "تم اكتشاف الإضافة وتفعيلها بنجاح — كل شيء جاهز!",
                                )
                            };
                            ui.label(egui::RichText::new(msg).size(13.5).strong().color(p.success));
                        });
                    });
                ui.add_space(12.0);
                ui.label(
                    egui::RichText::new(tr(
                        lang,
                        "You can now click the AD-DM button directly on YouTube or right-click any video/link.",
                        "استخدم زر التنزيل في يوتيوب، أو انقر بزر الفأرة الأيمن على الفيديو أو الرابط.",
                    ))
                    .size(12.5)
                    .color(p.muted),
                );
                return;
            }

            ui.label(
                egui::RichText::new(tr(
                    lang,
                    "Choose your browser to open the AD-DM setup page and copy the extension folder path:",
                    "اختر المتصفح لفتح دليل تثبيت الإضافة ونسخ مسار مجلدها.",
                ))
                .size(12.5)
                .color(p.muted),
            );
            ui.add_space(8.0);

            let launch_error_id = ui.id().with("extension-setup-launch-error");
            let mut launch_error = ui.data(|data| data.get_temp::<&'static str>(launch_error_id));
            ui.horizontal_wrapped(|ui| {
                for browser in &ext_report.browsers {
                    if !browser.browser_found {
                        continue;
                    }
                    if gradient_button(ui, p, &crate::ui::arabic::browser_label(lang, browser.name), egui::vec2(118.0, 32.0)).clicked() {
                        if copy_extension_path(ext_dir.as_deref()) {
                            *copied_flash = Some(Instant::now());
                        }
                        launch_error = open_browser_extensions_setup(browser, lang)
                            .err()
                            .map(|_| browser.extensions_url);
                    }
                }
            });

            ui.data_mut(|data| {
                if let Some(url) = launch_error {
                    data.insert_temp(launch_error_id, url);
                } else {
                    data.remove::<&'static str>(launch_error_id);
                }
            });
            ui.add_space(6.0);
            if launch_error.is_some() {
                ui.label(tr(lang, "Couldn't open the browser directly.", "تعذّر فتح المتصفح مباشرةً."));
            }
            ui.label(tr(
                lang,
                "To open the browser's Extensions page directly, type the matching address:",
                "لفتح صفحة الإضافات مباشرةً، اكتب العنوان المناسب في شريط عناوين المتصفح:",
            ));
            let addresses = ext_report.browsers.iter()
                .filter(|browser| browser.browser_found)
                .map(|browser| browser.extensions_url)
                .collect::<Vec<_>>()
                .join("  ·  ");
            if !addresses.is_empty() {
                ui.label(egui::RichText::new(addresses).monospace().size(12.0).color(p.text));
            }

            ui.add_space(12.0);
            egui::Frame::none()
                .fill(p.input_bg)
                .rounding(10.0)
                .inner_margin(Margin::symmetric(14.0, 12.0))
                .show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    for (num, en_step, ar_step) in [
                        (
                            "1",
                            "Turn on Developer mode (top-right corner)",
                            "فعّل وضع المطوّر أعلى الصفحة",
                        ),
                        (
                            "2",
                            "Click Load unpacked",
                            "اختر تحميل إضافة غير مضغوطة",
                        ),
                        (
                            "3",
                            "In the folder picker, paste the path into its address bar and select the folder",
                            "الصق المسار في شريط العناوين داخل نافذة اختيار المجلد، ثم أكّد الاختيار",
                        ),
                    ] {
                        ui.horizontal(|ui| {
                            ui.label(
                                egui::RichText::new(format!("{}.", num))
                                    .size(13.0)
                                    .strong()
                                    .color(p.accent),
                            );
                            ui.label(
                                egui::RichText::new(tr(lang, en_step, ar_step))
                                    .size(13.0)
                                    .color(p.text),
                            );
                        });
                        ui.add_space(4.0);
                    }
                });

            ui.add_space(10.0);
            ui.horizontal(|ui| {
                status_dot(ui, p.accent);
                ui.add_space(4.0);
                let show_copied = copied_flash
                    .map(|t| t.elapsed() < Duration::from_secs(6))
                    .unwrap_or(false);
                let wait_text = if show_copied {
                    tr(
                        lang,
                        "Path copied! Waiting for extension to activate...",
                        "تم نسخ المسار! في انتظار تفعيل الإضافة في المتصفح...",
                    )
                } else {
                    tr(
                        lang,
                        "Waiting for extension to activate automatically...",
                        "في انتظار تفعيل الإضافة — سيتم الكشف تلقائياً فور إضافتها...",
                    )
                };
                ui.label(egui::RichText::new(wait_text).size(12.0).color(p.muted));
            });

            ui.add_space(10.0);
            ui.horizontal(|ui| {
                if ui.button(tr(lang, "Copy path again", "نسخ المسار")).clicked() {
                    if copy_extension_path(ext_dir.as_deref()) {
                        *copied_flash = Some(Instant::now());
                    }
                }
                if ui.button(tr(lang, "Open folder", "فتح المجلد")).clicked() {
                    open_extension_folder(ext_dir.as_deref());
                }
                if ui.button(tr(lang, "Check now", "فحص الآن")).clicked() {
                    *ext_report = detect_extensions();
                }
            });
        });
}
