pub mod about_view;
#[cfg(windows)]
mod completion_ui;
mod extension_ui;
mod captured_download_ui;
mod history_view;
mod link_import_ui;
mod notifications_ui;
#[cfg(windows)]
mod update_notice;
#[cfg(windows)]
mod native_drop;
#[cfg(windows)]
mod tray;
#[cfg(windows)]
pub(crate) use tray::show_native_window;
pub mod arabic;
pub mod downloads_view;
pub mod settings_view;
pub mod theme;
pub mod topbar;

use std::sync::Arc;
use std::time::{Duration, Instant};

use eframe::egui::{self, Margin, RichText};

use crate::config::is_media_url;
use crate::extension_detect::{detect_extensions, ExtensionReport};
use crate::manager::DownloadManager;
use crate::models::{AppLanguage, AppSettings};
use crate::ui::about_view::render_about_view;
use crate::ui::downloads_view::{render_downloads_view, ComposerState, QueueView};
use crate::ui::settings_view::render_settings_view;
use crate::ui::theme::{apply_theme, palette, Palette};
use crate::ui::topbar::render_titlebar;
use extension_ui::render_extension_wizard;

#[derive(PartialEq, Clone, Copy)]
pub enum NavTab {
    All,
    History,
    Settings,
    About,
}

pub struct AdDmApp {
    manager: Arc<DownloadManager>,
    rt_handle: tokio::runtime::Handle,
    settings: AppSettings,
    composer: ComposerState,
    captured_download: captured_download_ui::CapturedDownloadDialog,
    download_notices: notifications_ui::DownloadNotices,
    #[cfg(windows)]
    app_updater: crate::app_update::Updater,
    #[cfg(windows)]
    update_notice: update_notice::UpdateNotice,
    active_tab: NavTab,
    last_clip: String,
    last_clip_check: Instant,
    ext_report: ExtensionReport,
    last_ext_check: Instant,
    show_ext_wizard: bool,
    ext_copied_flash: Option<Instant>,
    settings_dirty: Option<Instant>,
    queue_view: QueueView,
    history: history_view::HistoryView,
    importer: link_import_ui::LinkImport,
    #[cfg(windows)]
    native_drop: Option<native_drop::NativeDrop>,
    #[cfg(windows)]
    tray: Option<tray::BackgroundTray>,
    #[cfg(windows)]
    power_dialog: completion_ui::PowerDialog,
}

impl AdDmApp {
    pub fn new(
        cc: &eframe::CreationContext<'_>,
        manager: Arc<DownloadManager>,
        rt_handle: tokio::runtime::Handle,
    ) -> Self {
        let settings = manager.get_settings();
        #[cfg(windows)]
        let settings = {
            let mut settings = settings;
            if let Ok(registered) = crate::startup::registered() {
                if settings.start_with_windows != registered {
                    settings.start_with_windows = registered;
                    manager.save_settings(settings.clone());
                }
            }
            settings
        };
        crate::ui::arabic::install_arabic_font(&cc.egui_ctx);
        apply_theme(&cc.egui_ctx, settings.theme);
        #[cfg(windows)]
        let tray = tray::BackgroundTray::new(settings.language).ok();
        let composer = ComposerState::new(settings.default_quality.clone());
        #[cfg(windows)]
        let app_updater = crate::app_update::Updater::new(&cc.egui_ctx, rt_handle.clone());
        let ext_report = detect_extensions();
        Self {
            manager,
            rt_handle,
            settings,
            composer,
            captured_download: Default::default(),
            download_notices: Default::default(),
            #[cfg(windows)]
            app_updater,
            #[cfg(windows)]
            update_notice: Default::default(),
            active_tab: NavTab::All,
            last_clip: String::new(),
            last_clip_check: Instant::now(),
            ext_report,
            last_ext_check: Instant::now(),
            show_ext_wizard: false,
            ext_copied_flash: None,
            settings_dirty: None,
            queue_view: QueueView::default(),
            history: history_view::HistoryView::default(),
            importer: link_import_ui::LinkImport::default(),
            #[cfg(windows)]
            native_drop: native_drop::NativeDrop::register(cc),
            #[cfg(windows)]
            tray,
            #[cfg(windows)]
            power_dialog: completion_ui::PowerDialog::default(),
        }
    }

    /// Writes pending settings changes to disk immediately.
    fn flush_settings(&mut self) {
        if self.settings_dirty.take().is_some() {
            self.manager.save_settings(self.settings.clone());
        }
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
                    if !self.composer.is_editing() {
                        self.composer.open_link(t);
                        self.active_tab = NavTab::All;
                    }
                }
            }
        }
    }
}

impl eframe::App for AdDmApp {
    fn update(&mut self, ctx: &egui::Context, frame: &mut eframe::Frame) {
        #[cfg(windows)]
        if ctx.input(|input| input.viewport().close_requested()) {
            self.power_dialog.cancel(&self.manager);
        }
        if ctx.input(|input| input.viewport().close_requested()) {
            self.flush_settings();
        }
        let show = self.manager.take_window_request();
        #[cfg(windows)]
        if let Some(tray) = &mut self.tray {
            tray.attach_window(frame, ctx);
            if tray.process(ctx, show, self.settings.start_minimized_to_tray) {
                self.queue_view.progress_windows.show_in_background(
                    ctx,
                    &self.settings,
                    &self.manager,
                    &self.rt_handle,
                );
                ctx.request_repaint_after(Duration::from_millis(300));
                return;
            }
        }
        #[cfg(not(windows))]
        let _ = (show, frame);
        ctx.request_repaint_after(Duration::from_millis(120));
        self.download_notices.receive(self.manager.take_download_notices());
        self.check_clipboard();
        #[cfg(windows)]
        let dropped = self
            .native_drop
            .as_ref()
            .map_or_else(Vec::new, native_drop::NativeDrop::take);
        #[cfg(not(windows))]
        let dropped = ctx.input(|input| {
            input
                .raw
                .dropped_files
                .iter()
                .filter_map(|file| {
                    file.path
                        .clone()
                        .map(crate::link_import::ImportSource::File)
                        .or_else(|| {
                            file.bytes.as_ref().map(|data| {
                                crate::link_import::ImportSource::Text(
                                    String::from_utf8_lossy(data).into_owned(),
                                )
                            })
                        })
                })
                .collect::<Vec<_>>()
        });
        if !dropped.is_empty() {
            self.active_tab = NavTab::All;
            self.importer.add(dropped);
        }
        if let Some(links) = self.importer.update(ctx, &self.rt_handle) {
            self.active_tab = NavTab::All;
            self.composer.open_import(links);
        }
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
            self.composer.open_link(state.pending_url.clone());
            self.active_tab = NavTab::All;
        }

        let p = palette(self.settings.theme);
        let busy = state.tasks.iter().any(|task| task.state == "running");
        let actions = render_titlebar(
            ctx,
            p,
            self.settings.language,
            &mut self.active_tab,
            self.settings
                .schedule
                .enabled
                .then(|| self.manager.schedule_open()),
            busy,
        );
        if actions.open_folder {
            let _ = open_saved_path(std::path::Path::new(&state.download_dir), true);
        }
        if actions.extension_setup {
            self.show_ext_wizard = true;
        }
        if ctx.input_mut(|input| {
            input.consume_shortcut(&egui::KeyboardShortcut::new(
                egui::Modifiers::COMMAND,
                egui::Key::N,
            ))
        }) {
            self.active_tab = NavTab::All;
            self.composer.open(self.settings.default_quality.clone());
        }

        // A small proportional gutter keeps the workspace fluid: it grows with the
        // window instead of stopping at a fixed maximum width.
        let side = (ctx.available_rect().width() * 0.02).clamp(18.0, 48.0);
        let mut history_requeued = false;
        #[cfg(windows)]
        let mut apply_update = false;
        egui::CentralPanel::default()
            .frame(egui::Frame::none().fill(p.bg).inner_margin(Margin {
                left: side,
                right: side,
                top: 20.0,
                bottom: 16.0,
            }))
            .show(ctx, |ui| match self.active_tab {
                NavTab::All => {
                    self.queue_view.actions_blocked = self.composer.is_open()
                        || self.show_ext_wizard
                        || self.download_notices.has_completion()
                        || self.manager.pending_captured_download().is_some();
                    self.importer.status(ui, p, self.settings.language);
                    if render_downloads_view(
                        ui,
                        p,
                        self.settings.language,
                        &mut self.queue_view,
                        &state.tasks,
                        &self.manager,
                        &self.rt_handle,
                    ) {
                        self.composer.open(self.settings.default_quality.clone());
                    }
                }
                NavTab::History => {
                    history_requeued = self.history.show(
                        ui,
                        p,
                        self.settings.language,
                        &self.manager,
                        &self.rt_handle,
                    );
                }
                NavTab::Settings => {
                    #[cfg(windows)]
                    let _runtime = self.rt_handle.enter();
                    if render_settings_view(
                        ctx,
                        ui,
                        p,
                        &mut self.settings,
                        &self.manager,
                        &mut self.ext_report,
                        &mut self.show_ext_wizard,
                    ) {
                        self.settings_dirty = Some(Instant::now());
                    }
                }
                NavTab::About => {
                    let about = about_view::scroll_page(ui, |ui| {
                        render_about_view(ui, p, self.settings.language, |ui| {
                            #[cfg(windows)]
                            return about_view::render_updates(
                                ui,
                                p,
                                self.settings.language,
                                &self.app_updater,
                                &self.manager,
                            );
                            #[cfg(not(windows))]
                            {
                                let _ = ui;
                                false
                            }
                        })
                    });
                    #[cfg(windows)]
                    {
                        apply_update = about.inner;
                    }
                    #[cfg(not(windows))]
                    let _ = about;
                }
            });
        #[cfg(windows)]
        if apply_update {
            self.flush_settings();
            if let Some(tray) = &mut self.tray {
                tray.quit();
            }
            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
            return;
        }
        if let Some(since) = self.settings_dirty {
            let idle = since.elapsed() >= Duration::from_millis(400)
                && !ctx.input(|input| input.pointer.any_down());
            if idle || self.active_tab != NavTab::Settings {
                self.flush_settings();
            }
        }
        if history_requeued {
            self.active_tab = NavTab::All;
            self.queue_view.show_all();
        }

        if self.queue_view.take_import_request() {
            if let Some(files) = rfd::FileDialog::new()
                .add_filter(
                    crate::ui::arabic::tr(self.settings.language, "Link files", "ملفات الروابط"),
                    &["txt", "csv"],
                )
                .pick_files()
            {
                self.importer.add(
                    files
                        .into_iter()
                        .map(crate::link_import::ImportSource::File)
                        .collect(),
                );
            }
        }
        let requests = self.composer.show(ctx, p, self.settings.language);
        if !requests.is_empty() {
            let _guard = self.rt_handle.enter();
            let ids = self.manager.enqueue_batch(requests);
            self.active_tab = NavTab::All;
            self.queue_view.show_added(ids.into_iter().next());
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
        {
            let _guard = self.rt_handle.enter();
            if let Some(id) = self.captured_download.show(ctx, p, self.settings.language, &self.manager) {
                self.active_tab = NavTab::All;
                self.queue_view.show_added(Some(id));
            }
        }
        #[cfg(windows)]
        let power_prompt_pending = self.manager.pending_power_action().is_some();
        #[cfg(not(windows))]
        let power_prompt_pending = false;
        if !power_prompt_pending
            && !self.composer.is_open()
            && !self.show_ext_wizard
            && self.manager.pending_captured_download().is_none()
        {
            if let Some(id) = self.download_notices.show(ctx, p, self.settings.language) {
                self.active_tab = NavTab::All;
                self.queue_view.show_added(Some(id));
            }
            #[cfg(windows)]
            {
                let status = self.app_updater.status();
                if self.active_tab == NavTab::About {
                    self.update_notice.hide(status);
                } else if !self.download_notices.has_completion()
                    && self.update_notice.show(ctx, p, self.settings.language, status)
                {
                    self.active_tab = NavTab::About;
                }
            }
        }
        #[cfg(windows)]
        self.power_dialog
            .show(ctx, self.settings.language, &self.manager);
        self.queue_view.progress_windows.show(
            ctx,
            p,
            self.settings.language,
            &state.tasks,
            &self.manager,
            &self.rt_handle,
        );
    }
}

pub(super) fn reading_row<R>(
    ui: &mut egui::Ui,
    lang: AppLanguage,
    height: f32,
    wrap: bool,
    body: impl FnOnce(&mut egui::Ui) -> R,
) -> egui::InnerResponse<R> {
    let mut rect = ui.available_rect_before_wrap();
    rect.max.y = rect.min.y + height;
    ui.scope_builder(
        egui::UiBuilder::new()
            .max_rect(rect)
            .layout(reading_order(lang).with_main_wrap(wrap)),
        body,
    )
}

pub(super) fn reading_order(lang: AppLanguage) -> egui::Layout {
    if lang == AppLanguage::Arabic {
        egui::Layout::right_to_left(egui::Align::Center)
    } else {
        egui::Layout::left_to_right(egui::Align::Center)
    }
}

/// The title block that opens every page, so all tabs share one rhythm.
pub(super) fn page_heading(
    ui: &mut egui::Ui,
    lang: AppLanguage,
    p: Palette,
    title: &str,
    subtitle: &str,
) {
    let align = if lang == AppLanguage::Arabic {
        egui::Align::Max
    } else {
        egui::Align::Min
    };
    reading_row(ui, lang, 48.0, true, |ui| {
        ui.with_layout(egui::Layout::top_down(align), |ui| {
            ui.spacing_mut().item_spacing.y = 2.0;
            ui.label(RichText::new(title).size(25.0).strong().color(p.text));
            if !subtitle.is_empty() {
                ui.label(RichText::new(subtitle).size(12.5).color(p.muted));
            }
        });
    });
}

/// Lay out two card columns side by side, ordered by the reading direction.
///
/// Both columns are top-aligned and receive half of the available width. The
/// parent cursor is advanced once, below the taller column, so the caller can
/// keep adding full-width content underneath.
pub(super) fn columns(
    ui: &mut egui::Ui,
    lang: AppLanguage,
    gap: f32,
    body: impl FnOnce(&mut egui::Ui, &mut egui::Ui),
) {
    let area = ui.available_rect_before_wrap();
    let width = ((area.width() - gap) * 0.5).max(120.0);
    let align = if lang == AppLanguage::Arabic {
        egui::Align::Max
    } else {
        egui::Align::Min
    };
    let (first_x, second_x) = if lang == AppLanguage::Arabic {
        (area.right() - width, area.left())
    } else {
        (area.left(), area.left() + width + gap)
    };
    let first_rect = egui::Rect::from_min_size(
        egui::pos2(first_x, area.top()),
        egui::vec2(width, area.height()),
    );
    let second_rect = egui::Rect::from_min_size(
        egui::pos2(second_x, area.top()),
        egui::vec2(width, area.height()),
    );
    let mut first = ui.new_child(
        egui::UiBuilder::new()
            .max_rect(first_rect)
            .layout(egui::Layout::top_down(align)),
    );
    let mut second = ui.new_child(
        egui::UiBuilder::new()
            .max_rect(second_rect)
            .layout(egui::Layout::top_down(align)),
    );
    first.set_width(width);
    second.set_width(width);
    body(&mut first, &mut second);
    let bottom = first
        .min_rect()
        .bottom()
        .max(second.min_rect().bottom());
    if bottom.is_finite() {
        ui.advance_cursor_after_rect(egui::Rect::from_min_max(
            area.min,
            egui::pos2(area.right(), bottom),
        ));
    }
}

pub(super) fn open_saved_path(path: &std::path::Path, folder: bool) -> anyhow::Result<()> {
    #[cfg(windows)]
    {
        if folder {
            crate::completion::open_folder(path)
        } else {
            crate::completion::open_file(path)
        }
    }
    #[cfg(not(windows))]
    {
        let _ = folder;
        let command = if cfg!(target_os = "macos") {
            "open"
        } else {
            "xdg-open"
        };
        std::process::Command::new(command).arg(path).spawn()?;
        Ok(())
    }
}
