//! Pure data model of a container. No Win32 here, so it is unit-testable.
//!
//! Three independent properties, as required by the specification:
//! * expanded / minimized (`minimized`)
//! * locked / unlocked (`locked`)
//! * position in the stacking order (owned by `ContainerManager::z_order`)
//!
//! The GRID (internal layout) is a fourth, independent property.

use super::grid::GridConfig;
use super::item::{Item, ItemId};
use super::slots::Slots;
use super::style::Style;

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

    /// `other` lies entirely inside this rectangle.
    #[cfg(test)]
    pub const fn contains_rect(&self, other: Rect) -> bool {
        other.x >= self.x
            && other.y >= self.y
            && other.right() <= self.right()
            && other.bottom() <= self.bottom()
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
    /// Cell occupancy: which item sits in which cell.
    pub slots: Slots,
    pub style: Style,
    /// Items referenced by `slots` (order is given by `slots`).
    pub items: Vec<Item>,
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
            style: Style::default(),
            items: Vec::new(),
        }
    }

    pub fn item(&self, id: ItemId) -> Option<&Item> {
        self.items.iter().find(|i| i.id == id)
    }

    pub fn item_mut(&mut self, id: ItemId) -> Option<&mut Item> {
        self.items.iter_mut().find(|i| i.id == id)
    }

    /// Add items starting at slot `at` (or the first free slots when `None`).
    /// Occupied target cells push their content further: nothing is lost.
    pub fn add_items(&mut self, items: Vec<Item>, at: Option<usize>) {
        for (n, item) in items.into_iter().enumerate() {
            let id = item.id;
            self.items.push(item);
            match at {
                Some(start) => self.slots.insert(start + n, id),
                None => {
                    self.slots.push(id);
                }
            }
        }
    }

    /// Detach an item (slot left empty). The original file is not touched.
    pub fn take_item(&mut self, id: ItemId) -> Option<Item> {
        let idx = self.items.iter().position(|i| i.id == id)?;
        if let Some(slot) = self.slots.position(id) {
            self.slots.take(slot);
        }
        Some(self.items.remove(idx))
    }

    /// Drop items whose id is missing from `slots` and slots pointing to
    /// unknown items (repairs inconsistent persisted data).
    pub fn repair(&mut self) {
        let known: std::collections::HashSet<ItemId> = self.items.iter().map(|i| i.id).collect();
        for idx in 0..self.slots.used_len() {
            if let Some(id) = self.slots.get(idx) {
                if !known.contains(&id) {
                    self.slots.take(idx);
                }
            }
        }
        let orphans: Vec<ItemId> = self
            .items
            .iter()
            .map(|i| i.id)
            .filter(|id| self.slots.position(*id).is_none())
            .collect();
        for id in orphans {
            self.slots.push(id);
        }
    }

    /// Set the GRID configuration. In Auto Resize mode the container's
    /// expanded size follows the grid (`title_bar_height` and `dpi` are those
    /// of its current monitor); position never changes. When minimized, only
    /// the width and the remembered expanded height are updated, so the
    /// container stays collapsed. In Fixed Size mode the rectangle is kept.
    /// `chrome_w` / `chrome_h` are the window pixels around the grid content
    /// (title bar, borders, shadow margin). Returns `true` if the rectangle changed.
    pub fn apply_grid(&mut self, grid: GridConfig, chrome_w: i32, chrome_h: i32, dpi: u32) -> bool {
        self.grid = grid;
        if !grid.auto_resize {
            return false;
        }
        let (w, h) = grid.auto_content_size(dpi);
        let before = (self.rect, self.expanded_height);
        self.rect.width = chrome_w + w;
        self.expanded_height = chrome_h + h;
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
        assert!(c.apply_grid(g, 0, 30, 96));
        assert_eq!(c.rect, Rect::new(70, 80, 336, 30 + 292));
        assert!(!c.apply_grid(g, 0, 30, 96), "same grid: no change");
        assert_eq!(c.grid, g);
    }

    #[test]
    fn fixed_size_grid_keeps_the_rectangle() {
        let mut c = Container::new(1, "t", Rect::new(0, 0, 300, 250));
        assert!(!c.apply_grid(GridConfig::new(8, 8, false).unwrap(), 0, 30, 96));
        assert_eq!(c.rect, Rect::new(0, 0, 300, 250));
        assert_eq!(c.grid.size().capacity(), 64);
    }

    #[test]
    fn grid_change_while_minimized_stays_minimized_and_restores_to_grid() {
        let mut c = Container::new(1, "t", Rect::new(0, 0, 300, 250));
        c.minimize(30);
        c.apply_grid(GridConfig::new(2, 2, true).unwrap(), 0, 30, 96);
        assert!(c.minimized);
        assert_eq!(c.rect.height, 30);
        c.restore();
        let (w, h) = GridConfig::new(2, 2, true).unwrap().auto_content_size(96);
        assert_eq!((c.rect.width, c.rect.height), (w, 30 + h));
    }

    #[test]
    fn minimize_restore_preserves_grid_and_slots_exactly() {
        let mut c = Container::new(1, "t", Rect::new(0, 0, 300, 250));
        c.apply_grid(GridConfig::new(5, 2, false).unwrap(), 0, 30, 96);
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
        a.apply_grid(g, 0, 30, 96);
        b.apply_grid(g, 0, 60, 192);
        assert_eq!(b.rect.width, a.rect.width * 2);
        assert_eq!(b.rect.height, a.rect.height * 2);
    }

    #[test]
    fn chrome_is_added_around_auto_grid() {
        let mut c = Container::new(1, "t", Rect::new(5, 5, 10, 10));
        let g = GridConfig::new(4, 3, true).unwrap();
        c.apply_grid(g, 20, 50, 96);
        assert_eq!((c.rect.width, c.rect.height), (20 + 336, 50 + 292));
    }

    #[test]
    fn items_add_insert_take_and_repair() {
        let mut c = Container::new(1, "t", Rect::new(0, 0, 10, 10));
        let mk = |id| Item::new(id, format!(r"C:\x\{id}.lnk"), false, None);
        c.add_items(vec![mk(1), mk(2)], None);
        c.add_items(vec![mk(3)], Some(0));
        assert_eq!(c.slots.items().collect::<Vec<_>>(), vec![3, 1, 2]);
        let taken = c.take_item(1).unwrap();
        assert_eq!(taken.id, 1);
        assert_eq!(c.slots.get(1), None, "cell left empty");
        assert!(c.item(1).is_none());
        // Corrupt data: an item without slot and a slot without item.
        c.items.push(mk(9));
        c.slots.place(5, 77);
        c.repair();
        assert!(c.slots.position(9).is_some());
        assert!(c.slots.position(77).is_none());
        assert_eq!(c.items.len(), c.slots.item_count());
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
