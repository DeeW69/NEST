//! Push buttons and title-bar caption buttons.

use super::{focus_ring, Interaction};
use crate::render::color;
use crate::render::design::metrics::RectF;
use crate::render::design::painter::{rf, Align, Painter};
use crate::render::design::{tokens, typography};
use crate::render::theme::Theme;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ButtonKind {
    /// Accent fill: the main action ("Terminé").
    Primary,
    /// Neutral fill with a border.
    Secondary,
    /// No fill until hovered.
    Subtle,
    /// Destructive or reset action.
    Danger,
}

pub fn draw(p: &Painter, t: &Theme, r: RectF, label: &str, kind: ButtonKind, st: Interaction) {
    let pal = &t.palette;
    let radius = tokens::RADIUS_CONTROL * p.scale;
    let a = st.alpha();
    let active = !st.disabled;
    let (fill, text, border) = match kind {
        ButtonKind::Primary => {
            let fill = if active && st.pressed {
                pal.accent_pressed()
            } else if active && st.hover {
                pal.accent_hover()
            } else {
                pal.accent
            };
            (Some(fill), pal.on_accent, None)
        }
        ButtonKind::Secondary | ButtonKind::Danger => {
            let fill = if active && st.pressed {
                pal.pressed()
            } else if active && st.hover {
                pal.hover
            } else {
                pal.interactive
            };
            let text = if kind == ButtonKind::Danger {
                pal.danger
            } else {
                pal.text
            };
            (Some(fill), text, Some(pal.border))
        }
        ButtonKind::Subtle => {
            let fill = if active && st.pressed {
                Some(pal.pressed())
            } else if active && st.hover {
                Some(pal.hover)
            } else {
                None
            };
            (fill, pal.text, None)
        }
    };
    if let Some(fill) = fill {
        p.fill_rounded(rf(r), radius, color(fill, a));
    }
    if let Some(border) = border {
        p.stroke_rounded(rf(r.inset(0.5)), radius, tokens::BORDER, color(border, a));
    }
    if let Some(fmt) = p.format(typography::BODY) {
        p.text_aligned(
            label,
            &fmt,
            rf(r.inset_xy(tokens::SPACE_S * p.scale, 0.0)),
            color(text, a),
            Align::Center,
            false,
        );
    }
    if st.focused {
        focus_ring(p, t, r, radius);
    }
}

/// Title-bar button (close): flat, full height; `close` turns red on hover.
pub fn caption(p: &Painter, t: &Theme, r: RectF, glyph: char, close: bool, st: Interaction) {
    let pal = &t.palette;
    let hot = st.hover || st.pressed;
    let fg = if close && hot {
        if st.pressed {
            p.fill_rounded(rf(r), 0.0, color(pal.danger.mix(pal.text, 0.2), 1.0));
        } else {
            p.fill_rounded(rf(r), 0.0, color(pal.danger, 1.0));
        }
        pal.on_accent
    } else {
        if st.pressed {
            p.fill_rounded(rf(r), 0.0, color(pal.pressed(), 1.0));
        } else if st.hover {
            p.fill_rounded(rf(r), 0.0, color(pal.hover, 1.0));
        }
        pal.text
    };
    if !p.glyph(glyph, typography::GLYPH_SMALL, rf(r), color(fg, 1.0)) {
        // Fallback cross.
        let (cx, cy) = r.center();
        let k = 5.0 * p.scale;
        p.line((cx - k, cy - k), (cx + k, cy + k), p.scale, color(fg, 1.0));
        p.line((cx - k, cy + k), (cx + k, cy - k), p.scale, color(fg, 1.0));
    }
    if st.focused {
        focus_ring(p, t, r.inset(3.0 * p.scale), 0.0);
    }
}
