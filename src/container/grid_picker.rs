//! GRID picker: the 8 × 8 matrix selector (like "Insert table" in Word/Excel).
//!
//! This is the interaction state machine only; the Direct2D popup that draws
//! it and feeds it mouse/keyboard events is a thin layer on top. Hovering
//! previews, a click or Enter commits, leaving or Escape cancels and restores
//! the original size. Coordinates are 1-based (column, row), origin (1, 1).

use super::geometry::Bounds;
use super::grid::{GridSize, GRID_MAX, GRID_MIN};

/// Popup geometry in physical pixels for a DPI (logical sizes × dpi / 96).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PickerGeometry {
    /// Transparent margin around the panel, for the shadow.
    pub inset: i32,
    pub padding: i32,
    pub header: i32,
    pub cell: i32,
    pub gap: i32,
    pub footer: i32,
    pub radius: i32,
}

impl PickerGeometry {
    /// Sizes from the design tokens, scaled to dpi.
    pub fn for_dpi(dpi: u32) -> Self {
        use crate::render::design::tokens as tk;
        let s = |v: f32| (v as i32 * dpi as i32 + 48) / 96;
        Self {
            inset: s(tk::SHADOW_MARGIN),
            padding: s(tk::SPACE_M),
            header: s(tk::PICKER_HEADER),
            cell: s(tk::PICKER_CELL),
            gap: s(tk::SPACE_XS),
            footer: s(tk::PICKER_FOOTER),
            radius: s(tk::RADIUS_POPUP),
        }
    }

    fn matrix_side(&self) -> i32 {
        let n = i32::from(GRID_MAX);
        n * self.cell + (n - 1) * self.gap
    }

    /// Whole window size, shadow margin included.
    pub fn size(&self) -> (i32, i32) {
        let side = self.matrix_side();
        (
            2 * self.inset + 2 * self.padding + side,
            2 * self.inset + 2 * self.padding + self.header + side + self.footer,
        )
    }

    /// The visible panel (window minus shadow margin).
    pub fn panel(&self) -> Bounds {
        let (w, h) = self.size();
        Bounds::new(self.inset, self.inset, w - self.inset, h - self.inset)
    }

    pub fn header_rect(&self) -> Bounds {
        let p = self.panel();
        Bounds::new(
            p.left + self.padding,
            p.top + self.padding,
            p.right - self.padding,
            p.top + self.padding + self.header,
        )
    }

    pub fn footer_rect(&self) -> Bounds {
        let p = self.panel();
        Bounds::new(
            p.left + self.padding,
            p.bottom - self.padding - self.footer,
            p.right - self.padding,
            p.bottom - self.padding,
        )
    }

    fn matrix_origin(&self) -> (i32, i32) {
        let h = self.header_rect();
        (h.left, h.bottom)
    }

    /// Cell (column, row), 1-based.
    pub fn cell_rect(&self, column: u8, row: u8) -> Bounds {
        let (x0, y0) = self.matrix_origin();
        let step = self.cell + self.gap;
        let x = x0 + (i32::from(column) - 1) * step;
        let y = y0 + (i32::from(row) - 1) * step;
        Bounds::new(x, y, x + self.cell, y + self.cell)
    }

    /// Cell under a point; gaps belong to the cell before them.
    pub fn cell_at(&self, x: i32, y: i32) -> Option<(u8, u8)> {
        let (x0, y0) = self.matrix_origin();
        let side = self.matrix_side();
        if x < x0 || y < y0 || x >= x0 + side || y >= y0 + side {
            return None;
        }
        let step = self.cell + self.gap;
        let c = ((x - x0) / step + 1).clamp(1, i32::from(GRID_MAX)) as u8;
        let r = ((y - y0) / step + 1).clamp(1, i32::from(GRID_MAX)) as u8;
        Some((c, r))
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PickerKey {
    Left,
    Right,
    Up,
    Down,
    Enter,
    Escape,
}

/// What the owner of the picker must do after an event.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PickerOutcome {
    /// Still open; show `GridPicker::preview()` (may equal the original).
    Previewing,
    /// Apply this size and close.
    Committed(GridSize),
    /// Restore the original size and close.
    Cancelled,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct GridPicker {
    original: GridSize,
    /// Highlighted cell (column, row); `None` when the pointer left the matrix.
    hover: Option<(u8, u8)>,
}

impl GridPicker {
    /// Open the picker on a container whose current size is `original`.
    /// The keyboard cursor starts on the current size.
    pub fn open(original: GridSize) -> Self {
        Self {
            original,
            hover: Some((original.columns(), original.rows())),
        }
    }

    pub fn original(&self) -> GridSize {
        self.original
    }

    /// Size to preview right now: the hovered one, or the original.
    pub fn preview(&self) -> GridSize {
        self.hover
            .and_then(|(c, r)| GridSize::new(c, r).ok())
            .unwrap_or(self.original)
    }

    /// Is cell (column, row) inside the highlighted rectangle (1,1)–hover?
    pub fn is_highlighted(&self, column: u8, row: u8) -> bool {
        matches!(self.hover, Some((c, r)) if column >= GRID_MIN && row >= GRID_MIN && column <= c && row <= r)
    }

    /// Status line: `4 × 3 — 12 emplacements`.
    pub fn label(&self) -> String {
        let s = self.preview();
        let n = s.capacity();
        format!("{s} — {n} emplacement{}", if n > 1 { "s" } else { "" })
    }

    /// Pointer over a cell. Out-of-range cells count as leaving the matrix.
    pub fn hover(&mut self, column: u8, row: u8) -> PickerOutcome {
        self.hover = GridSize::new(column, row).ok().map(|_| (column, row));
        PickerOutcome::Previewing
    }

    /// Pointer left the matrix: preview falls back to the original.
    pub fn leave(&mut self) -> PickerOutcome {
        self.hover = None;
        PickerOutcome::Previewing
    }

    /// Click on a cell: commit it (ignored if out of range).
    pub fn click(&mut self, column: u8, row: u8) -> PickerOutcome {
        match GridSize::new(column, row) {
            Ok(size) => PickerOutcome::Committed(size),
            Err(_) => PickerOutcome::Previewing,
        }
    }

    /// Popup closed without validation (focus lost, click outside).
    pub fn dismiss(&mut self) -> PickerOutcome {
        self.hover = None;
        PickerOutcome::Cancelled
    }

    pub fn key(&mut self, key: PickerKey) -> PickerOutcome {
        let (c, r) = self
            .hover
            .unwrap_or((self.original.columns(), self.original.rows()));
        let step = |v: u8, d: i8| (v as i8 + d).clamp(GRID_MIN as i8, GRID_MAX as i8) as u8;
        match key {
            PickerKey::Left => self.hover = Some((step(c, -1), r)),
            PickerKey::Right => self.hover = Some((step(c, 1), r)),
            PickerKey::Up => self.hover = Some((c, step(r, -1))),
            PickerKey::Down => self.hover = Some((c, step(r, 1))),
            PickerKey::Enter => return self.click(c, r),
            PickerKey::Escape => return self.dismiss(),
        }
        PickerOutcome::Previewing
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn size(c: u8, r: u8) -> GridSize {
        GridSize::new(c, r).unwrap()
    }

    #[test]
    fn hover_previews_and_highlights_from_origin() {
        let mut p = GridPicker::open(size(4, 3));
        p.hover(3, 5);
        assert_eq!(p.preview(), size(3, 5));
        assert_eq!(p.label(), "3 × 5 — 15 emplacements");
        assert!(p.is_highlighted(1, 1) && p.is_highlighted(3, 5) && p.is_highlighted(2, 4));
        assert!(!p.is_highlighted(4, 1) && !p.is_highlighted(1, 6));
        assert_eq!(
            p.original(),
            size(4, 3),
            "hover does not change the original"
        );
    }

    #[test]
    fn every_one_of_the_64_cells_can_be_previewed_and_committed() {
        for s in GridSize::all() {
            let mut p = GridPicker::open(size(1, 1));
            p.hover(s.columns(), s.rows());
            assert_eq!(p.preview(), s);
            let highlighted = (1..=8)
                .flat_map(|r| (1..=8).map(move |c| (c, r)))
                .filter(|&(c, r)| p.is_highlighted(c, r))
                .count();
            assert_eq!(highlighted, s.capacity());
            assert_eq!(p.click(s.columns(), s.rows()), PickerOutcome::Committed(s));
        }
    }

    #[test]
    fn min_and_max_selection() {
        let mut p = GridPicker::open(size(4, 3));
        assert_eq!(p.click(1, 1), PickerOutcome::Committed(size(1, 1)));
        p.hover(1, 1);
        assert_eq!(p.label(), "1 × 1 — 1 emplacement");
        assert_eq!(p.click(8, 8), PickerOutcome::Committed(size(8, 8)));
    }

    #[test]
    fn invalid_cells_are_ignored() {
        let mut p = GridPicker::open(size(4, 3));
        p.hover(9, 2);
        assert_eq!(p.preview(), size(4, 3), "out of range = left the matrix");
        assert_eq!(p.click(0, 3), PickerOutcome::Previewing);
        assert_eq!(p.click(3, 9), PickerOutcome::Previewing);
    }

    #[test]
    fn leaving_without_click_reverts_the_preview() {
        let mut p = GridPicker::open(size(4, 3));
        p.hover(7, 7);
        p.leave();
        assert_eq!(p.preview(), size(4, 3));
        assert!(!p.is_highlighted(1, 1));
    }

    #[test]
    fn escape_and_dismiss_cancel() {
        let mut p = GridPicker::open(size(4, 3));
        p.hover(6, 2);
        assert_eq!(p.key(PickerKey::Escape), PickerOutcome::Cancelled);
        assert_eq!(p.preview(), size(4, 3));
        let mut p = GridPicker::open(size(2, 2));
        p.hover(5, 5);
        assert_eq!(p.dismiss(), PickerOutcome::Cancelled);
    }

    #[test]
    fn keyboard_navigation_is_clamped_and_enter_commits() {
        let mut p = GridPicker::open(size(4, 3));
        p.key(PickerKey::Right);
        p.key(PickerKey::Down);
        assert_eq!(p.preview(), size(5, 4));
        for _ in 0..20 {
            p.key(PickerKey::Left);
            p.key(PickerKey::Up);
        }
        assert_eq!(p.preview(), size(1, 1));
        for _ in 0..20 {
            p.key(PickerKey::Right);
            p.key(PickerKey::Down);
        }
        assert_eq!(p.preview(), size(8, 8));
        assert_eq!(
            p.key(PickerKey::Enter),
            PickerOutcome::Committed(size(8, 8))
        );
    }

    #[test]
    fn keyboard_resumes_from_original_after_leave() {
        let mut p = GridPicker::open(size(4, 3));
        p.hover(8, 8);
        p.leave();
        p.key(PickerKey::Right);
        assert_eq!(p.preview(), size(5, 3));
    }

    #[test]
    fn geometry_hit_test_matches_cell_rects_at_every_dpi() {
        for dpi in [96, 120, 144, 192] {
            let g = PickerGeometry::for_dpi(dpi);
            let (w, h) = g.size();
            assert!(g.footer_rect().bottom <= h && g.panel().right <= w);
            for c in 1..=8 {
                for r in 1..=8 {
                    let b = g.cell_rect(c, r);
                    assert_eq!(g.cell_at(b.left, b.top), Some((c, r)));
                    assert_eq!(g.cell_at(b.right - 1, b.bottom - 1), Some((c, r)));
                    if c < 8 && r < 8 {
                        // The gap after a cell still selects that cell.
                        assert_eq!(g.cell_at(b.right, b.bottom), Some((c, r)));
                    }
                }
            }
            let first = g.cell_rect(1, 1);
            assert_eq!(g.cell_at(first.left - 1, first.top), None);
            assert_eq!(g.cell_at(first.left, first.top - 1), None);
            let last = g.cell_rect(8, 8);
            assert_eq!(g.cell_at(last.right, last.top), None);
            assert!(last.bottom <= g.footer_rect().top);
        }
        assert_eq!(PickerGeometry::for_dpi(96).size(), (248, 306));
    }
}
