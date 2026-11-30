use std::{
    ffi::OsStr,
    io::Read,
    os::windows::{ffi::OsStrExt, fs::OpenOptionsExt, process::CommandExt},
    path::{Path, PathBuf},
    process::Command,
    sync::{
        atomic::{AtomicBool, Ordering},
        Arc, Mutex,
    },
    time::Duration,
};

use anyhow::{ensure, Context, Result};
use eframe::egui;
use serde::Deserialize;
use sha2::{Digest, Sha256};
use tokio::io::AsyncWriteExt;
use uuid::Uuid;
use windows_sys::Win32::{
    Foundation::{CloseHandle, ERROR_INVALID_PARAMETER, WAIT_OBJECT_0},
    Storage::FileSystem::{ReplaceFileW, FILE_SHARE_READ},
    System::Threading::{OpenProcess, WaitForSingleObject},
};

use crate::manager::DownloadManager;

pub const VERSION: &str = env!("CARGO_PKG_VERSION");
pub const RELEASES: &str = "https://github.com/AboElsid/AD-DM/releases";
const LATEST: &str = "https://api.github.com/repos/AboElsid/AD-DM/releases/latest";
const ASSET: &str = "AD-DM.exe";
const LIMIT: u64 = 100 * 1024 * 1024;
const SYNCHRONIZE: u32 = 0x0010_0000;

#[derive(Clone)]
pub enum Status {
    Checking,
    Current,
    Available(Offer),
    Downloading { received: u64, total: u64 },
    Ready(Arc<Prepared>),
    Failed,
}

#[derive(Clone)]
pub struct Offer {
    pub version: String,
    url: String,
    size: u64,
    digest: String,
}

pub struct Prepared {
    path: PathBuf,
    destination: PathBuf,
    digest: String,
    handed_off: AtomicBool,
}

impl Drop for Prepared {
    fn drop(&mut self) {
        if !self.handed_off.load(Ordering::Relaxed) {
            let _ = std::fs::remove_file(&self.path);
        }
    }
}

#[derive(Clone)]
pub struct Updater {
    state: Arc<Mutex<Status>>,
    runtime: tokio::runtime::Handle,
}

impl Updater {
    pub fn new(ctx: &egui::Context, runtime: tokio::runtime::Handle) -> Self {
        let updater = Self {
            state: Arc::new(Mutex::new(Status::Current)),
            runtime,
        };
        updater.check(ctx);
        updater
    }

    pub fn status(&self) -> Status {
        self.state.lock().unwrap().clone()
    }

    pub fn check(&self, ctx: &egui::Context) {
        let mut state = self.state.lock().unwrap();
        if matches!(
            *state,
            Status::Checking | Status::Downloading { .. } | Status::Ready(_)
        ) {
            return;
        }
        *state = Status::Checking;
        drop(state);
        let updater = self.clone();
        let ctx = ctx.clone();
        self.runtime.spawn(async move {
            updater.publish(&ctx, check().await);
        });
    }

    pub fn download(&self, ctx: &egui::Context) {
        let mut state = self.state.lock().unwrap();
        let Status::Available(offer) = &*state else {
            return;
        };
        let offer = offer.clone();
        *state = Status::Downloading {
            received: 0,
            total: offer.size,
        };
        drop(state);
        let updater = self.clone();
        let ctx = ctx.clone();
        self.runtime.spawn(async move {
            let result = prepare(offer, |received, total| {
                *updater.state.lock().unwrap() = Status::Downloading { received, total };
                ctx.request_repaint();
            })
            .await;
            updater.publish(
                &ctx,
                result.map(|prepared| Status::Ready(Arc::new(prepared))),
            );
        });
    }

    pub fn install(&self, manager: &DownloadManager) -> Result<bool> {
        let Status::Ready(update) = self.status() else {
            return Ok(false);
        };
        manager.start_app_update(|| {
            let read_lock = std::fs::OpenOptions::new()
                .read(true)
                .share_mode(FILE_SHARE_READ)
                .open(&update.path)?;
            verify_hash(&read_lock, &update.digest)?;
            Command::new(&update.path)
                .arg("--apply-update")
                .arg(std::process::id().to_string())
                .arg(&update.destination)
                .arg(&update.digest)
                .creation_flags(0x08000000)
                .spawn()
                .context("Could not launch AD-DM update")?;
            update.handed_off.store(true, Ordering::Relaxed);
            Ok(())
        })
    }

    fn publish(&self, ctx: &egui::Context, result: Result<Status>) {
        *self.state.lock().unwrap() = result.unwrap_or_else(|error| {
            eprintln!("AD-DM update: {error:#}");
            Status::Failed
        });
        ctx.request_repaint();
    }
}

#[derive(Deserialize)]
struct GithubRelease {
    tag_name: String,
    draft: bool,
    prerelease: bool,
    assets: Vec<Asset>,
}

#[derive(Deserialize)]
struct Asset {
    name: String,
    browser_download_url: String,
    size: u64,
    digest: Option<String>,
}

fn version(tag: &str) -> Option<[u32; 3]> {
    let mut fields = tag.strip_prefix('v').unwrap_or(tag).split('.');
    let number = [
        fields.next()?.parse().ok()?,
        fields.next()?.parse().ok()?,
        fields.next()?.parse().ok()?,
    ];
    fields.next().is_none().then_some(number)
}

fn offer(release: GithubRelease, current: [u32; 3]) -> Result<Option<Offer>> {
    let latest = version(&release.tag_name).context("Invalid release version")?;
    if release.draft || release.prerelease || latest <= current {
        return Ok(None);
    }
    let url = format!(
        "{RELEASES}/download/v{}.{}.{}/{ASSET}",
        latest[0], latest[1], latest[2]
    );
    let asset = release
        .assets
        .into_iter()
        .find(|asset| asset.name == ASSET && asset.browser_download_url == url)
        .context("The Windows release is missing its update asset")?;
    let digest = asset
        .digest
        .as_deref()
        .and_then(|digest| digest.strip_prefix("sha256:"))
        .filter(|hash| hash.len() == 64 && hash.bytes().all(|byte| byte.is_ascii_hexdigit()))
        .context("The release SHA-256 is missing")?
        .to_owned();
    ensure!((1..=LIMIT).contains(&asset.size), "Unexpected update size");
    Ok(Some(Offer {
        version: release.tag_name,
        url,
        size: asset.size,
        digest,
    }))
}

fn client() -> Result<reqwest::Client> {
    Ok(reqwest::Client::builder()
        .https_only(true)
        .user_agent(concat!("AD-DM/", env!("CARGO_PKG_VERSION")))
        .connect_timeout(Duration::from_secs(10))
        .timeout(Duration::from_secs(180))
        .redirect(reqwest::redirect::Policy::custom(|attempt| {
            if attempt.previous().len() < 5
                && matches!(
                    attempt.url().host_str(),
                    Some(
                        "github.com"
                            | "release-assets.githubusercontent.com"
                            | "objects.githubusercontent.com"
                    )
                )
            {
                attempt.follow()
            } else {
                attempt.error("Unexpected GitHub download redirect")
            }
        }))
        .build()?)
}

async fn check() -> Result<Status> {
    let release = client()?
        .get(LATEST)
        .send()
        .await?
        .error_for_status()?
        .json()
        .await?;
    Ok(offer(
        release,
        version(VERSION).context("Invalid application version")?,
    )?
    .map_or(Status::Current, Status::Available))
}

async fn prepare(offer: Offer, progress: impl Fn(u64, u64)) -> Result<Prepared> {
    ensure!(
        std::env::consts::ARCH == "x86_64",
        "This update is for Windows x64"
    );
    let destination = std::env::current_exe()?;
    ensure!(
        destination
            .file_name()
            .is_some_and(|name| name.eq_ignore_ascii_case("AD-DM.exe")),
        "In-app updates require the AD-DM.exe filename"
    );
    let directory = destination.parent().context("Could not locate AD-DM")?;
    // The staged update must be beside the installed executable to replace it atomically.
    let mut response = client()?.get(&offer.url).send().await?.error_for_status()?;
    let stage_path = directory.join(format!(".ad-dm-{}.update.exe", Uuid::new_v4()));
    let mut file = tokio::fs::OpenOptions::new()
        .create_new(true)
        .write(true)
        .open(&stage_path)
        .await?;
    let prepared = Prepared {
        path: stage_path,
        destination,
        digest: offer.digest,
        handed_off: AtomicBool::new(false),
    };
    let mut sha = Sha256::new();
    let mut received = 0;
    let result = async {
        while let Some(chunk) = response.chunk().await? {
            received += chunk.len() as u64;
            ensure!(received <= offer.size, "Unexpected update size");
            file.write_all(&chunk).await?;
            sha.update(&chunk);
            progress(received, offer.size);
        }
        ensure!(received == offer.size, "Incomplete update");
        ensure!(
            format!("{:x}", sha.finalize()).eq_ignore_ascii_case(&prepared.digest),
            "AD-DM release SHA-256 does not match"
        );
        file.sync_all().await?;
        Ok::<_, anyhow::Error>(())
    }
    .await;
    drop(file);
    result?;
    Ok(prepared)
}

fn is_stage(path: &Path) -> bool {
    path.file_name()
        .and_then(OsStr::to_str)
        .and_then(|name| name.strip_prefix(".ad-dm-")?.strip_suffix(".update.exe"))
        .is_some_and(|id| Uuid::parse_str(id).is_ok())
}

fn wait_for_exit(pid: u32) -> Result<()> {
    ensure!(
        pid > 0 && pid != std::process::id(),
        "Invalid update process"
    );
    let handle = unsafe { OpenProcess(SYNCHRONIZE, 0, pid) };
    if handle.is_null() {
        let error = std::io::Error::last_os_error();
        if error.raw_os_error() == Some(ERROR_INVALID_PARAMETER as i32) {
            return Ok(());
        }
        return Err(error.into());
    }
    let wait = unsafe { WaitForSingleObject(handle, 45_000) };
    unsafe { CloseHandle(handle) };
    ensure!(wait == WAIT_OBJECT_0, "AD-DM is still running");
    Ok(())
}

fn wide(path: &Path) -> Vec<u16> {
    path.as_os_str().encode_wide().chain(Some(0)).collect()
}

fn verify_hash(mut file: impl Read, digest: &str) -> Result<()> {
    let mut sha = Sha256::new();
    let mut buffer = [0; 64 * 1024];
    loop {
        let size = file.read(&mut buffer)?;
        if size == 0 {
            break;
        }
        sha.update(&buffer[..size]);
    }
    ensure!(
        format!("{:x}", sha.finalize()).eq_ignore_ascii_case(digest),
        "Staged update changed"
    );
    Ok(())
}

pub fn apply(pid: u32, destination: &Path, digest: &str) -> Result<()> {
    let stage = std::env::current_exe()?;
    ensure!(
        is_stage(&stage)
            && stage.parent() == destination.parent()
            && destination
                .file_name()
                .is_some_and(|name| name.eq_ignore_ascii_case("AD-DM.exe")),
        "Invalid AD-DM update path"
    );
    let staged_file = std::fs::OpenOptions::new()
        .read(true)
        .share_mode(FILE_SHARE_READ)
        .open(&stage)?;
    verify_hash(&staged_file, digest)?;
    wait_for_exit(pid)?;

    let replacement = stage.with_extension("replace");
    let backup = stage.with_extension("backup");
    let result = (|| -> Result<()> {
        {
            let mut source = std::fs::File::open(&stage)?;
            let mut output = std::fs::OpenOptions::new()
                .write(true)
                .create_new(true)
                .open(&replacement)?;
            std::io::copy(&mut source, &mut output)?;
            output.sync_all()?;
        }
        let ok = unsafe {
            ReplaceFileW(
                wide(destination).as_ptr(),
                wide(&replacement).as_ptr(),
                wide(&backup).as_ptr(),
                0,
                std::ptr::null_mut(),
                std::ptr::null_mut(),
            )
        };
        if ok == 0 {
            return Err(std::io::Error::last_os_error().into());
        }
        Command::new(destination)
            .arg("--updated-from")
            .arg(std::process::id().to_string())
            .arg(&stage)
            .spawn()?;
        let _ = std::fs::remove_file(&backup);
        Ok(())
    })();
    if result.is_err() {
        let _ = std::fs::remove_file(&replacement);
        if backup.is_file() {
            std::fs::rename(&backup, destination)
                .context("Could not restore the previous AD-DM")?;
        }
        if destination.is_file() {
            let _ = Command::new(destination).spawn();
        }
    }
    result
}

pub fn cleanup(pid: u32, stage: PathBuf) {
    if !is_stage(&stage)
        || std::env::current_exe()
            .ok()
            .is_none_or(|exe| exe.parent() != stage.parent())
    {
        return;
    }
    std::thread::spawn(move || {
        if wait_for_exit(pid).is_ok() {
            let _ = std::fs::remove_file(stage);
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    fn release() -> GithubRelease {
        GithubRelease {
            tag_name: "v4.0.10".into(),
            draft: false,
            prerelease: false,
            assets: vec![Asset {
                name: ASSET.into(),
                browser_download_url: format!("{RELEASES}/download/v4.0.10/{ASSET}"),
                size: 1024,
                digest: Some(format!("sha256:{}", "a".repeat(64))),
            }],
        }
    }

    #[test]
    fn offers_only_new_stable_versions() {
        assert!(offer(release(), [4, 0, 9]).unwrap().is_some());
        assert!(offer(release(), [4, 0, 10]).unwrap().is_none());
        let mut future = release();
        future.prerelease = true;
        assert!(offer(future, [4, 0, 9]).unwrap().is_none());
    }

    #[test]
    fn requires_a_matching_release_asset_and_sha256() {
        let mut incomplete = release();
        incomplete.assets[0].digest = None;
        assert!(offer(incomplete, [4, 0, 9]).is_err());
        let mut foreign = release();
        foreign.assets[0].browser_download_url = "https://example.com/AD-DM.exe".into();
        assert!(offer(foreign, [4, 0, 9]).is_err());
    }
}
