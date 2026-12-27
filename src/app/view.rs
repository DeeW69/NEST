//! Per-container visual state, rendering and mouse handling.

use std::collections::HashSet;

use windows::Win32::Foundation::HWND;
use windows::Win32::UI::Input::KeyboardAndMouse::{ReleaseCapture, SetCapture};

use super::{Action, App};
use crate::container::geometry::{geometry, Hit, HitState};
use crate::container::item::ItemId;
use crate::container::model::ContainerId;
use crate::container::window::{self as cwin, Mouse};
use crate::render::draw::{draw_container, DropFeedback, Part, Scene};
use crate::render::surface::Surface;
use crate::render::with_graphics;

/// UI state of one container window (not persisted).
pub struct View {
    pub hwnd: HWND,
    pub tooltip: HWND,
    pub surface: Surface,
    pub hover: Option<Part>,
    pub pressed: Option<Part>,
    pub scroll_y: i32,
    pub selection: HashSet<ItemId>,
    pub drop: Option<DropFeedback>,
    /// Expanded temporarily by a drag hovering a minimized container.
    pub temp_expanded: bool,
    /// Where the left button went down on an item (drag threshold).
    pub press_point: Option<(i32, i32)>,
    /// The container has the keyboard (F6, screen reader): LOT 6.
    pub has_focus: bool,
    /// Slot with the keyboard focus.
    pub focus_slot: Option<usize>,
}

impl View {
    pub fn new(hwnd: HWND, tooltip: HWND) -> Self {
        Self {
            hwnd,
            tooltip,
            surface: Surface::new(),
            hover: None,
            pressed: None,
            scroll_y: 0,
            selection: HashSet::new(),
            drop: None,
            temp_expanded: false,
            press_point: None,
            has_focus: false,
            focus_slot: None,
        }
    }
}

impl App {
    pub(super) fn hit_state_of(
        &self,
        id: ContainerId,
    ) -> Option<(crate::container::style::Style, HitState)> {
        let c = self.manager.get(id)?;
        Some((
            c.style,
            HitState {
                locked: c.locked,
                minimized: c.minimized,
                auto_resize: c.grid.auto_resize,
            },
        ))
    }

    pub(super) fn request_render(&self, id: ContainerId) {
        if let Some(v) = self.views.get(&id) {
            cwin::request_render(v.hwnd);
        }
    }

    /// Grid slot under a window point, if it is in the body.
    pub(super) fn slot_at(&self, id: ContainerId, x: i32, y: i32) -> Option<usize> {
        let c = self.manager.get(id)?;
        let v = self.views.get(&id)?;
        if c.minimized {
            return None;
        }
        let m = cwin::metrics(v.hwnd);
        let (w, h) = cwin::window_size(v.hwnd);
        let geo = geometry(w, h, &m, &c.style);
        if !geo.viewport.contains(x, y) {
            return None;
        }
        let layout = c.grid.layout(
            (geo.viewport.width(), geo.viewport.height()),
            m.dpi,
            c.slots.used_len(),
        );
        layout.slot_at(x - geo.viewport.left, y - geo.viewport.top + v.scroll_y)
    }

    /// Window point at the centre of a slot (or of the body / title when
    /// `slot` is `None` or the container is minimized). For tests.
    pub(super) fn slot_center(&self, id: ContainerId, slot: Option<usize>) -> Option<(i32, i32)> {
        let c = self.manager.get(id)?;
        let v = self.views.get(&id)?;
        let m = cwin::metrics(v.hwnd);
        let (w, h) = cwin::window_size(v.hwnd);
        let geo = geometry(w, h, &m, &c.style);
        let center = |b: crate::container::geometry::Bounds| {
            ((b.left + b.right) / 2, (b.top + b.bottom) / 2)
        };
        if c.minimized {
            return Some(center(geo.title));
        }
        let Some(slot) = slot else {
            return Some(center(geo.viewport));
        };
        let layout = c.grid.layout(
            (geo.viewport.width(), geo.viewport.height()),
            m.dpi,
            c.slots.used_len(),
        );
        let (x, y) = layout.cell_origin(slot);
        let half = (layout.cell_w / 2, layout.cell_h / 2);
        Some((
            geo.viewport.left + x + half.0,
            geo.viewport.top + y - v.scroll_y + half.1,
        ))
    }

    fn part_at(&self, id: ContainerId, x: i32, y: i32) -> (Hit, Option<Part>) {
        let Some(v) = self.views.get(&id) else {
            return (Hit::Nowhere, None);
        };
        // Hit-test with our own state: `cwin::hit` would re-borrow the app
        // state, which is already borrowed here, and fall back to `Body`.
        let Some((style, state)) = self.hit_state_of(id) else {
            return (Hit::Nowhere, None);
        };
        let (w, h) = cwin::window_size(v.hwnd);
        let m = cwin::metrics(v.hwnd);
        let hit = crate::container::geometry::hit_test(x, y, w, h, &m, &style, state);
        let part = match hit {
            Hit::Settings => Some(Part::Settings),
            Hit::Minimize => Some(Part::Minimize),
            Hit::Body => self.slot_at(id, x, y).map(Part::Cell),
            _ => None,
        };
        (hit, part)
    }

    pub(super) fn render(&mut self, id: ContainerId) {
        let Some(c) = self.manager.get(id) else {
            return;
        };
        let Some(view) = self.views.get_mut(&id) else {
            return;
        };
        let hwnd = view.hwnd;
        let m = cwin::metrics(hwnd);
        let (w, h) = cwin::window_size(hwnd);
        let geo = geometry(w, h, &m, &c.style);
        let layout = c.grid.layout(
            (geo.viewport.width(), geo.viewport.height()),
            m.dpi,
            c.slots.used_len(),
        );
        view.scroll_y = view.scroll_y.clamp(0, layout.scroll_max().1);
        let dragging: Vec<ItemId> = match &self.drag {
            Some(d) if d.active && d.source == id => d.items.clone(),
            _ => Vec::new(),
        };
        let icons = &self.icons;
        let icon_fn =
            |item: &crate::container::item::Item, size: u32| icons.get(item.effective_path(), size);
        let scene = Scene {
            container: c,
            metrics: m,
            size: (w, h),
            layout,
            scroll_y: view.scroll_y,
            hover: view.hover,
            pressed: view.pressed,
            selection: &view.selection,
            dragging: &dragging,
            drop: view.drop,
            icon: &icon_fn,
            // No ring on a slot left empty (item dragged out, removed).
            focus: view
                .focus_slot
                .filter(|s| view.has_focus && c.slots.get(*s).is_some()),
        };
        let surface = &mut view.surface;
        let drawn =
            with_graphics(|g| surface.draw(w, h, |rt, cache| draw_container(rt, g, cache, &scene)));
        match drawn {
            Some(Ok(())) => {
                if let Err(e) = view.surface.present(hwnd) {
                    tracing::warn!("UpdateLayeredWindow failed for container {id}: {e}");
                }
            }
            Some(Err(e)) => {
                tracing::warn!("render of container {id} failed: {e}");
                cwin::request_render(hwnd);
            }
            None => {}
        }
        cwin::update_tooltip(view.tooltip, hwnd, geo.settings, geo.minimize, c.minimized);
    }

    /// Mouse input on a container. Returns an action to run once the
    /// application state is released (menus, dialogs, launching).
    pub(super) fn mouse(&mut self, id: ContainerId, ev: Mouse) -> Option<Action> {
        match ev {
            Mouse::Move { x, y } => {
                if self.drag_move(id, x, y) {
                    return None;
                }
                let (_, part) = self.part_at(id, x, y);
                let v = self.views.get_mut(&id)?;
                if v.hover != part {
                    v.hover = part;
                    cwin::request_render(v.hwnd);
                }
                None
            }
            Mouse::Leave => {
                let v = self.views.get_mut(&id)?;
                if v.hover.take().is_some() {
                    cwin::request_render(v.hwnd);
                }
                None
            }
            Mouse::Down {
                x,
                y,
                ctrl,
                shift: _,
            } => {
                let (_, part) = self.part_at(id, x, y);
                let item = match part {
                    Some(Part::Cell(idx)) => self.manager.get(id).and_then(|c| c.slots.get(idx)),
                    _ => None,
                };
                let v = self.views.get_mut(&id)?;
                v.pressed = part;
                v.press_point = None;
                match (part, item) {
                    (Some(Part::Settings | Part::Minimize), _) => unsafe {
                        SetCapture(v.hwnd);
                    },
                    (Some(Part::Cell(_)), Some(item)) => {
                        if ctrl {
                            if !v.selection.remove(&item) {
                                v.selection.insert(item);
                            }
                        } else if !v.selection.contains(&item) {
                            v.selection.clear();
                            v.selection.insert(item);
                        }
                        v.press_point = Some((x, y));
                        unsafe {
                            SetCapture(v.hwnd);
                        }
                    }
                    _ => {
                        if !ctrl {
                            v.selection.clear();
                        }
                    }
                }
                cwin::request_render(v.hwnd);
                None
            }
            Mouse::Up { x, y } => {
                if let Some(action) = self.drag_finish(id, x, y) {
                    return Some(action);
                }
                let (_, part) = self.part_at(id, x, y);
                let v = self.views.get_mut(&id)?;
                let pressed = v.pressed.take();
                v.press_point = None;
                unsafe {
                    let _ = ReleaseCapture();
                }
                cwin::request_render(v.hwnd);
                match (pressed, part) {
                    (Some(Part::Settings), Some(Part::Settings)) => Some(Action::OpenSettings(id)),
                    (Some(Part::Minimize), Some(Part::Minimize)) => {
                        self.toggle_minimized(id);
                        None
                    }
                    _ => None,
                }
            }
            Mouse::Double { x, y } => {
                let (hit, part) = self.part_at(id, x, y);
                match (hit, part) {
                    (Hit::Title | Hit::Caption, _) => {
                        self.toggle_minimized(id);
                        None
                    }
                    (_, Some(Part::Cell(idx))) => {
                        let item = self.manager.get(id)?.slots.get(idx)?;
                        Some(Action::Launch(item))
                    }
                    _ => None,
                }
            }
            Mouse::Context { x, y } => {
                let (_, part) = self.part_at(id, x, y);
                let item = match part {
                    Some(Part::Cell(idx)) => self.manager.get(id)?.slots.get(idx),
                    _ => None,
                };
                let slot = match part {
                    Some(Part::Cell(idx)) => Some(idx),
                    _ => None,
                };
                if let (Some(item), Some(v)) = (item, self.views.get_mut(&id)) {
                    if !v.selection.contains(&item) {
                        v.selection.clear();
                        v.selection.insert(item);
                        cwin::request_render(v.hwnd);
                    }
                }
                Some(match item {
                    Some(item) => Action::ItemMenu(id, item),
                    None => Action::ContainerMenu(id, slot),
                })
            }
            Mouse::Wheel { delta } => {
                let step = cwin::metrics(self.views.get(&id)?.hwnd).scale(48);
                let v = self.views.get_mut(&id)?;
                v.scroll_y = (v.scroll_y - delta * step / 120).max(0);
                cwin::request_render(v.hwnd);
                None
            }
            Mouse::CaptureLost => {
                self.drag_cancel();
                let v = self.views.get_mut(&id)?;
                if v.pressed.take().is_some() {
                    cwin::request_render(v.hwnd);
                }
                v.press_point = None;
                None
            }
        }
    }
}
