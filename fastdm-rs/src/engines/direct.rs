use std::path::PathBuf;
use std::sync::{
    atomic::{AtomicBool, Ordering},
    Arc,
};
use std::time::{Duration, Instant};

use futures_util::StreamExt;
use tokio::fs::OpenOptions;
use tokio::io::AsyncWriteExt;

use crate::browser_session::{SESSION_NEEDED, SESSION_REDIRECT};
use crate::config::{format_bytes, safe_filename, url_filename};
use crate::link_refresh::EXPIRED_STATUS;
use crate::manager::DownloadManager;
use crate::models::DownloadTask;
use crate::network_settings::{self, INVALID_NETWORK_SETTINGS};

pub async fn run_direct(
    manager: Arc<DownloadManager>,
    task: DownloadTask,
    cancel: Arc<AtomicBool>,
    pause: Arc<AtomicBool>,
    rate: Option<u64>,
) {
    let task_id = task.id.clone();
    let mut captured_response = manager.take_captured_response(&task_id);
    let settings = manager.get_settings();
    let browser_session = manager.browser_session(&task_id);
    if task.requires_browser_session && !browser_session.as_ref().is_some_and(|session| {
        crate::link_refresh::web_url(&task.url).is_some_and(|url| session.allows(&url))
    }) {
        manager.update_task(&task_id, |task| {
            task.state = "paused".into();
            task.status = SESSION_NEEDED.into();
        });
        return;
    }
    let client = (|| {
        let builder = network_settings::client_builder(&settings)?;
        let builder = if let Some(scope) = browser_session.clone() {
            builder.referer(false).redirect(reqwest::redirect::Policy::custom(move |attempt| {
                if attempt.previous().len() >= 10 || !scope.allows(attempt.url()) {
                    attempt.stop()
                } else {
                    attempt.follow()
                }
            }))
        } else {
            builder
        };
        builder.build().map_err(|_| ())
    })();
    let Ok(client) = client else {
        manager.update_task(&task_id, |task| {
            task.state = "error".into();
            task.status = INVALID_NETWORK_SETTINGS.into();
        });
        return;
    };

    let fname = task.filename_hint.as_deref()
        .filter(|name| crate::categories::valid_component(name))
        .map(str::to_owned)
        .unwrap_or_else(|| safe_filename(url_filename(&task.url)));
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
    let mut validator = task.resume_validator;
    let mut expected_total = task.resume_total;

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
        if let Some(session) = &browser_session {
            let current_session = manager.browser_session(&task_id);
            req = req.headers(current_session.as_ref().unwrap_or(session)
                .headers(!settings.custom_user_agent.trim().is_empty()));
        } else if !task.referer.is_empty() {
            req = req.header("Referer", &task.referer);
        }
        if existing_bytes > 0 {
            req = req.header("Range", format!("bytes={}-", existing_bytes));
            if !validator.is_empty() {
                req = req.header(reqwest::header::IF_RANGE, &validator);
            }
            manager.update_task(&task_id, |t| {
                t.status = format!("Resuming from {}...", format_bytes(existing_bytes));
            });
        } else {
            manager.update_task(&task_id, |t| {
                t.status = "Connecting...".into();
            });
        }

        let response = match captured_response.take().filter(|_| existing_bytes == 0) {
            Some(response) => Ok(response),
            None => tokio::select! {
                response = req.send() => response,
                () = super::wait_for_interrupt(&cancel, &pause) => continue,
            },
        };
        let resp = match response {
            Ok(r) if matches!(r.status(), reqwest::StatusCode::OK | reqwest::StatusCode::PARTIAL_CONTENT) => r,
            Ok(r) if browser_session.is_some() && r.status().is_redirection() => {
                manager.update_task(&task_id, |task| {
                    task.state = "paused".into();
                    task.status = SESSION_REDIRECT.into();
                });
                return;
            }
            Ok(r) if r.status() == reqwest::StatusCode::RANGE_NOT_SATISFIABLE => {
                manager.update_task(&task_id, |t| {
                    t.state = "paused".into();
                    t.status = "Server rejected resume range; partial file kept".into();
                });
                return;
            }
            Ok(r) if matches!(r.status(), reqwest::StatusCode::FORBIDDEN | reqwest::StatusCode::GONE) => {
                manager.update_task(&task_id, |t| {
                    t.state = "expired".into();
                    t.status = EXPIRED_STATUS.into();
                });
                return;
            }
            Ok(r) if matches!(r.status(), reqwest::StatusCode::UNAUTHORIZED | reqwest::StatusCode::NOT_FOUND | reqwest::StatusCode::BAD_REQUEST) => {
                let status = r.status();
                let expired = status != reqwest::StatusCode::NOT_FOUND && has_expired_signature(r).await;
                manager.update_task(&task_id, |t| {
                    t.state = if expired { "expired" } else { "paused" }.into();
                    t.status = if expired {
                        EXPIRED_STATUS.into()
                    } else {
                        format!("Source unavailable (HTTP {}); partial file kept", status.as_u16())
                    };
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

        let response_validator = resume_validator(resp.headers());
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
            if existing_bytes > 0 && (expected_total.is_some_and(|expected| expected != total)
                || (!validator.is_empty() && response_validator.as_deref()
                    .is_some_and(|received| received != validator && received.starts_with('"') == validator.starts_with('"'))))
            {
                manager.update_task(&task_id, |task| {
                    task.state = "paused".into();
                    task.status = "Source file changed; partial file kept".into();
                });
                return;
            }
            total
        } else {
            content_len
        };

        let updated_validator = match (existing_bytes, response_validator) {
            (0, received) => received.unwrap_or_default(),
            (_, Some(received)) if validator.is_empty() => received,
            _ => validator.clone(),
        };
        let updated_total = (total_size > 0).then_some(total_size);
        if validator != updated_validator || expected_total != updated_total {
            validator = updated_validator;
            expected_total = updated_total;
            manager.update_task(&task_id, |task| {
                task.resume_validator.clone_from(&validator);
                task.resume_total = expected_total;
            });
            manager.persist_tasks();
        }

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
                        t.transferred_bytes = Some(downloaded);
                        let display_total = (total_size > 0)
                            .then_some(total_size)
                            .or(task.transfer_total_bytes.filter(|size| downloaded <= *size));
                        t.transfer_total_bytes = display_total;
                        t.eta_seconds = display_total.filter(|_| speed > 0)
                            .map(|size| size.saturating_sub(downloaded) / speed);
                        if let Some(display_total) = display_total {
                            t.progress = (downloaded as f64 / display_total as f64).clamp(0.0, 0.999);
                            let eta = display_total.saturating_sub(downloaded) / speed.max(1);
                            t.status = format!(
                                "{} / {}  •  {}/s  •  ETA {}s",
                                format_bytes(downloaded),
                                format_bytes(display_total),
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
            t.final_size_bytes = Some(downloaded);
            t.status = format!("Completed  •  {}", format_bytes(downloaded));
        });
        return;
    }
}

fn transfer_time(bytes: usize, bytes_per_second: u64) -> Duration {
    Duration::from_secs_f64(bytes as f64 / bytes_per_second as f64)
}

fn resume_validator(headers: &reqwest::header::HeaderMap) -> Option<String> {
    let valid = |name| headers.get(name)?.to_str().ok();
    valid(reqwest::header::ETAG)
        .filter(|etag| etag.starts_with('"') && etag.ends_with('"'))
        .or_else(|| valid(reqwest::header::LAST_MODIFIED))
        .map(str::to_owned)
}

async fn has_expired_signature(mut response: reqwest::Response) -> bool {
    let expired = |text: &str| {
        let text = text.to_ascii_lowercase();
        ["requestexpired", "expiredtoken", "token expired", "signature expired", "signature has expired", "request has expired"]
            .iter()
            .any(|signal| text.contains(signal))
    };
    if ["www-authenticate", "x-amz-error-code", "x-ms-error-code"].iter().any(|name| {
        response.headers().get(*name).and_then(|value| value.to_str().ok()).is_some_and(expired)
    }) {
        return true;
    }
    tokio::time::timeout(Duration::from_secs(2), async {
        let mut preview = Vec::new();
        while preview.len() < 4096 {
            let Ok(Some(chunk)) = response.chunk().await else { break };
            preview.extend_from_slice(&chunk[..chunk.len().min(4096 - preview.len())]);
        }
        expired(&String::from_utf8_lossy(&preview))
    }).await.unwrap_or(false)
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

pub(crate) fn parse_content_range(range: &str) -> Option<(u64, u64, u64)> {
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
