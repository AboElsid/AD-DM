use std::sync::atomic::{AtomicBool, AtomicIsize, Ordering};

use raw_window_handle::{HasWindowHandle, RawWindowHandle};
use windows_sys::Win32::UI::WindowsAndMessaging::{ShowWindowAsync, SW_SHOW};

use eframe::egui::{self, ViewportCommand};
use tray_icon::{
    menu::{Menu, MenuEvent, MenuItem},
    Icon, MouseButton, MouseButtonState, TrayIcon, TrayIconBuilder, TrayIconEvent,
};

use crate::models::AppLanguage;

static WINDOW: AtomicIsize = AtomicIsize::new(0);
static QUIT: AtomicBool = AtomicBool::new(false);
static SHOW: AtomicBool = AtomicBool::new(false);

pub(crate) fn show_native_window() {
    let window = WINDOW.load(Ordering::Acquire);
    if window != 0 {
        unsafe { ShowWindowAsync(window as _, SW_SHOW) };
    }
}

pub struct BackgroundTray {
    _icon: TrayIcon,
    open: MenuItem,
    quit: MenuItem,
    hidden: bool,
    quitting: bool,
    attached: bool,
    startup_pending: bool,
}

impl BackgroundTray {
    pub fn new(language: AppLanguage) -> anyhow::Result<Self> {
        let image = crate::build_app_icon();
        let icon = Icon::from_rgba(image.rgba, image.width, image.height)?;
        let (open_label, quit_label) = match language {
            AppLanguage::Arabic => ("فتح AD-DM", "خروج"),
            AppLanguage::English => ("Open AD-DM", "Quit"),
        };
        let open = MenuItem::new(open_label, true, None);
        let quit = MenuItem::new(quit_label, true, None);
        let menu = Menu::new();
        menu.append_items(&[&open, &quit])?;
        let icon = TrayIconBuilder::new()
            .with_icon(icon)
            .with_tooltip("AD-DM")
            .with_menu(Box::new(menu))
            .with_menu_on_left_click(false)
            .build()?;
        Ok(Self {
            _icon: icon,
            open,
            quit,
            hidden: false,
            quitting: false,
            attached: false,
            startup_pending: true,
        })
    }

    pub fn attach_window(&mut self, frame: &eframe::Frame, ctx: &egui::Context) {
        if self.attached {
            return;
        }
        let Ok(handle) = frame.window_handle() else {
            return;
        };
        let RawWindowHandle::Win32(handle) = handle.as_raw() else {
            return;
        };
        WINDOW.store(handle.hwnd.get(), Ordering::Release);
        self.attached = true;
        let open = self.open.id().clone();
        let quit = self.quit.id().clone();
        let menu_ctx = ctx.clone();
        MenuEvent::set_event_handler(Some(move |event: MenuEvent| {
            if event.id == quit {
                QUIT.store(true, Ordering::Release);
            } else if event.id == open {
                SHOW.store(true, Ordering::Release);
            } else {
                return;
            }
            show_native_window();
            menu_ctx.request_repaint();
        }));
        let tray_ctx = ctx.clone();
        TrayIconEvent::set_event_handler(Some(move |event| {
            if matches!(
                event,
                TrayIconEvent::Click {
                    button: MouseButton::Left,
                    button_state: MouseButtonState::Up,
                    ..
                }
            ) {
                SHOW.store(true, Ordering::Release);
                show_native_window();
                tray_ctx.request_repaint();
            }
        }));
    }

    pub fn quit(&mut self) {
        self.quitting = true;
    }

    pub fn process(&mut self, ctx: &egui::Context, show: bool, start_minimized: bool) -> bool {
        let show = SHOW.swap(false, Ordering::AcqRel) || show;
        if QUIT.swap(false, Ordering::AcqRel) {
            self.quitting = true;
            ctx.send_viewport_cmd(ViewportCommand::Close);
        }
        if self.quitting {
            return false;
        }
        if self.attached && std::mem::take(&mut self.startup_pending) && start_minimized && !show {
            ctx.send_viewport_cmd(ViewportCommand::Visible(false));
            self.hidden = true;
        }
        if self.attached && ctx.input(|input| input.viewport().close_requested()) {
            ctx.send_viewport_cmd(ViewportCommand::CancelClose);
            ctx.send_viewport_cmd(ViewportCommand::Visible(false));
            self.hidden = true;
        }
        if show {
            self.hidden = false;
            ctx.send_viewport_cmd(ViewportCommand::Visible(true));
            ctx.send_viewport_cmd(ViewportCommand::Minimized(false));
            ctx.send_viewport_cmd(ViewportCommand::Focus);
        }
        self.hidden
    }
}

impl Drop for BackgroundTray {
    fn drop(&mut self) {
        WINDOW.store(0, Ordering::Release);
    }
}
