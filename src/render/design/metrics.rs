//! DPI scaling and float rectangles used by layouts and components.
//! Pure, unit-tested.

/// Logical → physical pixel conversion for one DPI.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Scale {
    pub dpi: u32,
}

impl Scale {
    pub fn new(dpi: u32) -> Self {
        Self {
            dpi: if dpi == 0 { 96 } else { dpi },
        }
    }

    pub fn factor(&self) -> f32 {
        self.dpi as f32 / 96.0
    }

    /// Logical pixels → physical pixels (float).
    pub fn px(&self, v: f32) -> f32 {
        v * self.factor()
    }

    /// Logical pixels → physical pixels (rounded integer).
    pub fn i(&self, v: i32) -> i32 {
        (v * self.dpi as i32 + 48) / 96
    }
}

/// Rectangle in physical pixels, half-open like `Bounds`.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct RectF {
    pub left: f32,
    pub top: f32,
    pub right: f32,
    pub bottom: f32,
}

impl RectF {
    pub const fn new(left: f32, top: f32, right: f32, bottom: f32) -> Self {
        Self {
            left,
            top,
            right,
            bottom,
        }
    }

    pub fn xywh(x: f32, y: f32, w: f32, h: f32) -> Self {
        Self::new(x, y, x + w, y + h)
    }

    pub fn width(&self) -> f32 {
        (self.right - self.left).max(0.0)
    }

    pub fn height(&self) -> f32 {
        (self.bottom - self.top).max(0.0)
    }

    pub fn center(&self) -> (f32, f32) {
        (
            (self.left + self.right) / 2.0,
            (self.top + self.bottom) / 2.0,
        )
    }

    pub fn contains(&self, x: f32, y: f32) -> bool {
        x >= self.left && x < self.right && y >= self.top && y < self.bottom
    }

    /// Shrink by `d` on every side (negative grows).
    pub fn inset(&self, d: f32) -> Self {
        Self::new(self.left + d, self.top + d, self.right - d, self.bottom - d)
    }

    pub fn inset_xy(&self, dx: f32, dy: f32) -> Self {
        Self::new(
            self.left + dx,
            self.top + dy,
            self.right - dx,
            self.bottom - dy,
        )
    }

    /// Rows/columns helpers for layouts.
    pub fn with_left(&self, left: f32) -> Self {
        Self { left, ..*self }
    }

    pub fn with_right(&self, right: f32) -> Self {
        Self { right, ..*self }
    }

    pub fn with_top(&self, top: f32) -> Self {
        Self { top, ..*self }
    }

    pub fn with_bottom(&self, bottom: f32) -> Self {
        Self { bottom, ..*self }
    }

    /// Centre a `w`×`h` box vertically at the left of `self`.
    pub fn left_box(&self, w: f32, h: f32) -> Self {
        let top = self.top + (self.height() - h) / 2.0;
        Self::new(self.left, top, self.left + w, top + h)
    }

    /// Centre a `w`×`h` box vertically at the right of `self`.
    pub fn right_box(&self, w: f32, h: f32) -> Self {
        let top = self.top + (self.height() - h) / 2.0;
        Self::new(self.right - w, top, self.right, top + h)
    }

    pub fn intersects(&self, o: &RectF) -> bool {
        self.left < o.right && o.left < self.right && self.top < o.bottom && o.top < self.bottom
    }

    pub fn contains_rect(&self, o: &RectF) -> bool {
        o.left >= self.left - 0.01
            && o.top >= self.top - 0.01
            && o.right <= self.right + 0.01
            && o.bottom <= self.bottom + 0.01
    }

    /// Pixel-aligned rectangle for native child windows: (x, y, w, h).
    pub fn to_pixels(self) -> (i32, i32, i32, i32) {
        let l = self.left.round() as i32;
        let t = self.top.round() as i32;
        (
            l,
            t,
            self.right.round() as i32 - l,
            self.bottom.round() as i32 - t,
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn scale_rounds_like_windows() {
        assert_eq!(Scale::new(96).i(10), 10);
        assert_eq!(Scale::new(120).i(10), 13); // 12.5 → 13
        assert_eq!(Scale::new(144).i(10), 15);
        assert_eq!(Scale::new(192).i(10), 20);
        assert_eq!(Scale::new(0).dpi, 96);
        assert!((Scale::new(120).px(8.0) - 10.0).abs() < f32::EPSILON);
    }

    #[test]
    fn rect_helpers() {
        let r = RectF::xywh(10.0, 20.0, 100.0, 40.0);
        assert_eq!((r.width(), r.height()), (100.0, 40.0));
        assert!(r.contains(10.0, 20.0) && !r.contains(110.0, 20.0));
        assert_eq!(r.inset(5.0), RectF::new(15.0, 25.0, 105.0, 55.0));
        assert_eq!(r.right_box(20.0, 10.0), RectF::new(90.0, 35.0, 110.0, 45.0));
        assert_eq!(r.left_box(20.0, 10.0), RectF::new(10.0, 35.0, 30.0, 45.0));
        assert!(r.contains_rect(&r.inset(1.0)) && !r.inset(1.0).contains_rect(&r));
        assert!(r.intersects(&RectF::xywh(50.0, 50.0, 10.0, 10.0)));
        assert!(!r.intersects(&RectF::xywh(110.0, 20.0, 10.0, 10.0)));
        assert_eq!(RectF::new(1.4, 2.6, 10.5, 9.4).to_pixels(), (1, 3, 10, 6));
    }
}
