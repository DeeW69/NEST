//! Segmented control: two to four exclusive options side by side (used in
//! place of radio buttons and drop-down lists).

use super::{focus_ring, Interaction};
use crate::container::style::Rgb;
use crate::render::color;
use crate::render::design::metrics::RectF;
use crate::render::design::painter::{rf, Align, Painter};
use crate::render::design::{tokens, typography};
use crate::render::theme::Theme;

pub fn segment_rect(r: RectF, count: usize, index: usize) -> RectF {
    let w = r.width() / count.max(1) as f32;
    RectF::new(
        r.left + w * index as f32,
        r.top,
        r.left + w * (index + 1) as f32,
        r.bottom,
    )
}

pub fn segment_at(r: RectF, count: usize, x: f32, y: f32) -> Option<usize> {
    (0..count).find(|i| segment_rect(r, count, *i).contains(x, y))
}

/// One option: label and an optional colour dot before it.
pub struct Segment<'a> {
    pub label: &'a str,
    pub dot: Option<Rgb>,
}

/// `hover` / `pressed`: index of the segment under the pointer.
#[allow(clippy::too_many_arguments)]
pub fn draw(
    p: &Painter,
    t: &Theme,
    r: RectF,
    segments: &[Segment],
    selected: usize,
    hover: Option<usize>,
    pressed: Option<usize>,
    st: Interaction,
) {
    let pal = &t.palette;
    let a = st.alpha();
    let radius = tokens::RADIUS_CONTROL * p.scale;
    p.fill_rounded(rf(r), radius, color(pal.interactive, a));
    p.stroke_rounded(
        rf(r.inset(0.5)),
        radius,
        tokens::BORDER,
        color(pal.border, a),
    );
    let inner = 3.0 * p.scale;
    // Body text when every label fits with some breathing room, else the
    // smaller caption size (e.g. « Système » in the narrow sidebar).
    let pad = tokens::SPACE_XS * p.scale;
    let dot_w = 20.0 * p.scale;
    let fits = |fmt: &windows::Win32::Graphics::DirectWrite::IDWriteTextFormat| {
        segments.iter().enumerate().all(|(i, seg)| {
            let s = segment_rect(r, segments.len(), i).inset(inner);
            let avail = s.width() - 2.0 * pad - if seg.dot.is_some() { dot_w } else { 0.0 };
            p.measure(seg.label, fmt, 10_000.0).0 <= avail
        })
    };
    let fmt = p
        .format(typography::BODY)
        .filter(|f| fits(f))
        .or_else(|| p.format(typography::CAPTION));
    for (i, seg) in segments.iter().enumerate() {
        let s = segment_rect(r, segments.len(), i).inset(inner);
        let is_sel = i == selected;
        let fill = if is_sel {
            Some(if pressed == Some(i) {
                pal.accent_pressed()
            } else if hover == Some(i) {
                pal.accent_hover()
            } else {
                pal.accent
            })
        } else if pressed == Some(i) && !st.disabled {
            Some(pal.pressed())
        } else if hover == Some(i) && !st.disabled {
            Some(pal.hover)
        } else {
            None
        };
        if let Some(fill) = fill {
            p.fill_rounded(rf(s), radius - 1.0, color(fill, a));
        }
        let fg = if is_sel { pal.on_accent } else { pal.text };
        let mut text = s;
        if let Some(dot) = seg.dot {
            let d = 10.0 * p.scale;
            let (_, cy) = s.center();
            let x = s.left + 8.0 * p.scale;
            p.fill_circle((x + d / 2.0, cy), d / 2.0, color(dot, a));
            p.circle((x + d / 2.0, cy), d / 2.0, p.scale, color(fg, 0.6 * a));
            text = s.with_left(x + d + 2.0 * p.scale);
        }
        if let Some(fmt) = &fmt {
            p.text_aligned(seg.label, fmt, rf(text), color(fg, a), Align::Center, false);
        }
    }
    if st.focused {
        focus_ring(p, t, r, radius);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn segments_split_evenly_and_hit_test() {
        let r = RectF::xywh(0.0, 0.0, 300.0, 30.0);
        assert_eq!(segment_rect(r, 3, 1), RectF::new(100.0, 0.0, 200.0, 30.0));
        assert_eq!(segment_at(r, 3, 250.0, 10.0), Some(2));
        assert_eq!(segment_at(r, 3, 0.0, 0.0), Some(0));
        assert_eq!(segment_at(r, 3, 300.0, 10.0), None);
        assert_eq!(segment_at(r, 3, 10.0, 40.0), None);
    }
}
