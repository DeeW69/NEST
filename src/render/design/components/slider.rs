//! Horizontal slider: value math (pure, tested) and drawing.

use super::{focus_ring, Interaction};
use crate::render::color;
use crate::render::design::metrics::RectF;
use crate::render::design::painter::{rf, Painter};
use crate::render::design::tokens;
use crate::render::theme::Theme;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SliderKey {
    Decrease,
    Increase,
    PageDecrease,
    PageIncrease,
    Home,
    End,
}

/// Horizontal travel of the thumb centre inside `r`.
fn travel(r: RectF, thumb: f32) -> (f32, f32) {
    let half = thumb / 2.0;
    (r.left + half, (r.right - half).max(r.left + half))
}

/// Thumb centre x for `value`.
pub fn thumb_x(r: RectF, thumb: f32, value: u16, min: u16, max: u16) -> f32 {
    let (a, b) = travel(r, thumb);
    if max <= min {
        return a;
    }
    let f = f32::from(value.clamp(min, max) - min) / f32::from(max - min);
    a + (b - a) * f
}

/// Value under the pointer at `x` (clamped, rounded to the nearest step).
pub fn value_at(r: RectF, thumb: f32, x: f32, min: u16, max: u16) -> u16 {
    let (a, b) = travel(r, thumb);
    if max <= min || b <= a {
        return min;
    }
    let f = ((x - a) / (b - a)).clamp(0.0, 1.0);
    (f32::from(min) + f * f32::from(max - min)).round() as u16
}

/// New value after a key press.
pub fn step(value: u16, key: SliderKey, min: u16, max: u16) -> u16 {
    let page = ((max - min) / 10).max(1);
    let v = value.clamp(min, max);
    match key {
        SliderKey::Decrease => v.saturating_sub(1).max(min),
        SliderKey::Increase => (v + 1).min(max),
        SliderKey::PageDecrease => v.saturating_sub(page).max(min),
        SliderKey::PageIncrease => v.saturating_add(page).min(max),
        SliderKey::Home => min,
        SliderKey::End => max,
    }
}

pub fn draw(p: &Painter, t: &Theme, r: RectF, value: u16, min: u16, max: u16, st: Interaction) {
    let pal = &t.palette;
    let a = st.alpha();
    let thumb = tokens::SLIDER_THUMB * p.scale;
    let (_, cy) = r.center();
    let x = thumb_x(r, thumb, value, min, max);
    let (left, right) = travel(r, thumb);
    let track_h = tokens::SLIDER_TRACK * p.scale;
    let track = |l: f32, rr: f32| RectF::new(l, cy - track_h / 2.0, rr, cy + track_h / 2.0);
    p.fill_rounded(
        rf(track(left, right)),
        track_h / 2.0,
        color(pal.text_secondary, 0.45 * a),
    );
    p.fill_rounded(rf(track(left, x)), track_h / 2.0, color(pal.accent, a));
    // Thumb: surface disc with a border, accent core growing on hover.
    p.fill_circle((x, cy), thumb / 2.0, color(pal.surface, a));
    p.circle(
        (x, cy),
        thumb / 2.0 - 0.5,
        tokens::BORDER,
        color(pal.border, a),
    );
    let inner = if st.disabled {
        tokens::SLIDER_THUMB_INNER
    } else if st.pressed {
        tokens::SLIDER_THUMB_INNER - 2.0
    } else if st.hover {
        tokens::SLIDER_THUMB_INNER_HOVER
    } else {
        tokens::SLIDER_THUMB_INNER
    } * p.scale;
    p.fill_circle((x, cy), inner / 2.0, color(pal.accent, a));
    if st.focused {
        let ring = RectF::new(
            x - thumb / 2.0,
            cy - thumb / 2.0,
            x + thumb / 2.0,
            cy + thumb / 2.0,
        );
        focus_ring(p, t, ring, thumb / 2.0);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn value_and_thumb_roundtrip() {
        let r = RectF::new(100.0, 0.0, 300.0, 20.0);
        for v in [0u16, 1, 37, 50, 99, 100] {
            let x = thumb_x(r, 20.0, v, 0, 100);
            assert_eq!(value_at(r, 20.0, x, 0, 100), v);
        }
        assert_eq!(value_at(r, 20.0, -50.0, 0, 100), 0);
        assert_eq!(value_at(r, 20.0, 5000.0, 0, 100), 100);
        assert_eq!(value_at(r, 20.0, 200.0, 24, 96), 60);
        // Degenerate ranges never panic.
        assert_eq!(value_at(r, 20.0, 200.0, 5, 5), 5);
        assert_eq!(thumb_x(r, 20.0, 5, 5, 5), 110.0);
    }

    #[test]
    fn keyboard_steps_are_bounded() {
        use SliderKey::*;
        assert_eq!(step(50, Increase, 0, 100), 51);
        assert_eq!(step(0, Decrease, 0, 100), 0);
        assert_eq!(step(100, Increase, 0, 100), 100);
        assert_eq!(step(50, PageIncrease, 0, 100), 60);
        assert_eq!(step(95, PageIncrease, 0, 100), 100);
        assert_eq!(step(3, PageDecrease, 0, 8), 2);
        assert_eq!(step(30, Home, 24, 96), 24);
        assert_eq!(step(30, End, 24, 96), 96);
        assert_eq!(step(10, Decrease, 24, 96), 24);
    }
}
