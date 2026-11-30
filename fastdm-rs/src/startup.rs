use std::io;
use std::mem::{size_of, size_of_val};
use std::os::windows::ffi::OsStrExt;
use std::path::Path;
use std::ptr::null_mut;

use windows_sys::core::{w, PCWSTR};
use windows_sys::Win32::Foundation::{
    ERROR_FILE_NOT_FOUND, ERROR_MORE_DATA, ERROR_PATH_NOT_FOUND, ERROR_SUCCESS,
};
use windows_sys::Win32::System::Registry::{
    RegDeleteKeyValueW, RegGetValueW, RegSetKeyValueW, HKEY_CURRENT_USER, REG_SZ, RRF_RT_REG_SZ,
};

const RUN_KEY: PCWSTR = w!(r"Software\Microsoft\Windows\CurrentVersion\Run");
const VALUE_NAME: PCWSTR = w!("AD-DM");
const RUN_MAX_CHARS: usize = 260;

pub fn registered() -> io::Result<bool> {
    let command = startup_command(&std::env::current_exe()?)?;
    matches_registration(&command)
}

pub fn set_registered(enabled: bool) -> io::Result<()> {
    let command = startup_command(&std::env::current_exe()?)?;
    let result = if enabled {
        unsafe {
            RegSetKeyValueW(
                HKEY_CURRENT_USER,
                RUN_KEY,
                VALUE_NAME,
                REG_SZ,
                command.as_ptr().cast(),
                (command.len() * size_of::<u16>()) as u32,
            )
        }
    } else if matches_registration(&command)? {
        unsafe { RegDeleteKeyValueW(HKEY_CURRENT_USER, RUN_KEY, VALUE_NAME) }
    } else {
        return Ok(());
    };
    if result == ERROR_SUCCESS
        || (!enabled && matches!(result, ERROR_FILE_NOT_FOUND | ERROR_PATH_NOT_FOUND))
    {
        Ok(())
    } else {
        Err(io::Error::from_raw_os_error(result as i32))
    }
}

fn matches_registration(command: &[u16]) -> io::Result<bool> {
    let mut existing = [0_u16; RUN_MAX_CHARS + 1];
    let mut bytes = size_of_val(&existing) as u32;
    let result = unsafe {
        RegGetValueW(
            HKEY_CURRENT_USER,
            RUN_KEY,
            VALUE_NAME,
            RRF_RT_REG_SZ,
            null_mut(),
            existing.as_mut_ptr().cast(),
            &mut bytes,
        )
    };
    match result {
        ERROR_SUCCESS => {
            let stored = String::from_utf16_lossy(&existing[..bytes as usize / size_of::<u16>()]);
            let expected = String::from_utf16_lossy(command);
            Ok(stored
                .trim_end_matches('\0')
                .eq_ignore_ascii_case(expected.trim_end_matches('\0')))
        }
        ERROR_FILE_NOT_FOUND | ERROR_PATH_NOT_FOUND | ERROR_MORE_DATA => Ok(false),
        _ => Err(io::Error::from_raw_os_error(result as i32)),
    }
}

fn startup_command(exe: &Path) -> io::Result<Vec<u16>> {
    if !exe.is_absolute() {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "Expected an absolute executable path",
        ));
    }
    let mut command = vec![b'"' as u16];
    for unit in exe.as_os_str().encode_wide() {
        if unit == 0 || unit == u16::from(b'"') {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                "Invalid executable path",
            ));
        }
        command.push(unit);
    }
    command.extend("\" --startup".encode_utf16());
    if command.len() > RUN_MAX_CHARS {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "Executable path exceeds the Windows Run limit",
        ));
    }
    command.push(0);
    Ok(command)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn quotes_executable_path_with_spaces_and_marks_logon_launch() {
        let command = startup_command(Path::new(r"C:\Program Files\AD-DM\AD-DM.exe")).unwrap();
        assert_eq!(command.last(), Some(&0));
        assert_eq!(
            String::from_utf16_lossy(&command[..command.len() - 1]),
            "\"C:\\Program Files\\AD-DM\\AD-DM.exe\" --startup"
        );
        assert!(startup_command(Path::new("AD-DM.exe")).is_err());
    }
}
