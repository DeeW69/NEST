//! Themes of the NEST interface (settings, GRID picker, dialogs).
//! Container colours never come from here: each container keeps its own.

// TODO(lot 2): removed once the theme engine uses it.
#![allow(dead_code)]

pub mod dark;
pub mod light;

pub use dark::DARK;
pub use light::LIGHT;

use super::design::palette::Palette;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ThemeKind {
    Light,
    Dark,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Theme {
    pub kind: ThemeKind,
    pub palette: Palette,
}

impl Theme {
    pub const fn dark() -> Self {
        Self {
            kind: ThemeKind::Dark,
            palette: DARK,
        }
    }

    pub const fn light() -> Self {
        Self {
            kind: ThemeKind::Light,
            palette: LIGHT,
        }
    }
}
