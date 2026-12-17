//! Frame of a text input. The text itself is a native EDIT control placed
//! inside the frame (IME, emoji panel Win + ., clipboard, screen readers and
//! undo keep working); the frame gives it the NEST look.

use super::Interaction;
use crate::render::color;
use crate::render::design::metrics::RectF;
use crate::render::design::painter::{rf, Painter};
use crate::render::design::tokens;
use crate::render::theme::Theme;

pub fn draw(p: &Painter, t: &Theme, r: RectF, st: Interaction) {
    let pal = &t.palette;
    let a = st.alpha();
    let radius = tokens::RADIUS_CONTROL * p.scale;
    let fill = fill_color(t, st);
    p.fill_rounded(rf(r), radius, color(fill, a));
    p.stroke_rounded(
        rf(r.inset(0.5)),
        radius,
        tokens::BORDER,
        color(pal.border, a),
    );
    if st.focused || st.selected {
        // Accent underline (Fluent): `selected` = the EDIT has the caret.
        let h = tokens::INPUT_UNDERLINE * p.scale;
        p.clip(rf(r.with_top(r.bottom - h)), || {
            p.fill_rounded(rf(r), radius, color(pal.accent, a));
        });
    }
}

/// Background of the frame, which the native EDIT must use too
/// (`WM_CTLCOLOREDIT`).
pub fn fill_color(t: &Theme, st: Interaction) -> crate::container::style::Rgb {
    let pal = &t.palette;
    if st.selected {
        pal.surface
    } else if st.hover && !st.disabled {
        pal.hover
    } else {
        pal.interactive
    }
}

/// Where to put the native EDIT inside a frame: inset horizontally and
/// vertically centred on a line of `line_h` physical pixels.
pub fn edit_rect(frame: RectF, scale: f32, line_h: f32) -> RectF {
    let pad = tokens::SPACE_S * scale + 2.0;
    let h = line_h.min(frame.height() - 4.0).max(1.0);
    let top = frame.top + (frame.height() - h) / 2.0;
    RectF::new(frame.left + pad, top, frame.right - pad, top + h)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn edit_rect_is_centred_inside_the_frame() {
        let f = RectF::xywh(0.0, 0.0, 200.0, 32.0);
        let e = edit_rect(f, 1.0, 18.0);
        assert!(f.contains_rect(&e));
        assert_eq!(e.top, 7.0);
        assert_eq!(e.height(), 18.0);
        // A line taller than the frame is clamped.
        let e = edit_rect(f, 1.0, 50.0);
        assert!(f.contains_rect(&e));
    }
}
