#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod config;
mod browser_session;
mod categories;
#[cfg(windows)]
mod completion;
mod engines;
mod file_integrity;
mod extension_detect;
mod manager;
mod models;
mod network_settings;
mod link_refresh;
mod link_import;
#[cfg(windows)]
mod notifications;
mod server;
mod scheduler;
mod site_grabber;
#[cfg(windows)]
mod startup;
mod queue_store;
mod ui;
#[cfg(windows)]
mod app_update;
#[cfg(windows)]
mod bundled_media;
#[cfg(windows)]
mod ytdlp_update;

use std::sync::Arc;

use eframe::egui::ViewportBuilder;

use crate::config::{BRIDGE_HOST, BRIDGE_PORT};
use crate::manager::DownloadManager;
use crate::server::routes::build_router;
use crate::ui::AdDmApp;

/// App icon: same look as `paint_logo` (rounded accent square + white download arrow),
/// rendered with anti-aliasing at 64x64 so it stays crisp on the taskbar, window and tray.
fn build_app_icon() -> eframe::egui::IconData {
    const N: usize = 64;
    let n = N as f32;
    let s = n / 32.0;
    let half = n / 2.0;

    // accent (38,132,235): lighter on the left, darker on the right, like paint_logo.
    let accent = [38.0_f32, 132.0, 235.0];
    let left = accent.map(|c| c + (255.0 - c) * 0.18);
    let right = accent.map(|c| c * (1.0 - 0.22));

    let seg = |ax: f32, ay: f32, bx: f32, by: f32| {
        ((half + ax * s, half + ay * s), (half + bx * s, half + by * s))
    };
    let segments = [
        seg(0.0, -8.0, 0.0, 4.5),   // shaft
        seg(-6.0, -1.5, 0.0, 5.0),  // head, left
        seg(6.0, -1.5, 0.0, 5.0),   // head, right
        seg(-7.0, 10.0, 7.0, 10.0), // base
    ];
    let half_width = (2.6 * s).max(1.5) / 2.0;

    let dist_to_segment = |p: (f32, f32), a: (f32, f32), b: (f32, f32)| {
        let (abx, aby) = (b.0 - a.0, b.1 - a.1);
        let t = (((p.0 - a.0) * abx + (p.1 - a.1) * aby) / (abx * abx + aby * aby)).clamp(0.0, 1.0);
        let (dx, dy) = (p.0 - a.0 - abx * t, p.1 - a.1 - aby * t);
        (dx * dx + dy * dy).sqrt()
    };

    let box_half = half - 1.0;
    let radius = n * 0.22;
    let mut rgba = vec![0u8; N * N * 4];
    for y in 0..N {
        for x in 0..N {
            let p = (x as f32 + 0.5, y as f32 + 0.5);

            // rounded-square coverage
            let qx = (p.0 - half).abs() - (box_half - radius);
            let qy = (p.1 - half).abs() - (box_half - radius);
            let sdf = qx.max(0.0).hypot(qy.max(0.0)) + qx.max(qy).min(0.0) - radius;
            let alpha = (0.5 - sdf).clamp(0.0, 1.0);
            if alpha <= 0.0 {
                continue;
            }

            // arrow coverage
            let mut arrow = 0.0_f32;
            for (a, b) in segments {
                let d = dist_to_segment(p, a, b) - half_width;
                arrow = arrow.max((0.5 - d).clamp(0.0, 1.0));
            }

            let t = p.0 / n;
            let idx = (y * N + x) * 4;
            for c in 0..3 {
                let base = left[c] + (right[c] - left[c]) * t;
                let v = base + (255.0 - base) * arrow;
                rgba[idx + c] = v.round().clamp(0.0, 255.0) as u8;
            }
            rgba[idx + 3] = (alpha * 255.0).round() as u8;
        }
    }
    eframe::egui::IconData {
        rgba,
        width: N as u32,
        height: N as u32,
    }
}

fn parse_protocol_arg(arg: &str) -> Option<crate::models::DownloadRequest> {
    let query = arg.strip_prefix("addm://download?")?;
    let mut url = String::new();
    let mut mode = "Auto / Video (MP4)".to_string();
    let mut quality = "Best Available".to_string();
    let mut title = String::new();
    let mut referer = String::new();
    let mut page_url = String::new();
    let mut open_only = false;

    for pair in query.split('&') {
        if let Some((k, v)) = pair.split_once('=') {
            let decoded = urlencoding_decode(v);
            match k {
                "url" => url = decoded,
                "mode" => mode = decoded,
                "quality" => quality = decoded,
                "title" => title = decoded,
                "referer" => referer = decoded,
                "page_url" => page_url = decoded,
                "open_only" => open_only = decoded == "1" || decoded == "true",
                _ => {}
            }
        }
    }
    if crate::models::collect_batch_links(&url).len() != 1 || url.contains(['\r', '\n']) {
        return None;
    }
    Some(crate::models::DownloadRequest {
        url,
        mode,
        quality,
        trim_start: String::new(),
        trim_end: String::new(),
        subtitles: false,
        playlist: false,
        title,
        referer,
        page_url,
        open_only,
        ..Default::default()
    })
}

fn urlencoding_decode(s: &str) -> String {
    let mut out = Vec::with_capacity(s.len());
    let bytes = s.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%' && i + 2 < bytes.len() {
            if let Ok(hex) = std::str::from_utf8(&bytes[i + 1..i + 3]) {
                if let Ok(val) = u8::from_str_radix(hex, 16) {
                    out.push(val);
                    i += 3;
                    continue;
                }
            }
        } else if bytes[i] == b'+' {
            out.push(b' ');
            i += 1;
            continue;
        }
        out.push(bytes[i]);
        i += 1;
    }
    String::from_utf8_lossy(&out).to_string()
}

fn main() {
    #[cfg(windows)]
    {
        let mut args = std::env::args_os().skip(1);
        let mode = args.next();
        let pid = args.next().and_then(|value| value.to_str()?.parse::<u32>().ok());
        if mode.as_deref() == Some(std::ffi::OsStr::new("--apply-update")) {
            if let (Some(pid), Some(destination), Some(digest)) =
                (pid, args.next(), args.next().and_then(|value| value.into_string().ok()))
            {
                if let Err(error) = app_update::apply(pid, std::path::Path::new(&destination), &digest) {
                    let message = format!("AD-DM could not complete the update.\n{error}");
                    let message: Vec<_> = message.encode_utf16().chain(Some(0)).collect();
                    let title: Vec<_> = "AD-DM".encode_utf16().chain(Some(0)).collect();
                    unsafe {
                        use windows_sys::Win32::UI::WindowsAndMessaging::{MessageBoxW, MB_ICONERROR};
                        MessageBoxW(std::ptr::null_mut(), message.as_ptr(), title.as_ptr(), MB_ICONERROR);
                    }
                }
            }
            return;
        }
        if mode.as_deref() == Some(std::ffi::OsStr::new("--updated-from")) {
            if let (Some(pid), Some(stage)) = (pid, args.next()) {
                app_update::cleanup(pid, stage.into());
            }
        }
    }

    let rt = tokio::runtime::Runtime::new().expect("Tokio runtime failed");
    let rt_handle = rt.handle().clone();

    let addr = format!("{}:{}", BRIDGE_HOST, BRIDGE_PORT);
    let listener = std::net::TcpListener::bind(&addr);
    let arg = std::env::args().nth(1);
    let headless = arg.as_deref() == Some("--headless");
    let windows_launch = arg.as_deref() == Some("--startup");
    let protocol_request = arg.as_deref().and_then(parse_protocol_arg);
    let Ok(listener) = listener else {
        if windows_launch {
            return;
        }
        let _ = rt.block_on(async {
            let client = reqwest::Client::new();
            let request = if let Some(req) = &protocol_request {
                client.post(format!("http://{addr}/download")).json(req)
            } else {
                client.post(format!("http://{addr}/api/show"))
            };
            request.timeout(std::time::Duration::from_secs(2)).send().await
        });
        return;
    };
    listener.set_nonblocking(true).expect("Configure local bridge");
    let manager = Arc::new(DownloadManager::new().expect("Open download queue"));
    {
        let _guard = rt_handle.enter();
        manager.recover_hash_checks();
        manager.dispatch();
    }

    #[cfg(windows)]
    let protocol_launch = protocol_request.is_some();
    if let Some(req) = protocol_request {
        let _guard = rt_handle.enter();
        manager.request_window();
        if req.open_only {
            manager.set_pending_url(req.url);
        } else {
            manager.enqueue(req);
        }
    }

    let router = build_router(Arc::clone(&manager));
    let scheduled_manager = Arc::clone(&manager);
    rt.spawn(async move {
        let mut clock = tokio::time::interval(std::time::Duration::from_secs(1));
        clock.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Skip);
        loop {
            clock.tick().await;
            scheduled_manager.dispatch();
        }
    });

    rt.spawn(async move {
        if let Ok(listener) = tokio::net::TcpListener::from_std(listener) {
            let _ = axum::serve(listener, router).await;
        }
    });

    if headless {
        rt.block_on(std::future::pending::<()>());
        return;
    }

    let viewport = ViewportBuilder::default()
            .with_title("AD-DM — Pro Download Manager")
            .with_icon(Arc::new(build_app_icon()))
            .with_decorations(false)
            .with_inner_size([1080.0, 700.0])
            .with_min_inner_size([840.0, 540.0]);
    #[cfg(windows)]
    let viewport = viewport
        .with_drag_and_drop(false)
        .with_active(protocol_launch || !manager.get_settings().start_minimized_to_tray);
    let options = eframe::NativeOptions {
        viewport,
        ..Default::default()
    };

    let _ = eframe::run_native(
        "AD-DM",
        options,
        Box::new(move |cc| Ok(Box::new(AdDmApp::new(cc, manager, rt_handle)))),
    );
}
