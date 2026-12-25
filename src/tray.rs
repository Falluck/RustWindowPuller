//! Notification area icon: opens the settings and quits the program.

use windows::core::{HSTRING, PCWSTR};
use windows::Win32::Foundation::{HWND, LPARAM, POINT, WPARAM};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::Controls::{LoadIconMetric, LIM_SMALL};
use windows::Win32::UI::Shell::{
    Shell_NotifyIconW, NIF_ICON, NIF_MESSAGE, NIF_TIP, NIM_ADD, NIM_DELETE, NOTIFYICONDATAW,
};
use windows::Win32::UI::WindowsAndMessaging::*;

use crate::i18n::strings;
use crate::ui;

pub const WM_TRAY: u32 = WM_APP + 1;
const MENU_QUIT: usize = 1;
const MENU_SETTINGS: usize = 2;
/// Identifier given to the icon in build.rs.
pub const ICON_RESOURCE: PCWSTR = PCWSTR(1 as _);

fn icon_data(hwnd: HWND) -> NOTIFYICONDATAW {
    NOTIFYICONDATAW {
        cbSize: size_of::<NOTIFYICONDATAW>() as u32,
        hWnd: hwnd,
        uID: 1,
        ..Default::default()
    }
}

/// The program icon, in the size used by the notification area.
fn load_icon() -> HICON {
    unsafe {
        GetModuleHandleW(None)
            .and_then(|instance| LoadIconMetric(instance, ICON_RESOURCE, LIM_SMALL))
            .or_else(|_| LoadIconW(None, IDI_APPLICATION))
            .unwrap_or_default()
    }
}

pub fn add(hwnd: HWND) {
    let mut data = icon_data(hwnd);
    data.uFlags = NIF_MESSAGE | NIF_ICON | NIF_TIP;
    data.uCallbackMessage = WM_TRAY;
    data.hIcon = load_icon();
    for (slot, unit) in data.szTip.iter_mut().zip("WindowPuller".encode_utf16()) {
        *slot = unit;
    }
    let _ = unsafe { Shell_NotifyIconW(NIM_ADD, &data) };
}

pub fn remove(hwnd: HWND) {
    let _ = unsafe { Shell_NotifyIconW(NIM_DELETE, &icon_data(hwnd)) };
}

pub fn on_event(hwnd: HWND, lparam: LPARAM) {
    match lparam.0 as u32 {
        WM_LBUTTONUP => ui::show(),
        WM_RBUTTONUP => {
            let _ = show_menu(hwnd);
        }
        _ => {}
    }
}

fn show_menu(hwnd: HWND) -> windows::core::Result<()> {
    unsafe {
        let mut cursor = POINT::default();
        GetCursorPos(&mut cursor)?;
        let menu = CreatePopupMenu()?;
        let strings = strings();
        AppendMenuW(
            menu,
            MF_STRING,
            MENU_SETTINGS,
            &HSTRING::from(strings.menu_settings),
        )?;
        AppendMenuW(menu, MF_SEPARATOR, 0, None)?;
        AppendMenuW(
            menu,
            MF_STRING,
            MENU_QUIT,
            &HSTRING::from(strings.menu_quit),
        )?;
        SetMenuDefaultItem(menu, MENU_SETTINGS as u32, 0)?;

        // Required for the menu to close when clicking elsewhere.
        let _ = SetForegroundWindow(hwnd);
        let choice = TrackPopupMenu(
            menu,
            TPM_RETURNCMD | TPM_NONOTIFY | TPM_RIGHTBUTTON,
            cursor.x,
            cursor.y,
            0,
            hwnd,
            None,
        );
        DestroyMenu(menu)?;

        match choice.0 as usize {
            MENU_SETTINGS => ui::show(),
            MENU_QUIT => PostMessageW(hwnd, WM_CLOSE, WPARAM(0), LPARAM(0))?,
            _ => {}
        }
        Ok(())
    }
}
