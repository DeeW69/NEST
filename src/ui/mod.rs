//! Focusable windows of NEST: settings panel and GRID picker.

pub mod picker;
pub mod settings;

use windows::core::Result;
use windows::Win32::Foundation::HINSTANCE;
use windows::Win32::UI::WindowsAndMessaging::{HICON, MSG};

pub fn register_classes(_instance: HINSTANCE, _big: HICON, _small: HICON) -> Result<()> {
    Ok(())
}

/// Keyboard navigation of the settings panel (Tab, Enter, Esc).
pub fn translate_dialog_message(_msg: &MSG) -> bool {
    false
}
