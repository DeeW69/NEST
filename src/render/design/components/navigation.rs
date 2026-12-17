//! Side navigation item: glyph + label, accent indicator when selected.

use super::{focus_ring, Interaction};
use crate::render::color;
use crate::render::design::metrics::RectF;
use crate::render::design::painter::{rf, Align, Painter};
use crate::render::design::{tokens, typography};
use crate::render::theme::Theme;

pub fn draw_item(p: &Painter, t: &Theme, r: RectF, glyph: char, label: &str, st: Interaction) {
    let pal = &t.palette;
    let radius = tokens::RADIUS_CONTROL * p.scale;
    let fill = if st.pressed {
        Some(pal.pressed())
    } else if st.hover {
        Some(pal.hover)
    } else if st.selected {
        Some(pal.interactive)
    } else {
        None
    };
    if let Some(fill) = fill {
        p.fill_rounded(rf(r), radius, color(fill, 1.0));
    }
    if st.selected {
        let w = tokens::NAV_INDICATOR_W * p.scale;
        let h = tokens::NAV_INDICATOR_H * p.scale;
        let (_, cy) = r.center();
        let bar = RectF::new(r.left, cy - h / 2.0, r.left + w, cy + h / 2.0);
        p.fill_rounded(rf(bar), w / 2.0, color(pal.accent, 1.0));
    }
    let pad = tokens::SPACE_M * p.scale;
    let glyph_box = RectF::xywh(r.left + pad, r.top, typography::GLYPH * p.scale, r.height());
    p.glyph(
        glyph,
        typography::GLYPH,
        rf(glyph_box),
        color(pal.text, 1.0),
    );
    if let Some(fmt) = p.format(typography::BODY) {
        let text = r.with_left(glyph_box.right + pad).with_right(r.right - pad);
        p.text_aligned(
            label,
            &fmt,
            rf(text),
            color(pal.text, 1.0),
            Align::Leading,
            false,
        );
    }
    if st.focused {
        focus_ring(p, t, r, radius);
    }
}
