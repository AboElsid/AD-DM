pub mod about_view;
pub mod arabic;
pub mod downloads_view;
pub mod settings_view;
pub mod theme;
pub mod topbar;

use std::sync::Arc;
use std::time::{Duration, Instant};

use eframe::egui::{self, Margin};

use crate::config::is_media_url;
use crate::extension_detect::{
    copy_extension_path, detect_extensions, open_browser_extensions_setup, open_extension_folder,
    ExtensionReport,
};
use crate::manager::DownloadManager;
use crate::models::{AppLanguage, AppSettings, DownloadRequest};
use crate::ui::about_view::render_about_view;
use crate::ui::arabic::tr;
use crate::ui::downloads_view::{render_downloads_view, ComposerState};
use crate::ui::settings_view::render_settings_view;
use crate::ui::theme::{apply_theme, palette, status_dot, with_alpha, Palette};
use crate::ui::topbar::render_topbar;

#[derive(PartialEq, Clone, Copy)]
pub enum NavTab {
    All,
    Active,
    Completed,
    Settings,
    About,
}

pub struct AdDmApp {
    manager: Arc<DownloadManager>,
    rt_handle: tokio::runtime::Handle,
    settings: AppSettings,
    composer: ComposerState,
    active_tab: NavTab,
    last_clip: String,
    last_clip_check: Instant,
    ext_report: ExtensionReport,
    last_ext_check: Instant,
    show_ext_wizard: bool,
    ext_copied_flash: Option<Instant>,
}

impl AdDmApp {
    pub fn new(
        cc: &eframe::CreationContext<'_>,
        manager: Arc<DownloadManager>,
        rt_handle: tokio::runtime::Handle,
    ) -> Self {
        let settings = manager.get_settings();
        crate::ui::arabic::install_arabic_font(&cc.egui_ctx);
        apply_theme(&cc.egui_ctx, settings.theme);
        let composer = ComposerState::new(settings.default_quality.clone());
        let ext_report = detect_extensions();
        Self {
            manager,
            rt_handle,
            settings,
            composer,
            active_tab: NavTab::All,
            last_clip: String::new(),
            last_clip_check: Instant::now(),
            ext_report,
            last_ext_check: Instant::now(),
            show_ext_wizard: false,
            ext_copied_flash: None,
        }
    }

    fn submit_download(&mut self) {
        let url = self.composer.url_input.trim().to_string();
        if url.is_empty() {
            return;
        }
        let req = DownloadRequest {
            url,
            mode: self.composer.mode.clone(),
            quality: self.composer.quality.clone(),
            trim_start: self.composer.trim_start.trim().to_string(),
            trim_end: self.composer.trim_end.trim().to_string(),
            subtitles: self.composer.subtitles,
            playlist: self.composer.playlist,
            title: String::new(),
            referer: String::new(),
            open_only: false,
        };
        let mgr = Arc::clone(&self.manager);
        let _guard = self.rt_handle.enter();
        mgr.enqueue(req);
        self.composer.url_input.clear();
    }

    fn check_clipboard(&mut self) {
        if !self.settings.clipboard_monitor {
            return;
        }
        if self.last_clip_check.elapsed() < Duration::from_millis(1200) {
            return;
        }
        self.last_clip_check = Instant::now();
        if let Ok(mut cb) = arboard::Clipboard::new() {
            if let Ok(txt) = cb.get_text() {
                let t = txt.trim().to_string();
                if t != self.last_clip && t.starts_with("http") && is_media_url(&t) {
                    self.last_clip = t.clone();
                    self.composer.url_input = t;
                    self.active_tab = NavTab::All;
                }
            }
        }
    }
}

impl eframe::App for AdDmApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        ctx.request_repaint_after(Duration::from_millis(120));
        self.check_clipboard();

        let live_ext = self.manager.get_live_extension();
        let ext_connected = live_ext.is_some() || self.ext_report.any_installed();
        let poll_interval = if self.show_ext_wizard {
            Duration::from_secs(2)
        } else {
            Duration::from_secs(6)
        };
        if !ext_connected && self.last_ext_check.elapsed() >= poll_interval {
            self.last_ext_check = Instant::now();
            self.ext_report = detect_extensions();
        }

        let state = self.manager.get_state();
        if !state.pending_url.is_empty() {
            self.composer.url_input = state.pending_url;
            self.active_tab = NavTab::All;
        }

        let p = palette(self.settings.theme);
        let total_cnt = state.tasks.len();
        let active_cnt = state.tasks.iter().filter(|t| t.state == "running").count();
        let done_cnt = state.tasks.iter().filter(|t| t.state == "done").count();

        let overall = if active_cnt == 0 {
            0.0
        } else {
            state
                .tasks
                .iter()
                .filter(|t| t.state == "running")
                .map(|t| t.progress as f32)
                .sum::<f32>()
                / active_cnt as f32
        };

        let mut open_dir = false;
        render_topbar(
            ctx,
            p,
            self.settings.language,
            &mut self.active_tab,
            total_cnt,
            active_cnt,
            done_cnt,
            overall,
            &mut open_dir,
        );
        if open_dir {
            let _ = std::process::Command::new("explorer").arg(&state.download_dir).spawn();
        }

        let avail_w = ctx.available_rect().width();
        let side = ((avail_w - 1040.0) / 2.0).max(0.0) + 30.0;

        let mut should_submit = false;
        let mut dismiss_banner = false;
        egui::CentralPanel::default()
            .frame(egui::Frame::none().fill(p.bg).inner_margin(Margin {
                left: side,
                right: side,
                top: 26.0,
                bottom: 14.0,
            }))
            .show(ctx, |ui| match self.active_tab {
                NavTab::All | NavTab::Active | NavTab::Completed => {
                    if !ext_connected
                        && !self.settings.ext_banner_dismissed
                        && self.ext_report.ext_dir.is_some()
                    {
                        render_extension_strip(
                            ui,
                            p,
                            self.settings.language,
                            &self.ext_report,
                            &mut self.show_ext_wizard,
                            &mut dismiss_banner,
                            &mut self.ext_copied_flash,
                        );
                        ui.add_space(10.0);
                    }
                    let filtered: Vec<_> = state
                        .tasks
                        .into_iter()
                        .filter(|t| match self.active_tab {
                            NavTab::Active => t.state == "running",
                            NavTab::Completed => t.state == "done",
                            _ => true,
                        })
                        .collect();
                    render_downloads_view(
                        ui,
                        p,
                        self.settings.language,
                        &mut self.composer,
                        &filtered,
                        &self.manager,
                        &self.rt_handle,
                        &mut should_submit,
                    );
                }
                NavTab::Settings => {
                    render_settings_view(
                        ctx,
                        ui,
                        p,
                        &mut self.settings,
                        &self.manager,
                        &mut self.ext_report,
                        &mut self.show_ext_wizard,
                    );
                }
                NavTab::About => {
                    render_about_view(ui, p, self.settings.language);
                }
            });

        if dismiss_banner {
            self.settings.ext_banner_dismissed = true;
            self.manager.save_settings(self.settings.clone());
        }

        if self.show_ext_wizard {
            render_extension_wizard(
                ctx,
                p,
                self.settings.language,
                &mut self.ext_report,
                live_ext.as_ref(),
                &mut self.show_ext_wizard,
                &mut self.ext_copied_flash,
            );
        }

        if should_submit {
            self.submit_download();
        }
    }
}

fn render_extension_strip(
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
        .rounding(12.0)
        .inner_margin(Margin::symmetric(14.0, 9.0))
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
                    let connect_btn = egui::Button::new(
                        egui::RichText::new(tr(lang, "Connect Browser", "ربط المتصفح"))
                            .size(12.5)
                            .strong()
                            .color(egui::Color32::WHITE),
                    )
                    .fill(p.accent_btn)
                    .rounding(8.0);
                    if ui.add(connect_btn).clicked() {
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

fn render_extension_wizard(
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
                .rounding(14.0)
                .inner_margin(Margin::same(18.0)),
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
                    let btn = egui::Button::new(
                        egui::RichText::new(browser.name)
                            .size(12.5)
                            .strong()
                            .color(egui::Color32::WHITE),
                    )
                    .fill(p.accent_btn)
                    .rounding(8.0);
                    if ui.add(btn).clicked() {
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
