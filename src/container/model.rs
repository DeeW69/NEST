//! Pure data model of a container. No Win32 here, so it is unit-testable.
//!
//! Three independent properties, as required by the specification:
//! * expanded / minimized (`minimized`)
//! * locked / unlocked (`locked`)
//! * position in the stacking order (owned by `ContainerManager::z_order`)
//!
//! The GRID (internal layout) is a fourth, independent property.

use super::grid::GridConfig;
use super::slots::Slots;

/// A rectangle in physical (per-monitor-DPI-aware) screen pixels.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Rect {
    pub x: i32,
    pub y: i32,
    pub width: i32,
    pub height: i32,
}

impl Rect {
    pub const fn new(x: i32, y: i32, width: i32, height: i32) -> Self {
        Self {
            x,
            y,
            width,
            height,
        }
    }

    pub const fn right(&self) -> i32 {
        self.x + self.width
    }

    pub const fn bottom(&self) -> i32 {
        self.y + self.height
    }
}

pub type ContainerId = u64;

#[derive(Debug, Clone, PartialEq)]
pub struct Container {
    pub id: ContainerId,
    pub title: String,
    /// Current on-screen rectangle (the title bar only when minimized).
    pub rect: Rect,
    /// Height to restore when leaving the minimized state.
    pub expanded_height: i32,
    pub minimized: bool,
    pub locked: bool,
    /// Internal layout (GRID). Independent of position, Z-order, lock and
    /// minimized state; kept as-is while minimized.
    pub grid: GridConfig,
    /// Cell occupancy (items arrive in V0.3).
    pub slots: Slots,
}

impl Container {
    pub fn new(id: ContainerId, title: impl Into<String>, rect: Rect) -> Self {
        Self {
            id,
            title: title.into(),
            rect,
            expanded_height: rect.height,
            minimized: false,
            locked: false,
            grid: GridConfig::default(),
            slots: Slots::new(),
        }
    }

    /// Set the GRID configuration. In Auto Resize mode the container's
    /// expanded size follows the grid (`title_bar_height` and `dpi` are those
    /// of its current monitor); position never changes. When minimized, only
    /// the width and the remembered expanded height are updated, so the
    /// container stays collapsed. In Fixed Size mode the rectangle is kept.
    /// Returns `true` if the rectangle changed.
    #[allow(dead_code)] // TODO(V0.2 UI): called by the GRID picker.
    pub fn apply_grid(&mut self, grid: GridConfig, title_bar_height: i32, dpi: u32) -> bool {
        self.grid = grid;
        if !grid.auto_resize {
            return false;
        }
        let (w, h) = grid.auto_content_size(dpi);
        let before = (self.rect, self.expanded_height);
        self.rect.width = w;
        self.expanded_height = title_bar_height + h;
        if !self.minimized {
            self.rect.height = self.expanded_height;
        }
        before != (self.rect, self.expanded_height)
    }

    /// Collapse to the title bar. Position and width are kept; the expanded
    /// height is remembered. Returns `false` if already minimized.
    pub fn minimize(&mut self, title_bar_height: i32) -> bool {
        if self.minimized {
            return false;
        }
        self.expanded_height = self.rect.height;
        self.rect.height = title_bar_height;
        self.minimized = true;
        true
    }

    /// Restore the previously remembered height. Returns `false` if already expanded.
    pub fn restore(&mut self) -> bool {
        if !self.minimized {
            return false;
        }
        self.rect.height = self.expanded_height;
        self.minimized = false;
        true
    }

    pub fn toggle_minimized(&mut self, title_bar_height: i32) {
        if self.minimized {
            self.restore();
        } else {
            self.minimize(title_bar_height);
        }
    }

    /// Record a rectangle reported by the window system (move / resize).
    pub fn set_rect_from_window(&mut self, rect: Rect) {
        self.rect = rect;
        if !self.minimized {
            self.expanded_height = rect.height;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn minimize_keeps_position_and_width_and_remembers_height() {
        let mut c = Container::new(1, "t", Rect::new(10, 20, 300, 250));
        assert!(c.minimize(28));
        assert_eq!(c.rect, Rect::new(10, 20, 300, 28));
        assert_eq!(c.expanded_height, 250);
        assert!(!c.minimize(28), "second minimize is a no-op");
        assert!(c.restore());
        assert_eq!(c.rect, Rect::new(10, 20, 300, 250));
        assert!(!c.restore());
    }

    #[test]
    fn auto_resize_grid_sets_size_but_never_position() {
        let mut c = Container::new(1, "t", Rect::new(70, 80, 300, 250));
        let g = GridConfig::new(4, 3, true).unwrap();
        assert!(c.apply_grid(g, 30, 96));
        assert_eq!(c.rect, Rect::new(70, 80, 336, 30 + 292));
        assert!(!c.apply_grid(g, 30, 96), "same grid: no change");
        assert_eq!(c.grid, g);
    }

    #[test]
    fn fixed_size_grid_keeps_the_rectangle() {
        let mut c = Container::new(1, "t", Rect::new(0, 0, 300, 250));
        assert!(!c.apply_grid(GridConfig::new(8, 8, false).unwrap(), 30, 96));
        assert_eq!(c.rect, Rect::new(0, 0, 300, 250));
        assert_eq!(c.grid.size().capacity(), 64);
    }

    #[test]
    fn grid_change_while_minimized_stays_minimized_and_restores_to_grid() {
        let mut c = Container::new(1, "t", Rect::new(0, 0, 300, 250));
        c.minimize(30);
        c.apply_grid(GridConfig::new(2, 2, true).unwrap(), 30, 96);
        assert!(c.minimized);
        assert_eq!(c.rect.height, 30);
        c.restore();
        let (w, h) = GridConfig::new(2, 2, true).unwrap().auto_content_size(96);
        assert_eq!((c.rect.width, c.rect.height), (w, 30 + h));
    }

    #[test]
    fn minimize_restore_preserves_grid_and_slots_exactly() {
        let mut c = Container::new(1, "t", Rect::new(0, 0, 300, 250));
        c.apply_grid(GridConfig::new(5, 2, false).unwrap(), 30, 96);
        c.slots.place(7, 42);
        let (grid, slots) = (c.grid, c.slots.clone());
        c.minimize(30);
        c.restore();
        assert_eq!((c.grid, &c.slots), (grid, &slots));
    }

    #[test]
    fn auto_resize_respects_dpi() {
        let mut a = Container::new(1, "t", Rect::new(0, 0, 10, 10));
        let mut b = a.clone();
        let g = GridConfig::new(3, 3, true).unwrap();
        a.apply_grid(g, 30, 96);
        b.apply_grid(g, 60, 192);
        assert_eq!(b.rect.width, a.rect.width * 2);
        assert_eq!(b.rect.height, a.rect.height * 2);
    }

    #[test]
    fn moving_while_minimized_does_not_lose_expanded_height() {
        let mut c = Container::new(1, "t", Rect::new(0, 0, 200, 200));
        c.minimize(30);
        c.set_rect_from_window(Rect::new(500, 400, 200, 30));
        c.restore();
        assert_eq!(c.rect, Rect::new(500, 400, 200, 200));
    }

    #[test]
    fn resize_while_expanded_updates_expanded_height() {
        let mut c = Container::new(1, "t", Rect::new(0, 0, 200, 200));
        c.set_rect_from_window(Rect::new(0, 0, 260, 340));
        c.toggle_minimized(30);
        c.toggle_minimized(30);
        assert_eq!(c.rect.height, 340);
    }

    #[test]
    fn lock_is_independent_from_minimize() {
        let mut c = Container::new(1, "t", Rect::new(0, 0, 200, 200));
        c.locked = true;
        c.minimize(30);
        assert!(c.locked && c.minimized);
        c.restore();
        assert!(c.locked && !c.minimized);
    }
}
