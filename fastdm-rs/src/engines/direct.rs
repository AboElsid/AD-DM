use std::path::PathBuf;
use std::sync::{
    atomic::{AtomicBool, Ordering},
    Arc,
};
use std::time::{Duration, Instant};

use futures_util::StreamExt;
use tokio::fs::OpenOptions;
use tokio::io::AsyncWriteExt;

use crate::config::{format_bytes, safe_filename, USER_AGENT};
use crate::manager::DownloadManager;
use crate::models::DownloadTask;

pub async fn run_direct(
    manager: Arc<DownloadManager>,
    task: DownloadTask,
    cancel: Arc<AtomicBool>,
    pause: Arc<AtomicBool>,
) {
    let task_id = task.id.clone();
    let client = reqwest::Client::builder()
        .user_agent(USER_AGENT)
        .connect_timeout(Duration::from_secs(20))
        .build()
        .unwrap();

    let raw_name = url_filename(&task.url);
    let fname = safe_filename(&raw_name);
    let final_path = PathBuf::from(&task.save_dir).join(&fname);
    let part_path = PathBuf::from(&task.save_dir).join(format!("{}.fastdm.part", fname));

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

        let resp = match req.send().await {
            Ok(r) if r.status().is_success() || r.status() == reqwest::StatusCode::PARTIAL_CONTENT => r,
            Ok(r) if r.status() == reqwest::StatusCode::RANGE_NOT_SATISFIABLE && existing_bytes > 0 => {
                let _ = tokio::fs::rename(&part_path, &final_path).await;
                manager.update_task(&task_id, |t| {
                    t.state = "done".into();
                    t.progress = 1.0;
                    t.status = format!("Completed  •  {}", format_bytes(existing_bytes));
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
        let base_offset = if is_partial { existing_bytes } else { 0 };
        let content_len = resp.content_length().unwrap_or(0);
        let total_size = if content_len > 0 { base_offset + content_len } else { 0 };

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

        while let Some(chunk) = stream.next().await {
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
                            t.progress = 0.5;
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

        if stream_broken {
            attempt += 1;
            if attempt > max_retries {
                manager.update_task(&task_id, |t| {
                    t.state = "paused".into();
                    t.status = format!("Disconnected at {} — click Resume", format_bytes(downloaded));
                });
                return;
            }
            manager.update_task(&task_id, |t| {
                t.status = format!("Network hiccup — auto-resuming ({}/{})...", attempt, max_retries);
            });
            tokio::time::sleep(Duration::from_secs(3)).await;
            continue;
        }

        let _ = file.flush().await;
        drop(file);
        let _ = tokio::fs::rename(&part_path, &final_path).await;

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

fn url_filename(url: &str) -> String {
    url.split('?')
        .next()
        .unwrap_or(url)
        .rsplit('/')
        .next()
        .filter(|s| !s.is_empty())
        .unwrap_or("downloaded_file")
        .to_string()
}
