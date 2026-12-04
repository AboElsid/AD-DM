<div align="center">
  <img src="docs/media/readme-banner.svg" alt="AD-DM · Native download manager for Windows" width="1200">
  <p>Resume interrupted downloads, grab media, and manage your queue in a native Rust app for Windows.</p>
  <p>
    <a href="https://github.com/AboElsid/AD-DM/releases/latest"><img src="https://img.shields.io/badge/Download%20for%20Windows%20x64-B92C40?style=for-the-badge" alt="Download for Windows x64"></a>
    <a href="https://github.com/AboElsid/AD-DM/releases/latest/download/AD-DM.exe"><img src="https://img.shields.io/badge/Standalone%20EXE-353840?style=for-the-badge" alt="Download the standalone EXE"></a>
  </p>
  <p>
    <a href="#features">Features</a> · <a href="#browser-extension">Browser extension</a> · <a href="#build-from-source">Build from source</a> · <a href="https://discord.gg/QJC8KWZ6F6">Discord</a>
  </p>
</div>

![AD-DM downloads workspace in the dark theme showing active, waiting, paused, and completed transfers](docs/media/downloads-en.png)

## Features

| Feature | What you can do |
| --- | --- |
| **Resumable transfers** | Resume direct HTTP downloads from a partial file when the server supports byte ranges. Interrupted transfers retry automatically. |
| **Browser handoff** | Send supported Chrome and Edge downloads straight to AD-DM, including links without a file extension. Queue several links at once by pasting them into the app or selecting them in your browser. |
| **Video and audio** | Download media from supported sites such as YouTube, Facebook, X, and TikTok, or from HLS/DASH streams. Choose a quality, extract MP3 audio, trim a clip, or include subtitles. |
| **Queue control** | Run concurrent transfers, set priorities, schedule downloads, and keep the queue running from the Windows notification area. SQLite preserves your queue and history between sessions. |
| **File verification** | Check a downloaded file against an expected SHA-256 or MD5 hash. |
| **English and Arabic** | Switch between English and a right-to-left Arabic layout with the embedded IBM Plex Sans Arabic font. |

<details>
<summary>واجهة AD-DM بالعربي · Arabic interface preview</summary>

![واجهة التحميلات باللغة العربية في الوضع الفاتح، مع حالات الملفات ونسب التقدّم](docs/media/downloads-ar.png)

</details>

## Install and update

| Option | What to do |
| --- | --- |
| **First install** | Open the [latest release](https://github.com/AboElsid/AD-DM/releases/latest) and run `AD-DM-Setup-v*.exe` for Windows x64. Choose English or Arabic during setup. |
| **Standalone** | Download [`AD-DM.exe`](https://github.com/AboElsid/AD-DM/releases/latest/download/AD-DM.exe) and run it from a writable folder. |
| **Already installed** | Open **More → About & updates**. Choose **Download update**, then **Restart and update** once active transfers are finished or paused. |

Release builds bundle the browser extension, yt-dlp, and FFmpeg. AD-DM prepares the bundled media tools when needed. App updates verify the published SHA-256 and use a smaller patch when one matches the installed executable. Your settings, history, and partial downloads stay in your profile.

If you use 4.0.2 or earlier, install the latest release to get the built-in updater.

## Browser extension

1. In AD-DM, open **More → Browser extension** and copy the folder path shown there.
2. In Chrome or Edge, open `chrome://extensions` or `edge://extensions` and turn on **Developer mode**.
3. Choose **Load unpacked** and select the AD-DM extension folder.
4. Keep AD-DM running. Use **Send browser downloads to AD-DM** in the extension popup to control automatic handoff. For media, use the popup or the AD-DM button on a supported video page.

The browser continues downloading if AD-DM is unavailable or declines the handoff. After updating AD-DM, reload the unpacked extension and refresh tabs that use it. The yt-dlp update control is under **Settings → Downloads**.

## Privacy and local data

AD-DM runs without ads, telemetry, or an account. Queue data, settings, and history stay on your device. The browser extension connects to the app through a loopback-only service at `127.0.0.1`. Windows Setup registers `addm://` for the current user so the extension can launch AD-DM.

## Build from source

AD-DM uses Rust with eframe/egui for the native Windows UI, Tokio for background work, and Axum for the local browser bridge.

```powershell
git clone https://github.com/AboElsid/AD-DM.git
cd AD-DM
cargo build --release --locked --manifest-path fastdm-rs/Cargo.toml
```

A source build uses external media tools.

<details>
<summary>Package and publish a Windows release</summary>

With GitHub CLI access, run [`scripts/package-windows.ps1`](scripts/package-windows.ps1) to bundle the Windows media tools and browser extension.

```powershell
.\scripts\package-windows.ps1 -OutputDirectory .\dist
```

To publish, update the version in `fastdm-rs/Cargo.toml` and regenerate `Cargo.lock`. Commit the changes and push a matching `vX.Y.Z` tag. The [release workflow](.github/workflows/release-windows.yml) builds and tests the installer, publishes `AD-DM.exe`, and verifies update patches for up to two recent eligible releases. Published patches reconstruct the full binary byte for byte and save at least 25% of its download size.

</details>

## Support

Built by **DR.AD (AD Studio) · AboElsid**. Get help on [Discord](https://discord.gg/QJC8KWZ6F6) or report a bug in [GitHub Issues](https://github.com/AboElsid/AD-DM/issues).
