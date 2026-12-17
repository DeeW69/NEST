//! Native rendering: Direct2D (software render target) + DirectWrite.
//!
//! Containers are layered windows: each one owns a [`surface::Surface`]
//! (32-bit premultiplied DIB + Direct2D DC render target) presented with
//! `UpdateLayeredWindow`. That gives per-pixel alpha, so the background
//! opacity never affects text, buttons or icons. Rendering only happens when
//! something changed (no render loop).
//!
//! Software rendering is deliberate: the result must be read back into a DIB
//! anyway, and it avoids loading GPU drivers into the process (memory).

pub mod design;
pub mod draw;
pub mod surface;
pub mod theme;

use std::cell::OnceCell;

use windows::core::{Result, HSTRING};
use windows::Win32::Foundation::BOOL;
use windows::Win32::Graphics::Direct2D::Common::D2D1_COLOR_F;
use windows::Win32::Graphics::Direct2D::{
    D2D1CreateFactory, ID2D1Factory, D2D1_FACTORY_OPTIONS, D2D1_FACTORY_TYPE_SINGLE_THREADED,
};
use windows::Win32::Graphics::DirectWrite::{
    DWriteCreateFactory, IDWriteFactory, IDWriteTextFormat, DWRITE_FACTORY_TYPE_SHARED,
    DWRITE_FONT_STRETCH_NORMAL, DWRITE_FONT_STYLE_NORMAL, DWRITE_FONT_WEIGHT,
};

use crate::container::style::Rgb;

/// Shared Direct2D / DirectWrite factories (UI thread only).
pub struct Graphics {
    pub d2d: ID2D1Factory,
    pub dwrite: IDWriteFactory,
    /// "Segoe Fluent Icons" (Windows 11) or "Segoe MDL2 Assets" (Windows 10).
    pub icon_font: Option<&'static str>,
    /// "Segoe UI Variable" is installed (Windows 11).
    pub variable_font: bool,
}

thread_local! {
    static GRAPHICS: OnceCell<Option<Graphics>> = const { OnceCell::new() };
}

/// Run `f` with the shared factories (created on first use).
pub fn with_graphics<R>(f: impl FnOnce(&Graphics) -> R) -> Option<R> {
    GRAPHICS.with(|cell| {
        cell.get_or_init(|| match Graphics::new() {
            Ok(g) => Some(g),
            Err(e) => {
                tracing::error!("Direct2D/DirectWrite unavailable: {e}");
                None
            }
        })
        .as_ref()
        .map(f)
    })
}

impl Graphics {
    fn new() -> Result<Self> {
        unsafe {
            let d2d: ID2D1Factory = D2D1CreateFactory(
                D2D1_FACTORY_TYPE_SINGLE_THREADED,
                Some(&D2D1_FACTORY_OPTIONS::default()),
            )?;
            let dwrite: IDWriteFactory = DWriteCreateFactory(DWRITE_FACTORY_TYPE_SHARED)?;
            let icon_font = ["Segoe Fluent Icons", "Segoe MDL2 Assets"]
                .into_iter()
                .find(|name| font_exists(&dwrite, name));
            let variable_font = font_exists(&dwrite, "Segoe UI Variable Text");
            tracing::info!(
                "graphics ready, icon font: {icon_font:?}, variable font: {variable_font}"
            );
            Ok(Self {
                d2d,
                dwrite,
                icon_font,
                variable_font,
            })
        }
    }

    pub fn text_format(
        &self,
        family: &str,
        size: f32,
        weight: DWRITE_FONT_WEIGHT,
    ) -> Result<IDWriteTextFormat> {
        unsafe {
            self.dwrite.CreateTextFormat(
                &HSTRING::from(family),
                None,
                weight,
                DWRITE_FONT_STYLE_NORMAL,
                DWRITE_FONT_STRETCH_NORMAL,
                size.max(1.0),
                &HSTRING::from("fr-fr"),
            )
        }
    }
}

fn font_exists(dwrite: &IDWriteFactory, family: &str) -> bool {
    unsafe {
        let mut collection = None;
        if dwrite
            .GetSystemFontCollection(&mut collection, false)
            .is_err()
        {
            return false;
        }
        let Some(collection) = collection else {
            return false;
        };
        let mut index = 0u32;
        let mut exists = BOOL(0);
        collection
            .FindFamilyName(&HSTRING::from(family), &mut index, &mut exists)
            .is_ok()
            && exists.as_bool()
    }
}

/// Straight (non-premultiplied) colour for Direct2D brushes.
pub fn color(c: Rgb, alpha: f32) -> D2D1_COLOR_F {
    D2D1_COLOR_F {
        r: f32::from(c.0) / 255.0,
        g: f32::from(c.1) / 255.0,
        b: f32::from(c.2) / 255.0,
        a: alpha.clamp(0.0, 1.0),
    }
}

/// UTF-16 without terminator, for DirectWrite.
pub fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().collect()
}
