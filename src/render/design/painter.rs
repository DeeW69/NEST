//! Drawing primitives shared by every NEST surface (containers, GRID picker,
//! settings window, dialogs). Thin, stateless wrappers over Direct2D and
//! DirectWrite; brushes are created per call (software target: cheap).

use windows::Win32::Graphics::Direct2D::Common::{
    D2D1_COLOR_F, D2D1_GRADIENT_STOP, D2D_POINT_2F, D2D_RECT_F,
};
use windows::Win32::Graphics::Direct2D::{
    ID2D1Bitmap, ID2D1RenderTarget, D2D1_ANTIALIAS_MODE_PER_PRIMITIVE,
    D2D1_BITMAP_INTERPOLATION_MODE_LINEAR, D2D1_DRAW_TEXT_OPTIONS_CLIP,
    D2D1_DRAW_TEXT_OPTIONS_ENABLE_COLOR_FONT, D2D1_ELLIPSE, D2D1_EXTEND_MODE_CLAMP, D2D1_GAMMA_2_2,
    D2D1_LINEAR_GRADIENT_BRUSH_PROPERTIES, D2D1_ROUNDED_RECT,
};
use windows::Win32::Graphics::DirectWrite::{
    IDWriteTextFormat, DWRITE_PARAGRAPH_ALIGNMENT_CENTER, DWRITE_PARAGRAPH_ALIGNMENT_NEAR,
    DWRITE_TEXT_ALIGNMENT_CENTER, DWRITE_TEXT_ALIGNMENT_LEADING, DWRITE_TEXT_ALIGNMENT_TRAILING,
    DWRITE_TEXT_METRICS, DWRITE_TRIMMING, DWRITE_TRIMMING_GRANULARITY_CHARACTER,
    DWRITE_WORD_WRAPPING_NO_WRAP, DWRITE_WORD_WRAPPING_WRAP,
};

use super::metrics::RectF;
use super::typography::TextStyle;
use crate::render::{wide, Graphics};

/// Horizontal text alignment.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Align {
    Leading,
    Center,
    Trailing,
}

pub fn rf(r: RectF) -> D2D_RECT_F {
    D2D_RECT_F {
        left: r.left,
        top: r.top,
        right: r.right,
        bottom: r.bottom,
    }
}

fn rounded(r: D2D_RECT_F, radius: f32) -> D2D1_ROUNDED_RECT {
    D2D1_ROUNDED_RECT {
        rect: r,
        radiusX: radius,
        radiusY: radius,
    }
}

pub struct Painter<'a> {
    pub rt: &'a ID2D1RenderTarget,
    pub g: &'a Graphics,
    /// Physical pixels per logical pixel (dpi / 96).
    pub scale: f32,
}

impl Painter<'_> {
    pub fn fill_rounded(&self, r: D2D_RECT_F, radius: f32, c: D2D1_COLOR_F) {
        unsafe {
            if let Ok(brush) = self.rt.CreateSolidColorBrush(&c, None) {
                if radius > 0.0 {
                    self.rt.FillRoundedRectangle(&rounded(r, radius), &brush);
                } else {
                    self.rt.FillRectangle(&r, &brush);
                }
            }
        }
    }

    pub fn stroke_rounded(&self, r: D2D_RECT_F, radius: f32, width: f32, c: D2D1_COLOR_F) {
        unsafe {
            if let Ok(brush) = self.rt.CreateSolidColorBrush(&c, None) {
                self.rt
                    .DrawRoundedRectangle(&rounded(r, radius), &brush, width, None);
            }
        }
    }

    pub fn line(&self, a: (f32, f32), b: (f32, f32), width: f32, c: D2D1_COLOR_F) {
        unsafe {
            if let Ok(brush) = self.rt.CreateSolidColorBrush(&c, None) {
                self.rt.DrawLine(
                    D2D_POINT_2F { x: a.0, y: a.1 },
                    D2D_POINT_2F { x: b.0, y: b.1 },
                    &brush,
                    width,
                    None,
                );
            }
        }
    }

    fn ellipse(center: (f32, f32), radius: f32) -> D2D1_ELLIPSE {
        D2D1_ELLIPSE {
            point: D2D_POINT_2F {
                x: center.0,
                y: center.1,
            },
            radiusX: radius,
            radiusY: radius,
        }
    }

    pub fn circle(&self, center: (f32, f32), radius: f32, width: f32, c: D2D1_COLOR_F) {
        unsafe {
            if let Ok(brush) = self.rt.CreateSolidColorBrush(&c, None) {
                self.rt
                    .DrawEllipse(&Self::ellipse(center, radius), &brush, width, None);
            }
        }
    }

    pub fn fill_circle(&self, center: (f32, f32), radius: f32, c: D2D1_COLOR_F) {
        unsafe {
            if let Ok(brush) = self.rt.CreateSolidColorBrush(&c, None) {
                self.rt.FillEllipse(&Self::ellipse(center, radius), &brush);
            }
        }
    }

    /// Fill `r` with a linear gradient. `horizontal`: left → right, else
    /// top → bottom. Stops are (offset 0..1, colour).
    pub fn fill_gradient(
        &self,
        r: D2D_RECT_F,
        radius: f32,
        horizontal: bool,
        stops: &[(f32, D2D1_COLOR_F)],
    ) {
        let stops: Vec<D2D1_GRADIENT_STOP> = stops
            .iter()
            .map(|(position, color)| D2D1_GRADIENT_STOP {
                position: *position,
                color: *color,
            })
            .collect();
        unsafe {
            let Ok(collection) = self.rt.CreateGradientStopCollection(
                &stops,
                D2D1_GAMMA_2_2,
                D2D1_EXTEND_MODE_CLAMP,
            ) else {
                return;
            };
            let props = D2D1_LINEAR_GRADIENT_BRUSH_PROPERTIES {
                startPoint: D2D_POINT_2F {
                    x: r.left,
                    y: r.top,
                },
                endPoint: if horizontal {
                    D2D_POINT_2F {
                        x: r.right,
                        y: r.top,
                    }
                } else {
                    D2D_POINT_2F {
                        x: r.left,
                        y: r.bottom,
                    }
                },
            };
            if let Ok(brush) = self.rt.CreateLinearGradientBrush(&props, None, &collection) {
                if radius > 0.0 {
                    self.rt.FillRoundedRectangle(&rounded(r, radius), &brush);
                } else {
                    self.rt.FillRectangle(&r, &brush);
                }
            }
        }
    }

    pub fn format(&self, style: TextStyle) -> Option<IDWriteTextFormat> {
        let family = style.family(self.g);
        self.g
            .text_format(family, style.size * self.scale, style.weight)
            .ok()
    }

    /// Draw text in a box. `wrap`: up to the box height, else single line,
    /// vertically centred. Always trimmed with an ellipsis; colour fonts
    /// (emoji) enabled.
    #[allow(clippy::too_many_arguments)]
    pub fn text_aligned(
        &self,
        s: &str,
        format: &IDWriteTextFormat,
        b: D2D_RECT_F,
        c: D2D1_COLOR_F,
        align: Align,
        wrap: bool,
    ) {
        if s.is_empty() || b.right <= b.left || b.bottom <= b.top {
            return;
        }
        unsafe {
            let _ = format.SetTextAlignment(match align {
                Align::Leading => DWRITE_TEXT_ALIGNMENT_LEADING,
                Align::Center => DWRITE_TEXT_ALIGNMENT_CENTER,
                Align::Trailing => DWRITE_TEXT_ALIGNMENT_TRAILING,
            });
            let _ = format.SetParagraphAlignment(if wrap {
                DWRITE_PARAGRAPH_ALIGNMENT_NEAR
            } else {
                DWRITE_PARAGRAPH_ALIGNMENT_CENTER
            });
            let _ = format.SetWordWrapping(if wrap {
                DWRITE_WORD_WRAPPING_WRAP
            } else {
                DWRITE_WORD_WRAPPING_NO_WRAP
            });
            if let Ok(sign) = self.g.dwrite.CreateEllipsisTrimmingSign(format) {
                let trimming = DWRITE_TRIMMING {
                    granularity: DWRITE_TRIMMING_GRANULARITY_CHARACTER,
                    delimiter: 0,
                    delimiterCount: 0,
                };
                let _ = format.SetTrimming(&trimming, &sign);
            }
            let text = wide(s);
            let Ok(layout) =
                self.g
                    .dwrite
                    .CreateTextLayout(&text, format, b.right - b.left, b.bottom - b.top)
            else {
                return;
            };
            if let Ok(brush) = self.rt.CreateSolidColorBrush(&c, None) {
                self.rt.DrawTextLayout(
                    D2D_POINT_2F {
                        x: b.left,
                        y: b.top,
                    },
                    &layout,
                    &brush,
                    D2D1_DRAW_TEXT_OPTIONS_ENABLE_COLOR_FONT | D2D1_DRAW_TEXT_OPTIONS_CLIP,
                );
            }
        }
    }

    /// Compatibility form used by the container renderer.
    pub fn text(
        &self,
        s: &str,
        format: &IDWriteTextFormat,
        b: D2D_RECT_F,
        c: D2D1_COLOR_F,
        centered: bool,
        wrap: bool,
    ) {
        let align = if centered {
            Align::Center
        } else {
            Align::Leading
        };
        self.text_aligned(s, format, b, c, align, wrap);
    }

    /// Size of `s` laid out on one line (or wrapped at `max_w`).
    pub fn measure(&self, s: &str, format: &IDWriteTextFormat, max_w: f32) -> (f32, f32) {
        unsafe {
            let _ = format.SetWordWrapping(DWRITE_WORD_WRAPPING_WRAP);
            let text = wide(s);
            let Ok(layout) =
                self.g
                    .dwrite
                    .CreateTextLayout(&text, format, max_w.max(1.0), 10_000.0)
            else {
                return (0.0, 0.0);
            };
            let mut m = DWRITE_TEXT_METRICS::default();
            if layout.GetMetrics(&mut m).is_err() {
                return (0.0, 0.0);
            }
            (m.widthIncludingTrailingWhitespace, m.height)
        }
    }

    pub fn bitmap(&self, bmp: &ID2D1Bitmap, r: D2D_RECT_F, opacity: f32) {
        unsafe {
            self.rt.DrawBitmap(
                bmp,
                Some(&r),
                opacity,
                D2D1_BITMAP_INTERPOLATION_MODE_LINEAR,
                None,
            );
        }
    }

    pub fn clip<R>(&self, r: D2D_RECT_F, f: impl FnOnce() -> R) -> R {
        unsafe {
            self.rt
                .PushAxisAlignedClip(&r, D2D1_ANTIALIAS_MODE_PER_PRIMITIVE)
        };
        let out = f();
        unsafe { self.rt.PopAxisAlignedClip() };
        out
    }

    /// Icon-font glyph centred in `b` (`None` when no icon font exists).
    pub fn glyph(&self, glyph: char, size: f32, b: D2D_RECT_F, c: D2D1_COLOR_F) -> bool {
        let Some(family) = self.g.icon_font else {
            return false;
        };
        let Ok(fmt) = self.g.text_format(
            family,
            size * self.scale,
            windows::Win32::Graphics::DirectWrite::DWRITE_FONT_WEIGHT_NORMAL,
        ) else {
            return false;
        };
        self.text_aligned(&glyph.to_string(), &fmt, b, c, Align::Center, false);
        true
    }
}
