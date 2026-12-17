//! Container geometry: DPI metrics, title-bar buttons, content viewport and
//! hit-testing. Pure, shared by rendering and input; unit-tested.

use super::style::Style;

// Hit-test codes (WM_NCHITTEST), repeated here to keep this module pure.
pub const HTLEFT: u32 = 10;
pub const HTRIGHT: u32 = 11;
pub const HTTOP: u32 = 12;
pub const HTTOPLEFT: u32 = 13;
pub const HTTOPRIGHT: u32 = 14;
pub const HTBOTTOM: u32 = 15;
pub const HTBOTTOMLEFT: u32 = 16;
pub const HTBOTTOMRIGHT: u32 = 17;

/// Axis-aligned box, half-open: `left <= x < right`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Bounds {
    pub left: i32,
    pub top: i32,
    pub right: i32,
    pub bottom: i32,
}

impl Bounds {
    pub const fn new(left: i32, top: i32, right: i32, bottom: i32) -> Self {
        Self {
            left,
            top,
            right,
            bottom,
        }
    }

    pub fn contains(&self, x: i32, y: i32) -> bool {
        x >= self.left && x < self.right && y >= self.top && y < self.bottom
    }

    pub fn width(&self) -> i32 {
        (self.right - self.left).max(0)
    }

    pub fn height(&self) -> i32 {
        (self.bottom - self.top).max(0)
    }
}

/// DPI-dependent sizes, in physical pixels.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Metrics {
    pub dpi: u32,
    pub title_height: i32,
    pub resize_border: i32,
    pub button_width: i32,
}

impl Metrics {
    pub fn for_dpi(dpi: u32) -> Self {
        let dpi = if dpi == 0 { 96 } else { dpi };
        let s = |v: i32| (v * dpi as i32 + 48) / 96;
        Self {
            dpi,
            title_height: s(32),
            resize_border: s(6),
            button_width: s(30),
        }
    }

    pub fn scale(&self, v: i32) -> i32 {
        (v * self.dpi as i32 + 48) / 96
    }

    pub fn scale_f(&self, v: f32) -> f32 {
        v * self.dpi as f32 / 96.0
    }

    pub fn min_width(&self) -> i32 {
        self.scale(150)
    }

    /// Transparent margin around the frame used to draw the shadow.
    pub fn inset(&self, style: &Style) -> i32 {
        if style.shadow {
            self.scale(10)
        } else {
            0
        }
    }

    pub fn border(&self, style: &Style) -> i32 {
        if style.border_width == 0 {
            0
        } else {
            self.scale(i32::from(style.border_width)).max(1)
        }
    }

    /// Window height of a minimized container.
    pub fn collapsed_height(&self, style: &Style) -> i32 {
        self.title_height + 2 * self.inset(style)
    }

    /// Window pixels around the grid content: (horizontal, vertical).
    pub fn chrome(&self, style: &Style) -> (i32, i32) {
        let i = self.inset(style);
        let b = self.border(style);
        (2 * i + 2 * b, 2 * i + self.title_height + b)
    }
}

/// Every region of a container window of size `w`×`h`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Geometry {
    /// The visible container (inside the shadow margin).
    pub frame: Bounds,
    pub title: Bounds,
    pub settings: Bounds,
    pub minimize: Bounds,
    /// Lock indicator, left of the settings button.
    pub lock: Bounds,
    /// Area available to the grid (below the title, inside the border).
    pub viewport: Bounds,
}

pub fn geometry(w: i32, h: i32, m: &Metrics, style: &Style) -> Geometry {
    let i = m.inset(style);
    let b = m.border(style);
    let frame = Bounds::new(i, i, (w - i).max(i), (h - i).max(i));
    let title = Bounds::new(
        frame.left,
        frame.top,
        frame.right,
        (frame.top + m.title_height).min(frame.bottom),
    );
    let pad = m.scale(2);
    let minimize = Bounds::new(
        title.right - b - pad - m.button_width,
        title.top,
        title.right - b - pad,
        title.bottom,
    );
    let settings = Bounds::new(
        minimize.left - m.button_width,
        title.top,
        minimize.left,
        title.bottom,
    );
    let lock = Bounds::new(
        settings.left - m.scale(22),
        title.top,
        settings.left,
        title.bottom,
    );
    let viewport = Bounds::new(
        frame.left + b,
        title.bottom,
        frame.right - b,
        (frame.bottom - b).max(title.bottom),
    );
    Geometry {
        frame,
        title,
        settings,
        minimize,
        lock,
        viewport,
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Hit {
    /// Transparent margin of a locked / minimized container.
    Nowhere,
    /// Title bar, draggable.
    Caption,
    /// Title bar of a locked container (clickable, not draggable).
    Title,
    Settings,
    Minimize,
    /// One of the HT* resize codes.
    Edge(u32),
    /// Grid area.
    Body,
}

/// Container state relevant to hit-testing.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct HitState {
    pub locked: bool,
    pub minimized: bool,
    /// Auto Resize: the GRID sets the size, so edges do not resize.
    pub auto_resize: bool,
}

pub fn hit_test(x: i32, y: i32, w: i32, h: i32, m: &Metrics, style: &Style, st: HitState) -> Hit {
    let HitState {
        locked,
        minimized,
        auto_resize,
    } = st;
    let g = geometry(w, h, m, style);
    if g.settings.contains(x, y) {
        return Hit::Settings;
    }
    if g.minimize.contains(x, y) {
        return Hit::Minimize;
    }
    if !locked && !minimized && !auto_resize {
        let band = m.resize_border;
        let f = g.frame;
        let (l, r) = (x < f.left + band, x >= f.right - band);
        let (t, b) = (y < f.top + band, y >= f.bottom - band);
        let code = match (l, r, t, b) {
            (true, _, true, _) => Some(HTTOPLEFT),
            (_, true, true, _) => Some(HTTOPRIGHT),
            (true, _, _, true) => Some(HTBOTTOMLEFT),
            (_, true, _, true) => Some(HTBOTTOMRIGHT),
            (true, ..) => Some(HTLEFT),
            (_, true, ..) => Some(HTRIGHT),
            (_, _, true, _) => Some(HTTOP),
            (.., true) => Some(HTBOTTOM),
            _ => None,
        };
        if let Some(code) = code {
            return Hit::Edge(code);
        }
    }
    if !g.frame.contains(x, y) {
        return Hit::Nowhere;
    }
    if g.title.contains(x, y) {
        return if locked { Hit::Title } else { Hit::Caption };
    }
    Hit::Body
}

#[cfg(test)]
mod tests {
    use super::*;

    fn st(locked: bool, minimized: bool) -> HitState {
        HitState {
            locked,
            minimized,
            auto_resize: false,
        }
    }

    #[test]
    fn auto_resize_disables_edges_only() {
        let m = Metrics::for_dpi(96);
        let s = flat();
        let auto = HitState {
            auto_resize: true,
            ..HitState::default()
        };
        assert_eq!(hit_test(2, 100, 300, 200, &m, &s, auto), Hit::Body);
        assert_eq!(hit_test(100, 16, 300, 200, &m, &s, auto), Hit::Caption);
    }

    fn flat() -> Style {
        Style {
            shadow: false,
            border_width: 0,
            ..Style::default()
        }
    }

    #[test]
    fn metrics_scale_with_dpi() {
        assert_eq!(Metrics::for_dpi(96).title_height, 32);
        assert_eq!(Metrics::for_dpi(144).title_height, 48);
        assert_eq!(Metrics::for_dpi(192).resize_border, 12);
        assert_eq!(Metrics::for_dpi(0), Metrics::for_dpi(96));
    }

    #[test]
    fn buttons_are_at_the_right_of_the_title_and_scale() {
        for dpi in [96, 144, 192] {
            let m = Metrics::for_dpi(dpi);
            let g = geometry(m.scale(300), m.scale(200), &m, &flat());
            assert!(g.minimize.right <= g.frame.right);
            assert_eq!(g.settings.right, g.minimize.left);
            assert_eq!(g.minimize.width(), m.button_width);
            assert_eq!(g.minimize.height(), m.title_height);
        }
    }

    #[test]
    fn caption_buttons_body_and_edges() {
        let m = Metrics::for_dpi(96);
        let s = flat();
        let g = geometry(300, 200, &m, &s);
        let mid = |b: Bounds| ((b.left + b.right) / 2, (b.top + b.bottom) / 2);
        let (sx, sy) = mid(g.settings);
        let (mx, my) = mid(g.minimize);
        assert_eq!(
            hit_test(sx, sy, 300, 200, &m, &s, st(false, false)),
            Hit::Settings
        );
        assert_eq!(
            hit_test(mx, my, 300, 200, &m, &s, st(false, false)),
            Hit::Minimize
        );
        assert_eq!(
            hit_test(100, 16, 300, 200, &m, &s, st(false, false)),
            Hit::Caption
        );
        assert_eq!(
            hit_test(150, 100, 300, 200, &m, &s, st(false, false)),
            Hit::Body
        );
        assert_eq!(
            hit_test(2, 100, 300, 200, &m, &s, st(false, false)),
            Hit::Edge(HTLEFT)
        );
        assert_eq!(
            hit_test(298, 198, 300, 200, &m, &s, st(false, false)),
            Hit::Edge(HTBOTTOMRIGHT)
        );
    }

    #[test]
    fn locked_and_minimized_have_no_edges_but_keep_buttons() {
        let m = Metrics::for_dpi(96);
        let s = flat();
        let g = geometry(300, 32, &m, &s);
        let (sx, sy) = ((g.settings.left + g.settings.right) / 2, 16);
        assert_eq!(
            hit_test(2, 100, 300, 200, &m, &s, st(true, false)),
            Hit::Body
        );
        assert_eq!(
            hit_test(100, 16, 300, 200, &m, &s, st(true, false)),
            Hit::Title
        );
        assert_eq!(
            hit_test(2, 10, 300, 32, &m, &s, st(false, true)),
            Hit::Caption
        );
        assert_eq!(
            hit_test(sx, sy, 300, 32, &m, &s, st(true, true)),
            Hit::Settings,
            "settings reachable when minimized"
        );
    }

    #[test]
    fn shadow_margin_and_chrome() {
        let m = Metrics::for_dpi(96);
        let s = Style::default(); // shadow on, border 1
        assert_eq!(m.inset(&s), 10);
        assert_eq!(m.collapsed_height(&s), 32 + 20);
        assert_eq!(m.chrome(&s), (22, 20 + 32 + 1));
        // Margin of a locked container lets clicks through.
        assert_eq!(
            hit_test(3, 100, 300, 200, &m, &s, st(true, false)),
            Hit::Nowhere
        );
        // Unlocked: the margin is a resize handle.
        assert_eq!(
            hit_test(3, 100, 300, 200, &m, &s, st(false, false)),
            Hit::Edge(HTLEFT)
        );
        let g = geometry(300, 200, &m, &s);
        assert_eq!(g.viewport, Bounds::new(11, 42, 289, 189));
    }
}
