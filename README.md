# AD-DM

Fast, native Windows download manager by **DR.AD (AD Studio) — AboElsid**, built in **100% Native Rust** (`eframe`/`egui` + `tokio` + `axum`) with a companion Chrome/Edge browser extension (zero Electron, zero WebView2, zero ads).

## Features
- **Native GPU-rendered Windows UI** with ultra-low RAM usage.
- **Automatic browser downloads** from Chrome and Edge. AD-DM can take over replayable HTTP(S) file downloads, including links with no file extension.
- **Resumable Direct Downloads** (`.fastdm.part` byte-range resume + auto-retry).
- **Media Downloads** via `yt-dlp` + `FFmpeg` (YouTube, X/Twitter, Facebook, TikTok, HLS/DASH, MP3 extraction, clip trimming, subtitles).
- **Persistent Download Queue** (`queue.sqlite3`) with automatic restart recovery, up to three active downloads, and migration from `tasks.json`.
- **Batch Downloads:** Paste a list of direct HTTP(S) links in the app, or select URL text in Chrome or Edge and choose **Queue selected links in AD-DM**.
- **Background Downloads:** Close the window to keep downloads running in the Windows notification area. Use the tray menu to reopen AD-DM or quit.
- **Full English & Arabic UI** with embedded `IBM Plex Sans Arabic` font.
- **Chrome / Edge Extension** with buttons on supported YouTube and Facebook video pages, a list of detected media, right-click download, and `addm://` protocol launch.

## Privacy, Security & Transparency
- **100% Open Source & Zero Telemetry:** AD-DM collects no personal data, no browsing history, and no analytics of any kind.
- **Localhost-Only API (`127.0.0.1`):** The embedded `axum` HTTP server binds strictly to `127.0.0.1` (your local machine only) solely to receive download URLs from the companion browser extension.
- **Custom Protocol (`addm://`):** Registered under `HKCU` (current user only, no admin privileges required) so the browser extension can launch AD-DM when you click download.
- **Third-Party Tools:** Media downloads rely on standard open-source `yt-dlp` and `FFmpeg` binaries.
- **Local Storage Only:** Your download queue and settings are stored locally on your device.

## Updating AD-DM

In AD-DM, open **More → About & updates**. The app checks GitHub for a stable x64 release on startup. Choose **Download update**, then **Restart and update** after active transfers finish or are paused. The updater verifies the published SHA-256 and replaces the AD-DM executable. Settings, download history and partial downloads stay in your profile.

Starting with 4.0.3, AD-DM downloads a smaller patch when one matches the installed executable. If the patch is unavailable or fails verification, AD-DM downloads the full executable. Upgrading from 4.0.2 or earlier requires one full download to get this updater.

For a first installation, run AD-DM-Setup from [Releases](https://github.com/AboElsid/AD-DM/releases). Choose Arabic or English and install it for your Windows account. The standalone AD-DM.exe also runs from a writable folder. Release builds contain the Windows media tools and the browser extension. AD-DM uses compatible tools available on PATH first. When needed, it prepares the bundled tools inside the Windows user data folder. The browser still requires loading the extension and granting its permissions from the browser setup screen.

To publish a new stable build, update the version in fastdm-rs/Cargo.toml and regenerate Cargo.lock, commit, and push a matching vX.Y.Z tag. The release workflow publishes the installer, the standalone AD-DM.exe, and verified patches for up to two recent releases that support them. Each patch must reproduce the new executable byte for byte and save at least 25% of its download size.

## Build from Source
Anyone can verify and compile the exact binary from source:
```bash
git clone https://github.com/AboElsid/AD-DM.git
cd AD-DM/fastdm-rs
cargo build --release
```
A plain source build uses external media tools. To build the self-contained Windows release, run scripts/package-windows.ps1 with an output directory and GitHub CLI access.

## Browser Extension
1. Open `chrome://extensions` (or `edge://extensions`)
2. Enable **Developer mode**
3. Click **Load unpacked** and select the folder shown in AD-DM under **More → Browser extension**.

Keep AD-DM running while you download from the browser. You can turn off **Send browser downloads to AD-DM** in the extension popup. The extension detects actual browser downloads, including download buttons without file extensions. It transfers replayable HTTP(S) files to AD-DM and lets the browser continue if AD-DM is closed or cannot accept the file. After updating AD-DM, reload its unpacked extension from the browser’s Extensions page and refresh any tabs where you want to use it.

For video and audio, use the extension popup or the AD-DM button on the video page. The popup also lists detected HLS, DASH, video and audio sources. Site support depends on yt-dlp. Its update control is under **Settings → Downloads**.

## Developer & Support
- **Developer:** DR.AD (AD Studio) — AboElsid
- **Discord Community & Support:** https://discord.gg/QJC8KWZ6F6
- **Bug Reports & Suggestions:** [GitHub Issues](https://github.com/AboElsid/AD-DM/issues)
