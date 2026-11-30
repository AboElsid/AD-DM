use std::collections::HashSet;
use std::os::windows::ffi::OsStrExt;
use std::os::windows::io::{FromRawHandle, OwnedHandle};
use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

use anyhow::{bail, Context};
use windows_sys::Win32::Foundation::{GetLastError, ERROR_NOT_ALL_ASSIGNED, LUID};
use windows_sys::Win32::Security::{
    AdjustTokenPrivileges, LookupPrivilegeValueW, LUID_AND_ATTRIBUTES, SE_PRIVILEGE_ENABLED,
    SE_SHUTDOWN_NAME, TOKEN_ADJUST_PRIVILEGES, TOKEN_PRIVILEGES, TOKEN_QUERY,
};
use windows_sys::Win32::System::Com::{
    CoInitializeEx, CoUninitialize, COINIT_APARTMENTTHREADED, COINIT_DISABLE_OLE1DDE,
};
use windows_sys::Win32::System::Power::SetSuspendState;
use windows_sys::Win32::System::Threading::{GetCurrentProcess, OpenProcessToken};
use windows_sys::Win32::UI::Shell::ShellExecuteW;
use windows_sys::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;

use crate::models::{CompletionAction, DownloadTask};

#[derive(Default)]
pub struct QueueCompletion {
    pub run_action: Option<CompletionAction>,
    pub pending: Option<PowerRequest>,
    interrupted: HashSet<String>,
    last_saved: Option<(PathBuf, PathBuf)>,
}

#[derive(Clone)]
pub struct PowerRequest {
    pub id: uuid::Uuid,
    pub action: CompletionAction,
}

impl QueueCompletion {
    pub fn record_transition(&mut self, task: &DownloadTask, previous: &str) {
        match (previous, task.state.as_str()) {
            ("running", "done") => {
                self.last_saved = Some((
                    PathBuf::from(&task.file_path),
                    PathBuf::from(&task.save_dir),
                ));
            }
            ("running" | "queued", "paused" | "error" | "expired") => self.interrupt(&task.id),
            ("paused" | "error" | "expired", "queued") => {
                self.interrupted.remove(&task.id);
            }
            _ => {}
        }
    }

    pub fn interrupt(&mut self, id: &str) {
        self.interrupted.insert(id.to_owned());
    }

    pub fn finish(&mut self, default_action: CompletionAction) -> bool {
        let saved = self.last_saved.take();
        let interrupted = !std::mem::take(&mut self.interrupted).is_empty();
        if saved.is_none() && !interrupted {
            return false;
        }
        let action = self.run_action.take().unwrap_or(default_action);
        let Some((file, directory)) = saved.filter(|_| !interrupted) else {
            return false;
        };
        match action {
            CompletionAction::None => {}
            CompletionAction::OpenFile | CompletionAction::OpenFolder => {
                let _ = std::thread::Builder::new()
                    .name("queue-open-download".into())
                    .spawn(move || {
                        let result = if action == CompletionAction::OpenFile
                            && file.is_file()
                            && can_open_automatically(&file)
                        {
                            open_file(&file)
                        } else {
                            let folder = file
                                .parent()
                                .filter(|path| !path.as_os_str().is_empty() && path.is_dir())
                                .unwrap_or(&directory);
                            open_folder(folder)
                        };
                        if let Err(error) = result {
                            eprintln!("Could not open completed download: {error}");
                        }
                    });
            }
            CompletionAction::Sleep | CompletionAction::ShutDown => {
                self.pending = Some(PowerRequest {
                    id: uuid::Uuid::new_v4(),
                    action,
                });
                return true;
            }
        }
        false
    }
}

pub fn open_folder(path: &Path) -> anyhow::Result<()> {
    let path = std::path::absolute(path)?;
    if !path.is_dir() {
        bail!("Download folder is missing");
    }
    Command::new(windows_dir()?.join("explorer.exe"))
        .arg(path)
        .spawn()?;
    Ok(())
}

fn windows_dir() -> anyhow::Result<PathBuf> {
    let root =
        PathBuf::from(std::env::var_os("SystemRoot").context("Windows directory is unavailable")?);
    anyhow::ensure!(root.is_absolute(), "Windows directory is invalid");
    Ok(root)
}

fn can_open_automatically(path: &Path) -> bool {
    let extension = path
        .extension()
        .and_then(|extension| extension.to_str())
        .unwrap_or_default();
    matches!(
        extension.to_ascii_lowercase().as_str(),
        "txt"
            | "pdf"
            | "png"
            | "jpg"
            | "jpeg"
            | "gif"
            | "webp"
            | "bmp"
            | "mp4"
            | "mkv"
            | "webm"
            | "mov"
            | "mp3"
            | "m4a"
            | "wav"
            | "flac"
            | "zip"
            | "7z"
            | "rar"
            | "docx"
            | "xlsx"
            | "pptx"
    )
}

pub(crate) fn open_file(path: &Path) -> anyhow::Result<()> {
    let path: Vec<_> = std::path::absolute(path)?
        .as_os_str()
        .encode_wide()
        .chain([0])
        .collect();
    let com = unsafe {
        CoInitializeEx(
            std::ptr::null(),
            (COINIT_APARTMENTTHREADED | COINIT_DISABLE_OLE1DDE) as u32,
        )
    };
    anyhow::ensure!(
        com >= 0,
        "Could not initialize Windows shell operations ({com:#x})"
    );
    let result = unsafe {
        ShellExecuteW(
            std::ptr::null_mut(),
            windows_sys::w!("open"),
            path.as_ptr(),
            std::ptr::null(),
            std::ptr::null(),
            SW_SHOWNORMAL,
        )
    };
    unsafe { CoUninitialize() };
    anyhow::ensure!(
        result as isize > 32,
        "Windows shell returned {}",
        result as isize
    );
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn completion_consumes_the_override_once() {
        let mut queue = QueueCompletion {
            run_action: Some(CompletionAction::Sleep),
            last_saved: Some(("episode.mp4".into(), "Downloads".into())),
            ..Default::default()
        };
        assert!(queue.finish(CompletionAction::None));
        assert_eq!(
            queue.pending.take().unwrap().action,
            CompletionAction::Sleep
        );
        assert_eq!(queue.run_action, None);
        assert!(!queue.finish(CompletionAction::Sleep));
    }

    #[test]
    fn an_interrupted_run_cannot_request_shutdown() {
        let mut queue = QueueCompletion {
            last_saved: Some(("episode.mp4".into(), "Downloads".into())),
            ..Default::default()
        };
        queue.interrupt("failed-task");
        assert!(!queue.finish(CompletionAction::ShutDown));
        assert!(queue.pending.is_none());
    }
}

pub fn execute_power_action(action: CompletionAction) -> anyhow::Result<()> {
    match action {
        CompletionAction::Sleep => sleep(),
        CompletionAction::ShutDown => {
            let status = Command::new(windows_dir()?.join(r"System32\shutdown.exe"))
                .args(["/s", "/t", "0"])
                .stdout(Stdio::null())
                .stderr(Stdio::null())
                .creation_flags(0x08000000)
                .status()?;
            anyhow::ensure!(status.success(), "Shutdown exited with {status}");
            Ok(())
        }
        _ => Ok(()),
    }
}

fn sleep() -> anyhow::Result<()> {
    let mut handle = std::ptr::null_mut();
    if unsafe {
        OpenProcessToken(
            GetCurrentProcess(),
            TOKEN_ADJUST_PRIVILEGES | TOKEN_QUERY,
            &mut handle,
        )
    } == 0
    {
        return Err(std::io::Error::last_os_error().into());
    }
    let _token = unsafe { OwnedHandle::from_raw_handle(handle) };
    let mut luid = LUID {
        LowPart: 0,
        HighPart: 0,
    };
    if unsafe { LookupPrivilegeValueW(std::ptr::null(), SE_SHUTDOWN_NAME, &mut luid) } == 0 {
        return Err(std::io::Error::last_os_error().into());
    }
    let requested = TOKEN_PRIVILEGES {
        PrivilegeCount: 1,
        Privileges: [LUID_AND_ATTRIBUTES {
            Luid: luid,
            Attributes: SE_PRIVILEGE_ENABLED,
        }],
    };
    let mut previous = unsafe { std::mem::zeroed::<TOKEN_PRIVILEGES>() };
    let mut bytes = 0;
    let adjusted = unsafe {
        AdjustTokenPrivileges(
            handle,
            0,
            &requested,
            std::mem::size_of_val(&previous) as u32,
            &mut previous,
            &mut bytes,
        )
    };
    if adjusted == 0 || unsafe { GetLastError() } == ERROR_NOT_ALL_ASSIGNED {
        return Err(std::io::Error::last_os_error().into());
    }
    let result = if unsafe { SetSuspendState(0, 0, 0) } != 0 {
        Ok(())
    } else {
        Err(std::io::Error::last_os_error())
    };
    unsafe {
        AdjustTokenPrivileges(
            handle,
            0,
            &previous,
            0,
            std::ptr::null_mut(),
            std::ptr::null_mut(),
        )
    };
    Ok(result?)
}
