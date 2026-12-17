//! Read-only access to the Windows theme settings. NEST never writes the
//! registry nor changes the Windows theme.

use std::cell::Cell;

use windows::core::w;
use windows::Win32::Graphics::Gdi::{
    GetSysColor, COLOR_BTNFACE, COLOR_BTNTEXT, COLOR_HIGHLIGHT, COLOR_HIGHLIGHTTEXT, COLOR_WINDOW,
    COLOR_WINDOWTEXT, SYS_COLOR_INDEX,
};
use windows::Win32::System::Registry::{RegGetValueW, HKEY_CURRENT_USER, RRF_RT_REG_DWORD};
use windows::Win32::UI::Accessibility::{HCF_HIGHCONTRASTON, HIGHCONTRASTW};
use windows::Win32::UI::WindowsAndMessaging::{
    SystemParametersInfoW, SPI_GETHIGHCONTRAST, SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS,
};

use super::SystemTheme;
use crate::container::style::Rgb;
use crate::render::design::palette::Palette;

thread_local! {
    /// Automation tests only: replaces the registry value
    /// (`Some(None)` = value absent). Never set in normal use.
    static OVERRIDE: Cell<Option<Option<bool>>> = const { Cell::new(None) };
    static CONTRAST_OVERRIDE: Cell<bool> = const { Cell::new(false) };
}

/// Automation tests: simulate the `AppsUseLightTheme` value.
pub fn set_override(value: Option<Option<bool>>) {
    OVERRIDE.with(|o| o.set(value));
}

/// Automation tests: simulate the high contrast setting being on (the
/// palette is still read from the current system colours).
pub fn set_contrast_override(on: bool) {
    CONTRAST_OVERRIDE.with(|o| o.set(on));
}

fn personalize_dword(name: windows::core::PCWSTR) -> Option<u32> {
    let mut data = 0u32;
    let mut size = std::mem::size_of::<u32>() as u32;
    let status = unsafe {
        RegGetValueW(
            HKEY_CURRENT_USER,
            w!("Software\\Microsoft\\Windows\\CurrentVersion\\Themes\\Personalize"),
            name,
            RRF_RT_REG_DWORD,
            None,
            Some(&mut data as *mut u32 as *mut _),
            Some(&mut size),
        )
    };
    status.is_ok().then_some(data)
}

/// `AppsUseLightTheme`: 1 = light, 0 = dark; `None` if absent/unreadable.
pub fn apps_use_light_theme() -> Option<bool> {
    if let Some(v) = OVERRIDE.with(Cell::get) {
        return v;
    }
    personalize_dword(w!("AppsUseLightTheme")).map(|v| v != 0)
}

/// `SystemUsesLightTheme` (taskbar / Start), used as a fallback.
pub fn system_uses_light_theme() -> Option<bool> {
    if OVERRIDE.with(Cell::get).is_some() {
        return None;
    }
    personalize_dword(w!("SystemUsesLightTheme")).map(|v| v != 0)
}

pub fn high_contrast_on() -> bool {
    if CONTRAST_OVERRIDE.with(Cell::get) {
        return true;
    }
    let mut hc = HIGHCONTRASTW {
        cbSize: std::mem::size_of::<HIGHCONTRASTW>() as u32,
        ..Default::default()
    };
    unsafe {
        SystemParametersInfoW(
            SPI_GETHIGHCONTRAST,
            hc.cbSize,
            Some(&mut hc as *mut _ as *mut _),
            SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS(0),
        )
        .is_ok()
            && hc.dwFlags.contains(HCF_HIGHCONTRASTON)
    }
}

fn sys(index: SYS_COLOR_INDEX) -> Rgb {
    Rgb::from_colorref(unsafe { GetSysColor(index) })
}

/// Palette built from the active high-contrast colours.
pub fn high_contrast_palette() -> Palette {
    let window = sys(COLOR_WINDOW);
    let text = sys(COLOR_WINDOWTEXT);
    let highlight = sys(COLOR_HIGHLIGHT);
    let button = sys(COLOR_BTNFACE);
    Palette {
        background: window,
        surface: window,
        interactive: button,
        hover: button.mix(highlight, 0.35),
        border: text,
        text,
        text_secondary: sys(COLOR_BTNTEXT),
        accent: highlight,
        on_accent: sys(COLOR_HIGHLIGHTTEXT),
        danger: highlight,
        success: highlight,
    }
}

/// Everything the theme depends on, read now.
pub fn read() -> SystemTheme {
    SystemTheme {
        apps_light: apps_use_light_theme(),
        system_light: system_uses_light_theme(),
        high_contrast: high_contrast_on().then(high_contrast_palette),
    }
}
