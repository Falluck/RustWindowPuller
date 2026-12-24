//! Remembers the last active window and moves it between virtual desktops.

use std::ffi::c_void;
use std::sync::atomic::{AtomicPtr, Ordering};
use std::thread::sleep;
use std::time::{Duration, Instant};

use windows::Win32::Foundation::{BOOL, HWND};
use windows::Win32::System::Threading::{AttachThreadInput, GetCurrentThreadId};
use windows::Win32::UI::Accessibility::{SetWinEventHook, HWINEVENTHOOK};
use windows::Win32::UI::Input::KeyboardAndMouse::{VK_LEFT, VK_RIGHT};
use windows::Win32::UI::WindowsAndMessaging::*;

use crate::keyboard;

const SWITCH_TIMEOUT: Duration = Duration::from_millis(500);
const FOCUS_TIMEOUT: Duration = Duration::from_millis(600);
const POLL_INTERVAL: Duration = Duration::from_millis(20);
/// Number of consecutive polls after which the focus is considered settled.
const FOCUS_STABLE_POLLS: u32 = 5;

/// Desktop, taskbars and system surfaces, which cannot be moved.
const IGNORED_CLASSES: [&str; 6] = [
    "Progman",
    "WorkerW",
    "Shell_TrayWnd",
    "Shell_SecondaryTrayWnd",
    "Windows.UI.Core.CoreWindow",
    "XamlExplorerHostIslandWindow", // Task view, Alt+Tab
];

static LAST_WINDOW: AtomicPtr<c_void> = AtomicPtr::new(std::ptr::null_mut());

#[derive(Clone, Copy)]
pub enum Direction {
    Left,
    Right,
}

/// Records the current active window, then every one that follows.
pub fn watch_active_window() {
    remember(unsafe { GetForegroundWindow() });
    unsafe {
        SetWinEventHook(
            EVENT_SYSTEM_FOREGROUND,
            EVENT_SYSTEM_FOREGROUND,
            None,
            Some(on_foreground_changed),
            0,
            0,
            WINEVENT_OUTOFCONTEXT | WINEVENT_SKIPOWNPROCESS,
        )
    };
}

unsafe extern "system" fn on_foreground_changed(
    _hook: HWINEVENTHOOK,
    _event: u32,
    hwnd: HWND,
    _object: i32,
    _child: i32,
    _thread: u32,
    _time: u32,
) {
    remember(hwnd);
}

fn remember(hwnd: HWND) {
    if is_movable(hwnd) {
        LAST_WINDOW.store(hwnd.0, Ordering::Relaxed);
    }
}

fn is_movable(hwnd: HWND) -> bool {
    if hwnd.is_invalid() || !unsafe { IsWindow(hwnd) }.as_bool() {
        return false;
    }
    let mut buffer = [0u16; 256];
    let length = unsafe { GetClassNameW(hwnd, &mut buffer) } as usize;
    let class = String::from_utf16_lossy(&buffer[..length]);
    !IGNORED_CLASSES.contains(&class.as_str())
}

/// The active window if possible, otherwise the last remembered one.
fn window_to_pull() -> Option<HWND> {
    let last = HWND(LAST_WINDOW.load(Ordering::Relaxed));
    [unsafe { GetForegroundWindow() }, last]
        .into_iter()
        .find(|&hwnd| is_movable(hwnd))
}

fn current_desktop() -> Option<u32> {
    winvd::get_current_desktop().ok()?.get_index().ok()
}

fn target_desktop(current: u32, count: u32, direction: Direction) -> Option<u32> {
    match direction {
        Direction::Left => current.checked_sub(1),
        Direction::Right => Some(current + 1).filter(|&target| target < count),
    }
}

/// Moves the window to the adjacent desktop and follows it. Does nothing if
/// there is no such desktop or if the window cannot be moved.
pub fn pull_window(direction: Direction) {
    let Some(hwnd) = window_to_pull() else { return };
    let Some(current) = current_desktop() else {
        return;
    };
    let Ok(count) = winvd::get_desktop_count() else {
        return;
    };
    let Some(target) = target_desktop(current, count, direction) else {
        return;
    };

    if !move_window(hwnd, target) {
        return;
    }
    switch_desktop(target, direction);
    focus(hwnd);
}

fn move_window(hwnd: HWND, target: u32) -> bool {
    if winvd::move_window_to_desktop(target, &hwnd).is_ok() {
        return true;
    }
    // Dialog boxes may not be movable by themselves, but follow their owner.
    let owner = unsafe { GetAncestor(hwnd, GA_ROOTOWNER) };
    !owner.is_invalid() && owner != hwnd && winvd::move_window_to_desktop(target, &owner).is_ok()
}

fn switch_desktop(target: u32, direction: Direction) {
    // Let Windows perform the switch, in order to keep the native animation.
    keyboard::send_win_ctrl(match direction {
        Direction::Left => VK_LEFT,
        Direction::Right => VK_RIGHT,
    });

    let deadline = Instant::now() + SWITCH_TIMEOUT;
    while Instant::now() < deadline {
        if current_desktop() == Some(target) {
            return;
        }
        sleep(POLL_INTERVAL);
    }
    // The keystrokes were blocked, by an elevated window for instance.
    let _ = winvd::switch_desktop(target);
}

/// Gives the focus to the window, and makes sure that it keeps it: Windows
/// also picks a window to activate at the end of a desktop switch.
fn focus(hwnd: HWND) {
    if unsafe { IsIconic(hwnd) }.as_bool() {
        let _ = unsafe { ShowWindowAsync(hwnd, SW_RESTORE) };
    }

    let deadline = Instant::now() + FOCUS_TIMEOUT;
    let mut stable_polls = 0;
    while Instant::now() < deadline && stable_polls < FOCUS_STABLE_POLLS {
        let foreground = unsafe { GetForegroundWindow() };
        if foreground == hwnd {
            stable_polls += 1;
        } else {
            stable_polls = 0;
            if !unsafe { SetForegroundWindow(hwnd) }.as_bool() {
                force_foreground(hwnd, foreground);
            }
        }
        sleep(POLL_INTERVAL);
    }
}

/// Windows may refuse a focus change, unless it comes from the thread that
/// currently has the focus: share its input state.
fn force_foreground(hwnd: HWND, foreground: HWND) {
    unsafe {
        let this_thread = GetCurrentThreadId();
        let other_thread = GetWindowThreadProcessId(foreground, None);
        if other_thread != 0
            && AttachThreadInput(this_thread, other_thread, BOOL::from(true)).as_bool()
        {
            let _ = SetForegroundWindow(hwnd);
            let _ = AttachThreadInput(this_thread, other_thread, BOOL::from(false));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn target_is_the_adjacent_desktop() {
        assert_eq!(target_desktop(1, 3, Direction::Left), Some(0));
        assert_eq!(target_desktop(1, 3, Direction::Right), Some(2));
    }

    #[test]
    fn no_target_past_the_edges() {
        assert_eq!(target_desktop(0, 3, Direction::Left), None);
        assert_eq!(target_desktop(2, 3, Direction::Right), None);
        assert_eq!(target_desktop(0, 1, Direction::Right), None);
    }
}
