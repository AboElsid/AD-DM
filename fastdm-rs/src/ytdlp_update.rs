use std::path::PathBuf;
use std::process::Stdio;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use anyhow::{ensure, Context};
use eframe::egui;
use serde::Deserialize;
use sha2::{Digest, Sha256};
use tokio::{io::AsyncWriteExt, process::Command};

use crate::config::{managed_ytdlp_path, ytdlp_path};

const REPOSITORY: &str = "https://github.com/yt-dlp/yt-dlp";
const LATEST_RELEASE: &str = "https://api.github.com/repos/yt-dlp/yt-dlp/releases/latest";
const BINARY_SIZE_LIMIT: u64 = 100 * 1024 * 1024;

#[derive(Clone, Copy)]
pub enum UpdateStatus {
    CheckingVersion,
    Ready,
    Missing,
    CheckingRelease,
    Downloading { received: u64, total: Option<u64> },
    Verifying,
    UpToDate,
    Updated,
    Failed,
}

impl UpdateStatus {
    pub fn busy(self) -> bool {
        matches!(
            self,
            Self::CheckingVersion
                | Self::CheckingRelease
                | Self::Downloading { .. }
                | Self::Verifying
        )
    }
}

#[derive(Clone)]
pub struct UpdateState {
    pub version: Option<String>,
    pub status: UpdateStatus,
}

#[derive(Clone)]
pub struct Updater(Arc<Mutex<UpdateState>>);

impl Updater {
    pub fn get(ctx: &egui::Context) -> Self {
        let id = egui::Id::new("ytdlp_updater");
        let stored = ctx.data(|data| data.get_temp::<Self>(id));
        if let Some(updater) = stored {
            return updater;
        }
        let updater = Self(Arc::new(Mutex::new(UpdateState {
            version: None,
            status: UpdateStatus::CheckingVersion,
        })));
        ctx.data_mut(|data| data.insert_temp(id, updater.clone()));
        let worker = updater.clone();
        let ctx = ctx.clone();
        tokio::spawn(async move {
            let version = installed_version().await;
            let status = if version.is_some() {
                UpdateStatus::Ready
            } else {
                UpdateStatus::Missing
            };
            *worker.0.lock().unwrap() = UpdateState { version, status };
            ctx.request_repaint();
        });
        updater
    }

    pub fn snapshot(&self) -> UpdateState {
        self.0.lock().unwrap().clone()
    }

    pub fn start(&self, ctx: &egui::Context) {
        {
            let mut state = self.0.lock().unwrap();
            if state.status.busy() {
                return;
            }
            state.status = UpdateStatus::CheckingRelease;
        }
        let worker = self.clone();
        let ctx = ctx.clone();
        tokio::spawn(async move {
            match update(|status| {
                worker.0.lock().unwrap().status = status;
                ctx.request_repaint();
            })
            .await
            {
                Ok((version, status)) => {
                    *worker.0.lock().unwrap() = UpdateState {
                        version: Some(version),
                        status,
                    };
                }
                Err(error) => {
                    eprintln!("yt-dlp update failed: {error:#}");
                    worker.0.lock().unwrap().status = UpdateStatus::Failed;
                }
            }
            ctx.request_repaint();
        });
    }
}

async fn installed_version() -> Option<String> {
    let executable = tokio::task::spawn_blocking(ytdlp_path).await.ok()?;
    let output = tokio::time::timeout(
        Duration::from_secs(10),
        Command::new(executable)
            .args(["--ignore-config", "--version"])
            .stdin(Stdio::null())
            .kill_on_drop(true)
            .creation_flags(0x08000000)
            .output(),
    )
    .await
    .ok()?
    .ok()?;
    let version = std::str::from_utf8(&output.stdout).ok()?.trim();
    (output.status.success() && version_number(version).is_some()).then(|| version.to_owned())
}

#[derive(Deserialize)]
struct Release {
    tag_name: String,
}

async fn update(progress: impl Fn(UpdateStatus)) -> anyhow::Result<(String, UpdateStatus)> {
    let client = reqwest::Client::builder()
        .user_agent(concat!("AD-DM/", env!("CARGO_PKG_VERSION")))
        .https_only(true)
        .connect_timeout(Duration::from_secs(15))
        .timeout(Duration::from_secs(300))
        .build()?;
    let release: Release = client
        .get(LATEST_RELEASE)
        .send()
        .await?
        .error_for_status()?
        .json()
        .await?;
    let latest = version_number(&release.tag_name).context("Invalid yt-dlp release tag")?;
    if let Some(current) = installed_version().await {
        if version_number(&current).is_some_and(|version| version >= latest) {
            return Ok((current, UpdateStatus::UpToDate));
        }
    }

    let asset = match std::env::consts::ARCH {
        "x86" => "yt-dlp_x86.exe",
        "aarch64" => "yt-dlp_arm64.exe",
        "x86_64" => "yt-dlp.exe",
        arch => anyhow::bail!("No Windows yt-dlp binary for {arch}"),
    };
    let release_url = format!("{REPOSITORY}/releases/download/{}", release.tag_name);
    let checksums = client
        .get(format!("{release_url}/SHA2-256SUMS"))
        .send()
        .await?
        .error_for_status()?
        .text()
        .await?;
    let expected = checksum_for(&checksums, asset).context("Release checksum is missing")?;
    let mut response = client
        .get(format!("{release_url}/{asset}"))
        .send()
        .await?
        .error_for_status()?;
    let total = response.content_length();
    ensure!(
        total.is_none_or(|size| size <= BINARY_SIZE_LIMIT),
        "yt-dlp binary is too large"
    );

    let destination = managed_ytdlp_path();
    let runtime = destination
        .parent()
        .context("Missing yt-dlp runtime directory")?;
    tokio::fs::create_dir_all(runtime).await?;
    let staging_path = runtime.join(format!(".yt-dlp-{}.download", uuid::Uuid::new_v4()));
    let mut file = tokio::fs::OpenOptions::new()
        .create_new(true)
        .write(true)
        .open(&staging_path)
        .await?;
    let staging = StagingFile(staging_path);
    let download = async {
        let mut hasher = Sha256::new();
        let mut received = 0;
        progress(UpdateStatus::Downloading { received, total });
        while let Some(bytes) = response.chunk().await? {
            received += bytes.len() as u64;
            ensure!(received <= BINARY_SIZE_LIMIT, "yt-dlp binary is too large");
            file.write_all(&bytes).await?;
            hasher.update(&bytes);
            progress(UpdateStatus::Downloading { received, total });
        }

        progress(UpdateStatus::Verifying);
        let actual = format!("{:x}", hasher.finalize());
        ensure!(
            actual.eq_ignore_ascii_case(expected),
            "yt-dlp SHA-256 verification failed"
        );
        file.sync_all().await?;
        Ok::<_, anyhow::Error>(())
    }
    .await;
    drop(file);
    download?;
    tokio::fs::rename(&staging.0, &destination)
        .await
        .context("Could not replace the managed yt-dlp executable")?;
    Ok((release.tag_name, UpdateStatus::Updated))
}

struct StagingFile(PathBuf);

impl Drop for StagingFile {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.0);
    }
}

fn checksum_for<'a>(manifest: &'a str, asset: &str) -> Option<&'a str> {
    manifest.lines().find_map(|line| {
        let mut fields = line.split_whitespace();
        let checksum = fields.next()?;
        let name = fields.next()?.trim_start_matches('*');
        (name == asset
            && checksum.len() == 64
            && checksum.bytes().all(|byte| byte.is_ascii_hexdigit()))
        .then_some(checksum)
    })
}

fn version_number(version: &str) -> Option<[u32; 4]> {
    let mut parsed = [0; 4];
    let mut components = version.split('.');
    for number in &mut parsed[..3] {
        *number = components.next()?.parse().ok()?;
    }
    if let Some(build) = components.next() {
        parsed[3] = build.parse().ok()?;
    }
    components.next().is_none().then_some(parsed)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_the_exact_binary_in_the_release_manifest() {
        let expected = "a".repeat(64);
        let manifest = format!(
            "{}  yt-dlp_x86.exe\n{expected} *yt-dlp.exe\ninvalid  yt-dlp_arm64.exe",
            "b".repeat(64)
        );
        assert_eq!(
            checksum_for(&manifest, "yt-dlp.exe"),
            Some(expected.as_str())
        );
        assert_eq!(checksum_for(&manifest, "yt-dlp_arm64.exe"), None);
    }

    #[test]
    fn compares_calendar_versions_numerically() {
        assert!(version_number("2026.10.1") > version_number("2026.9.2"));
        assert!(version_number("2026.10.1.231001") > version_number("2026.10.1"));
        assert_eq!(version_number("../../file"), None);
    }
}
