//! Focusable windows of NEST: settings panel and GRID picker.
//!
//! Unlike containers, these windows take the keyboard focus while they are
//! open (text input, Win + . emoji panel, shortcuts), then give it back.

pub mod dialog;
pub mod picker;
pub mod prompt;
pub mod settings;
pub mod uia;

use windows::core::{Result, HSTRING, PCWSTR};
use windows::Win32::Foundation::{HINSTANCE, HWND, LPARAM, WPARAM};
use windows::Win32::Graphics::Gdi::{
    CreateFontW, DeleteObject, CLEARTYPE_QUALITY, CLIP_DEFAULT_PRECIS, DEFAULT_CHARSET,
    DEFAULT_PITCH, FF_DONTCARE, FW_NORMAL, HFONT, OUT_DEFAULT_PRECIS,
};
use windows::Win32::UI::Controls::{
    InitCommonControlsEx, ICC_BAR_CLASSES, ICC_STANDARD_CLASSES, ICC_TAB_CLASSES,
    INITCOMMONCONTROLSEX,
};
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, GetWindowTextLengthW, GetWindowTextW, SendMessageW, SetWindowTextW, HICON,
    HMENU, MSG, WINDOW_EX_STYLE, WINDOW_STYLE, WM_SETFONT, WS_CHILD, WS_TABSTOP, WS_VISIBLE,
};

pub fn register_classes(instance: HINSTANCE, big: HICON, small: HICON) -> Result<()> {
    unsafe {
        let icc = INITCOMMONCONTROLSEX {
            dwSize: std::mem::size_of::<INITCOMMONCONTROLSEX>() as u32,
            dwICC: ICC_STANDARD_CLASSES | ICC_BAR_CLASSES | ICC_TAB_CLASSES,
        };
        let _ = InitCommonControlsEx(&icc);
    }
    settings::register_class(instance, big, small)?;
    picker::register_class(instance, small)?;
    prompt::register_class(instance, small)?;
    Ok(())
}

/// The interface theme changed (Windows setting or user preference):
/// redraw every open NEST window in place, without recreating it.
pub fn on_theme_changed() {
    let theme = crate::render::theme::current();
    let redrawn = picker::on_theme_changed() + settings::on_theme_changed();
    tracing::info!(
        "theme applied: {:?} ({redrawn} window(s) redrawn)",
        theme.kind
    );
}

/// Keyboard navigation (Tab, Enter, Esc) for the settings panels.
pub fn translate_dialog_message(msg: &MSG) -> bool {
    settings::translate(msg)
}

/// "Segoe UI" 9 pt at the given DPI. Caller deletes it.
pub fn ui_font(dpi: u32) -> HFONT {
    ui_font_pt(dpi, 9)
}

/// "Segoe UI" at pt points for the given DPI. Caller deletes it.
pub fn ui_font_pt(dpi: u32, pt: i32) -> HFONT {
    let height = -((pt * dpi as i32 + 36) / 72);
    unsafe {
        CreateFontW(
            height,
            0,
            0,
            0,
            FW_NORMAL.0 as i32,
            0,
            0,
            0,
            DEFAULT_CHARSET.0 as u32,
            OUT_DEFAULT_PRECIS.0 as u32,
            CLIP_DEFAULT_PRECIS.0 as u32,
            CLEARTYPE_QUALITY.0 as u32,
            (DEFAULT_PITCH.0 | FF_DONTCARE.0) as u32,
            &HSTRING::from("Segoe UI"),
        )
    }
}

pub fn delete_font(font: HFONT) {
    if !font.is_invalid() {
        unsafe {
            let _ = DeleteObject(font);
        }
    }
}

/// Create a child control. `style` is OR-ed with WS_CHILD | WS_VISIBLE.
pub fn control(
    parent: HWND,
    class: PCWSTR,
    text: &str,
    style: u32,
    id: u16,
    tabstop: bool,
) -> HWND {
    let mut s = WS_CHILD | WS_VISIBLE | WINDOW_STYLE(style);
    if tabstop {
        s |= WS_TABSTOP;
    }
    unsafe {
        CreateWindowExW(
            WINDOW_EX_STYLE(0),
            class,
            &HSTRING::from(text),
            s,
            0,
            0,
            10,
            10,
            parent,
            HMENU(id as isize as *mut _),
            crate::app::instance(),
            None,
        )
        .unwrap_or_default()
    }
}

pub fn set_font(hwnd: HWND, font: HFONT) {
    unsafe {
        SendMessageW(hwnd, WM_SETFONT, WPARAM(font.0 as usize), LPARAM(1));
    }
}

pub fn get_text(hwnd: HWND) -> String {
    unsafe {
        let len = GetWindowTextLengthW(hwnd).max(0) as usize;
        let mut buf = vec![0u16; len + 1];
        let n = GetWindowTextW(hwnd, &mut buf).max(0) as usize;
        String::from_utf16_lossy(&buf[..n])
    }
}

pub fn set_text(hwnd: HWND, text: &str) {
    unsafe {
        let _ = SetWindowTextW(hwnd, &HSTRING::from(text));
    }
}
