use std::cell::Cell;
use std::ffi::OsString;
use std::os::windows::ffi::OsStringExt;
use std::ptr;
use std::sync::{Arc, Mutex};

use eframe::egui;
use raw_window_handle::{HasWindowHandle, RawWindowHandle};
use windows::core::{implement, w, Result};
use windows::Win32::Foundation::{HGLOBAL, HWND, POINTL};
use windows::Win32::System::Com::{IDataObject, DVASPECT_CONTENT, FORMATETC, TYMED_HGLOBAL};
use windows::Win32::System::DataExchange::RegisterClipboardFormatW;
use windows::Win32::System::Memory::{GlobalLock, GlobalSize, GlobalUnlock};
use windows::Win32::System::Ole::{
    IDropTarget, IDropTarget_Impl, OleInitialize, OleUninitialize, RegisterDragDrop,
    ReleaseStgMedium, RevokeDragDrop, CF_HDROP, CF_UNICODETEXT, DROPEFFECT, DROPEFFECT_COPY,
    DROPEFFECT_LINK, DROPEFFECT_NONE,
};
use windows::Win32::System::SystemServices::MODIFIERKEYS_FLAGS;
use windows::Win32::UI::Shell::{DragQueryFileW, HDROP};

use crate::link_import::{ImportSource, IMPORT_LIMIT_BYTES};

pub struct NativeDrop {
    window: HWND,
    pending: Arc<Mutex<Vec<ImportSource>>>,
}

impl NativeDrop {
    pub fn register(cc: &eframe::CreationContext<'_>) -> Option<Self> {
        let RawWindowHandle::Win32(handle) = cc.window_handle().ok()?.as_raw() else {
            return None;
        };
        let window = HWND(handle.hwnd.get() as _);
        unsafe { OleInitialize(None) }.ok()?;
        let pending = Arc::new(Mutex::new(Vec::new()));
        let target: IDropTarget = DropTarget {
            allowed: Cell::new(false),
            url_format: unsafe { RegisterClipboardFormatW(w!("UniformResourceLocatorW")) } as u16,
            pending: pending.clone(),
            repaint: cc.egui_ctx.clone(),
        }
        .into();
        if unsafe { RegisterDragDrop(window, &target) }.is_err() {
            unsafe { OleUninitialize() };
            return None;
        }
        Some(Self { window, pending })
    }

    pub fn take(&self) -> Vec<ImportSource> {
        std::mem::take(&mut *self.pending.lock().unwrap())
    }
}

impl Drop for NativeDrop {
    fn drop(&mut self) {
        unsafe {
            let _ = RevokeDragDrop(self.window);
            OleUninitialize();
        }
    }
}

#[implement(IDropTarget)]
struct DropTarget {
    allowed: Cell<bool>,
    url_format: u16,
    pending: Arc<Mutex<Vec<ImportSource>>>,
    repaint: egui::Context,
}

impl IDropTarget_Impl for DropTarget_Impl {
    fn DragEnter(
        &self,
        data: Option<&IDataObject>,
        _: MODIFIERKEYS_FLAGS,
        _: &POINTL,
        effect: *mut DROPEFFECT,
    ) -> Result<()> {
        let allowed = data.is_some_and(|data| {
            self.formats()
                .any(|format| unsafe { data.QueryGetData(&descriptor(format)) }.is_ok())
        });
        self.allowed.set(allowed);
        write_effect(effect, allowed);
        Ok(())
    }

    fn DragOver(&self, _: MODIFIERKEYS_FLAGS, _: &POINTL, effect: *mut DROPEFFECT) -> Result<()> {
        write_effect(effect, self.allowed.get());
        Ok(())
    }

    fn DragLeave(&self) -> Result<()> {
        self.allowed.set(false);
        Ok(())
    }

    fn Drop(
        &self,
        data: Option<&IDataObject>,
        _: MODIFIERKEYS_FLAGS,
        _: &POINTL,
        effect: *mut DROPEFFECT,
    ) -> Result<()> {
        if write_effect(effect, self.allowed.replace(false)) {
            if let Some(sources) = data.and_then(|data| self.read_sources(data)) {
                self.pending.lock().unwrap().extend(sources);
                self.repaint.request_repaint();
                return Ok(());
            }
        }
        write_effect(effect, false);
        Ok(())
    }
}

impl DropTarget {
    fn formats(&self) -> impl Iterator<Item = u16> {
        [self.url_format, CF_HDROP.0, CF_UNICODETEXT.0]
            .into_iter()
            .filter(|format| *format != 0)
    }

    fn read_sources(&self, data: &IDataObject) -> Option<Vec<ImportSource>> {
        for format in self.formats() {
            let Ok(mut medium) = (unsafe { data.GetData(&descriptor(format)) }) else {
                continue;
            };
            let sources = if medium.tymed == TYMED_HGLOBAL.0 as u32 {
                let handle = unsafe { medium.u.hGlobal };
                if handle.0.is_null() {
                    Vec::new()
                } else if format == CF_HDROP.0 {
                    read_files(HDROP(handle.0))
                } else {
                    read_text(handle)
                        .map(|text| vec![ImportSource::Text(text)])
                        .unwrap_or_default()
                }
            } else {
                Vec::new()
            };
            unsafe { ReleaseStgMedium(&mut medium) };
            if !sources.is_empty() {
                return Some(sources);
            }
        }
        None
    }
}

fn descriptor(format: u16) -> FORMATETC {
    FORMATETC {
        cfFormat: format,
        ptd: ptr::null_mut(),
        dwAspect: DVASPECT_CONTENT.0 as u32,
        lindex: -1,
        tymed: TYMED_HGLOBAL.0 as u32,
    }
}

fn write_effect(effect: *mut DROPEFFECT, usable: bool) -> bool {
    let Some(effect) = (unsafe { effect.as_mut() }) else {
        return false;
    };
    *effect = if usable && (effect.0 & DROPEFFECT_COPY.0 != 0) {
        DROPEFFECT_COPY
    } else if usable && (effect.0 & DROPEFFECT_LINK.0 != 0) {
        DROPEFFECT_LINK
    } else {
        DROPEFFECT_NONE
    };
    *effect != DROPEFFECT_NONE
}

fn read_files(handle: HDROP) -> Vec<ImportSource> {
    let count = unsafe { DragQueryFileW(handle, u32::MAX, None) };
    (0..count.min(512))
        .filter_map(|index| {
            let length = unsafe { DragQueryFileW(handle, index, None) } as usize;
            if length == 0 || length > 32_768 {
                return None;
            }
            let mut buffer = vec![0_u16; length + 1];
            let read = unsafe { DragQueryFileW(handle, index, Some(&mut buffer)) } as usize;
            (read == length)
                .then(|| ImportSource::File(OsString::from_wide(&buffer[..read]).into()))
        })
        .collect()
}

fn read_text(handle: HGLOBAL) -> Option<String> {
    let bytes = unsafe { GlobalSize(handle) };
    if bytes < 2 || bytes > IMPORT_LIMIT_BYTES * 2 + 2 {
        return None;
    }
    let data = unsafe { GlobalLock(handle) }.cast::<u16>();
    if data.is_null() {
        return None;
    }
    let wide = unsafe { std::slice::from_raw_parts(data, bytes / 2) };
    let text = wide
        .iter()
        .position(|word| *word == 0)
        .and_then(|end| String::from_utf16(&wide[..end]).ok());
    let _ = unsafe { GlobalUnlock(handle) };
    text
}
