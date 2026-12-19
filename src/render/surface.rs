//! Per-window layered surface: 32-bit premultiplied top-down DIB section,
//! Direct2D DC render target bound to it, `UpdateLayeredWindow` to present.

use std::collections::HashMap;

use windows::core::Result;
use windows::Win32::Foundation::{HWND, POINT, RECT, SIZE};
use windows::Win32::Graphics::Direct2D::Common::{
    D2D1_ALPHA_MODE_PREMULTIPLIED, D2D1_PIXEL_FORMAT, D2D_SIZE_U,
};
use windows::Win32::Graphics::Direct2D::{
    ID2D1Bitmap, ID2D1DCRenderTarget, ID2D1RenderTarget, D2D1_BITMAP_PROPERTIES,
    D2D1_FEATURE_LEVEL_DEFAULT, D2D1_RENDER_TARGET_PROPERTIES, D2D1_RENDER_TARGET_TYPE_SOFTWARE,
    D2D1_RENDER_TARGET_USAGE_GDI_COMPATIBLE, D2D1_TEXT_ANTIALIAS_MODE_GRAYSCALE,
};
use windows::Win32::Graphics::Dxgi::Common::DXGI_FORMAT_B8G8R8A8_UNORM;
use windows::Win32::Graphics::Gdi::{
    BitBlt, CreateCompatibleDC, CreateDIBSection, DeleteDC, DeleteObject, SelectObject,
    AC_SRC_ALPHA, AC_SRC_OVER, BITMAPINFO, BITMAPINFOHEADER, BI_RGB, BLENDFUNCTION, DIB_RGB_COLORS,
    HBITMAP, HDC, HGDIOBJ, SRCCOPY,
};
use windows::Win32::UI::WindowsAndMessaging::{UpdateLayeredWindow, ULW_ALPHA};

use super::with_graphics;

/// Decoded icon: premultiplied BGRA, top-down.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct IconImage {
    pub width: u32,
    pub height: u32,
    pub bgra: Vec<u8>,
}

pub struct Surface {
    dc: HDC,
    dib: HBITMAP,
    old: HGDIOBJ,
    bits: *mut u8,
    size: (i32, i32),
    rt: Option<ID2D1DCRenderTarget>,
    /// Icon bitmaps bound to `rt`, keyed by (path, pixel size).
    bitmaps: HashMap<(String, u32), ID2D1Bitmap>,
}

impl Surface {
    pub fn new() -> Self {
        let dc = unsafe { CreateCompatibleDC(None) };
        Self {
            dc,
            dib: HBITMAP::default(),
            old: HGDIOBJ::default(),
            bits: std::ptr::null_mut(),
            size: (0, 0),
            rt: None,
            bitmaps: HashMap::new(),
        }
    }

    pub fn size(&self) -> (i32, i32) {
        self.size
    }

    fn ensure_dib(&mut self, w: i32, h: i32) -> Result<()> {
        if self.size == (w, h) && !self.dib.is_invalid() {
            return Ok(());
        }
        self.release_dib();
        let info = BITMAPINFO {
            bmiHeader: BITMAPINFOHEADER {
                biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
                biWidth: w,
                biHeight: -h, // top-down
                biPlanes: 1,
                biBitCount: 32,
                biCompression: BI_RGB.0,
                ..Default::default()
            },
            ..Default::default()
        };
        let mut bits = std::ptr::null_mut();
        unsafe {
            let dib = CreateDIBSection(self.dc, &info, DIB_RGB_COLORS, &mut bits, None, 0)?;
            self.old = SelectObject(self.dc, dib);
            self.dib = dib;
        }
        self.bits = bits.cast();
        self.size = (w, h);
        Ok(())
    }

    fn release_dib(&mut self) {
        if !self.dib.is_invalid() {
            unsafe {
                SelectObject(self.dc, self.old);
                let _ = DeleteObject(self.dib);
            }
            self.dib = HBITMAP::default();
            self.bits = std::ptr::null_mut();
        }
    }

    fn render_target(&mut self) -> Result<ID2D1DCRenderTarget> {
        if let Some(rt) = &self.rt {
            return Ok(rt.clone());
        }
        let props = D2D1_RENDER_TARGET_PROPERTIES {
            r#type: D2D1_RENDER_TARGET_TYPE_SOFTWARE,
            pixelFormat: D2D1_PIXEL_FORMAT {
                format: DXGI_FORMAT_B8G8R8A8_UNORM,
                alphaMode: D2D1_ALPHA_MODE_PREMULTIPLIED,
            },
            // 96 DPI: one DIP is one physical pixel; we scale ourselves.
            dpiX: 96.0,
            dpiY: 96.0,
            usage: D2D1_RENDER_TARGET_USAGE_GDI_COMPATIBLE,
            minLevel: D2D1_FEATURE_LEVEL_DEFAULT,
        };
        let rt = with_graphics(|g| unsafe { g.d2d.CreateDCRenderTarget(&props) })
            .unwrap_or_else(|| Err(windows::core::Error::from_win32()))?;
        unsafe { rt.SetTextAntialiasMode(D2D1_TEXT_ANTIALIAS_MODE_GRAYSCALE) };
        self.bitmaps.clear();
        self.rt = Some(rt.clone());
        Ok(rt)
    }

    /// Draw a `w`×`h` frame with `f`, starting from full transparency.
    pub fn draw(
        &mut self,
        w: i32,
        h: i32,
        f: impl FnOnce(&ID2D1RenderTarget, &mut BitmapCache),
    ) -> Result<()> {
        let (w, h) = (w.max(1), h.max(1));
        self.ensure_dib(w, h)?;
        let rt = self.render_target()?;
        let rect = RECT {
            left: 0,
            top: 0,
            right: w,
            bottom: h,
        };
        unsafe {
            rt.BindDC(self.dc, &rect)?;
            rt.BeginDraw();
            rt.Clear(None);
            let base: ID2D1RenderTarget = windows::core::Interface::cast(&rt)?;
            let mut cache = BitmapCache {
                rt: &base,
                map: &mut self.bitmaps,
            };
            f(&base, &mut cache);
            if let Err(e) = rt.EndDraw(None, None) {
                // D2DERR_RECREATE_TARGET and friends: rebuild next time.
                tracing::warn!("EndDraw failed ({e}); render target recreated");
                self.rt = None;
                self.bitmaps.clear();
                return Err(e);
            }
        }
        Ok(())
    }

    /// Draw a `w`×`h` frame with `f` over `base` (opaque premultiplied BGRA
    /// of the same size, e.g. a wallpaper) instead of transparency.
    pub fn draw_over(
        &mut self,
        w: i32,
        h: i32,
        base: &[u8],
        f: impl FnOnce(&ID2D1RenderTarget, &mut BitmapCache),
    ) -> Result<()> {
        let (w, h) = (w.max(1), h.max(1));
        self.ensure_dib(w, h)?;
        let len = (w * h * 4) as usize;
        if base.len() == len && !self.bits.is_null() {
            unsafe { std::ptr::copy_nonoverlapping(base.as_ptr(), self.bits, len) };
        }
        let rt = self.render_target()?;
        let rect = RECT {
            left: 0,
            top: 0,
            right: w,
            bottom: h,
        };
        unsafe {
            rt.BindDC(self.dc, &rect)?;
            rt.BeginDraw();
            let base_rt: ID2D1RenderTarget = windows::core::Interface::cast(&rt)?;
            let mut cache = BitmapCache {
                rt: &base_rt,
                map: &mut self.bitmaps,
            };
            f(&base_rt, &mut cache);
            if let Err(e) = rt.EndDraw(None, None) {
                tracing::warn!("EndDraw failed ({e}); render target recreated");
                self.rt = None;
                self.bitmaps.clear();
                return Err(e);
            }
        }
        Ok(())
    }

    /// Present the last frame on a layered window (size must match the window).
    pub fn present(&self, hwnd: HWND) -> Result<()> {
        let size = SIZE {
            cx: self.size.0,
            cy: self.size.1,
        };
        let src = POINT { x: 0, y: 0 };
        let blend = BLENDFUNCTION {
            BlendOp: AC_SRC_OVER as u8,
            BlendFlags: 0,
            SourceConstantAlpha: 255,
            AlphaFormat: AC_SRC_ALPHA as u8,
        };
        unsafe {
            UpdateLayeredWindow(
                hwnd,
                None,
                None,
                Some(&size),
                self.dc,
                Some(&src),
                windows::Win32::Foundation::COLORREF(0),
                Some(&blend),
                ULW_ALPHA,
            )
        }
    }

    /// Copy the last frame onto an ordinary (non-layered) window DC.
    /// The frame must be fully opaque: BitBlt ignores alpha.
    pub fn blit(&self, hdc: HDC, w: i32, h: i32) {
        unsafe {
            let _ = BitBlt(
                hdc,
                0,
                0,
                w.min(self.size.0),
                h.min(self.size.1),
                self.dc,
                0,
                0,
                SRCCOPY,
            );
        }
    }

    /// Premultiplied BGRA pixels of the last frame (for snapshots/tests).
    pub fn pixels(&self) -> &[u8] {
        if self.bits.is_null() {
            return &[];
        }
        let len = self.size.0 as usize * self.size.1 as usize * 4;
        unsafe { std::slice::from_raw_parts(self.bits, len) }
    }

    /// Forget cached bitmaps (e.g. after icons were refreshed).
    pub fn clear_bitmaps(&mut self) {
        self.bitmaps.clear();
    }
}

impl Drop for Surface {
    fn drop(&mut self) {
        self.release_dib();
        unsafe {
            let _ = DeleteDC(self.dc);
        }
    }
}

/// Lazily converts [`IconImage`]s into Direct2D bitmaps bound to the target.
pub struct BitmapCache<'a> {
    rt: &'a ID2D1RenderTarget,
    map: &'a mut HashMap<(String, u32), ID2D1Bitmap>,
}

impl BitmapCache<'_> {
    pub fn get(
        &mut self,
        key: &str,
        size: u32,
        image: impl FnOnce() -> Option<IconImage>,
    ) -> Option<ID2D1Bitmap> {
        let k = (key.to_string(), size);
        if let Some(b) = self.map.get(&k) {
            return Some(b.clone());
        }
        let img = image()?;
        let props = D2D1_BITMAP_PROPERTIES {
            pixelFormat: D2D1_PIXEL_FORMAT {
                format: DXGI_FORMAT_B8G8R8A8_UNORM,
                alphaMode: D2D1_ALPHA_MODE_PREMULTIPLIED,
            },
            dpiX: 96.0,
            dpiY: 96.0,
        };
        let bmp = unsafe {
            self.rt.CreateBitmap(
                D2D_SIZE_U {
                    width: img.width,
                    height: img.height,
                },
                Some(img.bgra.as_ptr().cast()),
                img.width * 4,
                &props,
            )
        }
        .ok()?;
        self.map.insert(k, bmp.clone());
        Some(bmp)
    }
}
