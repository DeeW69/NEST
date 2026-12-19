//! Arranged layout of the free desktop icons: columns from the top-left
//! corner of the work area, like an arranged Windows desktop.

use crate::container::model::Rect;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Grid {
    /// Origin of the first cell, in layer client pixels.
    pub x: i32,
    pub y: i32,
    pub cell_w: i32,
    pub cell_h: i32,
    pub icon: i32,
    pub rows: i32,
    pub columns: i32,
    pub scale: f32,
}

/// Grid for a work area given in layer client pixels.
pub fn grid(work: Rect, scale: f32) -> Grid {
    let s = |v: f32| (v * scale).round() as i32;
    let (cell_w, cell_h, margin) = (s(78.0), s(96.0), s(4.0));
    let rows = ((work.height - 2 * margin) / cell_h.max(1)).max(1);
    let columns = ((work.width - 2 * margin) / cell_w.max(1)).max(1);
    Grid {
        x: work.x + margin,
        y: work.y + margin,
        cell_w,
        cell_h,
        icon: s(48.0),
        rows,
        columns,
        scale,
    }
}

// Index-based helpers: the reference of the arranged (column-major) order,
// checked by the tests; the layer itself places icons with `placement`.
#[cfg(test)]
impl Grid {
    /// Icons that fit on the screen (the rest is not shown).
    pub fn capacity(&self) -> usize {
        (self.rows * self.columns) as usize
    }

    /// Cell of icon `index` (column-major).
    pub fn cell(&self, index: usize) -> Rect {
        let i = index as i32;
        Rect::new(
            self.x + (i / self.rows) * self.cell_w,
            self.y + (i % self.rows) * self.cell_h,
            self.cell_w,
            self.cell_h,
        )
    }

    /// Icon under a client point, among `count` icons.
    pub fn hit(&self, count: usize, x: i32, y: i32) -> Option<usize> {
        if x < self.x || y < self.y {
            return None;
        }
        let col = (x - self.x) / self.cell_w.max(1);
        let row = (y - self.y) / self.cell_h.max(1);
        if row >= self.rows || col >= self.columns {
            return None;
        }
        let index = (col * self.rows + row) as usize;
        // A small gap around each cell belongs to no icon.
        let c = self.cell(index);
        let pad = (2.0 * self.scale).round() as i32;
        let inside =
            x >= c.x + pad && x < c.x + c.width - pad && y >= c.y + pad && y < c.y + c.height - pad;
        (index < count.min(self.capacity()) && inside).then_some(index)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn column_major_cells_and_hits() {
        let g = grid(Rect::new(0, 0, 1000, 500), 1.0);
        assert_eq!((g.rows, g.columns), (5, 12));
        assert_eq!(g.cell(0), Rect::new(4, 4, 78, 96));
        assert_eq!(g.cell(1), Rect::new(4, 100, 78, 96));
        assert_eq!(g.cell(5), Rect::new(82, 4, 78, 96));
        assert_eq!(g.hit(10, 40, 40), Some(0));
        assert_eq!(g.hit(10, 90, 40), Some(5));
        assert_eq!(g.hit(5, 90, 40), None); // no sixth icon
        assert_eq!(g.hit(10, 1, 1), None); // margin
        assert_eq!(g.hit(10, 5, 40), None); // gap between cells
    }

    #[test]
    fn scales_with_dpi() {
        let g = grid(Rect::new(0, 0, 1920, 1152), 1.25);
        assert_eq!((g.cell_w, g.cell_h, g.icon), (98, 120, 60));
        assert_eq!(g.rows, 9);
        assert!(g.capacity() >= 9 * 19);
    }
}
