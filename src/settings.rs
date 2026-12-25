//! Settings, stored in the registry of the current user.

use windows::core::{w, Result, PCWSTR};
use windows::Win32::Foundation::{ERROR_FILE_NOT_FOUND, WIN32_ERROR};
use windows::Win32::System::Registry::*;

use crate::i18n::Language;

/// Argument used when started by Windows: do not show the settings window.
pub const BACKGROUND_ARGUMENT: &str = "--background";

const SETTINGS_KEY: PCWSTR = w!(r"Software\WindowPuller");
const LANGUAGE_VALUE: PCWSTR = w!("Language");

const RUN_KEY: PCWSTR = w!(r"Software\Microsoft\Windows\CurrentVersion\Run");
/// Where the Task Manager records the startup programs disabled by the user.
const APPROVED_KEY: PCWSTR =
    w!(r"Software\Microsoft\Windows\CurrentVersion\Explorer\StartupApproved\Run");
const RUN_VALUE: PCWSTR = w!("WindowPuller");

fn read_string(key: PCWSTR, value: PCWSTR) -> Option<String> {
    let mut buffer = [0u16; 1024];
    let mut size = size_of_val(&buffer) as u32;
    let result = unsafe {
        RegGetValueW(
            HKEY_CURRENT_USER,
            key,
            value,
            RRF_RT_REG_SZ,
            None,
            Some(buffer.as_mut_ptr().cast()),
            Some(&mut size),
        )
    };
    result.ok().ok()?;
    let length = buffer.iter().position(|&unit| unit == 0)?;
    Some(String::from_utf16_lossy(&buffer[..length]))
}

fn write_string(key: PCWSTR, value: PCWSTR, text: &str) -> Result<()> {
    let units: Vec<u16> = text.encode_utf16().chain([0]).collect();
    unsafe {
        RegSetKeyValueW(
            HKEY_CURRENT_USER,
            key,
            value,
            REG_SZ.0,
            Some(units.as_ptr().cast()),
            size_of_val(units.as_slice()) as u32,
        )
    }
    .ok()
}

fn delete_value(key: PCWSTR, value: PCWSTR) -> Result<()> {
    match unsafe { RegDeleteKeyValueW(HKEY_CURRENT_USER, key, value) } {
        ERROR_FILE_NOT_FOUND => Ok(()),
        result => result.ok(),
    }
}

/// The language chosen by the user, `None` for automatic detection.
pub fn language() -> Option<Language> {
    Language::from_code(&read_string(SETTINGS_KEY, LANGUAGE_VALUE)?)
}

pub fn set_language(choice: Option<Language>) -> Result<()> {
    match choice {
        Some(language) => write_string(SETTINGS_KEY, LANGUAGE_VALUE, language.code()),
        None => delete_value(SETTINGS_KEY, LANGUAGE_VALUE),
    }
}

pub fn starts_with_windows() -> bool {
    read_string(RUN_KEY, RUN_VALUE).is_some() && !disabled_in_task_manager()
}

fn disabled_in_task_manager() -> bool {
    let mut data = [0u8; 12];
    let mut size = data.len() as u32;
    let result: WIN32_ERROR = unsafe {
        RegGetValueW(
            HKEY_CURRENT_USER,
            APPROVED_KEY,
            RUN_VALUE,
            RRF_RT_REG_BINARY,
            None,
            Some(data.as_mut_ptr().cast()),
            Some(&mut size),
        )
    };
    // An odd first byte means disabled.
    result.is_ok() && data[0] & 1 == 1
}

pub fn set_starts_with_windows(enabled: bool) -> Result<()> {
    if enabled {
        write_string(RUN_KEY, RUN_VALUE, &startup_command()?)?;
    } else {
        delete_value(RUN_KEY, RUN_VALUE)?;
    }
    delete_value(APPROVED_KEY, RUN_VALUE)
}

/// If the program was moved, makes Windows start it from its new location.
pub fn repair_startup_command() {
    let Some(command) = read_string(RUN_KEY, RUN_VALUE) else {
        return;
    };
    let exists = quoted_path(&command).is_some_and(|path| std::path::Path::new(path).exists());
    if !exists {
        if let Ok(command) = startup_command() {
            let _ = write_string(RUN_KEY, RUN_VALUE, &command);
        }
    }
}

fn startup_command() -> Result<String> {
    let path = std::env::current_exe().map_err(windows::core::Error::from)?;
    Ok(format!("\"{}\" {BACKGROUND_ARGUMENT}", path.display()))
}

fn quoted_path(command: &str) -> Option<&str> {
    command.strip_prefix('"')?.split('"').next()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn startup_command_contains_the_quoted_path() {
        let command = startup_command().unwrap();
        let path = std::env::current_exe().unwrap();
        assert_eq!(quoted_path(&command), path.to_str());
        assert!(command.ends_with(" --background"));
    }
}
