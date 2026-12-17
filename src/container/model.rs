//! Pure data model of a container. No Win32 here, so it is unit-testable.
//!
//! Three independent properties, as required by the specification:
//! * expanded / minimized (`minimized`)
//! * locked / unlocked (`locked`)
//! * position in the stacking order (owned by `ContainerManager::z_order`)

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
        }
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
