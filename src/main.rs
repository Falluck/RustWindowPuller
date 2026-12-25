//! WindowPuller: drag the active window to the adjacent virtual desktop and
//! follow it, with Win+Ctrl+Shift+Left / Right.

#![windows_subsystem = "windows"]

mod i18n;
mod keyboard;
mod puller;
mod settings;
mod theme;
mod tray;
mod ui;

use std::sync::atomic::{AtomicU32, Ordering};
use std::time::Duration;

use i18n::strings;
use puller::Direction;
use windows::core::{w, Result, HSTRING, PCWSTR};
use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, WPARAM};
use windows::Win32::System::Com::{CoInitializeEx, COINIT_MULTITHREADED};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::Input::KeyboardAndMouse::{
    RegisterHotKey, UnregisterHotKey, MOD_CONTROL, MOD_NOREPEAT, MOD_SHIFT, MOD_WIN, VK_LEFT,
    VK_RIGHT,
};
use windows::Win32::UI::WindowsAndMessaging::*;

const CLASS_NAME: PCWSTR = w!("WindowPullerHiddenWindow");
const HOTKEY_LEFT: i32 = 1;
const HOTKEY_RIGHT: i32 = 2;

/// Message broadcast by Explorer when the taskbar is (re)created.
static TASKBAR_CREATED: AtomicU32 = AtomicU32::new(0);

/// Theme forced by `WINDOWPULLER_PREVIEW=light|dark`, in debug builds only.
/// The program then only shows its settings window: no shortcut and no icon, so
/// that it can run next to an installed version.
fn preview_theme() -> Option<String> {
    if cfg!(debug_assertions) {
        std::env::var("WINDOWPULLER_PREVIEW").ok()
    } else {
        None
    }
}

fn main() {
    i18n::set_language(settings::language());
    if let Err(message) = run() {
        let text = HSTRING::from(message);
        unsafe { MessageBoxW(None, &text, w!("WindowPuller"), MB_OK | MB_ICONERROR) };
        std::process::exit(1);
    }
}

fn run() -> std::result::Result<(), String> {
    theme::apply_to_menus();
    if preview_theme().is_some() {
        ui::show();
        return message_loop();
    }

    // Multithreaded apartment: COM calls then never dispatch window messages,
    // so a hotkey cannot be handled in the middle of another one.
    unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) }
        .ok()
        .map_err(|e| format!("{}\n\n{e}", strings().error_com))?;

    winvd::get_desktop_count().map_err(|e| format!("{}\n\n{e:?}", strings().error_unsupported))?;

    close_previous_instance()?;

    let hwnd = create_hidden_window().map_err(|e| format!("{}\n\n{e}", strings().error_window))?;
    register_hotkeys(hwnd).map_err(|e| format!("{}\n\n{e}", strings().error_hotkeys))?;
    puller::watch_active_window();
    tray::add(hwnd);
    settings::repair_startup_command();
    if !std::env::args().any(|argument| argument == settings::BACKGROUND_ARGUMENT) {
        ui::show();
    }
    message_loop()
}

fn message_loop() -> std::result::Result<(), String> {
    let mut msg = MSG::default();
    while unsafe { GetMessageW(&mut msg, None, 0, 0) }.0 > 0 {
        if ui::handle_keyboard(&msg) {
            continue;
        }
        unsafe {
            let _ = TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
    }
    Ok(())
}

/// Starting the program again replaces the running instance.
fn close_previous_instance() -> std::result::Result<(), String> {
    let find = || unsafe { FindWindowW(CLASS_NAME, None) }.ok();

    for _ in 0..100 {
        let Some(previous) = find() else {
            return Ok(());
        };
        let _ = unsafe { PostMessageW(previous, WM_CLOSE, WPARAM(0), LPARAM(0)) };
        std::thread::sleep(Duration::from_millis(20));
    }
    Err(strings().error_already_running.into())
}

fn create_hidden_window() -> Result<HWND> {
    unsafe {
        TASKBAR_CREATED.store(
            RegisterWindowMessageW(w!("TaskbarCreated")),
            Ordering::Relaxed,
        );

        let instance = GetModuleHandleW(None)?;
        let class = WNDCLASSW {
            lpfnWndProc: Some(window_proc),
            hInstance: instance.into(),
            lpszClassName: CLASS_NAME,
            ..Default::default()
        };
        if RegisterClassW(&class) == 0 {
            return Err(windows::core::Error::from_win32());
        }

        // A real top-level window, not a message-only one, which would not
        // receive the TaskbarCreated broadcast.
        CreateWindowExW(
            WS_EX_TOOLWINDOW,
            CLASS_NAME,
            w!("WindowPuller"),
            WS_POPUP,
            0,
            0,
            0,
            0,
            None,
            None,
            instance,
            None,
        )
    }
}

fn register_hotkeys(hwnd: HWND) -> Result<()> {
    let modifiers = MOD_WIN | MOD_CONTROL | MOD_SHIFT | MOD_NOREPEAT;
    unsafe {
        RegisterHotKey(hwnd, HOTKEY_LEFT, modifiers, VK_LEFT.0.into())?;
        RegisterHotKey(hwnd, HOTKEY_RIGHT, modifiers, VK_RIGHT.0.into())
    }
}

fn on_hotkey(hwnd: HWND, id: i32) {
    puller::pull_window(match id {
        HOTKEY_LEFT => Direction::Left,
        _ => Direction::Right,
    });

    // Drop the presses received during the move, so that they do not pile up.
    let mut msg = MSG::default();
    while unsafe { PeekMessageW(&mut msg, hwnd, WM_HOTKEY, WM_HOTKEY, PM_REMOVE) }.as_bool() {}
}

unsafe extern "system" fn window_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    match msg {
        WM_HOTKEY => on_hotkey(hwnd, wparam.0 as i32),
        tray::WM_TRAY => tray::on_event(hwnd, lparam),
        WM_DESTROY => {
            tray::remove(hwnd);
            let _ = UnregisterHotKey(hwnd, HOTKEY_LEFT);
            let _ = UnregisterHotKey(hwnd, HOTKEY_RIGHT);
            PostQuitMessage(0);
        }
        _ if msg == TASKBAR_CREATED.load(Ordering::Relaxed) => tray::add(hwnd),
        _ => return DefWindowProcW(hwnd, msg, wparam, lparam),
    }
    LRESULT(0)
}
