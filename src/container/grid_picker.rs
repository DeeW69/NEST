//! GRID picker: the 8 × 8 matrix selector (like "Insert table" in Word/Excel).
//!
//! This is the interaction state machine only; the Direct2D popup that draws
//! it and feeds it mouse/keyboard events is a thin layer on top. Hovering
//! previews, a click or Enter commits, leaving or Escape cancels and restores
//! the original size. Coordinates are 1-based (column, row), origin (1, 1).
// TODO(V0.2 UI): remove once the Direct2D GRID picker and renderer use this module.
#![allow(dead_code)]

use super::grid::{GridSize, GRID_MAX, GRID_MIN};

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
}
