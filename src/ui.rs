//! Settings window. Its controls are standard ones, so that the keyboard and
//! screen readers work as usual; only their appearance is customized.

use std::cell::Cell;
use std::sync::Once;

use windows::core::{w, Result, HSTRING, PCWSTR};
use windows::Win32::Foundation::{COLORREF, HWND, LPARAM, LRESULT, POINT, RECT, WPARAM};
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::Graphics::GdiPlus::{
    FillModeAlternate, GdipAddPathArc, GdipClosePathFigure, GdipCreateFromHDC, GdipCreatePath,
    GdipCreatePen1, GdipCreateSolidFill, GdipDeleteBrush, GdipDeleteGraphics, GdipDeletePath,
    GdipDeletePen, GdipDrawPath, GdipFillPath, GdipSetPixelOffsetMode, GdipSetSmoothingMode,
    GdiplusStartup, GdiplusStartupInput, PixelOffsetModeHalf, SmoothingModeAntiAlias, Status,
    UnitPixel,
};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::Controls::*;
use windows::Win32::UI::HiDpi::{AdjustWindowRectExForDpi, GetDpiForMonitor, MDT_EFFECTIVE_DPI};
use windows::Win32::UI::Input::KeyboardAndMouse::SetFocus;
use windows::Win32::UI::WindowsAndMessaging::*;

use crate::i18n::{self, strings, Language};
use crate::theme::{self, palette};
use crate::{settings, tray};

const CLASS_NAME: PCWSTR = w!("WindowPullerSettings");
const TITLE: PCWSTR = w!("WindowPuller");
const STYLE: WINDOW_STYLE =
    WINDOW_STYLE(WS_CAPTION.0 | WS_SYSMENU.0 | WS_MINIMIZEBOX.0 | WS_CLIPCHILDREN.0);
const VERSION: &str = concat!("v", env!("CARGO_PKG_VERSION"));
const CHANNEL: &str = if cfg!(debug_assertions) {
    "Debug"
} else {
    "Release"
};

const ID_STARTUP: usize = 100;
const ID_LANGUAGE: usize = 101;
const WM_LANGUAGE_SELECTED: u32 = WM_APP + 1;

/// Rectangle in 96 DPI units: x, y, width, height.
#[derive(Clone, Copy)]
struct Area(i32, i32, i32, i32);

const CLIENT_SIZE: (i32, i32) = (400, 344);
const LOGO: Area = Area(16, 14, 64, 64);
const NAME: Area = Area(90, 18, 290, 30);
const BADGE: Area = Area(90, 52, 56, 20);
const SHORTCUT_CARD: Area = Area(20, 92, 360, 66);
const SHORTCUT_ACTION: Area = Area(36, 102, 328, 22);
const SHORTCUT_KEYS: Area = Area(36, 126, 328, 22);
const STARTUP_CARD: Area = Area(20, 166, 360, 52);
const LANGUAGE_CARD: Area = Area(20, 226, 360, 52);
const LANGUAGE_LABEL: Area = Area(36, 241, 120, 22);
const LANGUAGE_LIST: Area = Area(164, 238, 200, 28);
const HINT: Area = Area(20, 290, 360, 40);

#[derive(Clone, Copy)]
struct Ui {
    window: HWND,
    startup: HWND,
    language_label: HWND,
    language_list: HWND,
    dpi: i32,
    title_font: HFONT,
    text_font: HFONT,
    bold_font: HFONT,
    small_font: HFONT,
}

thread_local! {
    static UI: Cell<Option<Ui>> = const { Cell::new(None) };
}

fn scale(value: i32, dpi: i32) -> i32 {
    (value * dpi + 48) / 96
}

impl Area {
    fn to_rect(self, dpi: i32) -> RECT {
        let Area(x, y, width, height) = self;
        RECT {
            left: scale(x, dpi),
            top: scale(y, dpi),
            right: scale(x + width, dpi),
            bottom: scale(y + height, dpi),
        }
    }
}

/// Shows the window, creating it if needed.
pub fn show() {
    let window = match UI.get() {
        Some(ui) => ui.window,
        None => match create() {
            Ok(window) => window,
            Err(e) => {
                show_error(None, strings().error_window, &e);
                return;
            }
        },
    };
    unsafe {
        let _ = ShowWindow(window, SW_SHOWNORMAL);
        let _ = SetForegroundWindow(window);
    }
}

/// Handles Tab, Space, Escape... Returns whether the message was consumed.
pub fn handle_keyboard(msg: &MSG) -> bool {
    UI.get()
        .is_some_and(|ui| unsafe { IsDialogMessageW(ui.window, msg) }.as_bool())
}

fn show_error(parent: Option<HWND>, text: &str, error: &windows::core::Error) {
    let text = HSTRING::from(format!("{text}\n\n{error}"));
    unsafe {
        MessageBoxW(
            parent.unwrap_or_default(),
            &text,
            TITLE,
            MB_OK | MB_ICONERROR,
        )
    };
}

fn create() -> Result<HWND> {
    static INITIALIZE: Once = Once::new();

    unsafe {
        let instance = GetModuleHandleW(None)?;
        INITIALIZE.call_once(|| {
            let mut token = 0;
            let input = GdiplusStartupInput {
                GdiplusVersion: 1,
                ..Default::default()
            };
            GdiplusStartup(&mut token, &input, std::ptr::null_mut());

            RegisterClassW(&WNDCLASSW {
                lpfnWndProc: Some(window_proc),
                hInstance: instance.into(),
                hIcon: LoadIconW(instance, tray::ICON_RESOURCE).unwrap_or_default(),
                hCursor: LoadCursorW(None, IDC_ARROW).unwrap_or_default(),
                lpszClassName: CLASS_NAME,
                ..Default::default()
            });
        });

        // Centered on the monitor where the user is.
        let mut cursor = POINT::default();
        let _ = GetCursorPos(&mut cursor);
        let monitor = MonitorFromPoint(cursor, MONITOR_DEFAULTTOPRIMARY);
        let mut info = MONITORINFO {
            cbSize: size_of::<MONITORINFO>() as u32,
            ..Default::default()
        };
        let _ = GetMonitorInfoW(monitor, &mut info);
        let (mut dpi, mut dpi_y) = (96, 96);
        let _ = GetDpiForMonitor(monitor, MDT_EFFECTIVE_DPI, &mut dpi, &mut dpi_y);
        let (width, height) = window_size(dpi as i32)?;
        let work = info.rcWork;

        let window = CreateWindowExW(
            WINDOW_EX_STYLE(0),
            CLASS_NAME,
            TITLE,
            STYLE,
            work.left + (work.right - work.left - width) / 2,
            work.top + (work.bottom - work.top - height) / 2,
            width,
            height,
            None,
            None,
            instance,
            None,
        )?;

        let child = |class, style: WINDOW_STYLE, id: usize| {
            CreateWindowExW(
                WINDOW_EX_STYLE(0),
                class,
                None,
                WS_CHILD | WS_VISIBLE | style,
                0,
                0,
                0,
                0,
                window,
                HMENU(id as _),
                instance,
                None,
            )
        };
        let startup = child(
            w!("BUTTON"),
            WS_TABSTOP | WINDOW_STYLE(BS_AUTOCHECKBOX as u32),
            ID_STARTUP,
        );
        // Just before the list, whose accessible name it provides.
        let language_label = child(w!("STATIC"), WINDOW_STYLE(0), 0);
        let language_list = child(
            w!("COMBOBOX"),
            WS_TABSTOP | WS_VSCROLL | WINDOW_STYLE((CBS_DROPDOWNLIST | CBS_HASSTRINGS) as u32),
            ID_LANGUAGE,
        );
        let (startup, language_label, language_list) =
            match (startup, language_label, language_list) {
                (Ok(startup), Ok(label), Ok(list)) => (startup, label, list),
                (Err(e), _, _) | (_, Err(e), _) | (_, _, Err(e)) => {
                    let _ = DestroyWindow(window);
                    return Err(e);
                }
            };

        UI.set(Some(Ui {
            window,
            startup,
            language_label,
            language_list,
            dpi: dpi as i32,
            title_font: HFONT::default(),
            text_font: HFONT::default(),
            bold_font: HFONT::default(),
            small_font: HFONT::default(),
        }));
        apply_dpi(dpi as i32);
        apply_language();
        apply_theme();
        refresh_startup();
        let _ = SetFocus(startup);
        Ok(window)
    }
}

fn window_size(dpi: i32) -> Result<(i32, i32)> {
    let mut rect = Area(0, 0, CLIENT_SIZE.0, CLIENT_SIZE.1).to_rect(dpi);
    unsafe {
        AdjustWindowRectExForDpi(&mut rect, STYLE, false, WINDOW_EX_STYLE(0), dpi as u32)?;
    }
    Ok((rect.right - rect.left, rect.bottom - rect.top))
}

fn send(hwnd: HWND, message: u32, wparam: usize, lparam: isize) -> isize {
    unsafe { SendMessageW(hwnd, message, WPARAM(wparam), LPARAM(lparam)) }.0
}

fn create_font(face: PCWSTR, size: i32, weight: FONT_WEIGHT, dpi: i32) -> HFONT {
    unsafe {
        CreateFontW(
            -scale(size, dpi),
            0,
            0,
            0,
            weight.0 as i32,
            0,
            0,
            0,
            DEFAULT_CHARSET.0.into(),
            OUT_DEFAULT_PRECIS.0.into(),
            CLIP_DEFAULT_PRECIS.0.into(),
            CLEARTYPE_QUALITY.0.into(),
            FF_DONTCARE.0.into(),
            face,
        )
    }
}

fn delete_fonts(ui: &Ui) {
    for font in [ui.title_font, ui.text_font, ui.bold_font, ui.small_font] {
        let _ = unsafe { DeleteObject(font) };
    }
}

/// Creates the fonts and places the controls for the given DPI.
fn apply_dpi(dpi: i32) {
    let Some(old) = UI.get() else { return };
    let text = w!("Segoe UI Variable Text");
    let ui = Ui {
        dpi,
        title_font: create_font(w!("Segoe UI Variable Display"), 22, FW_SEMIBOLD, dpi),
        text_font: create_font(text, 14, FW_NORMAL, dpi),
        bold_font: create_font(text, 14, FW_SEMIBOLD, dpi),
        small_font: create_font(text, 12, FW_NORMAL, dpi),
        ..old
    };
    UI.set(Some(ui));

    for control in [ui.startup, ui.language_label, ui.language_list] {
        send(control, WM_SETFONT, ui.text_font.0 as usize, 1);
    }
    delete_fonts(&old);

    let place = |control, area: Area, height: i32| {
        let rect = area.to_rect(dpi);
        let width = rect.right - rect.left;
        let _ = unsafe { MoveWindow(control, rect.left, rect.top, width, height, true) };
    };
    let height = |area: Area| scale(area.3, dpi);
    place(ui.startup, STARTUP_CARD, height(STARTUP_CARD));
    place(ui.language_label, LANGUAGE_LABEL, height(LANGUAGE_LABEL));
    // The height of a list includes its open part, and the closed part is
    // sized by its item height, which excludes the borders.
    let item = scale(LANGUAGE_LIST.3 - 6, dpi);
    send(
        ui.language_list,
        CB_SETITEMHEIGHT,
        usize::MAX,
        item as isize,
    );
    send(ui.language_list, CB_SETITEMHEIGHT, 0, item as isize);
    place(ui.language_list, LANGUAGE_LIST, scale(240, dpi));
}

/// Updates every text.
fn apply_language() {
    let Some(ui) = UI.get() else { return };
    let strings = strings();
    let set_text = |control, text: &str| {
        let _ = unsafe { SetWindowTextW(control, &HSTRING::from(text)) };
    };
    set_text(ui.startup, strings.start_with_windows);
    set_text(ui.language_label, strings.language);

    send(ui.language_list, CB_RESETCONTENT, 0, 0);
    let automatic = format!("{} ({})", strings.automatic, Language::detect().name());
    let names = Language::ALL.map(Language::name);
    for name in std::iter::once(automatic.as_str()).chain(names) {
        let name = HSTRING::from(name);
        send(ui.language_list, CB_ADDSTRING, 0, name.as_ptr() as isize);
    }
    let selected = settings::language()
        .and_then(|choice| Language::ALL.iter().position(|&l| l == choice))
        .map_or(0, |index| index + 1);
    send(ui.language_list, CB_SETCURSEL, selected, 0);

    let _ = unsafe { InvalidateRect(ui.window, None, true) };
}

fn apply_theme() {
    let Some(ui) = UI.get() else { return };
    theme::apply_to_menus();
    theme::apply_to_title_bar(ui.window);

    let (list_theme, popup_theme) = if theme::is_dark() {
        (w!("DarkMode_CFD"), w!("DarkMode_Explorer"))
    } else {
        (w!("CFD"), w!("Explorer"))
    };
    unsafe {
        let _ = SetWindowTheme(ui.language_list, list_theme, None);
        let mut info = COMBOBOXINFO {
            cbSize: size_of::<COMBOBOXINFO>() as u32,
            ..Default::default()
        };
        if GetComboBoxInfo(ui.language_list, &mut info).is_ok() {
            let _ = SetWindowTheme(info.hwndList, popup_theme, None);
        }
        let _ = RedrawWindow(
            ui.window,
            None,
            None,
            RDW_INVALIDATE | RDW_ERASE | RDW_ALLCHILDREN,
        );
    }
}

/// The setting can also be changed from the Task Manager.
fn refresh_startup() {
    if let Some(ui) = UI.get() {
        let checked = settings::starts_with_windows() as usize;
        send(ui.startup, BM_SETCHECK, checked, 0);
    }
}

fn on_startup_clicked(ui: &Ui) {
    let checked = send(ui.startup, BM_GETCHECK, 0, 0) == 1;
    if let Err(e) = settings::set_starts_with_windows(checked) {
        show_error(Some(ui.window), strings().error_startup_setting, &e);
    }
    refresh_startup();
}

fn on_language_selected(ui: &Ui) {
    let index = send(ui.language_list, CB_GETCURSEL, 0, 0);
    let choice = usize::try_from(index - 1)
        .ok()
        .and_then(|index| Language::ALL.get(index).copied());
    if choice == settings::language() {
        return;
    }
    if let Err(e) = settings::set_language(choice) {
        show_error(Some(ui.window), strings().error_language_setting, &e);
    }
    i18n::set_language(settings::language());
    apply_language();
}

// ---------------------------------------------------------------- Drawing

/// Draws off-screen, then copies the result at once to avoid flickering.
fn draw_buffered(target: HDC, rect: RECT, draw: impl FnOnce(HDC)) {
    let (width, height) = (rect.right - rect.left, rect.bottom - rect.top);
    unsafe {
        let hdc = CreateCompatibleDC(target);
        let bitmap = CreateCompatibleBitmap(target, width, height);
        let previous = SelectObject(hdc, bitmap);
        let _ = SetViewportOrgEx(hdc, -rect.left, -rect.top, None);
        SetBkMode(hdc, TRANSPARENT);
        draw(hdc);
        let _ = BitBlt(
            target, rect.left, rect.top, width, height, hdc, rect.left, rect.top, SRCCOPY,
        );
        SelectObject(hdc, previous);
        let _ = DeleteObject(bitmap);
        let _ = DeleteDC(hdc);
    }
}

fn fill(hdc: HDC, rect: &RECT, color: COLORREF) {
    unsafe {
        SetDCBrushColor(hdc, color);
        FillRect(hdc, rect, HBRUSH(GetStockObject(DC_BRUSH).0));
    }
}

fn draw_text(
    hdc: HDC,
    text: &str,
    mut rect: RECT,
    font: HFONT,
    color: COLORREF,
    format: DRAW_TEXT_FORMAT,
) {
    let mut text: Vec<u16> = text.encode_utf16().collect();
    unsafe {
        let previous = SelectObject(hdc, font);
        SetTextColor(hdc, color);
        DrawTextW(hdc, &mut text, &mut rect, format | DT_NOPREFIX);
        SelectObject(hdc, previous);
    }
}

const ONE_LINE: DRAW_TEXT_FORMAT = DRAW_TEXT_FORMAT(DT_SINGLELINE.0 | DT_VCENTER.0);

fn argb(color: COLORREF) -> u32 {
    let bgr = color.0;
    0xff00_0000 | (bgr & 0xff) << 16 | bgr & 0xff00 | bgr >> 16 & 0xff
}

/// Antialiased rounded rectangle; filled, or outlined if `outline` is given.
fn round_rect(hdc: HDC, rect: RECT, radius: i32, color: COLORREF, outline: Option<i32>) {
    let inset = outline.unwrap_or(0) as f32 / 2.0;
    let (left, top) = (rect.left as f32 + inset, rect.top as f32 + inset);
    let (right, bottom) = (rect.right as f32 - inset, rect.bottom as f32 - inset);
    let size = (2 * radius) as f32 - 2.0 * inset;
    unsafe {
        let mut graphics = std::ptr::null_mut();
        let mut path = std::ptr::null_mut();
        if GdipCreateFromHDC(hdc, &mut graphics) != Status(0) {
            return;
        }
        GdipSetSmoothingMode(graphics, SmoothingModeAntiAlias);
        GdipSetPixelOffsetMode(graphics, PixelOffsetModeHalf);
        GdipCreatePath(FillModeAlternate, &mut path);
        GdipAddPathArc(path, left, top, size, size, 180.0, 90.0);
        GdipAddPathArc(path, right - size, top, size, size, 270.0, 90.0);
        GdipAddPathArc(path, right - size, bottom - size, size, size, 0.0, 90.0);
        GdipAddPathArc(path, left, bottom - size, size, size, 90.0, 90.0);
        GdipClosePathFigure(path);
        if let Some(width) = outline {
            let mut pen = std::ptr::null_mut();
            GdipCreatePen1(argb(color), width as f32, UnitPixel, &mut pen);
            GdipDrawPath(graphics, pen, path);
            GdipDeletePen(pen);
        } else {
            let mut brush = std::ptr::null_mut();
            GdipCreateSolidFill(argb(color), &mut brush);
            GdipFillPath(graphics, brush.cast(), path);
            GdipDeleteBrush(brush.cast());
        }
        GdipDeletePath(path);
        GdipDeleteGraphics(graphics);
    }
}

fn paint_window(ui: &Ui, hdc: HDC, client: RECT) {
    let colors = palette();
    let strings = strings();
    let rect = |area: Area| area.to_rect(ui.dpi);

    fill(hdc, &client, colors.background);

    let logo = rect(LOGO);
    let size = logo.right - logo.left;
    unsafe {
        let icon = GetModuleHandleW(None)
            .and_then(|i| LoadIconWithScaleDown(i, tray::ICON_RESOURCE, size, size));
        if let Ok(icon) = icon {
            let _ = DrawIconEx(
                hdc, logo.left, logo.top, icon, size, size, 0, None, DI_NORMAL,
            );
            let _ = DestroyIcon(icon);
        }
    }

    let name = rect(NAME);
    draw_text(
        hdc,
        "WindowPuller",
        name,
        ui.title_font,
        colors.text,
        ONE_LINE,
    );

    let badge = rect(BADGE);
    let radius = (badge.bottom - badge.top) / 2;
    round_rect(hdc, badge, radius, colors.accent, None);
    let centered = ONE_LINE | DT_CENTER;
    draw_text(
        hdc,
        VERSION,
        badge,
        ui.small_font,
        colors.on_accent,
        centered,
    );
    let channel = RECT {
        left: badge.right + scale(8, ui.dpi),
        right: client.right,
        ..badge
    };
    draw_text(hdc, CHANNEL, channel, ui.small_font, colors.muted, ONE_LINE);

    let radius = scale(8, ui.dpi);
    round_rect(hdc, rect(SHORTCUT_CARD), radius, colors.card, None);
    round_rect(hdc, rect(LANGUAGE_CARD), radius, colors.card, None);
    let (action, keys) = (rect(SHORTCUT_ACTION), rect(SHORTCUT_KEYS));
    draw_text(
        hdc,
        strings.shortcut_action,
        action,
        ui.text_font,
        colors.text,
        ONE_LINE,
    );
    draw_text(
        hdc,
        strings.shortcut_keys,
        keys,
        ui.bold_font,
        colors.accent,
        ONE_LINE,
    );

    let hint = rect(HINT);
    draw_text(
        hdc,
        strings.background_hint,
        hint,
        ui.small_font,
        colors.muted,
        DT_WORDBREAK,
    );
}

/// Draws the startup check box as a card with a switch.
fn paint_startup(ui: &Ui, draw: &NMCUSTOMDRAW) {
    let colors = palette();
    let has = |state: NMCUSTOMDRAW_DRAW_STATE_FLAGS| draw.uItemState.contains(state);
    let checked = send(ui.startup, BM_GETCHECK, 0, 0) == 1;
    let px = |value| scale(value, ui.dpi);

    draw_buffered(draw.hdc, draw.rc, |hdc| {
        let card = draw.rc;
        fill(hdc, &card, colors.background);
        let color = if has(CDIS_HOT) {
            colors.card_hover
        } else {
            colors.card
        };
        round_rect(hdc, card, px(8), color, None);

        let text = RECT {
            left: card.left + px(16),
            right: card.right - px(68),
            ..card
        };
        let label = strings().start_with_windows;
        draw_text(hdc, label, text, ui.text_font, colors.text, ONE_LINE);

        let middle = (card.top + card.bottom) / 2;
        let switch = RECT {
            left: card.right - px(56),
            top: middle - px(10),
            right: card.right - px(16),
            bottom: middle + px(10),
        };
        let knob_color = if checked {
            round_rect(hdc, switch, px(10), colors.accent, None);
            colors.on_accent
        } else {
            round_rect(hdc, switch, px(10), colors.muted, Some(px(1)));
            colors.muted
        };
        let center = if checked {
            switch.right - px(10)
        } else {
            switch.left + px(10)
        };
        let knob = RECT {
            left: center - px(6),
            top: middle - px(6),
            right: center + px(6),
            bottom: middle + px(6),
        };
        round_rect(hdc, knob, px(6), knob_color, None);

        if has(CDIS_FOCUS) && has(CDIS_SHOWKEYBOARDCUES) {
            round_rect(hdc, card, px(8), colors.text, Some(px(2)));
        }
    });
}

/// Colors of the label and of the list.
fn control_colors(wparam: WPARAM) -> LRESULT {
    let colors = palette();
    let hdc = HDC(wparam.0 as _);
    unsafe {
        SetTextColor(hdc, colors.text);
        SetBkColor(hdc, colors.card);
        SetDCBrushColor(hdc, colors.card);
        LRESULT(GetStockObject(DC_BRUSH).0 as isize)
    }
}

unsafe extern "system" fn window_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    let default = || DefWindowProcW(hwnd, msg, wparam, lparam);
    let Some(ui) = UI.get() else { return default() };

    match msg {
        WM_PAINT => {
            let mut paint = PAINTSTRUCT::default();
            let hdc = BeginPaint(hwnd, &mut paint);
            let mut client = RECT::default();
            let _ = GetClientRect(hwnd, &mut client);
            draw_buffered(hdc, client, |hdc| paint_window(&ui, hdc, client));
            let _ = EndPaint(hwnd, &paint);
        }
        WM_ERASEBKGND => return LRESULT(1),
        WM_CTLCOLORSTATIC | WM_CTLCOLORLISTBOX => return control_colors(wparam),
        WM_NOTIFY => {
            let header = &*(lparam.0 as *const NMHDR);
            if header.hwndFrom != ui.startup || header.code != NM_CUSTOMDRAW {
                return default();
            }
            let draw = &*(lparam.0 as *const NMCUSTOMDRAW);
            // CDDS_PREERASE comes first, and must be left to the control.
            if draw.dwDrawStage != CDDS_PREPAINT {
                return LRESULT(CDRF_DODEFAULT as isize);
            }
            paint_startup(&ui, draw);
            return LRESULT(CDRF_SKIPDEFAULT as isize);
        }
        WM_COMMAND => {
            let (id, code) = (wparam.0 & 0xffff, (wparam.0 >> 16) as u32);
            match (id, code) {
                (ID_STARTUP, BN_CLICKED) => on_startup_clicked(&ui),
                // Once closed: the items cannot be replaced while it is open.
                (ID_LANGUAGE, CBN_SELENDOK) => {
                    let _ = PostMessageW(hwnd, WM_LANGUAGE_SELECTED, WPARAM(0), LPARAM(0));
                }
                // Escape
                (id, _) if id == IDCANCEL.0 as usize => {
                    let _ = DestroyWindow(hwnd);
                }
                _ => {}
            }
        }
        WM_LANGUAGE_SELECTED => on_language_selected(&ui),
        WM_ACTIVATE => {
            if wparam.0 & 0xffff != 0 {
                refresh_startup();
            }
            return default();
        }
        // Not WM_THEMECHANGED, which apply_theme itself triggers.
        WM_SETTINGCHANGE => apply_theme(),
        WM_DPICHANGED => {
            let rect = &*(lparam.0 as *const RECT);
            let (width, height) = (rect.right - rect.left, rect.bottom - rect.top);
            let flags = SWP_NOZORDER | SWP_NOACTIVATE;
            let _ = SetWindowPos(hwnd, None, rect.left, rect.top, width, height, flags);
            apply_dpi((wparam.0 & 0xffff) as i32);
            let _ = InvalidateRect(hwnd, None, true);
        }
        WM_DESTROY => {
            UI.set(None);
            delete_fonts(&ui);
            if crate::preview_theme().is_some() {
                PostQuitMessage(0);
            }
        }
        _ => return default(),
    }
    LRESULT(0)
}
