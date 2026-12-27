//! Containers for screen readers and the keyboard (LOT 6).
//!
//! * UI Automation: a container is a list named after its title; each item
//!   is a list item with its name, type (Dossier, Fichier, Application…),
//!   bounds, position in the list, selection, keyboard focus, Invoke (open)
//!   and SelectionItem (select, add to / remove from the selection).
//! * Keyboard: containers are never activated by a click (D1). They get the
//!   keyboard when a screen reader moves the focus to one of their items,
//!   or with F6 from the NEST desktop (F6 / Shift+F6 go from container to
//!   container, then back to the desktop). Arrows move the focus (Shift
//!   extends the selection, Ctrl moves it alone), Home / End, Space and
//!   Ctrl+Space select, Ctrl+A selects all, Enter opens, Shift+F10 or the
//!   Menu key opens the item menu at the item, Escape gives the keyboard
//!   back to the desktop.
//!
//! Nothing here changes a file, the Z-order or a container's place.

use std::collections::HashSet;

use windows::Win32::Foundation::HWND;
use windows::Win32::UI::Accessibility::{
    UIA_ListControlTypeId, UIA_ListItemControlTypeId, UIA_CONTROLTYPE_ID,
};
use windows::Win32::UI::Input::KeyboardAndMouse::{
    SetFocus, VIRTUAL_KEY, VK_A, VK_APPS, VK_DOWN, VK_END, VK_ESCAPE, VK_F10, VK_F6, VK_HOME,
    VK_LEFT, VK_RETURN, VK_RIGHT, VK_SPACE, VK_UP,
};
use windows::Win32::UI::WindowsAndMessaging::SetForegroundWindow;

use super::{perform, with_app, Action, App};
use crate::container::geometry::geometry;
use crate::container::item::ItemId;
use crate::container::model::ContainerId;
use crate::container::window as cwin;
use crate::render::design::metrics::RectF;
use crate::ui::uia;

pub static CONTAINER_UIA: uia::Source = uia::Source {
    nodes: uia_nodes,
    act: uia_act,
    root: Some(uia_root),
};

/// Keyboard move inside a grid of `columns` columns where `occupied[i]`
/// tells whether slot `i` holds an item. Returns the new focused slot
/// (only slots that hold an item), or `None` when there is none.
pub fn next_slot(
    occupied: &[bool],
    columns: usize,
    current: Option<usize>,
    key: Move,
) -> Option<usize> {
    let items: Vec<usize> = (0..occupied.len()).filter(|i| occupied[*i]).collect();
    let (first, last) = (*items.first()?, *items.last()?);
    let Some(cur) = current.filter(|c| occupied.get(*c) == Some(&true)) else {
        return Some(first);
    };
    let cols = columns.max(1);
    Some(match key {
        Move::Home => first,
        Move::End => last,
        Move::Left => items
            .iter()
            .rev()
            .copied()
            .find(|i| *i < cur)
            .unwrap_or(cur),
        Move::Right => items.iter().copied().find(|i| *i > cur).unwrap_or(cur),
        Move::Up => {
            // Same column first, else the nearest item above.
            let mut i = cur;
            loop {
                if i < cols {
                    break items
                        .iter()
                        .rev()
                        .copied()
                        .find(|j| *j < cur)
                        .unwrap_or(cur);
                }
                i -= cols;
                if occupied[i] {
                    break i;
                }
            }
        }
        Move::Down => {
            let mut i = cur;
            loop {
                i += cols;
                if i >= occupied.len() {
                    break items.iter().copied().find(|j| *j > cur).unwrap_or(cur);
                }
                if occupied[i] {
                    break i;
                }
            }
        }
    })
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Move {
    Left,
    Right,
    Up,
    Down,
    Home,
    End,
}

impl App {
    fn id_of_hwnd(&self, hwnd: HWND) -> Option<ContainerId> {
        self.views
            .iter()
            .find(|(_, v)| v.hwnd == hwnd)
            .map(|(id, _)| *id)
    }

    /// Cell of a slot in window pixels, and whether it is scrolled out.
    fn cell_of(&self, id: ContainerId, slot: usize) -> Option<(RectF, bool)> {
        let c = self.manager.get(id)?;
        let v = self.views.get(&id)?;
        let m = cwin::metrics(v.hwnd);
        let (w, h) = cwin::window_size(v.hwnd);
        let geo = geometry(w, h, &m, &c.style);
        let l = c.grid.layout(
            (geo.viewport.width(), geo.viewport.height()),
            m.dpi,
            c.slots.used_len(),
        );
        let (cx, cy) = l.cell_origin(slot);
        let x = (geo.viewport.left + cx) as f32;
        let y = (geo.viewport.top + cy - v.scroll_y) as f32;
        let r = RectF::new(x, y, x + l.cell_w as f32, y + l.cell_h as f32);
        let off = r.bottom <= geo.viewport.top as f32 || r.top >= geo.viewport.bottom as f32;
        Some((r, off))
    }

    fn uia_nodes(&self, hwnd: HWND) -> Vec<uia::Node> {
        let Some(id) = self.id_of_hwnd(hwnd) else {
            return Vec::new();
        };
        let (Some(c), Some(v)) = (self.manager.get(id), self.views.get(&id)) else {
            return Vec::new();
        };
        if c.minimized {
            return Vec::new();
        }
        (0..c.slots.used_len())
            .filter_map(|slot| {
                let item = c.item(c.slots.get(slot)?)?;
                let (rect, offscreen) = self.cell_of(id, slot)?;
                Some(uia::Node {
                    key: slot as i32,
                    id: format!("container-{id}-item-{}", item.id),
                    name: item.display_name().to_string(),
                    help: if item.missing {
                        format!("Introuvable : {}", item.target)
                    } else {
                        item.target.clone()
                    },
                    control: UIA_ListItemControlTypeId,
                    rect,
                    focusable: true,
                    focused: v.has_focus && v.focus_slot == Some(slot),
                    enabled: true,
                    kind: uia::Kind::Item {
                        selected: v.selection.contains(&item.id),
                        item_type: item.kind.label().to_string(),
                        offscreen,
                    },
                })
            })
            .collect()
    }

    /// Keep the focused cell visible (scroll).
    fn scroll_into_view(&mut self, id: ContainerId, slot: usize) {
        let Some((r, _)) = self.cell_of(id, slot) else {
            return;
        };
        let Some(c) = self.manager.get(id) else {
            return;
        };
        let Some(v) = self.views.get(&id) else { return };
        let m = cwin::metrics(v.hwnd);
        let (w, h) = cwin::window_size(v.hwnd);
        let vp = geometry(w, h, &m, &c.style).viewport;
        let v = self.views.get_mut(&id).expect("view");
        if r.top < vp.top as f32 {
            v.scroll_y -= (vp.top as f32 - r.top).ceil() as i32;
        } else if r.bottom > vp.bottom as f32 {
            v.scroll_y += (r.bottom - vp.bottom as f32).ceil() as i32;
        }
        v.scroll_y = v.scroll_y.max(0);
    }

    /// Move the keyboard focus to `slot`; `select`: replace the selection
    /// with it, `extend`: add it.
    fn focus_slot(&mut self, id: ContainerId, slot: usize, select: bool, extend: bool) {
        let item = self.manager.get(id).and_then(|c| c.slots.get(slot));
        if let Some(v) = self.views.get_mut(&id) {
            v.focus_slot = Some(slot);
            if let Some(item) = item {
                if select {
                    v.selection.clear();
                    v.selection.insert(item);
                } else if extend {
                    v.selection.insert(item);
                }
            }
        }
        self.scroll_into_view(id, slot);
        self.request_render(id);
    }

    /// Key pressed on a focused container. Returns an action to run once
    /// the state is released.
    fn container_key(
        &mut self,
        id: ContainerId,
        vk: VIRTUAL_KEY,
        ctrl: bool,
        shift: bool,
    ) -> KeyResult {
        let Some(c) = self.manager.get(id) else {
            return KeyResult::None;
        };
        let occupied: Vec<bool> = (0..c.slots.used_len())
            .map(|i| c.slots.get(i).is_some())
            .collect();
        let columns = self
            .views
            .get(&id)
            .map(|v| {
                let m = cwin::metrics(v.hwnd);
                let (w, h) = cwin::window_size(v.hwnd);
                let geo = geometry(w, h, &m, &c.style);
                c.grid
                    .layout(
                        (geo.viewport.width(), geo.viewport.height()),
                        m.dpi,
                        c.slots.used_len(),
                    )
                    .columns as usize
            })
            .unwrap_or(1);
        let current = self.views.get(&id).and_then(|v| v.focus_slot);
        let mv = match vk {
            VK_LEFT => Some(Move::Left),
            VK_RIGHT => Some(Move::Right),
            VK_UP => Some(Move::Up),
            VK_DOWN => Some(Move::Down),
            VK_HOME => Some(Move::Home),
            VK_END => Some(Move::End),
            _ => None,
        };
        if let Some(mv) = mv {
            if let Some(s) = next_slot(&occupied, columns, current, mv) {
                self.focus_slot(id, s, !ctrl && !shift, shift);
                return KeyResult::Focused(s);
            }
            return KeyResult::None;
        }
        let focus_item = current.and_then(|s| self.manager.get(id).and_then(|c| c.slots.get(s)));
        match vk {
            VK_SPACE => {
                let (Some(s), Some(item)) = (current, focus_item) else {
                    return KeyResult::None;
                };
                if let Some(v) = self.views.get_mut(&id) {
                    if ctrl {
                        if !v.selection.remove(&item) {
                            v.selection.insert(item);
                        }
                    } else {
                        v.selection.clear();
                        v.selection.insert(item);
                    }
                }
                self.request_render(id);
                KeyResult::Selected(s)
            }
            VK_A if ctrl => {
                let all: HashSet<ItemId> = self
                    .manager
                    .get(id)
                    .map(|c| c.slots.items().collect())
                    .unwrap_or_default();
                if let Some(v) = self.views.get_mut(&id) {
                    v.selection = all;
                }
                self.request_render(id);
                KeyResult::None
            }
            VK_RETURN => {
                let mut items: Vec<ItemId> = self
                    .views
                    .get(&id)
                    .map(|v| {
                        self.manager
                            .get(id)
                            .map(|c| {
                                c.slots
                                    .items()
                                    .filter(|i| v.selection.contains(i))
                                    .collect()
                            })
                            .unwrap_or_default()
                    })
                    .unwrap_or_default();
                if items.is_empty() {
                    items.extend(focus_item);
                }
                KeyResult::Open(items)
            }
            VK_APPS => self.keyboard_menu(id, current, focus_item),
            VK_F10 if shift => self.keyboard_menu(id, current, focus_item),
            VK_F6 => KeyResult::NextPane {
                from: Some(id),
                back: shift,
            },
            VK_ESCAPE => KeyResult::ToDesktop,
            _ => KeyResult::None,
        }
    }

    fn keyboard_menu(
        &mut self,
        id: ContainerId,
        slot: Option<usize>,
        item: Option<ItemId>,
    ) -> KeyResult {
        let v = self.views.get(&id);
        let point = |r: RectF| {
            let mut wr = windows::Win32::Foundation::RECT::default();
            if let Some(v) = v {
                unsafe {
                    let _ = windows::Win32::UI::WindowsAndMessaging::GetWindowRect(v.hwnd, &mut wr);
                }
            }
            (
                wr.left + ((r.left + r.right) / 2.0) as i32,
                wr.top + ((r.top + r.bottom) / 2.0) as i32,
            )
        };
        let at = slot
            .and_then(|s| self.cell_of(id, s))
            .map(|(r, _)| point(r));
        match item {
            Some(item) => {
                if let Some(v) = self.views.get_mut(&id) {
                    if !v.selection.contains(&item) {
                        v.selection.clear();
                        v.selection.insert(item);
                    }
                }
                KeyResult::Menu(Action::ItemMenu(id, item), at)
            }
            None => KeyResult::Menu(Action::ContainerMenu(id, None), at),
        }
    }

    /// Containers front to back, visible ones only.
    fn keyboard_order(&self) -> Vec<ContainerId> {
        self.manager
            .z_order()
            .iter()
            .copied()
            .filter(|id| self.views.contains_key(id))
            .collect()
    }
}

enum KeyResult {
    None,
    Focused(usize),
    Selected(usize),
    Open(Vec<ItemId>),
    Menu(Action, Option<(i32, i32)>),
    NextPane {
        from: Option<ContainerId>,
        back: bool,
    },
    ToDesktop,
}

fn uia_nodes(hwnd: HWND) -> Vec<uia::Node> {
    with_app(|app| app.uia_nodes(hwnd)).unwrap_or_default()
}

fn uia_root(hwnd: HWND) -> (String, UIA_CONTROLTYPE_ID) {
    let title = with_app(|app| {
        app.id_of_hwnd(hwnd)
            .and_then(|id| app.manager.get(id))
            .map(|c| c.title.clone())
    })
    .flatten()
    .unwrap_or_default();
    (format!("Container {title}"), UIA_ListControlTypeId)
}

fn uia_act(hwnd: HWND, key: i32, act: uia::Act) {
    let slot = key.max(0) as usize;
    let Some((id, item)) = with_app(|app| {
        let id = app.id_of_hwnd(hwnd)?;
        let item = app.manager.get(id)?.slots.get(slot)?;
        Some((id, item))
    })
    .flatten() else {
        return;
    };
    match act {
        uia::Act::Invoke => perform(Action::Launch(item)),
        uia::Act::Focus => {
            activate(hwnd);
            with_app(|app| app.focus_slot(id, slot, true, false));
            uia::focus_changed(hwnd, key, &CONTAINER_UIA);
        }
        uia::Act::Select | uia::Act::AddToSelection | uia::Act::RemoveFromSelection => {
            with_app(|app| {
                if let Some(v) = app.views.get_mut(&id) {
                    match act {
                        uia::Act::Select => {
                            v.selection.clear();
                            v.selection.insert(item);
                        }
                        uia::Act::AddToSelection => {
                            v.selection.insert(item);
                        }
                        _ => {
                            v.selection.remove(&item);
                        }
                    }
                    v.focus_slot = Some(slot);
                }
                app.request_render(id);
            });
            uia::selection_changed(hwnd, key, &CONTAINER_UIA);
        }
        _ => {}
    }
}

/// Give the keyboard to a container window. Its place in the Z-order does
/// not change (`WM_WINDOWPOSCHANGING` refuses it).
fn activate(hwnd: HWND) {
    unsafe {
        let _ = SetForegroundWindow(hwnd);
        let _ = SetFocus(hwnd);
    }
}

// --- entry points (container window procedure, desktop layer) ----------------

/// Left click in a container's item area: the clicked item (if any)
/// becomes the keyboard focus and the container takes the keyboard. The
/// window does not come forward (`WM_WINDOWPOSCHANGING` refuses it).
pub fn on_click(id: ContainerId, x: i32, y: i32) {
    let hwnd = with_app(|app| {
        let used = app.manager.get(id)?.slots.used_len();
        let (fx, fy) = (x as f32, y as f32);
        let hit = (0..used).find(|s| {
            app.manager
                .get(id)
                .is_some_and(|c| c.slots.get(*s).is_some())
                && app.cell_of(id, *s).is_some_and(|(r, off)| {
                    !off && fx >= r.left && fx < r.right && fy >= r.top && fy < r.bottom
                })
        });
        let v = app.views.get_mut(&id)?;
        if hit.is_some() {
            v.focus_slot = hit;
        }
        let hwnd = v.hwnd;
        app.request_render(id);
        Some(hwnd)
    })
    .flatten();
    if let Some(hwnd) = hwnd {
        activate(hwnd);
    }
}

/// `WM_SETFOCUS` / `WM_KILLFOCUS` on a container.
pub fn on_focus(id: ContainerId, on: bool) {
    let focused = with_app(|app| {
        let first = app
            .manager
            .get(id)
            .and_then(|c| (0..c.slots.used_len()).find(|i| c.slots.get(*i).is_some()));
        let v = app.views.get_mut(&id)?;
        v.has_focus = on;
        if on && v.focus_slot.is_none() {
            v.focus_slot = first;
        }
        let r = (v.hwnd, v.focus_slot);
        app.request_render(id);
        Some(r)
    })
    .flatten();
    if let (true, Some((hwnd, Some(slot)))) = (on, focused) {
        uia::focus_changed(hwnd, slot as i32, &CONTAINER_UIA);
    }
}

/// `WM_KEYDOWN` on a focused container.
pub fn on_key(id: ContainerId, vk: u16, ctrl: bool, shift: bool) {
    let Some((hwnd, result)) = with_app(|app| {
        let hwnd = app.views.get(&id)?.hwnd;
        Some((hwnd, app.container_key(id, VIRTUAL_KEY(vk), ctrl, shift)))
    })
    .flatten() else {
        return;
    };
    match result {
        KeyResult::None => {}
        KeyResult::Focused(s) => uia::focus_changed(hwnd, s as i32, &CONTAINER_UIA),
        KeyResult::Selected(s) => uia::selection_changed(hwnd, s as i32, &CONTAINER_UIA),
        KeyResult::Open(items) => {
            for item in items {
                perform(Action::Launch(item));
            }
        }
        KeyResult::Menu(action, at) => {
            super::set_next_menu_point(at);
            perform(action);
        }
        KeyResult::NextPane { from, back } => next_pane(from, back),
        KeyResult::ToDesktop => {
            if !crate::desktop::engine::take_keyboard() {
                // No NEST desktop: leave the keyboard where Windows puts it.
                tracing::debug!("container {id}: Escape, no NEST desktop to give the keyboard to");
            }
        }
    }
}

/// F6 / Shift+F6: next (previous) container, then the NEST desktop.
/// `from`: the container that has the keyboard (`None`: the desktop).
pub fn next_pane(from: Option<ContainerId>, back: bool) {
    let Some(order) = with_app(|app| app.keyboard_order()) else {
        return;
    };
    let target = match from {
        None => {
            if back {
                order.last().copied()
            } else {
                order.first().copied()
            }
        }
        Some(id) => {
            let i = order.iter().position(|c| *c == id);
            match (i, back) {
                (Some(i), false) => order.get(i + 1).copied(),
                (Some(i), true) => i.checked_sub(1).and_then(|j| order.get(j).copied()),
                (None, _) => order.first().copied(),
            }
        }
    };
    match target {
        Some(id) => {
            if let Some(hwnd) = with_app(|app| app.views.get(&id).map(|v| v.hwnd)).flatten() {
                tracing::info!("keyboard focus to container {id}");
                activate(hwnd);
            }
        }
        None => {
            if !crate::desktop::engine::take_keyboard() {
                // No NEST desktop: wrap around the containers.
                if let Some(first) = order.first() {
                    if Some(*first) != from {
                        next_pane(None, back);
                    }
                }
            }
        }
    }
}

/// Automation: what a screen reader sees in a container.
pub fn describe(id: ContainerId) -> Result<String, String> {
    let hwnd = with_app(|app| app.views.get(&id).map(|v| v.hwnd))
        .flatten()
        .ok_or("container introuvable")?;
    let (name, _) = uia_root(hwnd);
    let nodes = uia_nodes(hwnd);
    let total = nodes.len();
    let mut out = vec![format!("{name}: {total} élément(s)")];
    for (i, n) in nodes.iter().enumerate() {
        let (sel, ty, off) = match &n.kind {
            uia::Kind::Item {
                selected,
                item_type,
                offscreen,
            } => (*selected, item_type.clone(), *offscreen),
            _ => (false, String::new(), false),
        };
        out.push(format!(
            "{}/{total} {:?} type={ty} selected={sel} focused={} offscreen={off} rect={:.0},{:.0},{:.0},{:.0}",
            i + 1,
            n.name,
            n.focused,
            n.rect.left,
            n.rect.top,
            n.rect.width(),
            n.rect.height()
        ));
    }
    Ok(out.join("\n"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keyboard_moves_between_items_only() {
        // 3 columns: items in slots 0, 1, 3, 5, 7 (holes in 2, 4, 6).
        let occ = [true, true, false, true, false, true, false, true];
        assert_eq!(next_slot(&occ, 3, None, Move::Right), Some(0));
        assert_eq!(next_slot(&occ, 3, Some(1), Move::Right), Some(3));
        assert_eq!(next_slot(&occ, 3, Some(3), Move::Left), Some(1));
        assert_eq!(next_slot(&occ, 3, Some(0), Move::Left), Some(0));
        assert_eq!(next_slot(&occ, 3, Some(1), Move::Down), Some(7));
        assert_eq!(next_slot(&occ, 3, Some(0), Move::Down), Some(3));
        assert_eq!(next_slot(&occ, 3, Some(5), Move::Up), Some(3));
        assert_eq!(next_slot(&occ, 3, Some(1), Move::Up), Some(0));
        assert_eq!(next_slot(&occ, 3, Some(7), Move::Down), Some(7));
        assert_eq!(next_slot(&occ, 3, Some(5), Move::Home), Some(0));
        assert_eq!(next_slot(&occ, 3, Some(0), Move::End), Some(7));
        // A focus on an empty slot restarts at the first item.
        assert_eq!(next_slot(&occ, 3, Some(2), Move::Down), Some(0));
        assert_eq!(next_slot(&[false, false], 3, None, Move::Down), None);
        assert_eq!(next_slot(&[], 3, None, Move::Down), None);
    }
}
