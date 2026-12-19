//! Drag feedback and internal drag of items between cells and containers.
//!
//! Two sources feed the same feedback (`View::drop`):
//! - OLE drops from the desktop, rs-desktop, Explorer or any application
//!   (`shell::dragdrop`), which call [`drop_over`] / [`drop_leave`];
//! - internal drags of NEST items, handled here with mouse capture: past the
//!   system drag threshold the pressed item (or the whole selection) follows
//!   the pointer; releasing it over a container cell moves (or swaps) it.
//!
//! A minimized container hovered for [`EXPAND_DELAY_MS`] is expanded
//! temporarily, and minimized again when the drag leaves or ends.

use windows::Win32::Foundation::{HWND, POINT, RECT};
use windows::Win32::UI::Input::KeyboardAndMouse::ReleaseCapture;
use windows::Win32::UI::WindowsAndMessaging::{
    GetAncestor, GetSystemMetrics, GetWindowRect, KillTimer, LoadCursorW, SetCursor, SetTimer,
    WindowFromPoint, GA_ROOT, IDC_ARROW, IDC_NO, SM_CXDRAG, SM_CYDRAG,
};

use super::{with_app, Action, App};
use crate::container::item::ItemId;
use crate::container::model::ContainerId;
use crate::render::draw::{DropFeedback, Part};

/// Timer id (per container window) for the hover-to-expand delay.
pub const EXPAND_TIMER: usize = 0x4E01;
pub const EXPAND_DELAY_MS: u32 = 700;

pub struct InternalDrag {
    pub source: ContainerId,
    pub items: Vec<ItemId>,
    pub active: bool,
    /// Container currently under the pointer.
    pub target: Option<ContainerId>,
}

fn window_origin(hwnd: HWND) -> (i32, i32) {
    let mut r = RECT::default();
    unsafe {
        let _ = GetWindowRect(hwnd, &mut r);
    }
    (r.left, r.top)
}

impl App {
    fn container_of_hwnd(&self, hwnd: HWND) -> Option<ContainerId> {
        self.views
            .iter()
            .find(|(_, v)| v.hwnd == hwnd)
            .map(|(id, _)| *id)
    }

    /// Container visible under a screen point (other windows hide them).
    fn container_at_screen(&self, x: i32, y: i32) -> Option<ContainerId> {
        let hwnd = unsafe { WindowFromPoint(POINT { x, y }) };
        if hwnd.is_invalid() {
            return None;
        }
        let root = unsafe { GetAncestor(hwnd, GA_ROOT) };
        self.container_of_hwnd(root)
            .or_else(|| self.container_of_hwnd(hwnd))
    }

    /// Show drop feedback on `id` (slot under the window point, allowed or
    /// not); start the hover-to-expand timer on a minimized container.
    pub(super) fn set_drop_feedback(
        &mut self,
        id: ContainerId,
        local: Option<(i32, i32)>,
        allowed: bool,
    ) {
        let slot = local.and_then(|(x, y)| self.slot_at(id, x, y));
        let minimized = self.manager.get(id).is_some_and(|c| c.minimized);
        let Some(v) = self.views.get_mut(&id) else {
            return;
        };
        let feedback = Some(DropFeedback { slot, allowed });
        if v.drop.is_none() && minimized && allowed {
            unsafe {
                SetTimer(v.hwnd, EXPAND_TIMER, EXPAND_DELAY_MS, None);
            }
        }
        if v.drop != feedback {
            v.drop = feedback;
            crate::container::window::request_render(v.hwnd);
        }
    }

    /// Remove drop feedback; collapse a temporarily expanded container.
    pub(super) fn clear_drop_feedback(&mut self, id: ContainerId) {
        let Some(v) = self.views.get_mut(&id) else {
            return;
        };
        unsafe {
            let _ = KillTimer(v.hwnd, EXPAND_TIMER);
        }
        let had = v.drop.take().is_some();
        let temp = std::mem::replace(&mut v.temp_expanded, false);
        if had {
            crate::container::window::request_render(v.hwnd);
        }
        if temp {
            self.set_minimized(id, Some(true));
            tracing::info!("container {id}: temporary expansion ended");
        }
    }

    /// Hover-to-expand timer fired.
    pub(super) fn expand_timer(&mut self, id: ContainerId) {
        let Some(v) = self.views.get(&id) else { return };
        unsafe {
            let _ = KillTimer(v.hwnd, EXPAND_TIMER);
        }
        let hovering = v.drop.is_some();
        if hovering && self.manager.get(id).is_some_and(|c| c.minimized) {
            self.set_minimized(id, Some(false));
            if let Some(v) = self.views.get_mut(&id) {
                v.temp_expanded = true;
            }
            tracing::info!("container {id}: expanded temporarily by a drag");
        }
    }

    // --- internal drag --------------------------------------------------------

    /// Mouse moved on the container that has the capture. Returns true when
    /// an internal drag is (now) in progress.
    pub(super) fn drag_move(&mut self, id: ContainerId, x: i32, y: i32) -> bool {
        if self.drag.as_ref().is_some_and(|d| d.active) {
            let hwnd = match self.views.get(&id) {
                Some(v) => v.hwnd,
                None => return true,
            };
            let (ox, oy) = window_origin(hwnd);
            let (sx, sy) = (ox + x, oy + y);
            let target = self.container_at_screen(sx, sy).map(|t| {
                let (tx, ty) = self.views.get(&t).map_or((0, 0), |v| window_origin(v.hwnd));
                (t, sx - tx, sy - ty)
            });
            let over_nothing = target.is_none();
            self.drag_over(target);
            if over_nothing
                && self.desktop_layer
                && self.drag_has_desktop_items()
                && crate::desktop::engine::layer_at(sx, sy)
            {
                unsafe {
                    if let Ok(c) = LoadCursorW(None, IDC_ARROW) {
                        SetCursor(c);
                    }
                }
            }
            return true;
        }
        // Not dragging yet: start past the system threshold.
        let Some(v) = self.views.get(&id) else {
            return false;
        };
        let (Some((px, py)), Some(Part::Cell(idx))) = (v.press_point, v.pressed) else {
            return false;
        };
        let (dx, dy) = unsafe { (GetSystemMetrics(SM_CXDRAG), GetSystemMetrics(SM_CYDRAG)) };
        if (x - px).abs() <= dx.max(2) && (y - py).abs() <= dy.max(2) {
            return false;
        }
        let Some(item) = self.manager.get(id).and_then(|c| c.slots.get(idx)) else {
            return false;
        };
        self.drag_start(id, item);
        self.drag_move(id, x, y)
    }

    /// Begin dragging `item` (and the rest of the selection if it is part of it).
    pub(super) fn drag_start(&mut self, id: ContainerId, item: ItemId) {
        let Some(c) = self.manager.get(id) else {
            return;
        };
        let v = self.views.get_mut(&id);
        let items: Vec<ItemId> = match v {
            Some(v) if v.selection.contains(&item) && v.selection.len() > 1 => {
                // Keep the visual (slot) order.
                c.slots
                    .items()
                    .filter(|i| v.selection.contains(i))
                    .collect()
            }
            _ => vec![item],
        };
        if let Some(v) = self.views.get_mut(&id) {
            v.pressed = None;
            v.press_point = None;
            crate::container::window::request_render(v.hwnd);
        }
        tracing::info!(
            "internal drag of {} item(s) from container {id}",
            items.len()
        );
        self.drag = Some(InternalDrag {
            source: id,
            items,
            active: true,
            target: None,
        });
    }

    /// Pointer over `target` (container, window x, y) or over nothing.
    pub(super) fn drag_over(&mut self, target: Option<(ContainerId, i32, i32)>) {
        let previous = self.drag.as_ref().and_then(|d| d.target);
        let new = target.map(|t| t.0);
        if previous != new {
            if let Some(p) = previous {
                self.clear_drop_feedback(p);
            }
        }
        if let Some(d) = self.drag.as_mut() {
            d.target = new;
        }
        if let Some((t, x, y)) = target {
            self.set_drop_feedback(t, Some((x, y)), true);
        }
        unsafe {
            let cursor = if target.is_some() { IDC_ARROW } else { IDC_NO };
            if let Ok(c) = LoadCursorW(None, cursor) {
                SetCursor(c);
            }
        }
    }

    /// Button released: drop on the target cell (move or swap).
    pub(super) fn drag_finish(&mut self, id: ContainerId, x: i32, y: i32) -> Option<Action> {
        let drag = self.drag.as_ref().filter(|d| d.active)?;
        let target = drag.target;
        if target.is_none() && self.desktop_layer {
            // Released over the NEST desktop layer: desktop items leave the
            // container and appear there (visual only, no file moves).
            let (ox, oy) = self
                .views
                .get(&id)
                .map_or((0, 0), |v| window_origin(v.hwnd));
            let (sx, sy) = (ox + x, oy + y);
            if crate::desktop::engine::layer_at(sx, sy) {
                let (src, items) = (drag.source, drag.items.clone());
                if self.items_to_desktop(src, &items, sx, sy) > 0 {
                    self.drag = None;
                    unsafe {
                        let _ = ReleaseCapture();
                    }
                    return None;
                }
            }
        }
        let slot =
            target.and_then(|t| self.views.get(&t).and_then(|v| v.drop).and_then(|f| f.slot));
        self.drag_drop(target, slot);
        unsafe {
            let _ = ReleaseCapture();
        }
        None
    }

    /// Complete the current drag on `target` at `slot` (end of the grid if
    /// `None`); without target nothing changes.
    pub(super) fn drag_drop(&mut self, target: Option<ContainerId>, slot: Option<usize>) -> usize {
        let Some(drag) = self.drag.take() else {
            return 0;
        };
        if let Some(t) = drag.target {
            self.clear_drop_feedback(t);
        }
        let Some(dst) = target else {
            tracing::info!("internal drag cancelled (no container under the pointer)");
            self.request_render(drag.source);
            return 0;
        };
        let at = slot.unwrap_or_else(|| self.manager.get(dst).map_or(0, |c| c.slots.used_len()));
        let moved = self.manager.move_items(&drag.items, dst, at);
        tracing::info!(
            "{moved} item(s) moved from container {} to container {dst} at slot {at}",
            drag.source
        );
        if let Some(v) = self.views.get_mut(&drag.source) {
            v.selection.clear();
        }
        if let Some(v) = self.views.get_mut(&dst) {
            v.selection = drag.items.iter().copied().collect();
        }
        if drag.source != dst {
            self.update(drag.source, |_| {});
        }
        self.update(dst, |_| {});
        moved
    }

    fn drag_has_desktop_items(&self) -> bool {
        let Some(d) = self.drag.as_ref() else {
            return false;
        };
        let Some(c) = self.manager.get(d.source) else {
            return false;
        };
        d.items
            .iter()
            .filter_map(|i| c.item(*i))
            .any(|it| crate::desktop::engine::is_desktop_item(&it.target))
    }

    /// Container items put on the NEST desktop layer at a screen point: the
    /// ones that are desktop items leave the container (visual only: the
    /// files stay where they are) and their icons appear at that point.
    pub(super) fn items_to_desktop(
        &mut self,
        src: ContainerId,
        items: &[ItemId],
        x: i32,
        y: i32,
    ) -> usize {
        let Some(c) = self.manager.get(src) else {
            return 0;
        };
        let ours: Vec<(ItemId, String)> = items
            .iter()
            .filter_map(|i| c.item(*i).map(|it| (*i, it.target.clone())))
            .filter(|(_, t)| crate::desktop::engine::is_desktop_item(t))
            .collect();
        if ours.is_empty() {
            return 0;
        }
        let targets: Vec<String> = ours.iter().map(|o| o.1.clone()).collect();
        crate::desktop::engine::put_at(&targets, x, y);
        let mut removed = Vec::new();
        if let Some(c) = self.manager.get_mut(src) {
            for (i, _) in &ours {
                if let Some(it) = c.take_item(*i) {
                    removed.push(it);
                }
            }
        }
        for item in &removed {
            crate::shell::organize::restore_quietly(item);
            tracing::info!(
                "item {:?} taken from container {src} to the NEST desktop (original untouched)",
                item.target
            );
        }
        if let Some(v) = self.views.get_mut(&src) {
            v.selection.clear();
        }
        self.update(src, |_| {});
        removed.len()
    }
    pub(super) fn drag_cancel(&mut self) {
        if let Some(drag) = self.drag.take() {
            if let Some(t) = drag.target {
                self.clear_drop_feedback(t);
            }
            self.request_render(drag.source);
        }
    }
}

// --- entry points for the OLE drop target ---------------------------------------

/// Window-relative point of a screen point for a container.
fn local_point(app: &App, id: ContainerId, x: i32, y: i32) -> Option<(i32, i32)> {
    let v = app.views.get(&id)?;
    let (ox, oy) = window_origin(v.hwnd);
    Some((x - ox, y - oy))
}

/// External drag over a container (screen coordinates).
pub fn drop_over(id: ContainerId, x: i32, y: i32, allowed: bool) {
    with_app(|app| {
        let local = local_point(app, id, x, y);
        app.set_drop_feedback(id, local, allowed);
    });
}

/// Slot under a screen point, for the drop position.
pub fn drop_slot(id: ContainerId, x: i32, y: i32) -> Option<usize> {
    with_app(|app| {
        let (lx, ly) = local_point(app, id, x, y)?;
        app.slot_at(id, lx, ly)
    })
    .flatten()
}

pub fn drop_leave(id: ContainerId) {
    with_app(|app| app.clear_drop_feedback(id));
}

/// WM_TIMER on a container window.
pub fn on_timer(id: ContainerId, timer: usize) {
    if timer == EXPAND_TIMER {
        with_app(|app| app.expand_timer(id));
    }
}
