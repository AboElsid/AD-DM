pub mod direct;
pub mod media;
#[cfg(windows)]
mod windows_job;

use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

async fn wait_for_interrupt(cancel: &AtomicBool, pause: &AtomicBool) {
    while !cancel.load(Ordering::Relaxed) && !pause.load(Ordering::Relaxed) {
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
}
