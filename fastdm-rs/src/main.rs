#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod config;
mod engines;
mod extension_detect;
mod manager;
mod models;
mod server;
mod ui;

use std::sync::Arc;

use eframe::egui::ViewportBuilder;

use crate::config::{BRIDGE_HOST, BRIDGE_PORT};
use crate::manager::DownloadManager;
use crate::server::routes::build_router;
use crate::ui::AdDmApp;

fn build_app_icon() -> eframe::egui::IconData {
    let size = 32usize;
    let mut rgba = vec![0u8; size * size * 4];
    for y in 0..size {
        for x in 0..size {
            let idx = (y * size + x) * 4;
            let dx = if x < 6 { 6 - x } else if x >= size - 6 { x - (size - 7) } else { 0 };
            let dy = if y < 6 { 6 - y } else if y >= size - 6 { y - (size - 7) } else { 0 };
            if dx * dx + dy * dy > 36 {
                continue;
            }
            let t = y as f32 / size as f32;
            let mut r = (14.0 + 18.0 * (1.0 - t)) as u8;
            let mut g = (118.0 + 50.0 * (1.0 - t)) as u8;
            let mut b = (212.0 + 35.0 * (1.0 - t)) as u8;

            let in_shaft = (14..=17).contains(&x) && (7..=19).contains(&y);
            let in_head = (16..=22).contains(&y) && ((x as isize - 15).abs() <= (22 - y as isize));
            let in_tray = (8..=23).contains(&x) && (24..=26).contains(&y);
            if in_shaft || in_head || in_tray {
                r = 255;
                g = 255;
                b = 255;
            }
            rgba[idx] = r;
            rgba[idx + 1] = g;
            rgba[idx + 2] = b;
            rgba[idx + 3] = 255;
        }
    }
    eframe::egui::IconData {
        rgba,
        width: size as u32,
        height: size as u32,
    }
}

fn parse_protocol_arg(arg: &str) -> Option<crate::models::DownloadRequest> {
    let query = arg.strip_prefix("addm://download?")?;
    let mut url = String::new();
    let mut mode = "Auto / Video (MP4)".to_string();
    let mut quality = "Best Available".to_string();
    let mut title = String::new();
    let mut referer = String::new();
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
                "open_only" => open_only = decoded == "1" || decoded == "true",
                _ => {}
            }
        }
    }
    if url.is_empty() {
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
        open_only,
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
    let rt = tokio::runtime::Runtime::new().expect("Tokio runtime failed");
    let rt_handle = rt.handle().clone();

    let manager = Arc::new(DownloadManager::new());

    if let Some(arg) = std::env::args().nth(1) {
        if let Some(req) = parse_protocol_arg(&arg) {
            let _guard = rt_handle.enter();
            if req.open_only {
                manager.set_pending_url(req.url);
            } else {
                manager.enqueue(req);
            }
        }
    }

    let router = build_router(Arc::clone(&manager));

    rt.spawn(async move {
        let addr = format!("{}:{}", BRIDGE_HOST, BRIDGE_PORT);
        if let Ok(listener) = tokio::net::TcpListener::bind(&addr).await {
            let _ = axum::serve(listener, router).await;
        }
    });

    let options = eframe::NativeOptions {
        viewport: ViewportBuilder::default()
            .with_title("AD-DM — Pro Download Manager")
            .with_icon(Arc::new(build_app_icon()))
            .with_decorations(false)
            .with_inner_size([1080.0, 700.0])
            .with_min_inner_size([840.0, 540.0]),
        ..Default::default()
    };

    let _ = eframe::run_native(
        "AD-DM",
        options,
        Box::new(move |cc| Ok(Box::new(AdDmApp::new(cc, manager, rt_handle)))),
    );
}
