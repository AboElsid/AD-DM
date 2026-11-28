use std::process::Stdio;
use std::sync::{
    atomic::{AtomicBool, Ordering},
    Arc,
};

use tokio::io::{AsyncBufReadExt, BufReader};
use tokio::process::Command;

use crate::config::{ffmpeg_location, ytdlp_path, USER_AGENT};
use crate::manager::DownloadManager;
use crate::models::DownloadTask;

pub async fn run_media(
    manager: Arc<DownloadManager>,
    task: DownloadTask,
    cancel: Arc<AtomicBool>,
    pause: Arc<AtomicBool>,
) {
    let task_id = task.id.clone();
    manager.update_task(&task_id, |t| {
        t.status = "Fetching media metadata...".into();
    });

    let mut cmd = Command::new(ytdlp_path());
    cmd.stdout(Stdio::piped()).stderr(Stdio::piped());

    #[cfg(windows)]
    cmd.creation_flags(0x08000000); // CREATE_NO_WINDOW

    let is_audio = task.mode == "Audio (MP3)";
    let outtmpl = if task.playlist {
        format!(r"{}\%(playlist_title)s\%(playlist_index)02d - %(title)s.%(ext)s", task.save_dir)
    } else {
        format!(r"{}\%(title)s.%(ext)s", task.save_dir)
    };

    let settings = manager.get_settings();
    let frags = settings.concurrent_fragments.clamp(2, 16).to_string();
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
        "--print",
        "after_move:FASTDM_FILE:%(filepath)s",
        "--concurrent-fragments",
        &frags,
        "--user-agent",
        USER_AGENT,
        "-o",
        &outtmpl,
    ]);

    if let Some(ff_dir) = ffmpeg_location() {
        cmd.args(["--ffmpeg-location", &ff_dir]);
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
        let fmt = match task.quality.as_str() {
            "2160p (4K)" => "bestvideo[height<=2160]+bestaudio/best[height<=2160]/best",
            "1440p" => "bestvideo[height<=1440]+bestaudio/best[height<=1440]/best",
            "1080p" => "bestvideo[height<=1080]+bestaudio/best[height<=1080]/best",
            "720p" => "bestvideo[height<=720]+bestaudio/best[height<=720]/best",
            "480p" => "bestvideo[height<=480]+bestaudio/best[height<=480]/best",
            "360p" => "bestvideo[height<=360]+bestaudio/best[height<=360]/best",
            _ => "bestvideo+bestaudio/best",
        };
        cmd.args(["-f", fmt, "--merge-output-format", "mp4"]);
    }

    if task.subtitles && !is_audio {
        cmd.args(["--write-subs", "--write-auto-subs", "--sub-langs", "ar,en", "--embed-subs"]);
    }

    if !task.trim_start.is_empty() || !task.trim_end.is_empty() {
        let start = if task.trim_start.is_empty() { "00:00" } else { &task.trim_start };
        let end = if task.trim_end.is_empty() { "inf" } else { &task.trim_end };
        cmd.args(["--download-sections", &format!("*{}-{}", start, end), "--force-keyframes-at-cuts"]);
    }

    cmd.arg(&task.url);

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

    if let Some(stdout) = child.stdout.take() {
        let mut reader = BufReader::new(stdout).lines();
        while let Ok(Some(line)) = reader.next_line().await {
            if cancel.load(Ordering::Relaxed) {
                let _ = child.kill().await;
                manager.update_task(&task_id, |t| {
                    t.state = "error".into();
                    t.status = "Cancelled".into();
                });
                return;
            }
            if pause.load(Ordering::Relaxed) {
                let _ = child.kill().await;
                manager.update_task(&task_id, |t| {
                    t.state = "paused".into();
                    t.status = "Paused — click Resume to continue".into();
                });
                return;
            }
            if let Some(fp) = line.strip_prefix("FASTDM_FILE:") {
                let path_str = fp.trim().to_string();
                manager.update_task(&task_id, |t| {
                    t.file_path = path_str;
                });
            } else if line.contains("[download]") && line.contains('%') {
                if let Some(pct_str) = line.split_whitespace().find(|w| w.ends_with('%')) {
                    if let Ok(pct) = pct_str.trim_end_matches('%').parse::<f64>() {
                        manager.update_task(&task_id, |t| {
                            t.progress = (pct / 100.0).clamp(0.0, 1.0);
                            t.status = line.replace("[download]", "").trim().to_string();
                        });
                    }
                }
            } else if line.contains("[Merger]") || line.contains("[ExtractAudio]") {
                manager.update_task(&task_id, |t| {
                    t.progress = 1.0;
                    t.status = "Merging & finalizing with FFmpeg...".into();
                });
            }
        }
    }

    match child.wait().await {
        Ok(status) if status.success() => {
            manager.update_task(&task_id, |t| {
                t.state = "done".into();
                t.progress = 1.0;
                t.status = "Completed  •  Saved to folder".into();
            });
        }
        _ => {
            if !cancel.load(Ordering::Relaxed) && !pause.load(Ordering::Relaxed) {
                manager.update_task(&task_id, |t| {
                    t.state = "paused".into();
                    t.status = "Interrupted — click Resume to continue".into();
                });
            }
        }
    }
}
