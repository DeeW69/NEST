//! Text styles of the NEST interface (Segoe UI family, sizes in logical
//! pixels). "Segoe UI Variable" is used on Windows 11 when installed,
//! "Segoe UI" otherwise.

use windows::Win32::Graphics::DirectWrite::{
    DWRITE_FONT_WEIGHT, DWRITE_FONT_WEIGHT_NORMAL, DWRITE_FONT_WEIGHT_SEMI_BOLD,
};

use crate::render::Graphics;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TextStyle {
    pub size: f32,
    pub weight: DWRITE_FONT_WEIGHT,
    /// Display face (titles) rather than text face.
    pub display: bool,
}

impl TextStyle {
    pub fn family(&self, g: &Graphics) -> &'static str {
        match (g.variable_font, self.display) {
            (true, true) => "Segoe UI Variable Display",
            (true, false) => "Segoe UI Variable Text",
            (false, _) => "Segoe UI",
        }
    }
}

const fn style(size: f32, semibold: bool, display: bool) -> TextStyle {
    TextStyle {
        size,
        weight: if semibold {
            DWRITE_FONT_WEIGHT_SEMI_BOLD
        } else {
            DWRITE_FONT_WEIGHT_NORMAL
        },
        display,
    }
}

/// Small hints, values, footers.
pub const CAPTION: TextStyle = style(12.0, false, false);
/// Default control and label text.
pub const BODY: TextStyle = style(14.0, false, false);
pub const BODY_STRONG: TextStyle = style(14.0, true, false);
/// Window caption in the custom title bar.
pub const WINDOW_TITLE: TextStyle = style(12.0, false, false);
/// Card headers.
pub const SUBTITLE: TextStyle = style(14.0, true, false);
/// Section header of the settings window.
pub const SECTION: TextStyle = style(24.0, true, true);
/// Icon-font glyph size in buttons and navigation.
pub const GLYPH: f32 = 16.0;
pub const GLYPH_SMALL: f32 = 10.0;

/// Point size of the native edit controls (matches [`BODY`] at 96 DPI).
pub const EDIT_PT: i32 = 10;
