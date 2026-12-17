//! Tooltip bubble: measured text in a small surface with a border.

use crate::render::color;
use crate::render::design::metrics::RectF;
use crate::render::design::painter::{rf, Align, Painter};
use crate::render::design::{tokens, typography};
use crate::render::theme::Theme;

/// Bubble size (physical pixels) for `text`.
pub fn size(p: &Painter, text: &str) -> (f32, f32) {
    let Some(fmt) = p.format(typography::CAPTION) else {
        return (0.0, 0.0);
    };
    let (w, h) = p.measure(text, &fmt, tokens::TOOLTIP_MAX_W * p.scale);
    (
        (w + 2.0 * tokens::TOOLTIP_PAD_X * p.scale).ceil(),
        (h + 2.0 * tokens::TOOLTIP_PAD_Y * p.scale).ceil(),
    )
}

pub fn draw(p: &Painter, t: &Theme, r: RectF, text: &str) {
    let radius = tokens::RADIUS_CONTROL * p.scale;
    p.fill_rounded(rf(r), radius, color(t.palette.surface, 1.0));
    p.stroke_rounded(
        rf(r.inset(0.5)),
        radius,
        tokens::BORDER,
        color(t.palette.border, 1.0),
    );
    if let Some(fmt) = p.format(typography::CAPTION) {
        let inner = r.inset_xy(
            tokens::TOOLTIP_PAD_X * p.scale,
            tokens::TOOLTIP_PAD_Y * p.scale,
        );
        p.text_aligned(
            text,
            &fmt,
            rf(inner),
            color(t.palette.text, 1.0),
            Align::Leading,
            true,
        );
    }
}
