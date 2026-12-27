//! Application state and the hidden main window (tray, menus, system events).
//!
//! All UI runs on one thread. State lives in a thread-local `RefCell`;
//! window procedures reach it through [`with_app`], which uses `try_borrow_mut`
//! so that messages re-entering synchronously (e.g. WM_WINDOWPOSCHANGED sent
//! from inside our own SetWindowPos) are skipped instead of panicking. Modal
//! loops (menus, dialogs) always run with the state released: input handlers
//! return an [`Action`] that is performed afterwards.

pub mod access;
pub(crate) mod automation;
pub(crate) mod drag;
mod view;

use crate::render::theme::{self, ThemeMode};
use std::cell::{Cell, RefCell};
use std::collections::HashMap;

use windows::core::{w, Result, PCWSTR};
use windows::Win32::Foundation::{HINSTANCE, HWND, LPARAM, LRESULT, POINT, WPARAM};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::Accessibility::{SetWinEventHook, UnhookWinEvent, HWINEVENTHOOK};
use windows::Win32::UI::HiDpi::GetDpiForSystem;
use windows::Win32::UI::WindowsAndMessaging::{
    AppendMenuW, CreatePopupMenu, CreateWindowExW, DefWindowProcW, DestroyIcon, DestroyMenu,
    DestroyWindow, DispatchMessageW, GetCursorPos, GetMessageW, GetSystemMetrics, KillTimer,
    PostMessageW, PostQuitMessage, RegisterClassExW, RegisterWindowMessageW, SetForegroundWindow,
    SetTimer, ShowWindow, TrackPopupMenu, TranslateMessage, EVENT_SYSTEM_FOREGROUND, HICON, HMENU,
    MF_GRAYED, MF_POPUP, MF_SEPARATOR, MF_STRING, MSG, PBT_APMRESUMEAUTOMATIC,
    PBT_APMRESUMESUSPEND, SM_CXICON, SM_CXSMICON, SW_HIDE, SW_SHOWNOACTIVATE, TPM_RETURNCMD,
    TPM_RIGHTBUTTON, WINEVENT_OUTOFCONTEXT, WINEVENT_SKIPOWNPROCESS, WM_APP, WM_CONTEXTMENU,
    WM_COPYDATA, WM_DESTROY, WM_DISPLAYCHANGE, WM_ENDSESSION, WM_LBUTTONDBLCLK, WM_NULL,
    WM_POWERBROADCAST, WM_RBUTTONUP, WM_SETTINGCHANGE, WM_SYSCOLORCHANGE, WM_TIMER, WNDCLASSEXW,
    WS_EX_TOOLWINDOW, WS_OVERLAPPED,
};

use crate::container::geometry::HitState;
use crate::container::item::ItemId;
use crate::container::manager::ContainerManager;
use crate::container::model::{Container, ContainerId, Rect};
use crate::container::style::Style;
use crate::container::window::{self as cwin, Mouse};
use crate::desktop::integration::{self, IntegrationMode};
use crate::desktop::monitors;
use crate::shell::icons::IconStore;
use crate::system::{icon, tray::TrayIcon};

use drag::InternalDrag;
use view::View;

const MAIN_CLASS: PCWSTR = w!("NEST.Main");
const WM_APP_TRAY: u32 = WM_APP + 1;
/// wParam: foreground HWND that triggered the request (0 if none).
const WM_APP_RESTACK: u32 = WM_APP + 2;
/// Icons finished extracting on the worker thread.
pub const WM_APP_ICONS_READY: u32 = WM_APP + 3;
/// A desktop folder changed on disk (desktop layer watcher thread).
pub const WM_APP_DESKTOP_CHANGED: u32 = WM_APP + 4;
/// Turn the desktop layer on once the configuration is loaded.
const WM_APP_DESKTOP_START: u32 = WM_APP + 5;

const TIMER_RESTACK: usize = 1;
const TIMER_RESCUE: usize = 2;
/// Debounced save of the configuration.
const TIMER_SAVE: usize = 3;
/// One-shot check of the items' paths after an event (foreground change).
const TIMER_PATHS: usize = 4;
/// Debounced refresh of the desktop layer after a folder change.
const TIMER_DESKTOP: usize = 5;
/// Rebuild of the desktop layer after a display change.
const TIMER_LAYOUT: usize = 6;
const SAVE_DELAY_MS: u32 = 800;

// Menu command ids.
mod cmd {
    pub const NEW: u32 = 100;
    pub const SHOW_ALL: u32 = 101;
    pub const HIDE_ALL: u32 = 102;
    pub const EXPAND_ALL: u32 = 103;
    pub const MINIMIZE_ALL: u32 = 104;
    pub const LOCK_ALL: u32 = 105;
    pub const UNLOCK_ALL: u32 = 106;
    pub const ABOUT: u32 = 107;
    pub const QUIT: u32 = 108;

    pub const TOGGLE_MIN: u32 = 200;
    pub const TOGGLE_LOCK: u32 = 201;
    pub const FRONT: u32 = 202;
    pub const BACK: u32 = 203;
    pub const DUPLICATE: u32 = 204;
    pub const DELETE: u32 = 205;
    pub const SETTINGS: u32 = 206;
    pub const GRID: u32 = 207;
    pub const NEW_FOLDER: u32 = 208;

    pub const RESTORE_ALL: u32 = 109;
    pub const THEME_SYSTEM: u32 = 110;
    pub const THEME_LIGHT: u32 = 111;
    pub const THEME_DARK: u32 = 112;
    pub const DESKTOP_LAYER: u32 = 113;
}

/// Work to do once the application state is released.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Action {
    OpenSettings(ContainerId),
    OpenGridPicker(ContainerId),
    /// Container context menu; the slot under the cursor, if any.
    ContainerMenu(ContainerId, Option<usize>),
    ItemMenu(ContainerId, ItemId),
    Launch(ItemId),
}

pub struct App {
    instance: HINSTANCE,
    main: HWND,
    manager: ContainerManager,
    views: HashMap<ContainerId, View>,
    mode: IntegrationMode,
    visible: bool,
    tray: TrayIcon,
    app_icons: [HICON; 2],
    hook: HWINEVENTHOOK,
    created_count: i32,
    icons: IconStore,
    drag: Option<InternalDrag>,
    data_dir: std::path::PathBuf,
    /// Last save succeeded (required before any Organisation-mode move).
    persist_ok: bool,
    /// Preference: NEST desktop layer on.
    desktop_layer: bool,
}

thread_local! {
    static APP: RefCell<Option<App>> = const { RefCell::new(None) };
    /// Copies of immutable values needed by re-entrant callbacks.
    static MAIN_HWND: Cell<isize> = const { Cell::new(0) };
    static TASKBAR_CREATED: Cell<u32> = const { Cell::new(0) };
    /// Screen point of the next menu (keyboard menus of a container).
    static MENU_AT: Cell<Option<(i32, i32)>> = const { Cell::new(None) };
}

/// The next menu opens at this screen point instead of the cursor.
pub(crate) fn set_next_menu_point(at: Option<(i32, i32)>) {
    MENU_AT.with(|m| m.set(at));
}

pub(crate) fn automation_enabled() -> bool {
    automation::enabled()
}

pub fn main_hwnd() -> HWND {
    HWND(MAIN_HWND.with(Cell::get) as *mut _)
}

/// Tooltip controls of the open container windows.
pub(crate) fn tooltips() -> Vec<HWND> {
    with_app(|app| app.views.values().map(|v| v.tooltip).collect()).unwrap_or_default()
}

pub fn instance() -> HINSTANCE {
    unsafe { GetModuleHandleW(None).map(Into::into).unwrap_or_default() }
}

/// Run `f` on the application state, unless it is already borrowed
/// (re-entrant message) or not yet initialised.
pub(crate) fn with_app<R>(f: impl FnOnce(&mut App) -> R) -> Option<R> {
    APP.with(|cell| {
        let mut guard = cell.try_borrow_mut().ok()?;
        guard.as_mut().map(f)
    })
}

// ---------------------------------------------------------------------------
// Entry points used by container windows.
// ---------------------------------------------------------------------------

pub fn hit_state(id: ContainerId) -> Option<(Style, HitState)> {
    with_app(|app| app.hit_state_of(id)).flatten()
}

pub fn render(id: ContainerId) {
    if with_app(|app| app.render(id)).is_none() {
        // State busy (re-entrant call): try again on the next pump.
        if let Some(hwnd) = view_hwnd(id) {
            cwin::request_render(hwnd);
        }
    }
}

fn view_hwnd(id: ContainerId) -> Option<HWND> {
    APP.with(|cell| {
        let guard = cell.try_borrow().ok()?;
        guard.as_ref()?.views.get(&id).map(|v| v.hwnd)
    })
}

pub fn on_mouse(id: ContainerId, ev: Mouse) {
    if let Some(Some(action)) = with_app(|app| app.mouse(id, ev)) {
        perform(action);
    }
}

/// A container was clicked: bring it in front of the other containers
/// (never in front of applications).
pub fn focus_container(id: ContainerId) {
    with_app(|app| {
        if app.manager.bring_to_front(id) {
            app.restack();
            app.schedule_save();
        }
    });
}

pub fn toggle_minimized(id: ContainerId) {
    with_app(|app| app.toggle_minimized(id));
}

pub fn on_window_rect_changed(id: ContainerId, rect: Rect) {
    with_app(|app| {
        if let Some(c) = app.manager.get_mut(id) {
            if c.rect != rect {
                c.set_rect_from_window(rect);
                app.schedule_save();
            }
        }
    });
}

pub fn on_dpi_changed(id: ContainerId, suggested: Rect) {
    let Some(hwnd) = view_hwnd(id) else { return };
    cwin::apply_rect(hwnd, suggested);
    with_app(|app| {
        if let Some(c) = app.manager.get_mut(id) {
            c.set_rect_from_window(suggested);
        }
        app.relayout(id);
    });
}

/// Run an action with the state released.
pub fn perform(action: Action) {
    match action {
        Action::OpenSettings(id) => crate::ui::settings::open(id),
        Action::OpenGridPicker(id) => crate::ui::picker::open(id, None, None),
        Action::ContainerMenu(id, slot) => show_container_menu(id, slot),
        Action::ItemMenu(id, item) => show_item_menu(id, item),
        Action::Launch(item) => open_item(item),
    }
}

// ---------------------------------------------------------------------------
// Public API used by the settings panel, the GRID picker, drag-and-drop.
// ---------------------------------------------------------------------------

/// Read a container (snapshot).
pub fn container(id: ContainerId) -> Option<Container> {
    with_app(|app| app.manager.get(id).cloned()).flatten()
}

/// Modify a container, then re-layout, re-render and schedule a save.
pub fn update_container(id: ContainerId, f: impl FnOnce(&mut Container)) {
    with_app(|app| app.update(id, f));
}

/// (id, title) of every container, front to back.
pub fn containers() -> Vec<(ContainerId, String)> {
    with_app(|app| {
        app.manager
            .in_z_order()
            .iter()
            .map(|c| (c.id, c.title.clone()))
            .collect()
    })
    .unwrap_or_default()
}

/// Snapshot of an item, wherever it is.
pub fn item(item: ItemId) -> Option<crate::container::item::Item> {
    with_app(|app| {
        let owner = app.manager.owner_of(item)?;
        app.manager.get(owner)?.item(item).cloned()
    })
    .flatten()
}

/// Items an item action applies to: the selection when it contains `item`,
/// otherwise `item` alone (slot order).
pub fn selection_for(id: ContainerId, item: ItemId) -> Vec<ItemId> {
    with_app(|app| {
        let c = app.manager.get(id)?;
        let v = app.views.get(&id)?;
        if v.selection.len() > 1 && v.selection.contains(&item) {
            Some(
                c.slots
                    .items()
                    .filter(|i| v.selection.contains(i))
                    .collect(),
            )
        } else {
            None
        }
    })
    .flatten()
    .unwrap_or_else(|| vec![item])
}

/// Name shown in NEST only (empty = back to the original name).
pub fn rename_item(item: ItemId, name: &str) {
    with_app(|app| {
        let Some(owner) = app.manager.owner_of(item) else {
            return;
        };
        let name = name.trim().to_string();
        app.update(owner, |c| {
            if let Some(it) = c.item_mut(item) {
                it.custom_name = (!name.is_empty() && name != it.name).then_some(name);
                tracing::info!("item {item} renamed in NEST to {:?}", it.display_name());
            }
        });
    });
}

/// Remove references from a container. The originals are never touched;
/// an organised shortcut goes back to the desktop first.
pub fn remove_items(id: ContainerId, items: &[ItemId]) {
    with_app(|app| {
        let mut removed = Vec::new();
        if let Some(c) = app.manager.get_mut(id) {
            for i in items {
                if let Some(item) = c.take_item(*i) {
                    removed.push(item);
                }
            }
        }
        for item in &removed {
            crate::shell::organize::restore_quietly(item);
            tracing::info!(
                "item removed from container {id}: {:?} (original untouched)",
                item.target
            );
        }
        if let Some(v) = app.views.get_mut(&id) {
            v.selection.clear();
        }
        app.update(id, |_| {});
    });
}

/// Number of shortcuts currently tidied into NEST (Organisation mode).
pub fn organized_count() -> usize {
    with_app(|app| {
        app.manager
            .iter()
            .flat_map(|c| c.items.iter())
            .filter(|i| i.organized.is_some())
            .count()
    })
    .unwrap_or(0)
}

/// Can this item be tidied into NEST? Desktop shortcut, plain reference,
/// and the configuration can be saved.
pub fn can_organize(item: ItemId) -> bool {
    let Some(it) = self::item(item) else {
        return false;
    };
    let persist_ok = with_app(|app| app.persist_ok).unwrap_or(false);
    persist_ok
        && crate::shell::organize::desktop_dir()
            .is_some_and(|d| crate::shell::organize::eligible(&it, &d))
}

/// Organisation mode: move a desktop shortcut into NEST's store. The caller
/// has obtained the user's explicit confirmation. Rolled back if the
/// configuration cannot record it.
pub fn organize_item(item: ItemId) -> std::result::Result<(), String> {
    let it = self::item(item).ok_or("élément introuvable")?;
    if !with_app(|app| app.persist_ok).unwrap_or(false) {
        return Err("La configuration ne peut pas être enregistrée : le mode Organisation est indisponible.".into());
    }
    let org = crate::shell::organize::organize(&it)?;
    let saved = with_app(|app| {
        let owner = app.manager.owner_of(item)?;
        if let Some(i) = app.manager.get_mut(owner).and_then(|c| c.item_mut(item)) {
            i.organized = Some(org.clone());
        }
        app.save_now();
        app.update(owner, |_| {});
        Some(app.persist_ok)
    })
    .flatten()
    .unwrap_or(false);
    if !saved {
        // Never leave a shortcut that the configuration does not know about.
        let _ = crate::shell::organize::restore(&org);
        with_app(|app| {
            if let Some(owner) = app.manager.owner_of(item) {
                if let Some(i) = app.manager.get_mut(owner).and_then(|c| c.item_mut(item)) {
                    i.organized = None;
                }
                app.update(owner, |_| {});
            }
        });
        return Err("La configuration n'a pas pu être enregistrée : le raccourci a été remis sur le bureau.".into());
    }
    tracing::info!(
        "shortcut organised: {:?} -> {:?}",
        org.original_path,
        org.stored_path
    );
    Ok(())
}

/// Put an organised shortcut back on the desktop; the item stays in its
/// container as a plain reference to the restored file.
pub fn restore_item(item: ItemId) -> std::result::Result<std::path::PathBuf, String> {
    let it = self::item(item).ok_or("élément introuvable")?;
    let org = it.organized.clone().ok_or("cet élément n'est pas rangé")?;
    let back = crate::shell::organize::restore(&org)?;
    with_app(|app| {
        if let Some(owner) = app.manager.owner_of(item) {
            if let Some(i) = app.manager.get_mut(owner).and_then(|c| c.item_mut(item)) {
                i.organized = None;
                i.target = back.display().to_string();
            }
            app.save_now();
            app.update(owner, |_| {});
        }
    });
    Ok(back)
}

/// Restore every organised shortcut (tray menu). Returns how many.
pub fn restore_all_organized() -> usize {
    let items: Vec<ItemId> = with_app(|app| {
        app.manager
            .iter()
            .flat_map(|c| c.items.iter())
            .filter(|i| i.organized.is_some())
            .map(|i| i.id)
            .collect()
    })
    .unwrap_or_default();
    items
        .into_iter()
        .filter(|i| match restore_item(*i) {
            Ok(_) => true,
            Err(e) => {
                tracing::error!("restore of item {i} failed: {e}");
                false
            }
        })
        .count()
}

/// Re-check every item against the file system now.
pub fn check_paths() {
    with_app(|app| app.check_paths());
}

/// Open an item: follows a rename or move done outside NEST first, and
/// offers to re-link an item whose original cannot be found.
pub fn open_item(item: ItemId) {
    check_paths();
    let Some(it) = self::item(item) else { return };
    if it.missing && it.is_tracked() {
        crate::shell::item_menu::offer_relink(item);
    } else {
        crate::shell::launch::open(it.effective_path());
    }
}

/// Point items at new paths (explicit user choice). Nothing is moved.
pub fn relink_items(changes: &[(ItemId, String)]) -> usize {
    with_app(|app| {
        let mut owners = Vec::new();
        let mut n = 0;
        for (item, path) in changes {
            let Some(owner) = app.manager.owner_of(*item) else {
                continue;
            };
            if let Some(it) = app.manager.get_mut(owner).and_then(|c| c.item_mut(*item)) {
                if !it.is_tracked() {
                    continue;
                }
                tracing::info!("item {item} re-linked: {:?} -> {path:?}", it.target);
                let is_dir = std::path::Path::new(path).is_dir();
                it.retarget(path, is_dir);
                it.file_ref = crate::shell::fsref::file_ref(path);
                n += 1;
                if !owners.contains(&owner) {
                    owners.push(owner);
                }
            }
        }
        for o in owners {
            app.update(o, |_| {});
        }
        n
    })
    .unwrap_or(0)
}

/// Other missing items that can follow a re-link from `old_parent` to
/// `new_parent` (same file name found there).
pub fn relink_candidates(
    except: ItemId,
    old_parent: &std::path::Path,
    new_parent: &std::path::Path,
) -> Vec<(ItemId, String)> {
    with_app(|app| {
        let missing: Vec<(ItemId, String)> = app
            .manager
            .iter()
            .flat_map(|c| c.items.iter())
            .filter(|i| i.id != except && i.missing && i.is_tracked())
            .map(|i| (i.id, i.target.clone()))
            .collect();
        crate::shell::fsref::candidates(&missing, old_parent, new_parent, |p| p.exists())
    })
    .unwrap_or_default()
}

/// A file or folder was renamed on disk by NEST: every item at or below
/// the old path follows. Returns how many items changed.
pub fn rebase_items(old: &str, new: &str) -> usize {
    with_app(|app| {
        let mut owners = Vec::new();
        let mut n = 0;
        let ids: Vec<ContainerId> = app.manager.iter().map(|c| c.id).collect();
        for id in ids {
            if let Some(c) = app.manager.get_mut(id) {
                for it in c.items.iter_mut().filter(|i| i.is_tracked()) {
                    if let Some(t) = crate::container::item::rebase(&it.target, old, new) {
                        let is_dir = std::path::Path::new(&t).is_dir();
                        it.retarget(&t, is_dir);
                        n += 1;
                        if !owners.contains(&id) {
                            owners.push(id);
                        }
                    }
                }
            }
        }
        for o in owners {
            app.update(o, |_| {});
        }
        n
    })
    .unwrap_or(0)
}

/// Create a real folder `parent\name` and add it to a container. Never
/// replaces an existing file or folder.
pub fn create_folder_in(
    id: ContainerId,
    slot: Option<usize>,
    parent: &str,
    name: &str,
) -> std::result::Result<std::path::PathBuf, crate::shell::fsref::CreateError> {
    let path = crate::shell::fsref::create_folder(std::path::Path::new(parent), name)?;
    tracing::info!("folder created by NEST: {path:?}");
    add_paths(
        id,
        slot,
        vec![crate::shell::dragdrop::DroppedItem {
            target: path.display().to_string(),
            is_dir: true,
            name: None,
        }],
    );
    Ok(path)
}

/// Move items to the end of another container.
pub fn move_items_to(items: &[ItemId], dst: ContainerId) {
    with_app(|app| {
        let sources: Vec<ContainerId> = items
            .iter()
            .filter_map(|i| app.manager.owner_of(*i))
            .collect();
        let at = app.manager.get(dst).map_or(0, |c| c.slots.used_len());
        let n = app.manager.move_items(items, dst, at);
        tracing::info!("{n} item(s) moved to container {dst}");
        for s in sources {
            if let Some(v) = app.views.get_mut(&s) {
                v.selection.clear();
            }
            app.update(s, |_| {});
        }
        app.update(dst, |_| {});
    });
}

// ---------------------------------------------------------------------------
// App implementation.
// ---------------------------------------------------------------------------

impl App {
    fn hwnd_of(&self, id: ContainerId) -> Option<HWND> {
        self.views.get(&id).map(|v| v.hwnd)
    }

    /// Re-detect the desktop anchor and re-apply the Z-order.
    fn refresh_mode(&mut self, foreground: HWND) {
        let new_mode = if !foreground.is_invalid() && integration::is_desktop_class(foreground) {
            IntegrationMode::Desktop(foreground)
        } else {
            IntegrationMode::detect()
        };
        if std::mem::discriminant(&new_mode) != std::mem::discriminant(&self.mode) {
            tracing::info!("integration mode: {}", new_mode.label());
        }
        self.mode = new_mode;
    }

    fn restack(&mut self) {
        let hwnds: Vec<HWND> = self
            .manager
            .z_order()
            .iter()
            .filter_map(|id| self.hwnd_of(*id))
            .chain(crate::desktop::engine::hwnds())
            .collect();
        integration::restack(&hwnds, self.mode);
    }

    /// Lower-case targets of every container item (desktop layer).
    fn members(&self) -> std::collections::HashSet<String> {
        self.manager
            .iter()
            .flat_map(|c| c.items.iter())
            .map(|i| i.target.to_lowercase())
            .collect()
    }

    fn next_default_rect(&mut self) -> Rect {
        let scale = |v: i32| v * unsafe { GetDpiForSystem() } as i32 / 96;
        let work = monitors::work_areas()
            .iter()
            .find(|a| a.primary)
            .map(|a| a.work)
            .unwrap_or(Rect::new(0, 0, 1280, 720));
        let step = scale(32) * (self.created_count % 8);
        self.created_count += 1;
        Rect::new(
            work.x + scale(96) + step,
            work.y + scale(96) + step,
            scale(360),
            scale(320),
        )
    }

    fn create_container(&mut self, title: &str, rect: Option<Rect>) -> Option<ContainerId> {
        let rect = rect.unwrap_or_else(|| self.next_default_rect());
        let id = self.manager.create(title, rect);
        let id = self.attach_window(id)?;
        self.relayout(id);
        self.schedule_save();
        Some(id)
    }

    fn attach_window(&mut self, id: ContainerId) -> Option<ContainerId> {
        let rect = self.manager.get(id)?.rect;
        match cwin::create(self.instance, id, rect) {
            Ok(hwnd) => {
                let tooltip = cwin::create_tooltip(self.instance, hwnd);
                crate::ui::native_theme::apply_tooltip(
                    tooltip,
                    crate::render::theme::current().kind,
                );
                self.views.insert(id, View::new(hwnd, tooltip));
                crate::shell::dragdrop::register(hwnd, id);
                // First frame through the message loop: the one-time Direct2D
                // initialisation (~0.2-0.3 s, WARP) does not delay start-up;
                // a layered window stays invisible until its first frame.
                self.request_render(id);
                if self.visible {
                    unsafe {
                        let _ = ShowWindow(hwnd, SW_SHOWNOACTIVATE);
                    }
                }
                self.restack();
                self.request_icons(id);
                tracing::info!("container {id} created at {rect:?}");
                Some(id)
            }
            Err(e) => {
                tracing::error!("CreateWindowExW failed for container {id}: {e}");
                self.manager.remove(id);
                None
            }
        }
    }

    fn duplicate(&mut self, id: ContainerId) {
        let offset = unsafe { GetDpiForSystem() } as i32 * 24 / 96;
        if let Some(new_id) = self.manager.duplicate(id, offset) {
            self.attach_window(new_id);
            self.schedule_save();
        }
    }

    fn delete(&mut self, id: ContainerId) {
        if let Some(c) = self.manager.remove(id) {
            // Organised shortcuts go back to the desktop: never lost.
            for item in &c.items {
                crate::shell::organize::restore_quietly(item);
            }
        }
        if let Some(view) = self.views.remove(&id) {
            crate::shell::dragdrop::revoke(view.hwnd);
            unsafe {
                let _ = DestroyWindow(view.hwnd);
            }
        }
        crate::ui::settings::close_for(id);
        self.schedule_save();
        tracing::info!("container {id} deleted");
    }

    /// Modify a container's model, re-layout and repaint it.
    fn update(&mut self, id: ContainerId, f: impl FnOnce(&mut Container)) {
        if let Some(c) = self.manager.get_mut(id) {
            f(c);
            c.style = c.style.sanitized();
        }
        self.relayout(id);
        self.request_icons(id);
        self.request_render(id);
        self.schedule_save();
    }

    /// Recompute the window size from GRID (Auto Resize), the minimized
    /// height and the chrome; apply it if it changed.
    fn relayout(&mut self, id: ContainerId) {
        let Some(hwnd) = self.hwnd_of(id) else { return };
        let m = cwin::metrics(hwnd);
        let Some(c) = self.manager.get_mut(id) else {
            return;
        };
        let (cw, ch) = m.chrome(&c.style);
        let grid = c.grid;
        c.apply_grid(grid, cw, ch, m.dpi);
        if c.minimized {
            c.rect.height = m.collapsed_height(&c.style);
        }
        c.rect.width = c.rect.width.max(m.min_width());
        let rect = c.rect;
        if cwin::window_size(hwnd) != (rect.width, rect.height) {
            cwin::apply_rect(hwnd, rect);
        }
        self.request_render(id);
    }

    fn set_minimized(&mut self, id: ContainerId, minimized: Option<bool>) {
        let Some(hwnd) = self.hwnd_of(id) else { return };
        let m = cwin::metrics(hwnd);
        let Some(c) = self.manager.get_mut(id) else {
            return;
        };
        let collapsed = m.collapsed_height(&c.style);
        match minimized {
            Some(true) => {
                c.minimize(collapsed);
            }
            Some(false) => {
                c.restore();
            }
            None => c.toggle_minimized(collapsed),
        }
        if !c.minimized {
            if let Some(v) = self.views.get_mut(&id) {
                v.temp_expanded = false;
            }
        }
        let rect = c.rect;
        cwin::apply_rect(hwnd, rect);
        self.request_render(id);
        self.schedule_save();
    }

    fn toggle_minimized(&mut self, id: ContainerId) {
        self.set_minimized(id, None);
    }

    fn for_all(&mut self, f: impl Fn(&mut App, ContainerId)) {
        let ids: Vec<ContainerId> = self.manager.iter().map(|c| c.id).collect();
        for id in ids {
            f(self, id);
        }
    }

    fn set_visible(&mut self, visible: bool) {
        self.visible = visible;
        for v in self.views.values() {
            unsafe {
                let _ = ShowWindow(v.hwnd, if visible { SW_SHOWNOACTIVATE } else { SW_HIDE });
            }
        }
        if visible {
            self.restack();
        }
        unsafe {
            let _ = PostMessageW(self.main, WM_TIMER, WPARAM(TIMER_SAVE), LPARAM(0));
        }
    }

    /// Bring back containers whose title bar is no longer on any screen.
    fn rescue_offscreen(&mut self) {
        let areas = monitors::work_areas();
        let ids: Vec<ContainerId> = self.manager.iter().map(|c| c.id).collect();
        for id in ids {
            let Some(hwnd) = self.hwnd_of(id) else {
                continue;
            };
            let m = cwin::metrics(hwnd);
            let Some(c) = self.manager.get_mut(id) else {
                continue;
            };
            let title_h = m.collapsed_height(&c.style);
            if let Some(new_rect) = monitors::rescue_position(c.rect, title_h, m.scale(32), &areas)
            {
                tracing::info!("container {id} rescued from {:?} to {new_rect:?}", c.rect);
                c.set_rect_from_window(new_rect);
                cwin::apply_rect(hwnd, new_rect);
            }
        }
    }

    /// Bring every item up to date with the file system (see
    /// `shell::fsref::check_item`). Cheap: one attribute query per item.
    fn check_paths(&mut self) {
        let ids: Vec<ContainerId> = self.manager.iter().map(|c| c.id).collect();
        for id in ids {
            let (mut repaint, mut save) = (false, false);
            if let Some(c) = self.manager.get_mut(id) {
                for it in c.items.iter_mut() {
                    let (r, s) = crate::shell::fsref::check_item(it);
                    repaint |= r;
                    save |= s;
                }
            }
            if save {
                self.update(id, |_| {});
            } else if repaint {
                self.request_icons(id);
                self.request_render(id);
            }
        }
    }

    /// Ask the icon worker for every icon this container displays.
    fn request_icons(&mut self, id: ContainerId) {
        let (Some(c), Some(hwnd)) = (self.manager.get(id), self.hwnd_of(id)) else {
            return;
        };
        let m = cwin::metrics(hwnd);
        let size =
            crate::container::grid::scale(u32::from(c.grid.icon_size()), m.dpi).max(16) as u32;
        // Fixed Size may shrink icons: also request the smaller sizes lazily
        // through the render path (IconStore::get schedules missing ones).
        for item in &c.items {
            self.icons.request(item.effective_path(), size);
        }
    }

    /// Save shortly (several changes in a row are written once).
    fn schedule_save(&self) {
        unsafe {
            SetTimer(self.main, TIMER_SAVE, SAVE_DELAY_MS, None);
        }
        // Membership may have changed: the desktop layer follows at once.
        if self.desktop_layer {
            crate::desktop::engine::set_members(self.members());
        }
    }

    /// Containers as they must be persisted, front-most first. A container
    /// expanded only temporarily by a drag is saved minimized.
    fn persisted_containers(&self) -> Vec<Container> {
        self.manager
            .in_z_order()
            .into_iter()
            .map(|c| {
                let mut c = c.clone();
                if let (Some(v), true) = (self.views.get(&c.id), !c.minimized) {
                    if v.temp_expanded {
                        let m = cwin::metrics(v.hwnd);
                        c.minimize(m.collapsed_height(&c.style));
                    }
                }
                c
            })
            .collect()
    }

    /// Two example containers for the very first start.
    fn create_demo_containers(&mut self) {
        let scale = |v: i32| v * unsafe { GetDpiForSystem() } as i32 / 96;
        let work = monitors::work_areas()
            .iter()
            .find(|a| a.primary)
            .map(|a| a.work)
            .unwrap_or(Rect::new(0, 0, 1280, 720));
        let (x, y) = (work.x + scale(120), work.y + scale(120));
        self.create_container("🎮 Gaming", Some(Rect::new(x, y, scale(340), scale(240))));
        self.create_container(
            "💻 Développement",
            Some(Rect::new(
                x + scale(220),
                y + scale(160),
                scale(340),
                scale(240),
            )),
        );
        self.created_count = 2;
    }

    /// Load `containers.json` (recovering from corruption), repair
    /// interrupted Organisation-mode moves and create the windows. Returns a
    /// message for the user when something had to be recovered.
    fn load_configuration(&mut self) -> Option<String> {
        use crate::storage::Source;
        let loaded = crate::storage::load(&self.data_dir);
        crate::render::theme::set_mode(loaded.preferences.theme);
        crate::ui::native_theme::apply_menus(crate::render::theme::current().kind);
        if loaded.preferences.desktop_layer {
            // Started from the message loop, once the state is released.
            unsafe {
                let _ = PostMessageW(self.main, WM_APP_DESKTOP_START, WPARAM(0), LPARAM(0));
            }
        }
        let mut containers = loaded.containers;
        let desktop = crate::shell::organize::desktop_dir();
        let repairs = crate::shell::organize::reconcile(
            &mut containers,
            &crate::shell::organize::store_dir(),
            desktop.as_deref(),
        );
        for r in &repairs {
            tracing::warn!("organisation mode repaired at start-up: {r}");
        }
        let corrupt = loaded
            .corrupt_moved_to
            .as_ref()
            .map(|p| format!("\n\nLe fichier illisible a été conservé :\n{}", p.display()))
            .unwrap_or_default();
        let notice = match &loaded.source {
            Source::Fresh | Source::Main => None,
            Source::Backup(from) => Some(format!(
                "La configuration de NEST était illisible ; la sauvegarde la plus récente a été utilisée :\n{}{corrupt}",
                from.display()
            )),
            Source::Unrecoverable => Some(format!(
                "La configuration de NEST était illisible et aucune sauvegarde n'est utilisable : NEST repart d'une configuration neuve.{corrupt}"
            )),
        };
        if containers.is_empty() {
            self.create_demo_containers();
        } else {
            tracing::info!(
                "{} container(s) loaded ({:?})",
                containers.len(),
                loaded.source
            );
            self.manager = ContainerManager::from_containers(containers);
            let ids: Vec<ContainerId> = self.manager.z_order().to_vec();
            self.created_count = ids.len() as i32;
            for id in ids {
                if self.attach_window(id).is_some() {
                    self.relayout(id);
                }
            }
            self.rescue_offscreen();
        }
        if loaded.source == Source::Main {
            crate::storage::session_backup(&self.data_dir);
        }
        // Items renamed or moved while NEST was not running; identities of
        // items saved by older versions (filled in, nothing else changes).
        self.check_paths();
        self.publish_desktop_filter(false);
        // Write a good file right away after a first start, a recovery or a repair.
        if loaded.source != Source::Main || !repairs.is_empty() {
            self.save_now();
        } else {
            self.persist_ok = true;
        }
        notice
    }

    /// Write the configuration now (atomic). Returns a status line.
    fn save_now(&mut self) -> String {
        unsafe {
            let _ = KillTimer(self.main, TIMER_SAVE);
        }
        let preferences = crate::storage::Preferences {
            theme: crate::render::theme::mode(),
            desktop_layer: self.desktop_layer,
        };
        let json = crate::storage::to_json(&self.persisted_containers(), preferences);
        self.publish_desktop_filter(false);
        match crate::storage::save_atomic(&self.data_dir, &json) {
            Ok(()) => {
                if !self.persist_ok {
                    tracing::info!("configuration saved");
                }
                self.persist_ok = true;
                format!(
                    "saved {} container(s), {} bytes",
                    self.manager.iter().count(),
                    json.len()
                )
            }
            Err(e) => {
                self.persist_ok = false;
                tracing::error!("saving the configuration failed: {e}");
                format!("error: {e}")
            }
        }
    }

    fn handle_tray_command(&mut self, command: u32) {
        match command {
            cmd::NEW => {
                self.create_container("📁 Nouveau container", None);
            }
            cmd::SHOW_ALL => self.set_visible(true),
            cmd::HIDE_ALL => self.set_visible(false),
            cmd::EXPAND_ALL => self.for_all(|app, id| app.set_minimized(id, Some(false))),
            cmd::MINIMIZE_ALL => self.for_all(|app, id| app.set_minimized(id, Some(true))),
            cmd::LOCK_ALL => self.for_all(|app, id| app.update(id, |c| c.locked = true)),
            cmd::UNLOCK_ALL => self.for_all(|app, id| app.update(id, |c| c.locked = false)),
            _ => {}
        }
    }

    /// Publish the desktop filter (see `shell::desktop_filter`); `empty` when
    /// NEST quits, so no desktop icon stays left out without NEST showing it.
    fn publish_desktop_filter(&self, empty: bool) {
        use crate::shell::desktop_filter as df;
        let desktops = df::desktop_dirs();
        let items = self
            .manager
            .iter()
            .flat_map(|c| c.items.iter())
            .filter(|_| !empty);
        let text = df::build(items, &desktops, std::process::id());
        match df::publish(&df::path(), &text) {
            Ok(true) => tracing::debug!("desktop filter published"),
            Ok(false) => {}
            Err(e) => tracing::warn!("publishing the desktop filter failed: {e}"),
        }
    }

    fn shutdown(&mut self) {
        self.save_now();
        // The shell's desktop shows every icon again.
        crate::desktop::engine::stop();
        self.publish_desktop_filter(true);
        self.tray.remove();
        unsafe {
            if !self.hook.is_invalid() {
                let _ = UnhookWinEvent(self.hook);
            }
            let _ = KillTimer(self.main, TIMER_RESTACK);
            let _ = KillTimer(self.main, TIMER_RESCUE);
            for v in self.views.values() {
                crate::shell::dragdrop::revoke(v.hwnd);
                let _ = DestroyWindow(v.hwnd);
            }
            for icon in self.app_icons {
                let _ = DestroyIcon(icon);
            }
        }
        self.views.clear();
        tracing::info!("NEST stopped");
    }
}

// ---------------------------------------------------------------------------
// Menus.
// ---------------------------------------------------------------------------

/// A menu entry: id (0 = separator), label, enabled, optional submenu.
pub(crate) struct MenuEntry {
    pub id: u32,
    pub label: String,
    pub enabled: bool,
    pub checked: bool,
    pub submenu: Vec<MenuEntry>,
}

impl MenuEntry {
    pub fn item(id: u32, label: impl Into<String>) -> Self {
        Self {
            id,
            label: label.into(),
            enabled: true,
            checked: false,
            submenu: Vec::new(),
        }
    }

    pub fn check(id: u32, label: impl Into<String>, checked: bool) -> Self {
        Self {
            checked,
            ..Self::item(id, label)
        }
    }

    pub fn disabled(id: u32, label: impl Into<String>) -> Self {
        Self {
            enabled: false,
            ..Self::item(id, label)
        }
    }

    pub fn separator() -> Self {
        Self::item(0, "")
    }

    pub fn submenu(label: impl Into<String>, entries: Vec<MenuEntry>) -> Self {
        Self {
            enabled: !entries.is_empty(),
            submenu: entries,
            ..Self::item(0, label)
        }
    }
}

unsafe fn build_menu(entries: &[MenuEntry]) -> Option<HMENU> {
    let menu = CreatePopupMenu().ok()?;
    for e in entries {
        let wide: Vec<u16> = e.label.encode_utf16().chain(Some(0)).collect();
        let mut grayed = if e.enabled {
            MF_STRING
        } else {
            MF_STRING | MF_GRAYED
        };
        if e.checked {
            grayed |= windows::Win32::UI::WindowsAndMessaging::MF_CHECKED;
        }
        if !e.submenu.is_empty() || (e.id == 0 && !e.label.is_empty()) {
            let sub = build_menu(&e.submenu)?;
            let _ = AppendMenuW(
                menu,
                grayed | MF_POPUP,
                sub.0 as usize,
                PCWSTR(wide.as_ptr()),
            );
        } else if e.id == 0 {
            let _ = AppendMenuW(menu, MF_SEPARATOR, 0, None);
        } else {
            let _ = AppendMenuW(menu, grayed, e.id as usize, PCWSTR(wide.as_ptr()));
        }
    }
    Some(menu)
}

/// Show a popup menu at the cursor; returns the chosen command. Must be called
/// without the app state borrowed (modal loop).
pub(crate) fn track_menu(entries: &[MenuEntry]) -> Option<u32> {
    track_menu_at(entries, None)
}

/// [`track_menu`] at a screen point (keyboard menus: Shift+F10, Menu key)
/// instead of the cursor.
pub(crate) fn track_menu_at(entries: &[MenuEntry], at: Option<(i32, i32)>) -> Option<u32> {
    let main = main_hwnd();
    unsafe {
        let menu = build_menu(entries)?;
        let mut pt = POINT::default();
        let _ = GetCursorPos(&mut pt);
        if let Some((x, y)) = at.or_else(|| MENU_AT.with(|m| m.take())) {
            pt = POINT { x, y };
        }
        // Who had the keyboard before the menu (A4): the hidden main window
        // must not keep it once the menu is closed.
        let before = crate::ui::focus::Saved::now();
        // Required so the menu closes when clicking elsewhere (documented
        // TrackPopupMenu remark). The main window is hidden; containers keep
        // their place thanks to WM_WINDOWPOSCHANGING filtering.
        let _ = SetForegroundWindow(main);
        let chosen = TrackPopupMenu(
            menu,
            TPM_RETURNCMD | TPM_RIGHTBUTTON,
            pt.x,
            pt.y,
            0,
            main,
            None,
        );
        let _ = PostMessageW(main, WM_NULL, WPARAM(0), LPARAM(0));
        let _ = DestroyMenu(menu);
        let chosen = chosen.0 as u32;
        before.restore(main, chosen != 0);
        (chosen != 0).then_some(chosen)
    }
}

/// Write the configuration now (settings panel "Terminé").
pub fn save_now() {
    let _ = with_app(|a| a.save_now());
}

/// Themed information box (see [crate::ui::dialog]).
pub(crate) fn inform(title: &str, text: &str) {
    crate::ui::dialog::inform(None, title, text);
}

/// Themed error box (see [crate::ui::dialog]).
pub(crate) fn error(title: &str, text: &str) {
    crate::ui::dialog::error(None, title, text);
}

fn show_container_menu(id: ContainerId, slot: Option<usize>) {
    let Some(c) = container(id) else { return };
    let entries = vec![
        MenuEntry::item(cmd::SETTINGS, "Paramètres…"),
        MenuEntry::item(cmd::GRID, format!("Grille ({})…", c.grid.size())),
        MenuEntry::separator(),
        MenuEntry::item(
            crate::shell::dialogs::CMD_ADD_FILES,
            "Ajouter des fichiers ou applications…",
        ),
        MenuEntry::item(
            crate::shell::dialogs::CMD_ADD_FOLDER,
            "Ajouter un dossier existant…",
        ),
        MenuEntry::item(cmd::NEW_FOLDER, "Nouveau dossier…"),
        MenuEntry::separator(),
        MenuEntry::item(
            cmd::TOGGLE_MIN,
            if c.minimized {
                "Déployer"
            } else {
                "Minimiser"
            },
        ),
        MenuEntry::item(
            cmd::TOGGLE_LOCK,
            if c.locked {
                "Déverrouiller"
            } else {
                "Verrouiller"
            },
        ),
        MenuEntry::separator(),
        MenuEntry::item(cmd::FRONT, "Premier plan (entre containers)"),
        MenuEntry::item(cmd::BACK, "Arrière-plan (entre containers)"),
        MenuEntry::separator(),
        MenuEntry::item(cmd::DUPLICATE, "Dupliquer"),
        MenuEntry::item(cmd::DELETE, "Supprimer le container…"),
    ];
    let Some(choice) = track_menu(&entries) else {
        return;
    };
    match choice {
        cmd::SETTINGS => perform(Action::OpenSettings(id)),
        cmd::GRID => perform(Action::OpenGridPicker(id)),
        crate::shell::dialogs::CMD_ADD_FILES | crate::shell::dialogs::CMD_ADD_FOLDER => {
            let folders = choice == crate::shell::dialogs::CMD_ADD_FOLDER;
            let paths = crate::shell::dialogs::pick(folders);
            if !paths.is_empty() {
                add_paths(id, slot, paths);
            }
        }
        cmd::NEW_FOLDER => crate::shell::item_menu::new_folder(id, slot),
        cmd::TOGGLE_MIN => toggle_minimized(id),
        cmd::TOGGLE_LOCK => update_container(id, |c| c.locked = !c.locked),
        cmd::FRONT => focus_container(id),
        cmd::BACK => {
            with_app(|app| {
                if app.manager.send_to_back(id) {
                    app.restack();
                    app.schedule_save();
                }
            });
        }
        cmd::DUPLICATE => {
            with_app(|app| app.duplicate(id));
        }
        cmd::DELETE
            if crate::ui::dialog::confirm_danger(
                None,
                "Supprimer ce container ?",
                "Seul le container est supprimé : aucun fichier, raccourci ou application n'est touché. Les raccourcis rangés par NEST retournent sur le bureau.",
                "Supprimer",
            ) => {
                with_app(|app| app.delete(id));
            }
        _ => {}
    }
}

fn show_item_menu(id: ContainerId, item: ItemId) {
    crate::shell::item_menu::show(id, item);
}

/// Add file-system paths or shell parsing names to a container at a slot.
pub fn add_paths(
    id: ContainerId,
    slot: Option<usize>,
    targets: Vec<crate::shell::dragdrop::DroppedItem>,
) -> usize {
    with_app(|app| {
        let existing: Vec<String> = app
            .manager
            .get(id)
            .map(|c| c.items.iter().map(|i| i.target.to_lowercase()).collect())
            .unwrap_or_default();
        let mut seen = existing;
        let items: Vec<_> = targets
            .into_iter()
            .filter(|t| {
                let key = t.target.to_lowercase();
                if seen.contains(&key) {
                    tracing::info!("already in container {id}, not added twice: {:?}", t.target);
                    false
                } else {
                    seen.push(key);
                    true
                }
            })
            .map(|t| {
                let item_id = app.manager.alloc_item_id();
                let mut item =
                    crate::container::item::Item::new(item_id, t.target, t.is_dir, t.name);
                item.file_ref = crate::shell::fsref::file_ref(&item.target);
                item
            })
            .collect();
        let n = items.len();
        if let Some(c) = app.manager.get_mut(id) {
            for i in &items {
                tracing::info!(
                    "item added to container {id}: {:?} ({:?})",
                    i.target,
                    i.kind
                );
            }
            c.add_items(items, slot);
        }
        app.update(id, |_| {});
        n
    })
    .unwrap_or(0)
}

/// Re-apply the Z-order now (desktop layer creation); deferred if busy.
pub fn restack_all() {
    if with_app(|app| app.restack()).is_none() {
        unsafe {
            let _ = PostMessageW(main_hwnd(), WM_APP_RESTACK, WPARAM(0), LPARAM(0));
        }
    }
}

/// "Créer un container" (tray, desktop layer menu).
pub fn new_container() {
    with_app(|app| app.create_container("📁 Nouveau container", None));
}

/// Turn the NEST desktop layer on or off (preference saved). If it cannot
/// start, the shell's desktop simply stays visible.
pub fn set_desktop_layer(on: bool) {
    let mut ok = true;
    if on {
        let members = with_app(|app| app.members()).unwrap_or_default();
        if let Err(e) = crate::desktop::engine::start(members) {
            tracing::warn!("desktop layer not started: {e}");
            ok = false;
            if !automation::enabled() {
                error(
                    "Bureau NEST indisponible",
                    &format!("{e}\n\nLe bureau Windows reste affiché, avec toutes ses icônes."),
                );
            }
        }
    } else {
        crate::desktop::engine::stop();
    }
    with_app(|app| {
        app.desktop_layer = on && ok;
        app.schedule_save();
    });
}

/// Container items put on the NEST desktop layer at a screen point
/// (automation; the mouse path goes through the internal drag).
pub fn items_to_desktop(id: ContainerId, items: &[ItemId], x: i32, y: i32) -> usize {
    with_app(|app| app.items_to_desktop(id, items, x, y)).unwrap_or(0)
}
pub fn desktop_layer_enabled() -> bool {
    with_app(|app| app.desktop_layer).unwrap_or(false)
}

pub(crate) fn write_bmp_pub(
    path: &str,
    w: i32,
    h: i32,
    px: &[u8],
) -> std::result::Result<(), String> {
    automation::write_bmp(path, w, h, px)
}

/// "Thème de l'interface" submenu (the current mode is checked).
fn theme_menu() -> MenuEntry {
    let mode = theme::mode();
    let system = match theme::resolve(ThemeMode::System, &theme::system::read()).kind {
        theme::ThemeKind::Light => "clair",
        theme::ThemeKind::Dark => "sombre",
        theme::ThemeKind::HighContrast => "contraste élevé",
    };
    let entries = ThemeMode::ALL
        .iter()
        .map(|&m| {
            let (id, label) = match m {
                ThemeMode::System => (
                    cmd::THEME_SYSTEM,
                    format!("{} (actuellement : {system})", m.label()),
                ),
                ThemeMode::Light => (cmd::THEME_LIGHT, m.label().to_string()),
                ThemeMode::Dark => (cmd::THEME_DARK, m.label().to_string()),
            };
            MenuEntry::check(id, label, m == mode)
        })
        .collect();
    MenuEntry::submenu("Thème de l'interface", entries)
}

/// Change the interface theme preference: persisted, applied to the open
/// windows without restarting. Container colours are not affected.
pub fn set_theme_mode(mode: ThemeMode) {
    let changed = theme::set_mode(mode);
    with_app(|app| app.schedule_save());
    if changed {
        crate::ui::on_theme_changed();
    }
}

/// Windows settings changed: re-read the theme, redraw if it changed.
fn on_system_theme_event() {
    if theme::refresh() {
        crate::ui::on_theme_changed();
    }
}

fn show_tray_menu() {
    let entries = vec![
        MenuEntry::item(cmd::NEW, "Créer un container"),
        MenuEntry::separator(),
        MenuEntry::item(cmd::SHOW_ALL, "Afficher tous les containers"),
        MenuEntry::item(cmd::HIDE_ALL, "Masquer tous les containers"),
        MenuEntry::item(cmd::EXPAND_ALL, "Déployer tous les containers"),
        MenuEntry::item(cmd::MINIMIZE_ALL, "Minimiser tous les containers"),
        MenuEntry::item(cmd::LOCK_ALL, "Verrouiller tous les containers"),
        MenuEntry::item(cmd::UNLOCK_ALL, "Déverrouiller tous les containers"),
        MenuEntry::separator(),
        if organized_count() > 0 {
            MenuEntry::item(
                cmd::RESTORE_ALL,
                format!(
                    "Restaurer sur le bureau les raccourcis rangés ({})",
                    organized_count()
                ),
            )
        } else {
            MenuEntry::disabled(
                cmd::RESTORE_ALL,
                "Restaurer sur le bureau les raccourcis rangés",
            )
        },
        MenuEntry::separator(),
        MenuEntry::check(
            cmd::DESKTOP_LAYER,
            "Bureau NEST : masquer les icônes rangées",
            desktop_layer_enabled(),
        ),
        theme_menu(),
        MenuEntry::item(cmd::ABOUT, "À propos de NEST"),
        MenuEntry::separator(),
        MenuEntry::item(cmd::QUIT, "Quitter NEST"),
    ];
    let Some(choice) = track_menu(&entries) else {
        return;
    };
    match choice {
        cmd::ABOUT => inform(
            &format!("NEST {}", env!("CARGO_PKG_VERSION")),
            "Native Desktop Container Manager\n\nYour desktop. Your territory.\n\n100 % Rust · local · sans télémétrie",
        ),
        cmd::QUIT => unsafe {
            let _ = DestroyWindow(main_hwnd());
        },
        cmd::THEME_SYSTEM => set_theme_mode(ThemeMode::System),
        cmd::THEME_LIGHT => set_theme_mode(ThemeMode::Light),
        cmd::THEME_DARK => set_theme_mode(ThemeMode::Dark),
        cmd::DESKTOP_LAYER => set_desktop_layer(!desktop_layer_enabled()),
        cmd::RESTORE_ALL => {
            if crate::ui::dialog::confirm(
                None,
                &format!(
                    "Remettre sur le bureau les {} raccourci(s) rangé(s) par NEST ?",
                    organized_count()
                ),
                "Ils restent affichés dans leurs containers, comme simples références.",
                "Remettre sur le bureau",
            ) {
                let n = restore_all_organized();
                inform(
                    "Raccourcis remis sur le bureau",
                    &format!("{n} raccourci(s) remis sur le bureau."),
                );
            }
        }
        other => {
            with_app(|app| app.handle_tray_command(other));
        }
    }
}

// ---------------------------------------------------------------------------
// Hidden main window and WinEvent hook.
// ---------------------------------------------------------------------------

unsafe extern "system" fn on_win_event(
    _hook: HWINEVENTHOOK,
    event: u32,
    hwnd: HWND,
    _id_object: i32,
    _id_child: i32,
    _thread: u32,
    _time: u32,
) {
    let main = main_hwnd();
    if event == EVENT_SYSTEM_FOREGROUND && !main.is_invalid() {
        let _ = PostMessageW(main, WM_APP_RESTACK, WPARAM(hwnd.0 as usize), LPARAM(0));
    }
}

unsafe extern "system" fn main_wndproc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    let taskbar_created = TASKBAR_CREATED.with(Cell::get);
    match msg {
        WM_APP_TRAY => {
            match (lparam.0 & 0xFFFF) as u32 {
                WM_RBUTTONUP | WM_CONTEXTMENU => show_tray_menu(),
                WM_LBUTTONDBLCLK => {
                    with_app(|app| app.set_visible(true));
                }
                _ => {}
            }
            LRESULT(0)
        }
        WM_APP_RESTACK => {
            let foreground = HWND(wparam.0 as *mut _);
            with_app(|app| {
                app.refresh_mode(foreground);
                app.restack();
            });
            crate::desktop::engine::show_pending();
            // Wallpaper changed without a broadcast (slide show)? Cheap check.
            crate::desktop::engine::check_wallpaper();
            // Explorer may finish its own reordering (Win+D) slightly later:
            // one deferred pass, then the timer is killed. No polling.
            let _ = SetTimer(hwnd, TIMER_RESTACK, 250, None);
            // The user may have renamed, moved or deleted an original in
            // another window: check the paths once (one-shot timer).
            let _ = SetTimer(hwnd, TIMER_PATHS, 200, None);
            LRESULT(0)
        }
        WM_APP_DESKTOP_START => {
            set_desktop_layer(true);
            LRESULT(0)
        }
        WM_APP_DESKTOP_CHANGED => {
            let _ = SetTimer(hwnd, TIMER_DESKTOP, 150, None);
            LRESULT(0)
        }
        WM_TIMER if wparam.0 == TIMER_DESKTOP => {
            let _ = KillTimer(hwnd, TIMER_DESKTOP);
            crate::desktop::engine::refresh();
            LRESULT(0)
        }
        WM_TIMER if wparam.0 == TIMER_LAYOUT => {
            let _ = KillTimer(hwnd, TIMER_LAYOUT);
            crate::desktop::engine::on_display_change();
            LRESULT(0)
        }
        WM_APP_ICONS_READY => {
            crate::desktop::engine::on_icons_ready();
            with_app(|app| {
                app.icons.collect();
                for v in app.views.values_mut() {
                    v.surface.clear_bitmaps();
                    cwin::request_render(v.hwnd);
                }
            });
            LRESULT(0)
        }
        WM_TIMER if wparam.0 == TIMER_SAVE => {
            let _ = KillTimer(hwnd, TIMER_SAVE);
            if with_app(|app| app.save_now()).is_none() {
                // State busy: retry shortly.
                let _ = SetTimer(hwnd, TIMER_SAVE, SAVE_DELAY_MS, None);
            }
            // Every container change schedules a save: the desktop layer
            // places again icons a container now covers (LOT 5).
            crate::desktop::engine::containers_changed();
            LRESULT(0)
        }
        WM_TIMER if wparam.0 == TIMER_PATHS => {
            let _ = KillTimer(hwnd, TIMER_PATHS);
            with_app(|app| app.check_paths());
            LRESULT(0)
        }
        WM_ENDSESSION => {
            // Log-off / shutdown: the process may be ended without WM_DESTROY.
            if wparam.0 != 0 {
                with_app(|app| app.save_now());
            }
            LRESULT(0)
        }
        WM_TIMER => {
            let _ = KillTimer(hwnd, wparam.0);
            with_app(|app| {
                if wparam.0 == TIMER_RESCUE {
                    app.refresh_mode(HWND::default());
                    app.rescue_offscreen();
                } else {
                    let fg = windows::Win32::UI::WindowsAndMessaging::GetForegroundWindow();
                    app.refresh_mode(fg);
                }
                app.restack();
            });
            if wparam.0 == TIMER_RESCUE {
                // Resume, display change: the wallpaper may have changed.
                crate::desktop::engine::check_wallpaper();
            }
            LRESULT(0)
        }
        WM_DISPLAYCHANGE | WM_SETTINGCHANGE => {
            let _ = SetTimer(hwnd, TIMER_RESCUE, 500, None);
            // Displays, work area, taskbar position or auto-hide may have
            // changed: the layer compares and rebuilds only if needed (A1).
            let _ = SetTimer(hwnd, TIMER_LAYOUT, 500, None);
            if msg == WM_SETTINGCHANGE {
                // "ImmersiveColorSet" (app theme), SPI_SETHIGHCONTRAST and
                // others: re-reading two registry values is cheap.
                on_system_theme_event();
            }
            DefWindowProcW(hwnd, msg, wparam, lparam)
        }
        WM_SYSCOLORCHANGE => {
            on_system_theme_event();
            DefWindowProcW(hwnd, msg, wparam, lparam)
        }
        WM_POWERBROADCAST => {
            if wparam.0 as u32 == PBT_APMRESUMEAUTOMATIC || wparam.0 as u32 == PBT_APMRESUMESUSPEND
            {
                let _ = SetTimer(hwnd, TIMER_RESCUE, 1000, None);
            }
            LRESULT(1)
        }
        WM_COPYDATA if automation::enabled() => {
            let cds = &*(lparam.0 as *const windows::Win32::System::DataExchange::COPYDATASTRUCT);
            if cds.dwData != automation::NEST_COPYDATA_TAG || cds.lpData.is_null() {
                return LRESULT(0);
            }
            let bytes = std::slice::from_raw_parts(cds.lpData as *const u8, cds.cbData as usize);
            let line = String::from_utf8_lossy(bytes).to_string();
            let reply = automation::execute(line.trim());
            tracing::info!("automation: {line:?} -> {} bytes", reply.len());
            let _ = std::fs::write(automation::reply_path(), reply);
            LRESULT(1)
        }
        WM_DESTROY => {
            crate::ui::settings::close_all();
            with_app(App::shutdown);
            PostQuitMessage(0);
            LRESULT(0)
        }
        _ if taskbar_created != 0 && msg == taskbar_created => {
            // Explorer (re)started: new tray, new desktop window.
            tracing::info!("TaskbarCreated: re-registering tray icon and desktop anchor");
            with_app(|app| {
                app.tray.add();
                app.refresh_mode(HWND::default());
                app.restack();
            });
            LRESULT(0)
        }
        _ => DefWindowProcW(hwnd, msg, wparam, lparam),
    }
}

/// Initialise everything and run the message loop until "Quit".
pub fn run() -> Result<()> {
    unsafe {
        let instance: HINSTANCE = GetModuleHandleW(None)?.into();
        crate::shell::dragdrop::init();
        let big = icon::create_icon(GetSystemMetrics(SM_CXICON))?;
        let small = icon::create_icon(GetSystemMetrics(SM_CXSMICON))?;

        let main_class = WNDCLASSEXW {
            cbSize: std::mem::size_of::<WNDCLASSEXW>() as u32,
            lpfnWndProc: Some(main_wndproc),
            hInstance: instance,
            hIcon: big,
            hIconSm: small,
            lpszClassName: MAIN_CLASS,
            ..Default::default()
        };
        if RegisterClassExW(&main_class) == 0 {
            return Err(windows::core::Error::from_win32());
        }
        cwin::register_class(instance, small)?;
        crate::desktop::engine::register_class(instance)?;
        crate::ui::register_classes(instance, big, small)?;

        // Hidden top-level window (not message-only: it must receive
        // broadcasts such as WM_DISPLAYCHANGE and TaskbarCreated).
        let main = CreateWindowExW(
            WS_EX_TOOLWINDOW,
            MAIN_CLASS,
            w!("NEST"),
            WS_OVERLAPPED,
            0,
            0,
            0,
            0,
            HWND::default(),
            HMENU::default(),
            instance,
            None,
        )?;

        let tray = TrayIcon::new(main, small, WM_APP_TRAY);
        tray.add();

        let hook = SetWinEventHook(
            EVENT_SYSTEM_FOREGROUND,
            EVENT_SYSTEM_FOREGROUND,
            None,
            Some(on_win_event),
            0,
            0,
            WINEVENT_OUTOFCONTEXT | WINEVENT_SKIPOWNPROCESS,
        );
        if hook.is_invalid() {
            tracing::warn!("SetWinEventHook failed: Win+D handling disabled");
        }

        let mode = IntegrationMode::detect();
        tracing::info!("integration mode: {}", mode.label());

        let app = App {
            instance,
            main,
            manager: ContainerManager::new(),
            views: HashMap::new(),
            mode,
            visible: true,
            tray,
            app_icons: [big, small],
            hook,
            created_count: 0,
            icons: IconStore::start(main),
            drag: None,
            data_dir: crate::data_dir(),
            persist_ok: false,
            desktop_layer: false,
        };
        MAIN_HWND.with(|c| c.set(main.0 as isize));
        TASKBAR_CREATED.with(|c| c.set(RegisterWindowMessageW(w!("TaskbarCreated"))));
        APP.with(|cell| *cell.borrow_mut() = Some(app));

        let notice = with_app(App::load_configuration).flatten();
        if let Some(text) = notice {
            tracing::warn!("{text}");
            if !automation::enabled() {
                inform("NEST", &text);
            }
        }

        tracing::info!("NEST ready");
        let mut msg = MSG::default();
        while GetMessageW(&mut msg, HWND::default(), 0, 0).as_bool() {
            if crate::ui::translate_dialog_message(&msg) {
                continue;
            }
            let _ = TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
        APP.with(|cell| cell.borrow_mut().take());
    }
    Ok(())
}
