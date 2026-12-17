//! Toggle switch (replaces classic check boxes).

use super::{focus_ring, Interaction};
use crate::render::color;
use crate::render::design::metrics::RectF;
use crate::render::design::painter::{rf, Painter};
use crate::render::design::tokens;
use crate::render::theme::Theme;

/// Track rectangle of a toggle placed at the right of `row`.
pub fn track(row: RectF, scale: f32) -> RectF {
    row.right_box(tokens::TOGGLE_W * scale, tokens::TOGGLE_H * scale)
}

pub fn draw(p: &Painter, t: &Theme, track: RectF, on: bool, st: Interaction) {
    let pal = &t.palette;
    let a = st.alpha();
    let radius = track.height() / 2.0;
    let active = !st.disabled;
    if on {
        let fill = if active && st.pressed {
            pal.accent_pressed()
        } else if active && st.hover {
            pal.accent_hover()
        } else {
            pal.accent
        };
        p.fill_rounded(rf(track), radius, color(fill, a));
    } else {
        let fill = if active && (st.hover || st.pressed) {
            pal.hover
        } else {
            pal.interactive
        };
        p.fill_rounded(rf(track), radius, color(fill, a));
        p.stroke_rounded(
            rf(track.inset(0.5)),
            radius,
            tokens::BORDER,
            color(pal.text_secondary, a),
        );
    }
    let knob = if active && (st.hover || st.pressed) {
        tokens::TOGGLE_KNOB_HOVER
    } else {
        tokens::TOGGLE_KNOB
    } * p.scale
        / 2.0;
    let margin = track.height() / 2.0;
    let (_, cy) = track.center();
    let cx = if on {
        track.right - margin
    } else {
        track.left + margin
    };
    let knob_color = if on {
        pal.on_accent
    } else {
        pal.text_secondary
    };
    p.fill_circle((cx, cy), knob, color(knob_color, a));
    if st.focused {
        focus_ring(p, t, track, radius);
    }
}
