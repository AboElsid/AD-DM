use std::process::Stdio;
use std::sync::{
    atomic::{AtomicBool, Ordering},
    Arc,
};

use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};
use tokio::process::Command;

use crate::browser_session::MEDIA_COOKIES_FAILED;
use crate::config::{ffmpeg_location, ytdlp_path};
use crate::manager::DownloadManager;
use crate::models::DownloadTask;
use crate::network_settings::{self, ProxyRoute, INVALID_NETWORK_SETTINGS, MEDIA_PROXY_FAILED};

pub const MEDIA_UNSUPPORTED: &str = "No downloadable media found; try a video or audio link";
pub const MEDIA_SIGN_IN: &str = "This media needs a signed-in browser session";
pub const MEDIA_DRM: &str = "This media uses DRM protection";

fn configure_media_proxy(cmd: &mut Command, proxy: ProxyRoute) -> Option<String> {
    match proxy {
        ProxyRoute::System => None,
        ProxyRoute::Direct => {
            cmd.args(["--proxy", ""]);
            None
        }
        ProxyRoute::Manual(url) => {
            cmd.args(["--config-locations", "-"]).stdin(Stdio::piped());
            Some(network_settings::ytdlp_proxy_input(&url))
        }
    }
}

pub(crate) async fn available_resolutions(
    manager: &DownloadManager,
    url: reqwest::Url,
    referer: Option<reqwest::Url>,
) -> Option<Vec<(u32, u32)>> {
    static PROBES: tokio::sync::Semaphore = tokio::sync::Semaphore::const_new(3);
    let _permit = PROBES.try_acquire().ok()?;
    let settings = manager.get_settings();
    let route = settings.proxy.route().ok()?;
    let user_agent = network_settings::user_agent(&settings.custom_user_agent).ok()?;
    let (ytdlp, runtime) = tokio::task::spawn_blocking({
        let url = url.clone();
        move || {
            #[cfg(windows)]
            let runtime = crate::config::media_javascript_runtime(url.as_str());
            #[cfg(not(windows))]
            let runtime: Option<String> = { let _ = url; None };
            (ytdlp_path(), runtime)
        }
    }).await.ok()?;
    let mut cmd = Command::new(ytdlp);
    cmd.kill_on_drop(true).stdout(Stdio::piped()).stderr(Stdio::null());
    #[cfg(windows)]
    cmd.creation_flags(0x08000000);

    let proxy_input = configure_media_proxy(&mut cmd, route);
    cmd.args(["--no-playlist", "--skip-download", "--dump-single-json", "--no-warnings",
        "--socket-timeout", "8", "--extractor-retries", "0", "--user-agent", user_agent]);
    if let Some(runtime) = runtime {
        cmd.args(["--js-runtimes", &runtime]);
    }
    if let Some(browser) = settings.cookies_from_browser.yt_dlp_name() {
        cmd.args(["--no-cookies", "--cookies-from-browser", browser]);
    } else {
        cmd.arg("--no-cookies-from-browser");
    }
    if let Some(referer) = &referer {
        cmd.args(["--referer", referer.as_str()]);
    }
    cmd.arg("--").arg(url.as_str());

    let mut child = cmd.spawn().ok()?;
    #[cfg(windows)]
    let _process_tree = super::windows_job::kill_tree_on_drop(&child).ok();
    let output = tokio::time::timeout(std::time::Duration::from_secs(24), async {
        if let Some(proxy_input) = proxy_input {
            let mut stdin = child.stdin.take()?;
            stdin.write_all(proxy_input.as_bytes()).await.ok()?;
        }
        child.wait_with_output().await.ok()
    }).await.ok()??;
    if !output.status.success() {
        return None;
    }
    let info: serde_json::Value = serde_json::from_slice(&output.stdout).ok()?;
    let mut resolutions = std::collections::BTreeSet::new();
    for format in info.get("formats")?.as_array()? {
        if format["vcodec"].as_str() == Some("none") || format["has_drm"].as_bool() == Some(true) {
            continue;
        }
        let (Some(width), Some(height)) = (format["width"].as_u64(), format["height"].as_u64()) else {
            continue;
        };
        if (1..=16384).contains(&width) && (1..=16384).contains(&height) {
            resolutions.insert((width as u32, height as u32));
        }
    }
    Some(resolutions.into_iter().collect())
}

fn exact_format(quality: &str) -> Option<String> {
    if let Some(tier) = quality.strip_prefix("Tier ").and_then(|value| value.strip_suffix('p')) {
        let tier = tier.parse::<u32>().ok()?;
        if !(1..=16384).contains(&tier) {
            return None;
        }
        let landscape = format!("[height={tier}][width>={tier}]");
        let portrait = format!("[width={tier}][height>{tier}]");
        return Some(format!(
            "bestvideo{landscape}+bestaudio/bestvideo{portrait}+bestaudio/best{landscape}/best{portrait}/bestvideo{landscape}/bestvideo{portrait}"
        ));
    }
    let (width, height) = quality.strip_prefix("Exact ")?.split_once('x')?;
    let (width, height) = (width.parse::<u32>().ok()?, height.parse::<u32>().ok()?);
    if !(1..=16384).contains(&width) || !(1..=16384).contains(&height) {
        return None;
    }
    let filter = format!("[width={width}][height={height}]");
    Some(format!("bestvideo{filter}+bestaudio/best{filter}/bestvideo{filter}"))
}

pub async fn run_media(
    manager: Arc<DownloadManager>,
    task: DownloadTask,
    cancel: Arc<AtomicBool>,
    pause: Arc<AtomicBool>,
    rate: Option<u64>,
) {
    let task_id = task.id.clone();
    manager.update_task(&task_id, |t| {
        t.status = "Preparing media tools...".into();
    });

    let url = task.url.clone();
    let Ok((ytdlp, ffmpeg, js_runtime)) = tokio::task::spawn_blocking(move || {
        #[cfg(windows)]
        let js_runtime = crate::config::media_javascript_runtime(&url);
        #[cfg(not(windows))]
        let js_runtime: Option<String> = { let _ = url; None };
        (ytdlp_path(), ffmpeg_location(), js_runtime)
    }).await else {
        manager.update_task(&task_id, |task| {
            task.state = "error".into();
            task.status = "Could not prepare media tools".into();
        });
        return;
    };
    if cancel.load(Ordering::Relaxed) || pause.load(Ordering::Relaxed) {
        manager.update_task(&task_id, |task| {
            if cancel.load(Ordering::Relaxed) {
                task.state = "error".into();
                task.status = "Cancelled".into();
            } else {
                task.state = "paused".into();
                task.status = "Paused".into();
            }
        });
        return;
    }
    manager.update_task(&task_id, |t| t.status = "Fetching media metadata...".into());

    let mut cmd = Command::new(ytdlp);
    cmd.stdout(Stdio::piped()).stderr(Stdio::piped()).kill_on_drop(true);

    #[cfg(windows)]
    cmd.creation_flags(0x08000000); // CREATE_NO_WINDOW

    let is_audio = task.mode == "Audio (MP3)";
    let outtmpl = if task.playlist {
        r"%(playlist_title)s\%(playlist_index)02d - %(title)s.%(ext)s"
    } else {
        "%(title)s.%(ext)s"
    };

    let settings = manager.get_settings();
    let (Ok(proxy), Ok(user_agent)) = (
        settings.proxy.route(), network_settings::user_agent(&settings.custom_user_agent),
    ) else {
        manager.update_task(&task_id, |task| {
            task.state = "error".into();
            task.status = INVALID_NETWORK_SETTINGS.into();
        });
        return;
    };
    let private_proxy = !settings.proxy.username.is_empty() && matches!(proxy, ProxyRoute::Manual(_));
    let proxy_input = configure_media_proxy(&mut cmd, proxy);
    let frags = if rate.is_some() {
        1
    } else {
        settings.concurrent_fragments.clamp(2, 16)
    }.to_string();
    let bitrate = settings.audio_bitrate;

    cmd.args([
        "--continue",
        "--retries",
        "infinite",
        "--fragment-retries",
        "infinite",
        "--retry-sleep",
        "3",
        "--newline",
        "--progress",
        "--progress-template",
        "download:ADDM_PROGRESS|%(progress._percent_str)s|%(progress.speed)s|%(progress.eta)s|%(progress.downloaded_bytes)s|%(progress.total_bytes,progress.total_bytes_estimate)s|%(progress._default_template)s",
        "--print",
        "before_dl:ADDM_TITLE:%(title)j",
        "--print",
        "after_move:FASTDM_FILE:%(filepath)s",
        "--concurrent-fragments",
        &frags,
        "--user-agent",
        user_agent,
        "--paths",
        &format!("home:{}", task.save_dir),
        "-o",
        outtmpl,
    ]);

    if let Some(rate) = rate {
        cmd.args(["--limit-rate", &rate.to_string()]);
    }
    let cookie_browser = settings.cookies_from_browser.yt_dlp_name();
    if let Some(browser) = cookie_browser {
        cmd.args(["--no-cookies", "--cookies-from-browser", browser]);
    } else {
        cmd.arg("--no-cookies-from-browser");
    }

    if let Some(ff_dir) = ffmpeg {
        cmd.args(["--ffmpeg-location", &ff_dir]);
    }
    if let Some(runtime) = js_runtime {
        cmd.args(["--js-runtimes", &runtime]);
    }
    if !task.playlist {
        cmd.arg("--no-playlist");
    }
    if !task.referer.is_empty() {
        cmd.args(["--referer", &task.referer]);
    }

    if is_audio {
        cmd.args(["-f", "bestaudio/best", "-x", "--audio-format", "mp3", "--audio-quality", &bitrate]);
    } else {
        let exact = exact_format(&task.quality);
        let fmt = exact.as_deref().unwrap_or(match task.quality.as_str() {
            "2160p (4K)" => "bestvideo[height<=2160]+bestaudio/best[height<=2160]/best",
            "1440p" => "bestvideo[height<=1440]+bestaudio/best[height<=1440]/best",
            "1080p" => "bestvideo[height<=1080]+bestaudio/best[height<=1080]/best",
            "720p" => "bestvideo[height<=720]+bestaudio/best[height<=720]/best",
            "480p" => "bestvideo[height<=480]+bestaudio/best[height<=480]/best",
            "360p" => "bestvideo[height<=360]+bestaudio/best[height<=360]/best",
            _ => "bestvideo+bestaudio/best",
        });
        cmd.args([
            "-f", fmt, "-S", "res,vcodec:h264,acodec:aac", "--merge-output-format", "mp4/mkv",
        ]);
    }

    if task.subtitles && !is_audio {
        cmd.args(["--write-subs", "--write-auto-subs", "--sub-langs", "ar,en", "--embed-subs"]);
    }

    if !task.trim_start.is_empty() || !task.trim_end.is_empty() {
        let start = if task.trim_start.is_empty() { "00:00" } else { &task.trim_start };
        let end = if task.trim_end.is_empty() { "inf" } else { &task.trim_end };
        cmd.args(["--download-sections", &format!("*{}-{}", start, end), "--force-keyframes-at-cuts"]);
    }

    cmd.arg("--").arg(&task.url);

    let mut child = match cmd.spawn() {
        Ok(c) => c,
        Err(e) => {
            manager.update_task(&task_id, |t| {
                t.state = "error".into();
                t.status = format!("Failed to launch yt-dlp: {}", e);
            });
            return;
        }
    };

    // yt-dlp can leave an FFmpeg child running when the queue reaches a stop time.
    #[cfg(windows)]
    let process_tree = super::windows_job::kill_tree_on_drop(&child).ok();

    if let Some(proxy_input) = proxy_input {
        let delivered = if let Some(mut stdin) = child.stdin.take() {
            matches!(tokio::time::timeout(std::time::Duration::from_secs(10),
                stdin.write_all(proxy_input.as_bytes())).await, Ok(Ok(())))
        } else {
            false
        };
        if !delivered {
            manager.update_task(&task_id, |task| {
                task.state = "error".into();
                task.status = MEDIA_PROXY_FAILED.into();
            });
            return;
        }
    }

    let errors = child.stderr.take().map(|stderr| tokio::spawn(async move {
        let mut reader = BufReader::new(stderr).lines();
        let mut last_error = String::new();
        while let Ok(Some(line)) = reader.next_line().await {
            if line.starts_with("ERROR:") {
                last_error = line.chars().take(400).collect();
            }
        }
        last_error
    }));

    let mut saved_paths = std::collections::HashSet::new();
    if let Some(stdout) = child.stdout.take() {
        let mut reader = BufReader::new(stdout).lines();
        loop {
            if cancel.load(Ordering::Relaxed) || pause.load(Ordering::Relaxed) {
                break;
            }
            let line = match tokio::time::timeout(
                std::time::Duration::from_millis(250),
                reader.next_line(),
            ).await {
                Ok(Ok(Some(line))) => line,
                Ok(_) => break,
                Err(_) => continue,
            };
            if let Some(value) = line.strip_prefix("ADDM_TITLE:") {
                if let Ok(title) = serde_json::from_str::<String>(value) {
                    manager.update_task(&task_id, |t| {
                        if t.title == "Fetching..." && !title.trim().is_empty() {
                            t.title = title;
                        }
                    });
                }
            } else if let Some(fp) = line.strip_prefix("FASTDM_FILE:") {
                let path_str = fp.trim().to_string();
                if !path_str.is_empty() {
                    saved_paths.insert(path_str.clone());
                }
                manager.update_task(&task_id, |t| {
                    t.file_path = path_str;
                });
            } else if let Some(progress) = line.strip_prefix("ADDM_PROGRESS|") {
                let values: Vec<_> = progress.splitn(6, '|').collect();
                if let [percent, speed, eta, downloaded, total, status] = values.as_slice() {
                    manager.update_task(&task_id, |t| {
                        if let Ok(percent) = percent.trim().trim_end_matches('%').parse::<f64>() {
                            t.progress = (percent / 100.0).clamp(0.0, 1.0);
                        }
                        t.speed_bytes_per_sec = speed.parse::<f64>().ok()
                            .filter(|speed| speed.is_finite() && *speed >= 0.0)
                            .map(|speed| speed as u64);
                        t.eta_seconds = eta.parse().ok();
                        t.transferred_bytes = downloaded.parse().ok();
                        t.transfer_total_bytes = total.parse().ok();
                        if t.progress >= 1.0 {
                            t.speed_bytes_per_sec = None;
                            t.eta_seconds = None;
                            t.status = "Finalizing media...".into();
                        } else {
                            t.status = status.trim().to_owned();
                        }
                    });
                }
            } else if line.contains("[Merger]") || line.contains("[ExtractAudio]") {
                manager.update_task(&task_id, |t| {
                    t.progress = 1.0;
                    t.speed_bytes_per_sec = None;
                    t.eta_seconds = None;
                    t.status = "Merging & finalizing with FFmpeg...".into();
                });
            }
        }
    }

    let result = tokio::select! {
        biased;
        () = super::wait_for_interrupt(&cancel, &pause) => {
            #[cfg(windows)]
            drop(process_tree);
            let _ = child.kill().await;
            manager.update_task(&task_id, |task| {
                if cancel.load(Ordering::Relaxed) {
                    task.state = "error".into();
                    task.status = "Cancelled".into();
                } else {
                    task.state = "paused".into();
                    task.status = "Paused — click Resume to continue".into();
                }
            });
            return;
        }
        result = child.wait() => result,
    };
    #[cfg(windows)]
    drop(process_tree);

    match result {
        Ok(status) if status.success() => {
            // A playlist may produce several files. Only report a total when
            // all outputs reported by yt-dlp can be measured.
            let mut final_size = (!saved_paths.is_empty()).then_some(0_u64);
            for path in saved_paths {
                let size = tokio::fs::metadata(path).await.ok()
                    .filter(|metadata| metadata.is_file())
                    .map(|metadata| metadata.len());
                final_size = final_size.zip(size).and_then(|(total, size)| total.checked_add(size));
            }
            manager.update_task(&task_id, |t| {
                t.state = "done".into();
                t.progress = 1.0;
                t.final_size_bytes = final_size;
                t.status = "Completed  •  Saved to folder".into();
            });
        }
        _ => {
            let error = if let Some(errors) = errors {
                errors.await.unwrap_or_default()
            } else {
                String::new()
            };
            manager.update_task(&task_id, |t| {
                t.state = "paused".into();
                let detail = error.to_ascii_lowercase();
                t.status = if cookie_browser.is_some() && (detail.contains("cookie") || detail.contains("dpapi")) {
                    MEDIA_COOKIES_FAILED.into()
                } else if detail.contains("drm protected") || detail.contains("drm protection") {
                    t.state = "error".into();
                    MEDIA_DRM.into()
                } else if detail.contains("unsupported url") || detail.contains("no video formats found") {
                    t.state = "error".into();
                    MEDIA_UNSUPPORTED.into()
                } else if detail.contains("login required") || detail.contains("log in")
                    || detail.contains("login to") || detail.contains("sign in")
                {
                    t.state = "error".into();
                    MEDIA_SIGN_IN.into()
                } else if private_proxy {
                    MEDIA_PROXY_FAILED.into()
                } else if error.is_empty() {
                    "Interrupted — click Resume to continue".into()
                } else {
                    error
                };
            });
        }
    }
}
