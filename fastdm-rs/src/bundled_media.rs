use std::{
    io::{Cursor, Write},
    path::{Path, PathBuf},
    sync::OnceLock,
};

use anyhow::{ensure, Result};
use uuid::Uuid;

mod embedded {
    include!(concat!(env!("OUT_DIR"), "/embedded_media.rs"));
}

fn bundle_root() -> PathBuf {
    crate::manager::app_config_dir()
        .join("runtime")
        .join(concat!("bundled-", env!("CARGO_PKG_VERSION")))
}

fn write_file(path: &Path, bytes: &[u8]) -> std::io::Result<()> {
    if path.is_file() && std::fs::read(path)? == bytes {
        return Ok(());
    }
    let parent = path.parent().expect("Bundled file has a parent");
    std::fs::create_dir_all(parent)?;
    let temporary = parent.join(format!(".{}.part", Uuid::new_v4()));
    let result = (|| {
        let mut file = std::fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&temporary)?;
        file.write_all(bytes)?;
        file.sync_all()?;
        drop(file);
        std::fs::rename(&temporary, path)
    })();
    if result.is_err() {
        let _ = std::fs::remove_file(&temporary);
    }
    result
}

pub fn ytdlp_path() -> Option<PathBuf> {
    extract_executable("yt-dlp.exe", embedded::YTDLP?)
}

pub fn qjs_path() -> Option<PathBuf> {
    extract_executable("qjs.exe", embedded::QJS?)
}

fn extract_executable(name: &str, bytes: &[u8]) -> Option<PathBuf> {
    let root = bundle_root();
    let path = root.join(name);
    if std::fs::metadata(&path).map(|file| file.len()).ok() != Some(bytes.len() as u64) {
        if let Err(error) = write_file(&path, bytes) {
            eprintln!("Could not prepare bundled {name}: {error}");
            return None;
        }
    }
    if let Some(notices) = embedded::NOTICES {
        let _ = write_file(&root.join("third-party.txt"), notices);
    }
    Some(path)
}

fn ffmpeg_ready(dir: &Path) -> bool {
    ["ffmpeg.exe", "ffprobe.exe"].iter().all(|name| {
        std::fs::metadata(dir.join(name)).is_ok_and(|file| file.is_file() && file.len() > 0)
    })
}

pub fn ffmpeg_location() -> Option<PathBuf> {
    let bytes = embedded::FFMPEG?;
    let root = bundle_root();
    let path = root.join("ffmpeg");
    if !ffmpeg_ready(&path) {
        if let Err(error) = unpack_ffmpeg(bytes, &root, &path) {
            eprintln!("Could not prepare bundled FFmpeg: {error:#}");
            return None;
        }
    }
    if let Some(notices) = embedded::NOTICES {
        let _ = write_file(&root.join("third-party.txt"), notices);
    }
    Some(path)
}

fn unpack_ffmpeg(bytes: &[u8], root: &Path, target: &Path) -> Result<()> {
    let temporary = root.join(format!(".ffmpeg-{}", Uuid::new_v4()));
    std::fs::create_dir_all(root)?;
    std::fs::create_dir(&temporary)?;
    let result = (|| {
        sevenz_rust2::decompress_with_extract_fn(
            Cursor::new(bytes),
            &temporary,
            |entry, input, _| {
                let name = entry.name().rsplit('/').next().unwrap_or_default();
                if !entry.is_directory() && matches!(name, "ffmpeg.exe" | "ffprobe.exe" | "LICENSE")
                {
                    let mut file = std::fs::OpenOptions::new()
                        .create_new(true)
                        .write(true)
                        .open(temporary.join(name))?;
                    std::io::copy(input, &mut file)?;
                    file.sync_all()?;
                }
                Ok(true)
            },
        )?;
        ensure!(
            ffmpeg_ready(&temporary),
            "FFmpeg archive is missing a required executable"
        );
        match std::fs::rename(&temporary, target) {
            Ok(()) => Ok(()),
            Err(_) if ffmpeg_ready(target) => Ok(()),
            Err(error) => Err(error.into()),
        }
    })();
    let _ = std::fs::remove_dir_all(temporary);
    result
}

pub fn extension_dir() -> Option<PathBuf> {
    static EXTENSION: OnceLock<PathBuf> = OnceLock::new();
    if let Some(path) = EXTENSION.get() {
        return Some(path.clone());
    }
    let path = crate::manager::app_config_dir().join("extension");
    refresh_extension_bundle(&path).ok()?;
    let _ = EXTENSION.set(path.clone());
    Some(path)
}


fn refresh_extension_bundle(path: &Path) -> std::io::Result<()> {
    // Replace scripts and translations first, then publish the manifest version.
    for (relative, bytes) in embedded::EXTENSION.iter().filter(|(name, _)| *name != "manifest.json") {
        write_file(&path.join(relative), bytes)?;
    }
    if let Some((_, manifest)) = embedded::EXTENSION.iter().find(|(name, _)| *name == "manifest.json") {
        write_file(&path.join("manifest.json"), manifest)?;
    }
    Ok(())
}

#[cfg(test)]
mod extension_tests {
    use super::*;

    #[test]
    fn updates_an_existing_unpacked_extension_in_its_original_folder() {
        let folder = std::env::temp_dir().join(format!("addm-extension-test-{}", Uuid::new_v4()));
        std::fs::create_dir_all(&folder).unwrap();
        let worker = folder.join("background.js");
        let manifest = folder.join("manifest.json");
        std::fs::write(&worker, "importScripts('download-handoff.js');").unwrap();
        std::fs::write(&manifest, r#"{"version":"2.5.0"}"#).unwrap();
        refresh_extension_bundle(&folder).unwrap();
        refresh_extension_bundle(&folder).unwrap();
        let json: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(manifest).unwrap()).unwrap();
        assert_eq!(json["version"], "2.7.0");
        assert!(std::fs::read_to_string(worker).unwrap().contains("download-capture.js"));
        assert!(std::fs::read_to_string(folder.join("download-capture.js"))
            .unwrap()
            .contains("chrome.downloads.onCreated"));
        assert!(folder.join("youtube-resolutions.js").is_file());
        std::fs::remove_dir_all(folder).unwrap();
    }
}
