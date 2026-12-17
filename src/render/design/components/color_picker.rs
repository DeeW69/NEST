//! Colour picker: saturation/value square, hue bar, swatches and preset
//! palette. HSV conversions and hit-testing are pure and unit-tested.

use super::{focus_ring, Interaction};
use crate::container::style::Rgb;
use crate::render::color;
use crate::render::design::metrics::RectF;
use crate::render::design::painter::{rf, Painter};
use crate::render::design::tokens;
use crate::render::theme::Theme;

/// Hue 0..360, saturation and value 0..1.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Hsv {
    pub h: f32,
    pub s: f32,
    pub v: f32,
}

impl Hsv {
    pub fn from_rgb(c: Rgb) -> Self {
        let (r, g, b) = (
            f32::from(c.0) / 255.0,
            f32::from(c.1) / 255.0,
            f32::from(c.2) / 255.0,
        );
        let max = r.max(g).max(b);
        let min = r.min(g).min(b);
        let d = max - min;
        let h = if d <= f32::EPSILON {
            0.0
        } else if max == r {
            60.0 * (((g - b) / d).rem_euclid(6.0))
        } else if max == g {
            60.0 * ((b - r) / d + 2.0)
        } else {
            60.0 * ((r - g) / d + 4.0)
        };
        let s = if max <= f32::EPSILON { 0.0 } else { d / max };
        Self { h, s, v: max }
    }

    /// Like [`Hsv::from_rgb`], but keeps `previous_hue` when the colour has
    /// no hue (grey), so dragging toward grey does not reset the hue bar.
    pub fn from_rgb_keep_hue(c: Rgb, previous_hue: f32) -> Self {
        let mut hsv = Self::from_rgb(c);
        if hsv.s <= f32::EPSILON || hsv.v <= f32::EPSILON {
            hsv.h = previous_hue;
        }
        hsv
    }

    pub fn to_rgb(self) -> Rgb {
        let h = self.h.rem_euclid(360.0);
        let s = self.s.clamp(0.0, 1.0);
        let v = self.v.clamp(0.0, 1.0);
        let c = v * s;
        let x = c * (1.0 - ((h / 60.0).rem_euclid(2.0) - 1.0).abs());
        let m = v - c;
        let (r, g, b) = match (h / 60.0) as u32 {
            0 => (c, x, 0.0),
            1 => (x, c, 0.0),
            2 => (0.0, c, x),
            3 => (0.0, x, c),
            4 => (x, 0.0, c),
            _ => (c, 0.0, x),
        };
        let q = |f: f32| ((f + m) * 255.0).round().clamp(0.0, 255.0) as u8;
        Rgb(q(r), q(g), q(b))
    }
}

/// (saturation, value) under a point of the square (clamped).
pub fn sv_at(r: RectF, x: f32, y: f32) -> (f32, f32) {
    let s = ((x - r.left) / r.width().max(1.0)).clamp(0.0, 1.0);
    let v = 1.0 - ((y - r.top) / r.height().max(1.0)).clamp(0.0, 1.0);
    (s, v)
}

/// Hue under a point of the bar (clamped to 0..360).
pub fn hue_at(r: RectF, x: f32) -> f32 {
    ((x - r.left) / r.width().max(1.0)).clamp(0.0, 1.0) * 360.0
}

/// Preset colours with their names (tooltips, accessibility).
pub const PRESETS: [(Rgb, &str); 16] = [
    (Rgb(0x1E, 0x1F, 0x22), "Graphite"),
    (Rgb(0x29, 0x2D, 0x32), "Ardoise"),
    (Rgb(0x1B, 0x28, 0x38), "Nuit"),
    (Rgb(0x1F, 0x3A, 0x2E), "Forêt"),
    (Rgb(0x3B, 0x1F, 0x3A), "Aubergine"),
    (Rgb(0x4A, 0x1C, 0x24), "Bordeaux"),
    (Rgb(0xF4, 0xF5, 0xF7), "Blanc cassé"),
    (Rgb(0xA1, 0xA7, 0xB0), "Gris"),
    (Rgb(0x32, 0x87, 0xE8), "Bleu"),
    (Rgb(0x2B, 0xB3, 0xC0), "Turquoise"),
    (Rgb(0x4C, 0xC3, 0x8A), "Vert"),
    (Rgb(0xE8, 0xB5, 0x4A), "Ambre"),
    (Rgb(0xE8, 0x83, 0x3A), "Orange"),
    (Rgb(0xEF, 0x64, 0x64), "Rouge"),
    (Rgb(0x8E, 0x6C, 0xEF), "Violet"),
    (Rgb(0xE8, 0x6A, 0xA6), "Rose"),
];

/// Swatch rectangles of the preset palette: `columns` per row, from the
/// top-left of `r`.
pub fn preset_rects(r: RectF, columns: usize, scale: f32) -> Vec<RectF> {
    let size = tokens::SWATCH * scale;
    let gap = tokens::SWATCH_GAP * scale;
    (0..PRESETS.len())
        .map(|i| {
            let (c, row) = ((i % columns) as f32, (i / columns) as f32);
            RectF::xywh(
                r.left + c * (size + gap),
                r.top + row * (size + gap),
                size,
                size,
            )
        })
        .collect()
}

pub fn preset_at(r: RectF, columns: usize, scale: f32, x: f32, y: f32) -> Option<usize> {
    preset_rects(r, columns, scale)
        .iter()
        .position(|s| s.contains(x, y))
}

/// Total size of the preset palette.
pub fn presets_size(columns: usize, scale: f32) -> (f32, f32) {
    let size = tokens::SWATCH * scale;
    let gap = tokens::SWATCH_GAP * scale;
    let rows = PRESETS.len().div_ceil(columns);
    (
        columns as f32 * size + (columns as f32 - 1.0) * gap,
        rows as f32 * size + (rows as f32 - 1.0) * gap,
    )
}

/// Saturation/value square for `hsv.h`, with the handle at (s, v).
pub fn draw_sv(p: &Painter, t: &Theme, r: RectF, hsv: Hsv, st: Interaction) {
    let radius = tokens::RADIUS_CONTROL * p.scale;
    let hue = Hsv {
        h: hsv.h,
        s: 1.0,
        v: 1.0,
    }
    .to_rgb();
    p.fill_rounded(rf(r), radius, color(hue, 1.0));
    let white = Rgb(255, 255, 255);
    let black = Rgb(0, 0, 0);
    p.fill_gradient(
        rf(r),
        radius,
        true,
        &[(0.0, color(white, 1.0)), (1.0, color(white, 0.0))],
    );
    p.fill_gradient(
        rf(r),
        radius,
        false,
        &[(0.0, color(black, 0.0)), (1.0, color(black, 1.0))],
    );
    p.stroke_rounded(
        rf(r.inset(0.5)),
        radius,
        tokens::BORDER,
        color(t.palette.border, 1.0),
    );
    let x = r.left + hsv.s.clamp(0.0, 1.0) * r.width();
    let y = r.top + (1.0 - hsv.v.clamp(0.0, 1.0)) * r.height();
    let k = tokens::PICKER_HANDLE * p.scale;
    p.circle((x, y), k, 2.0 * p.scale, color(white, 1.0));
    p.circle((x, y), k + p.scale, p.scale, color(black, 0.6));
    if st.focused {
        focus_ring(p, t, r, radius);
    }
}

/// Hue bar with the handle at `hue`.
pub fn draw_hue(p: &Painter, t: &Theme, r: RectF, hue: f32, st: Interaction) {
    let radius = r.height() / 2.0;
    let stops: Vec<(
        f32,
        windows::Win32::Graphics::Direct2D::Common::D2D1_COLOR_F,
    )> = (0..=6)
        .map(|i| {
            let h = i as f32 * 60.0;
            let c = Hsv { h, s: 1.0, v: 1.0 }.to_rgb();
            (i as f32 / 6.0, color(c, 1.0))
        })
        .collect();
    p.fill_gradient(rf(r), radius, true, &stops);
    let x = r.left + (hue.clamp(0.0, 360.0) / 360.0) * r.width();
    let w = 6.0 * p.scale;
    let handle = RectF::new(
        x - w / 2.0,
        r.top - 2.0 * p.scale,
        x + w / 2.0,
        r.bottom + 2.0 * p.scale,
    );
    p.fill_rounded(rf(handle), w / 2.0, color(Rgb(255, 255, 255), 1.0));
    p.stroke_rounded(rf(handle), w / 2.0, p.scale, color(Rgb(0, 0, 0), 0.5));
    if st.focused {
        focus_ring(p, t, r, radius);
    }
}

/// One colour swatch; `selected` draws an accent ring.
pub fn draw_swatch(p: &Painter, t: &Theme, r: RectF, c: Rgb, st: Interaction) {
    let radius = tokens::RADIUS_SMALL * p.scale;
    p.fill_rounded(rf(r), radius, color(c, 1.0));
    p.stroke_rounded(
        rf(r.inset(0.5)),
        radius,
        tokens::BORDER,
        color(t.palette.border, 1.0),
    );
    if st.selected {
        let k = 2.0 * p.scale;
        p.stroke_rounded(rf(r.inset(-k)), radius + k, k, color(t.palette.accent, 1.0));
    } else if st.hover {
        let k = 1.5 * p.scale;
        p.stroke_rounded(
            rf(r.inset(-k)),
            radius + k,
            k,
            color(t.palette.text_secondary, 1.0),
        );
    }
    if st.focused {
        focus_ring(p, t, r.inset(-2.0 * p.scale), radius + 2.0 * p.scale);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rgb_hsv_roundtrip_is_exact() {
        for c in [
            Rgb(0, 0, 0),
            Rgb(255, 255, 255),
            Rgb(255, 0, 0),
            Rgb(0, 255, 0),
            Rgb(0, 0, 255),
            Rgb(0x32, 0x87, 0xE8),
            Rgb(0x1E, 0x1F, 0x22),
            Rgb(0x6A, 0x1B, 0x9A),
            Rgb(12, 200, 99),
        ] {
            assert_eq!(Hsv::from_rgb(c).to_rgb(), c, "{c}");
        }
        for (c, _) in PRESETS {
            assert_eq!(Hsv::from_rgb(c).to_rgb(), c);
        }
    }

    #[test]
    fn grey_keeps_previous_hue() {
        let hsv = Hsv::from_rgb_keep_hue(Rgb(128, 128, 128), 210.0);
        assert_eq!(hsv.h, 210.0);
        assert_eq!(hsv.s, 0.0);
        let hsv = Hsv::from_rgb_keep_hue(Rgb(255, 0, 0), 210.0);
        assert_eq!(hsv.h, 0.0);
    }

    #[test]
    fn square_and_bar_hit_testing() {
        let r = RectF::xywh(10.0, 10.0, 100.0, 50.0);
        assert_eq!(sv_at(r, 10.0, 10.0), (0.0, 1.0));
        assert_eq!(sv_at(r, 110.0, 60.0), (1.0, 0.0));
        assert_eq!(sv_at(r, -100.0, 500.0), (0.0, 0.0));
        assert_eq!(hue_at(r, 60.0), 180.0);
        assert_eq!(hue_at(r, 1000.0), 360.0);
    }

    #[test]
    fn preset_layout() {
        let r = RectF::xywh(0.0, 0.0, 400.0, 100.0);
        let rects = preset_rects(r, 8, 1.0);
        assert_eq!(rects.len(), 16);
        assert_eq!(
            presets_size(8, 1.0),
            (8.0 * 22.0 + 7.0 * 6.0, 2.0 * 22.0 + 6.0)
        );
        assert_eq!(preset_at(r, 8, 1.0, 1.0, 1.0), Some(0));
        assert_eq!(preset_at(r, 8, 1.0, 29.0, 29.0), Some(9));
        assert_eq!(preset_at(r, 8, 1.0, 23.0, 1.0), None); // gap
    }
}
