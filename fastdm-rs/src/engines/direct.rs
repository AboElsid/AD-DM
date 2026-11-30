use std::path::PathBuf;
use std::sync::{
    atomic::{AtomicBool, Ordering},
    Arc,
};
use std::time::{Duration, Instant};

use futures_util::StreamExt;
use tokio::fs::OpenOptions;
use tokio::io::AsyncWriteExt;

use crate::config::{format_bytes, safe_filename, url_filename, USER_AGENT};
use crate::manager::DownloadManager;
use crate::models::DownloadTask;

pub async fn run_direct(
    manager: Arc<DownloadManager>,
    task: DownloadTask,
    cancel: Arc<AtomicBool>,
    pause: Arc<AtomicBool>,
    rate: Option<u64>,
) {
    let task_id = task.id.clone();
    let client = reqwest::Client::builder()
        .user_agent(USER_AGENT)
        .connect_timeout(Duration::from_secs(20))
        .build()
        .unwrap();

    let fname = safe_filename(url_filename(&task.url));
    let destination = PathBuf::from(&task.save_dir);
    let part_path = destination.join(format!(".{}.fastdm.part", task.id));
    if let Err(error) = tokio::fs::create_dir_all(&destination).await {
        manager.update_task(&task_id, |t| {
            t.state = "error".into();
            t.status = format!("File error: {error}");
        });
        return;
    }
    if task.legacy_partial && !part_path.exists() {
        let legacy_name = task.url.split('?').next().unwrap_or(&task.url);
        let legacy_name = legacy_name.rsplit('/').next().filter(|name| !name.is_empty());
        let legacy_name = safe_filename(legacy_name.unwrap_or("downloaded_file"));
        let legacy = destination.join(format!("{legacy_name}.fastdm.part"));
        let _ = tokio::fs::rename(legacy, &part_path).await;
    }

    manager.update_task(&task_id, |t| {
        if t.title == "Fetching..." || t.title.starts_with("http") {
            t.title = fname.clone();
        }
    });

    let mut attempt = 0u32;
    let max_retries = 10u32;

    loop {
        if cancel.load(Ordering::Relaxed) {
            let _ = tokio::fs::remove_file(&part_path).await;
            manager.update_task(&task_id, |t| {
                t.state = "error".into();
                t.status = "Cancelled".into();
            });
            return;
        }
        if pause.load(Ordering::Relaxed) {
            manager.update_task(&task_id, |t| {
                t.state = "paused".into();
                t.status = "Paused — click Resume anytime".into();
            });
            return;
        }

        let existing_bytes = tokio::fs::metadata(&part_path).await.map(|m| m.len()).unwrap_or(0);

        let mut req = client.get(&task.url);
        if !task.referer.is_empty() {
            req = req.header("Referer", &task.referer);
        }
        if existing_bytes > 0 {
            req = req.header("Range", format!("bytes={}-", existing_bytes));
            manager.update_task(&task_id, |t| {
                t.status = format!("Resuming from {}...", format_bytes(existing_bytes));
            });
        } else {
            manager.update_task(&task_id, |t| {
                t.status = "Connecting...".into();
            });
        }

        let response = tokio::select! {
            response = req.send() => response,
            () = super::wait_for_interrupt(&cancel, &pause) => continue,
        };
        let resp = match response {
            Ok(r) if matches!(r.status(), reqwest::StatusCode::OK | reqwest::StatusCode::PARTIAL_CONTENT) => r,
            Ok(r) if r.status() == reqwest::StatusCode::RANGE_NOT_SATISFIABLE => {
                manager.update_task(&task_id, |t| {
                    t.state = "paused".into();
                    t.status = "Server rejected resume range; partial file kept".into();
                });
                return;
            }
            Ok(r) if matches!(r.status(), reqwest::StatusCode::UNAUTHORIZED | reqwest::StatusCode::FORBIDDEN | reqwest::StatusCode::NOT_FOUND | reqwest::StatusCode::GONE) => {
                manager.update_task(&task_id, |t| {
                    t.state = "paused".into();
                    t.status = format!("Source unavailable (HTTP {}); partial file kept", r.status().as_u16());
                });
                return;
            }
            Err(_) | Ok(_) => {
                attempt += 1;
                if attempt > max_retries {
                    manager.update_task(&task_id, |t| {
                        t.state = "paused".into();
                        t.status = "Network lost — click Resume when back online".into();
                    });
                    return;
                }
                manager.update_task(&task_id, |t| {
                    t.status = format!("Connection lost — retrying ({}/{})...", attempt, max_retries);
                });
                tokio::time::sleep(Duration::from_secs(3)).await;
                continue;
            }
        };

        let is_partial = resp.status() == reqwest::StatusCode::PARTIAL_CONTENT;
        if !is_partial && existing_bytes > 0 {
            manager.update_task(&task_id, |t| {
                t.state = "paused".into();
                t.status = "Server did not support resuming; partial file kept".into();
            });
            return;
        }
        let base_offset = if is_partial { existing_bytes } else { 0 };
        let content_len = resp.content_length().unwrap_or(0);
        let total_size = if is_partial {
            let range = resp.headers().get(reqwest::header::CONTENT_RANGE)
                .and_then(|value| value.to_str().ok())
                .and_then(parse_content_range);
            let Some((_, _, total)) = range.filter(|(start, end, total)| {
                *start == existing_bytes && *end < *total && *end >= *start
                    && (content_len == 0 || *end - *start + 1 == content_len)
            }) else {
                manager.update_task(&task_id, |t| {
                    t.state = "paused".into();
                    t.status = "Invalid server resume range; partial file kept".into();
                });
                return;
            };
            total
        } else {
            content_len
        };

        let mut file = match OpenOptions::new()
            .create(true)
            .write(true)
            .append(is_partial)
            .truncate(!is_partial)
            .open(&part_path)
            .await
        {
            Ok(f) => f,
            Err(e) => {
                manager.update_task(&task_id, |t| {
                    t.state = "error".into();
                    t.status = format!("File error: {}", e);
                });
                return;
            }
        };

        let mut stream = resp.bytes_stream();
        let mut downloaded = base_offset;
        let mut session_bytes: u64 = 0;
        let start = Instant::now();
        let mut stream_broken = false;

        loop {
            let chunk = tokio::select! {
                chunk = stream.next() => chunk,
                () = super::wait_for_interrupt(&cancel, &pause) => None,
            };
            if let (Some(Ok(bytes)), Some(rate)) = (&chunk, rate) {
                let deadline = tokio::time::Instant::now() + transfer_time(bytes.len(), rate);
                while !cancel.load(Ordering::Relaxed) && !pause.load(Ordering::Relaxed) {
                    let remaining = deadline.saturating_duration_since(tokio::time::Instant::now());
                    if remaining.is_zero() {
                        break;
                    }
                    tokio::time::sleep(remaining.min(Duration::from_millis(100))).await;
                }
            }
            if cancel.load(Ordering::Relaxed) {
                drop(file);
                let _ = tokio::fs::remove_file(&part_path).await;
                manager.update_task(&task_id, |t| {
                    t.state = "error".into();
                    t.status = "Cancelled".into();
                });
                return;
            }
            if pause.load(Ordering::Relaxed) {
                let _ = file.flush().await;
                manager.update_task(&task_id, |t| {
                    t.state = "paused".into();
                    t.status = format!("Paused at {} — click Resume", format_bytes(downloaded));
                });
                return;
            }

            let Some(chunk) = chunk else { break };
            match chunk {
                Ok(bytes) => {
                    if let Err(e) = file.write_all(&bytes).await {
                        manager.update_task(&task_id, |t| {
                            t.state = "error".into();
                            t.status = format!("Disk write error: {}", e);
                        });
                        return;
                    }
                    downloaded += bytes.len() as u64;
                    session_bytes += bytes.len() as u64;
                    attempt = 0; // Reset retry counter on healthy data

                    let elapsed = start.elapsed().as_secs_f64().max(0.1);
                    let speed = (session_bytes as f64 / elapsed) as u64;
                    manager.update_task(&task_id, |t| {
                        t.speed_bytes_per_sec = Some(speed);
                        t.eta_seconds = (total_size > 0 && speed > 0)
                            .then(|| total_size.saturating_sub(downloaded) / speed);
                        if total_size > 0 {
                            t.progress = (downloaded as f64 / total_size as f64).clamp(0.0, 1.0);
                            let eta = (total_size.saturating_sub(downloaded)) / speed.max(1);
                            t.status = format!(
                                "{} / {}  •  {}/s  •  ETA {}s",
                                format_bytes(downloaded),
                                format_bytes(total_size),
                                format_bytes(speed),
                                eta
                            );
                        } else {
                            t.progress = 0.0;
                            t.status = format!("{}  •  {}/s", format_bytes(downloaded), format_bytes(speed));
                        }
                    });
                }
                Err(_) => {
                    let _ = file.flush().await;
                    stream_broken = true;
                    break;
                }
            }
        }

        if stream_broken || (total_size > 0 && downloaded != total_size) {
            attempt += 1;
            if attempt > max_retries {
                manager.update_task(&task_id, |t| {
                    t.state = "paused".into();
                    t.status = format!("Disconnected at {} — click Resume", format_bytes(downloaded));
                });
                return;
            }
            manager.update_task(&task_id, |t| {
                t.speed_bytes_per_sec = None;
            t.eta_seconds = None;
            t.status = format!("Network hiccup — auto-resuming ({}/{})...", attempt, max_retries);
            });
            tokio::time::sleep(Duration::from_secs(3)).await;
            continue;
        }

        let flushed = file.sync_all().await;
        drop(file);
        let result = flushed.and_then(|()| finish_download(&part_path, &destination, &fname));
        let final_path = match result {
            Ok(path) => path,
            Err(error) => {
                manager.update_task(&task_id, |t| {
                    t.state = "error".into();
                    t.status = format!("Could not save file: {error}");
                });
                return;
            }
        };

        let fp = final_path.to_string_lossy().to_string();
        manager.update_task(&task_id, |t| {
            t.state = "done".into();
            t.progress = 1.0;
            t.file_path = fp;
            t.status = format!("Completed  •  {}", format_bytes(downloaded));
        });
        return;
    }
}

fn transfer_time(bytes: usize, bytes_per_second: u64) -> Duration {
    Duration::from_secs_f64(bytes as f64 / bytes_per_second as f64)
}

#[cfg(test)]
mod rate_tests {
    use super::*;

    #[test]
    fn throttle_delay_scales_with_bytes_and_rate() {
        assert_eq!(transfer_time(512, 1024), Duration::from_millis(500));
        assert_eq!(transfer_time(512, 2048), Duration::from_millis(250));
        assert_eq!(transfer_time(0, 1024), Duration::ZERO);
    }
}

fn parse_content_range(range: &str) -> Option<(u64, u64, u64)> {
    let (span, total) = range.strip_prefix("bytes ")?.split_once('/')?;
    let (start, end) = span.split_once('-')?;
    Some((start.parse().ok()?, end.parse().ok()?, total.parse().ok()?))
}

fn finish_download(part: &std::path::Path, dir: &std::path::Path, name: &str) -> std::io::Result<PathBuf> {
    static PUBLISH: std::sync::Mutex<()> = std::sync::Mutex::new(());
    let _guard = PUBLISH.lock().unwrap();
    let name = std::path::Path::new(name);
    let stem = name.file_stem().unwrap_or_default().to_string_lossy();
    let ext = name.extension().map(|ext| format!(".{}", ext.to_string_lossy())).unwrap_or_default();
    let mut target = dir.join(name);
    for index in 1.. {
        if !target.try_exists()? {
            std::fs::rename(part, &target)?;
            return Ok(target);
        }
        target = dir.join(format!("{stem} ({index}){ext}"));
    }
    unreachable!()
}
