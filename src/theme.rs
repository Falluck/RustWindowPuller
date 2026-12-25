//! Light and dark themes, following the Windows setting.

use windows::core::{w, PCSTR};
use windows::Win32::Foundation::{BOOL, COLORREF, HWND};
use windows::Win32::Graphics::Dwm::{DwmSetWindowAttribute, DWMWA_USE_IMMERSIVE_DARK_MODE};
use windows::Win32::System::LibraryLoader::{GetProcAddress, LoadLibraryW};
use windows::Win32::System::Registry::{RegGetValueW, HKEY_CURRENT_USER, RRF_RT_REG_DWORD};

pub struct Palette {
    pub background: COLORREF,
    pub card: COLORREF,
    pub card_hover: COLORREF,
    pub text: COLORREF,
    pub muted: COLORREF,
    pub accent: COLORREF,
    pub on_accent: COLORREF,
}

const fn rgb(hex: u32) -> COLORREF {
    COLORREF((hex & 0xff) << 16 | hex & 0xff00 | hex >> 16)
}

static LIGHT: Palette = Palette {
    background: rgb(0xf3f3f6),
    card: rgb(0xffffff),
    card_hover: rgb(0xf8f8fc),
    text: rgb(0x1b1b1f),
    muted: rgb(0x5f5f6b),
    accent: rgb(0x5b4bea),
    on_accent: rgb(0xffffff),
};

static DARK: Palette = Palette {
    background: rgb(0x202024),
    card: rgb(0x2c2c32),
    card_hover: rgb(0x34343b),
    text: rgb(0xffffff),
    muted: rgb(0xb0b0bc),
    accent: rgb(0xa79dff),
    on_accent: rgb(0x1b1840),
};

pub fn is_dark() -> bool {
    if let Some(theme) = crate::preview_theme() {
        return theme == "dark";
    }
    let mut light = 1u32;
    let mut size = size_of::<u32>() as u32;
    let result = unsafe {
        RegGetValueW(
            HKEY_CURRENT_USER,
            w!(r"Software\Microsoft\Windows\CurrentVersion\Themes\Personalize"),
            w!("AppsUseLightTheme"),
            RRF_RT_REG_DWORD,
            None,
            Some((&raw mut light).cast()),
            Some(&mut size),
        )
    };
    result.is_ok() && light == 0
}

pub fn palette() -> &'static Palette {
    if is_dark() {
        &DARK
    } else {
        &LIGHT
    }
}

pub fn apply_to_title_bar(hwnd: HWND) {
    let dark = BOOL::from(is_dark());
    let _ = unsafe {
        DwmSetWindowAttribute(
            hwnd,
            DWMWA_USE_IMMERSIVE_DARK_MODE,
            (&raw const dark).cast(),
            size_of::<BOOL>() as u32,
        )
    };
}

/// Lets the menus and the drop-down list follow the theme. These functions
/// have no name and no documentation: without them, both simply stay light.
pub fn apply_to_menus() {
    const SET_PREFERRED_APP_MODE: PCSTR = PCSTR(135 as _);
    const FLUSH_MENU_THEMES: PCSTR = PCSTR(136 as _);
    const ALLOW_DARK: i32 = 1;
    const FORCE_DARK: i32 = 2;
    const FORCE_LIGHT: i32 = 3;

    let mode = match crate::preview_theme().as_deref() {
        Some("dark") => FORCE_DARK,
        Some(_) => FORCE_LIGHT,
        None => ALLOW_DARK,
    };
    unsafe {
        let Ok(uxtheme) = LoadLibraryW(w!("uxtheme.dll")) else {
            return;
        };
        if let Some(function) = GetProcAddress(uxtheme, SET_PREFERRED_APP_MODE) {
            let set_mode: unsafe extern "system" fn(i32) -> i32 = std::mem::transmute(function);
            set_mode(mode);
        }
        if let Some(function) = GetProcAddress(uxtheme, FLUSH_MENU_THEMES) {
            let flush: unsafe extern "system" fn() = std::mem::transmute(function);
            flush();
        }
    }
}
