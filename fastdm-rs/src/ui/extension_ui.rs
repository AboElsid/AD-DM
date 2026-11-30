use std::time::{Duration, Instant};

use eframe::egui::{self, Margin};

use crate::extension_detect::{
    copy_extension_path, detect_extensions, open_browser_extensions_setup, open_extension_folder,
    ExtensionReport,
};
use crate::models::AppLanguage;
use crate::ui::arabic::tr;
use crate::ui::theme::{gradient_button, status_dot, with_alpha, Palette};

pub(super) fn render_extension_strip(
    ui: &mut egui::Ui,
    p: Palette,
    lang: AppLanguage,
    ext_report: &ExtensionReport,
    show_wizard: &mut bool,
    dismiss_banner: &mut bool,
    copied_flash: &mut Option<Instant>,
) {
    let ext_dir = ext_report.ext_dir.clone();
    egui::Frame::none()
        .fill(p.card)
        .stroke(egui::Stroke::new(1.0_f32, p.card_border))
        .rounding(10.0)
        .inner_margin(Margin::symmetric(16.0, 10.0))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal(|ui| {
                status_dot(ui, p.accent);
                ui.add_space(4.0);
                ui.label(
                    egui::RichText::new(tr(
                        lang,
                        "Connect your browser extension to download directly from YouTube & any site.",
                        "اربط إضافة المتصفح للتحميل المباشر من يوتيوب وأي موقع بضغطة واحدة.",
                    ))
                    .size(13.0)
                    .color(p.text),
                );
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    let close_btn = egui::Button::new(
                        egui::RichText::new("×").size(15.0).color(p.muted),
                    )
                    .frame(false);
                    if ui.add(close_btn).clicked() {
                        *dismiss_banner = true;
                    }
                    ui.add_space(4.0);
                    if gradient_button(
                        ui,
                        p,
                        &tr(lang, "Connect Browser", "ربط المتصفح"),
                        egui::vec2(140.0, 30.0),
                    )
                    .clicked()
                    {
                        if let Some(browser) = ext_report.primary_missing_browser() {
                            if open_browser_extensions_setup(browser, ext_dir.as_deref()) {
                                *copied_flash = Some(Instant::now());
                            }
                        } else if copy_extension_path(ext_dir.as_deref()) {
                            *copied_flash = Some(Instant::now());
                        }
                        *show_wizard = true;
                    }
                });
            });
        });
}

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
                .stroke(egui::Stroke::new(1.0_f32, p.card_border))
                .rounding(10.0)
                .inner_margin(Margin::same(20.0)),
        )
        .open(open)
        .show(ctx, |ui| {
            if ext_connected {
                egui::Frame::none()
                    .fill(with_alpha(p.success, 24))
                    .stroke(egui::Stroke::new(1.0_f32, with_alpha(p.success, 120)))
                    .rounding(10.0)
                    .inner_margin(Margin::symmetric(14.0, 12.0))
                    .show(ui, |ui| {
                        ui.set_width(ui.available_width());
                        ui.horizontal(|ui| {
                            status_dot(ui, p.success);
                            ui.add_space(6.0);
                            let msg = if let Some((browser, _)) = live_ext {
                                let en = format!("Connected to {} — you're all set!", browser);
                                let ar = format!("تم الربط بنجاح مع {} — كل شيء جاهز!", browser);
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
                        "يمكنك الآن الضغط على زر AD-DM مباشرة في يوتيوب أو كليك يمين على أي فيديو أو رابط.",
                    ))
                    .size(12.5)
                    .color(p.muted),
                );
                return;
            }

            ui.label(
                egui::RichText::new(tr(
                    lang,
                    "Choose your browser to open its Extensions page and copy the extension folder path:",
                    "اختر متصفحك لفتح صفحة الإضافات ونسخ مسار المجلد تلقائياً:",
                ))
                .size(12.5)
                .color(p.muted),
            );
            ui.add_space(8.0);

            ui.horizontal_wrapped(|ui| {
                for browser in &ext_report.browsers {
                    if !browser.browser_found {
                        continue;
                    }
                    if gradient_button(ui, p, browser.name, egui::vec2(118.0, 32.0)).clicked() {
                        if open_browser_extensions_setup(browser, ext_dir.as_deref()) {
                            *copied_flash = Some(Instant::now());
                        }
                    }
                }
            });

            ui.add_space(12.0);
            egui::Frame::none()
                .fill(p.input_bg)
                .stroke(egui::Stroke::new(1.0_f32, p.card_border))
                .rounding(10.0)
                .inner_margin(Margin::symmetric(14.0, 12.0))
                .show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    for (num, en_step, ar_step) in [
                        (
                            "1",
                            "Turn on Developer mode (top-right corner)",
                            "فعّل وضع المطور Developer mode في أعلى الصفحة",
                        ),
                        (
                            "2",
                            "Click Load unpacked",
                            "اضغط على زر Load unpacked",
                        ),
                        (
                            "3",
                            "Press Ctrl+V in the address bar and click Select Folder",
                            "اضغط Ctrl+V للصق المسار ثم Select Folder",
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
