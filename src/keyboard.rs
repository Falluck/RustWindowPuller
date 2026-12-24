//! Synthesizes the native Win+Ctrl+Left / Right shortcut.

use windows::Win32::UI::Input::KeyboardAndMouse::*;

fn is_down(key: VIRTUAL_KEY) -> bool {
    unsafe { GetAsyncKeyState(key.0.into()) < 0 }
}

fn key_event(key: VIRTUAL_KEY, up: bool) -> INPUT {
    let mut flags = KEYBD_EVENT_FLAGS(0);
    if matches!(key, VK_LEFT | VK_RIGHT | VK_LWIN | VK_RWIN | VK_RCONTROL) {
        flags |= KEYEVENTF_EXTENDEDKEY;
    }
    if up {
        flags |= KEYEVENTF_KEYUP;
    }
    INPUT {
        r#type: INPUT_KEYBOARD,
        Anonymous: INPUT_0 {
            ki: KEYBDINPUT {
                wVk: key,
                wScan: unsafe { MapVirtualKeyW(key.0.into(), MAPVK_VK_TO_VSC) } as u16,
                dwFlags: flags,
                ..Default::default()
            },
        },
    }
}

/// Sends Win+Ctrl+`arrow`, whatever modifiers the user is still holding, and
/// leaves those modifiers in the state they were in.
pub fn send_win_ctrl(arrow: VIRTUAL_KEY) {
    // Shift is part of our own hotkey: release it while sending.
    let to_release: Vec<_> = [VK_LSHIFT, VK_RSHIFT]
        .into_iter()
        .filter(|&key| is_down(key))
        .collect();

    let mut to_press = Vec::new();
    if !is_down(VK_LCONTROL) && !is_down(VK_RCONTROL) {
        to_press.push(VK_LCONTROL);
    }
    if !is_down(VK_LWIN) && !is_down(VK_RWIN) {
        to_press.push(VK_LWIN);
    }

    let mut inputs = Vec::new();
    inputs.extend(to_release.iter().map(|&key| key_event(key, true)));
    inputs.extend(to_press.iter().map(|&key| key_event(key, false)));
    // The user is probably still holding the arrow: release it first, so that
    // the next event is a new key press and not a repeat.
    inputs.push(key_event(arrow, true));
    inputs.push(key_event(arrow, false));
    inputs.push(key_event(arrow, true));
    inputs.extend(to_press.iter().rev().map(|&key| key_event(key, true)));
    inputs.extend(to_release.iter().map(|&key| key_event(key, false)));

    // A single call, so that real key presses cannot be interleaved.
    unsafe { SendInput(&inputs, size_of::<INPUT>() as i32) };
}
