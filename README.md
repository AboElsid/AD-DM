# AD-DM

Native Windows download manager by **DR.AD** (**AD Studio**), built in Rust (`eframe`/`egui` + `tokio` + `axum`) with a companion Chrome/Edge extension.

## Features
- Native GPU-rendered Windows UI (no Electron, no WebView2)
- Resumable direct file downloads (`.fastdm.part` byte-range resume + auto-retry)
- Media downloads via `yt-dlp` + `FFmpeg` (YouTube, X/Twitter, Facebook, TikTok, HLS/DASH, MP3 extraction, clip trimming, subtitles)
- Persistent download queue (`tasks.json`) that recovers after restarts
- Full English & Arabic UI with embedded `IBM Plex Sans Arabic` font
- Chrome / Edge extension with native YouTube button, right-click download, and `addm://` auto-launch

## Build
```bash
cd fastdm-rs
cargo build --release
```

Requires `yt-dlp` and `ffmpeg` in `PATH` (or alongside the executable).

## Browser Extension
1. Open `chrome://extensions` (or `edge://extensions`)
2. Enable **Developer mode**
3. Click **Load unpacked** and select the `extension/` folder
