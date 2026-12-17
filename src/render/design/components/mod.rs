//! Reusable, stateless components. Each one draws itself from a rectangle,
//! a value and an [`Interaction`] state; owners keep the state and do the
//! hit-testing (helpers for that are pure and unit-tested).
//!
//! A drop-down list is not part of the set: every choice in NEST has two to
//! four options, shown as a [`segmented`] control instead.

pub mod button;
pub mod color_picker;
pub mod navigation;
pub mod segmented;
pub mod slider;
pub mod text_input;
pub mod toggle;
pub mod tooltip;

use super::metrics::RectF;
use super::painter::{rf, Painter};
use super::tokens;
use crate::render::color;
use crate::render::theme::Theme;

/// Interactive state of one component.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Interaction {
    pub hover: bool,
    pub pressed: bool,
    /// Keyboard focus *and* focus cues visible (keyboard navigation).
    pub focused: bool,
    pub selected: bool,
    pub disabled: bool,
}

impl Interaction {
    /// Alpha multiplier for the whole component.
    pub fn alpha(&self) -> f32 {
        if self.disabled {
            tokens::DISABLED_ALPHA
        } else {
            1.0
        }
    }
}

/// Keyboard focus ring around `r` (outside it, by [`tokens::FOCUS_GAP`]).
pub fn focus_ring(p: &Painter, t: &Theme, r: RectF, radius: f32) {
    let gap = (tokens::FOCUS_GAP + tokens::FOCUS_RING / 2.0) * p.scale;
    let w = tokens::FOCUS_RING * p.scale;
    p.stroke_rounded(
        rf(r.inset(-gap)),
        radius + gap,
        w,
        color(t.palette.text, 1.0),
    );
}

/// Card: surface fill and hairline border.
pub fn card(p: &Painter, t: &Theme, r: RectF) {
    let radius = tokens::RADIUS_CARD * p.scale;
    p.fill_rounded(rf(r), radius, color(t.palette.surface, 1.0));
    p.stroke_rounded(
        rf(r.inset(0.5)),
        radius,
        tokens::BORDER,
        color(t.palette.border, 1.0),
    );
}

/// Soft drop shadow around a popup panel (concentric rings in the margin).
pub fn shadow(p: &Painter, r: RectF, radius: f32, margin: f32) {
    let rings = margin.max(0.0) as i32;
    let shift = 2.0 * p.scale;
    for i in 1..=rings {
        let k = i as f32 / margin;
        let a = tokens::SHADOW_ALPHA * (1.0 - k) * (1.0 - k);
        let g = r.inset(-(i as f32 - 0.5));
        let g = RectF::new(g.left, g.top + shift, g.right, g.bottom + shift);
        p.stroke_rounded(
            rf(g),
            radius + i as f32,
            1.0,
            color(crate::container::style::Rgb(0, 0, 0), a),
        );
    }
}
