//! DesktopEngine: the optional NEST desktop layer (D17).
//!
//! When enabled, NEST draws the desktop itself — the Windows wallpaper and
//! the *free* desktop icons, i.e. every desktop item that is not shown in a
//! container — in one window per display, stacked directly above the
//! shell's desktop window (Explorer, WinRust or any other shell) and below
//! the containers. The shell is never modified: no attribute, no setting,
//! no injection, no file moved. Its desktop is only covered.
//!
//! Each window covers the display's *work area*, never the whole display
//! (A1): a foreground window covering a display is taken by Windows 11 for
//! a full-screen application and the taskbar hides. The wallpaper is
//! composed for the whole display and cut to the window, so it lines up
//! with what Windows shows under the taskbar.
//!
//! Recovery is structural: the layer exists only while NEST runs. If NEST
//! quits, crashes or is uninstalled, its windows vanish with the process
//! and the shell's own desktop, with every icon, is visible again. Nothing
//! has to be restored.
//!
//! * Icons: [`super::provider`] (content of the desktop folders, system
//!   icons, minus container members), placed by [`super::placement`] on
//!   every display (free or grid-aligned positions, saved per display in
//!   `desktop-layout.json`, never in the desktop folders).
//! * Wallpaper: [`super::wallpaper`], recomposed when Windows announces a
//!   change (`SPI_SETDESKWALLPAPER`), when its cheap fingerprint changed
//!   (checked on foreground changes: slide shows) or the displays change.
//! * Changes made outside NEST: one change-notification handle per desktop
//!   folder, waited on by one thread while the layer is on (no polling).
//! * Interaction: click / Ctrl+click / rubber band / Ctrl+A select, arrows
//!   move the focus, Enter and double-click open, F2 renames on disk (never
//!   over an existing name), right-click and Shift+F10 open menus. Dragging
//!   icons onto the layer only repositions them; onto a container, a folder
//!   or an application it is a shell drag (the target decides; NEST never
//!   deletes after a drag). Dropping files from elsewhere is handed to the
//!   desktop folder (same result as a drop on the Windows desktop) and the
//!   new icons appear where they were dropped. UI Automation exposes the
//!   icons as focusable list items.

use std::cell::{Cell, RefCell};
use std::collections::HashSet;
use std::path::PathBuf;
use std::time::{Duration, Instant};

use windows::core::{implement, w, HSTRING, PCWSTR};
use windows::Win32::Foundation::{HANDLE, HINSTANCE, HWND, LPARAM, LRESULT, POINT, POINTL, WPARAM};
use windows::Win32::Graphics::Direct2D::Common::D2D_RECT_F;
use windows::Win32::Graphics::Gdi::{
    BeginPaint, ClientToScreen, EndPaint, InvalidateRect, PAINTSTRUCT,
};
use windows::Win32::System::Com::IDataObject;
use windows::Win32::System::Ole::{
    IDropTarget, IDropTarget_Impl, RegisterDragDrop, RevokeDragDrop, DROPEFFECT, DROPEFFECT_MOVE,
    DROPEFFECT_NONE,
};
use windows::Win32::System::SystemServices::MODIFIERKEYS_FLAGS;
use windows::Win32::UI::Input::KeyboardAndMouse::{
    DragDetect, GetKeyState, ReleaseCapture, SetCapture, SetFocus, TrackMouseEvent, TME_LEAVE,
    TRACKMOUSEEVENT, VIRTUAL_KEY, VK_A, VK_APPS, VK_CONTROL, VK_DOWN, VK_END, VK_ESCAPE, VK_F10,
    VK_F2, VK_F5, VK_F6, VK_HOME, VK_LEFT, VK_N, VK_RETURN, VK_RIGHT, VK_SHIFT, VK_SPACE, VK_UP,
};
use windows::Win32::UI::WindowsAndMessaging::*;

use crate::app::{self, MenuEntry};
use crate::container::model::Rect;
use crate::container::style::Rgb;
use crate::render::design::painter::{Align, Painter};
use crate::render::design::typography;
use crate::render::surface::Surface;
use crate::render::{color, with_graphics};
use crate::shell::icons::IconStore;
use crate::ui::uia;

use super::dragcheck;
use super::placement::{self, Arrangement, Screen, Spot};
use super::provider::{self, DesktopIcon};
use super::wallpaper;

pub const CLASS: PCWSTR = w!("NEST.DesktopLayer");

const OPEN: u32 = 600;
const COPY_PATH: u32 = 601;
const PROPERTIES: u32 = 602;
const LOCATION: u32 = 603;
const RENAME: u32 = 604;
const NEW_CONTAINER: u32 = 610;
const REFRESH: u32 = 611;
const DISPLAY: u32 = 612;
const PERSONALIZE: u32 = 613;
const DISABLE: u32 = 614;
const SNAP: u32 = 615;
const ARRANGE: u32 = 616;
const NEW_FOLDER: u32 = 617;
const ADD_BASE: u32 = 700;

/// Opening more icons at once than this asks first (like Explorer).
const OPEN_CONFIRM: usize = 15;
/// How long icons created by a drop on the layer are placed at the drop point.
const INCOMING_WINDOW: Duration = Duration::from_secs(15);

struct Layer {
    hwnd: HWND,
    /// Window area, screen pixels: the display's work area, never the
    /// whole display (see [`super::monitors::layer_rect`], A1).
    rect: Rect,
    /// Whole display, screen pixels (wallpaper composition).
    monitor: Rect,
    screen: Screen,
    surface: Surface,
    wallpaper: Vec<u8>,
    shown: bool,
}

struct Watcher {
    stop: isize,
    thread: Option<std::thread::JoinHandle<()>>,
}

impl Drop for Watcher {
    fn drop(&mut self) {
        unsafe {
            let _ = windows::Win32::System::Threading::SetEvent(HANDLE(self.stop as *mut _));
        }
        if let Some(t) = self.thread.take() {
            let _ = t.join();
        }
        unsafe {
            let _ = windows::Win32::Foundation::CloseHandle(HANDLE(self.stop as *mut _));
        }
    }
}

/// Rubber-band selection in progress (screen points).
struct Band {
    start: (i32, i32),
    current: (i32, i32),
    /// Selection kept from before (Ctrl held).
    base: HashSet<String>,
}

/// Files dropped on the layer from elsewhere: their icons are placed at
/// the drop point when they appear.
struct Incoming {
    x: i32,
    y: i32,
    known: HashSet<String>,
    placed: usize,
    at: Instant,
}

struct Engine {
    layers: Vec<Layer>,
    icons: Vec<DesktopIcon>,
    /// Lower-case path (or parsing name) of each icon: positions, selection.
    keys: Vec<String>,
    spots: Vec<Spot>,
    /// Every desktop item, container members included (lower case).
    all: HashSet<String>,
    members: HashSet<String>,
    arr: Arrangement,
    data_dir: PathBuf,
    selected: HashSet<String>,
    focus: Option<String>,
    hover: Option<usize>,
    band: Option<Band>,
    has_focus: bool,
    incoming: Option<Incoming>,
    wall_sig: String,
    last_render_us: u128,
    store: IconStore,
    dirs: Vec<PathBuf>,
    /// Container windows (screen pixels): icons are not placed under
    /// them (LOT 5).
    obstacles: Vec<Rect>,
    _watcher: Option<Watcher>,
}

/// A drag of icons started from the layer (A2: every point a NEST drop
/// target saw is kept, see [`dragcheck`]).
#[derive(Clone)]
struct SelfDrag {
    /// Screen point where the button went down.
    origin: (i32, i32),
    /// Dragged icons: keys and cells.
    items: Vec<(String, Rect)>,
    started: Instant,
    trace: Vec<dragcheck::Sample>,
    /// Diagonal of the virtual screen (jump threshold).
    diag: f64,
    /// What the drop did (log, automation).
    outcome: Option<String>,
    /// Started by the mouse (automation drops have no pointer path).
    mouse: bool,
}

impl SelfDrag {
    fn new(origin: (i32, i32), items: Vec<(String, Rect)>, diag: f64, mouse: bool) -> Self {
        Self {
            origin,
            items,
            started: Instant::now(),
            trace: Vec::new(),
            diag,
            outcome: None,
            mouse,
        }
    }
}

/// Most points kept per drag (OLE reports one every ~50 ms when idle).
const TRACE_MAX: usize = 4096;

thread_local! {
    static ENGINE: RefCell<Option<Engine>> = const { RefCell::new(None) };
    /// Icons being dragged from the layer.
    static SELF_DRAG: RefCell<Option<SelfDrag>> = const { RefCell::new(None) };
    /// Summary of the last drag from the layer (log, automation).
    static LAST_DRAG: RefCell<String> = const { RefCell::new(String::new()) };
}

/// A NEST drop target saw the pointer during a drag from the layer.
pub fn note_drag_point(target: dragcheck::Target, x: i32, y: i32) {
    SELF_DRAG.with(|d| {
        if let Ok(mut g) = d.try_borrow_mut() {
            if let Some(s) = g.as_mut() {
                if s.trace.len() >= TRACE_MAX {
                    s.trace.remove(0);
                }
                s.trace.push(dragcheck::Sample {
                    ms: s.started.elapsed().as_millis() as u64,
                    x,
                    y,
                    target,
                });
            }
        }
    });
}

/// Is a drag from the layer in progress?
pub fn self_dragging() -> bool {
    SELF_DRAG.with(|d| d.try_borrow().map(|g| g.is_some()).unwrap_or(false))
}

/// Why the drag from the layer in progress must not be carried out (the
/// pointer was moved by something else), or `None`.
pub fn drag_conflict() -> Option<String> {
    SELF_DRAG.with(|d| {
        d.try_borrow()
            .ok()?
            .as_ref()
            .and_then(|s| dragcheck::conflict(s.mouse.then_some(s.origin), &s.trace, s.diag))
    })
}

/// Record what the drop of the drag in progress did.
pub fn set_drag_outcome(text: String) {
    SELF_DRAG.with(|d| {
        if let Ok(mut g) = d.try_borrow_mut() {
            if let Some(s) = g.as_mut() {
                s.outcome = Some(text);
            }
        }
    });
}

fn with<R>(f: impl FnOnce(&mut Engine) -> R) -> Option<R> {
    ENGINE.with(|c| c.try_borrow_mut().ok()?.as_mut().map(f))
}

/// Is the layer on? (Busy state counts as on.)
pub fn enabled() -> bool {
    ENGINE.with(|c| c.try_borrow().map(|g| g.is_some()).unwrap_or(true))
}

pub fn register_class(instance: HINSTANCE) -> windows::core::Result<()> {
    let wc = WNDCLASSEXW {
        cbSize: std::mem::size_of::<WNDCLASSEXW>() as u32,
        style: CS_DBLCLKS,
        lpfnWndProc: Some(wndproc),
        hInstance: instance,
        hCursor: unsafe { LoadCursorW(None, IDC_ARROW)? },
        lpszClassName: CLASS,
        ..Default::default()
    };
    if unsafe { RegisterClassExW(&wc) } == 0 {
        return Err(windows::core::Error::from_win32());
    }
    Ok(())
}

/// Turn the layer on (idempotent). `members`: lower-case targets of every
/// container item.
pub fn start(members: HashSet<String>) -> Result<(), String> {
    if ENGINE.with(|c| c.borrow().is_some()) {
        set_members(members);
        return Ok(());
    }
    let dirs = crate::shell::desktop_filter::desktop_dirs();
    if dirs.is_empty() {
        return Err("dossier Bureau introuvable".into());
    }
    let data_dir = crate::data_dir();
    let mut engine = Engine {
        layers: Vec::new(),
        icons: Vec::new(),
        keys: Vec::new(),
        spots: Vec::new(),
        all: HashSet::new(),
        members,
        arr: Arrangement::load(&data_dir),
        data_dir,
        selected: HashSet::new(),
        focus: None,
        hover: None,
        band: None,
        has_focus: false,
        incoming: None,
        wall_sig: wallpaper::signature(),
        last_render_us: 0,
        store: IconStore::start(app::main_hwnd()),
        _watcher: watch(&dirs),
        dirs,
        obstacles: Vec::new(),
    };
    engine.build_layers()?;
    engine.reload_icons();
    ENGINE.with(|c| *c.borrow_mut() = Some(engine));
    with(|e| e.render_all());
    // Stack the hidden layers above the shell desktop, then show them.
    app::restack_all();
    show_pending();
    tracing::info!("desktop layer on");
    Ok(())
}

/// Turn the layer off: the shell's desktop is visible again.
pub fn stop() {
    let engine = ENGINE.with(|c| c.borrow_mut().take());
    if let Some(e) = engine {
        for l in &e.layers {
            destroy_layer(l.hwnd);
        }
        drop(e);
        tracing::info!("desktop layer off");
    }
}

fn destroy_layer(hwnd: HWND) {
    unsafe {
        let _ = RevokeDragDrop(hwnd);
        uia::on_destroy(hwnd);
        let _ = DestroyWindow(hwnd);
    }
}

/// Layer windows, for the Z-order (empty when off or busy).
pub fn hwnds() -> Vec<HWND> {
    ENGINE.with(|c| {
        c.try_borrow()
            .ok()
            .and_then(|g| {
                g.as_ref()
                    .map(|e| e.layers.iter().map(|l| l.hwnd).collect())
            })
            .unwrap_or_default()
    })
}

/// Show layers created hidden, once they are stacked.
pub fn show_pending() {
    with(|e| {
        for l in e.layers.iter_mut().filter(|l| !l.shown) {
            unsafe {
                let _ = ShowWindow(l.hwnd, SW_SHOWNA);
            }
            l.shown = true;
        }
    });
}

/// Container membership changed.
pub fn set_members(members: HashSet<String>) {
    with(|e| {
        if e.members != members {
            e.members = members;
            e.reload_icons();
            e.render_all();
        }
    });
}

/// A desktop folder changed on disk (debounced by the caller).
pub fn refresh() {
    with(|e| {
        e.reload_icons();
        e.render_all();
    });
}

/// Icons finished extracting.
pub fn on_icons_ready() {
    with(|e| {
        e.store.collect();
        for l in &mut e.layers {
            l.surface.clear_bitmaps();
        }
        e.render_all();
    });
}

/// Displays or work areas changed: rebuild the windows. Saved positions
/// are kept; icons of a missing display are placed on the others.
pub fn on_display_change() {
    let rebuilt = with(|e| {
        // Nothing changed (any WM_SETTINGCHANGE schedules this check):
        // keep the windows.
        let wanted: Vec<(String, Rect, Rect, u32)> = super::monitors::displays()
            .iter()
            .map(|d| {
                let r = super::monitors::layer_rect(
                    d.rect,
                    d.work,
                    &super::monitors::autohide_edges(d.rect),
                );
                (d.device.clone(), d.rect, r, d.dpi)
            })
            .collect();
        let current: Vec<(String, Rect, Rect, u32)> = e
            .layers
            .iter()
            .map(|l| {
                let dpi = (l.screen.scale * 96.0).round() as u32;
                (l.screen.device.clone(), l.monitor, l.rect, dpi)
            })
            .collect();
        if wanted == current {
            return false;
        }
        for l in &e.layers {
            destroy_layer(l.hwnd);
        }
        e.layers.clear();
        e.band = None;
        if let Err(err) = e.build_layers() {
            tracing::warn!("desktop layer: {err}");
        }
        e.layout();
        e.render_all();
        tracing::info!(
            "desktop layer rebuilt for {} display(s): {}",
            e.layers.len(),
            e.layers
                .iter()
                .map(|l| format!("{} {:?} x{}", l.screen.device, l.rect, l.screen.scale))
                .collect::<Vec<_>>()
                .join("; ")
        );
        true
    });
    if rebuilt == Some(true) {
        app::restack_all();
        show_pending();
    }
}

/// Windows changed the wallpaper.
pub fn on_wallpaper_change() {
    with(|e| {
        e.wall_sig = wallpaper::signature();
        e.compose_wallpapers();
        e.render_all();
    });
}

/// Cheap check (foreground change, resume): recompose only if the
/// wallpaper fingerprint changed (slide show, change not broadcast).
pub fn check_wallpaper() {
    let changed = with(|e| {
        let sig = wallpaper::signature();
        (sig != e.wall_sig).then(|| e.wall_sig = sig).is_some()
    })
    .unwrap_or(false);
    if changed {
        tracing::info!("desktop layer: wallpaper changed (fingerprint)");
        on_wallpaper_change();
    }
}

/// Visible container windows of this thread (screen pixels).
fn container_rects() -> Vec<Rect> {
    use windows::Win32::Foundation::{BOOL, RECT};
    use windows::Win32::System::Threading::GetCurrentThreadId;
    unsafe extern "system" fn each(hwnd: HWND, data: LPARAM) -> BOOL {
        let out = &mut *(data.0 as *mut Vec<Rect>);
        if IsWindowVisible(hwnd).as_bool()
            && super::integration::class_name(hwnd) == "NEST.Container"
        {
            let mut r = RECT::default();
            if GetWindowRect(hwnd, &mut r).is_ok() && r.right > r.left && r.bottom > r.top {
                out.push(Rect::new(r.left, r.top, r.right - r.left, r.bottom - r.top));
            }
        }
        BOOL(1)
    }
    let mut out: Vec<Rect> = Vec::new();
    unsafe {
        let _ = EnumThreadWindows(
            GetCurrentThreadId(),
            Some(each),
            LPARAM(&mut out as *mut _ as isize),
        );
    }
    out.sort_by_key(|r| (r.x, r.y, r.width, r.height));
    out
}

/// Containers were moved, resized, shown or hidden: icons placed
/// automatically, or entirely hidden by a container, are placed again.
pub fn containers_changed() {
    with(|e| {
        let now = container_rects();
        if now != e.obstacles {
            e.layout();
            e.render_all();
            tracing::debug!(
                "desktop layer: {} container area(s), icons placed again",
                now.len()
            );
        }
    });
}

/// Free icons currently drawn (automation, tests).
pub fn visible_items() -> Vec<String> {
    with(|e| e.icons.iter().map(|i| i.path.clone()).collect()).unwrap_or_default()
}

/// Save the primary layer's last frame as a BMP (automation).
pub fn snapshot(path: &str) -> Result<String, String> {
    with(|e| {
        e.render_all();
        let l = e
            .layers
            .iter()
            .find(|l| l.screen.primary)
            .ok_or("no layer")?;
        let (w, h) = l.surface.size();
        crate::app::write_bmp_pub(path, w, h, l.surface.pixels())?;
        Ok(format!("layer {w}x{h}, {} icon(s)", e.icons.len()))
    })
    .unwrap_or(Err("desktop layer off".into()))
}

/// Is a layer window the visible window at this screen point?
pub fn layer_at(x: i32, y: i32) -> bool {
    let hwnd = unsafe { WindowFromPoint(POINT { x, y }) };
    if hwnd.is_invalid() {
        return false;
    }
    let root = unsafe { GetAncestor(hwnd, GA_ROOT) };
    hwnds().iter().any(|h| *h == root || *h == hwnd)
}

/// Is `target` an item of a desktop folder (or a desktop system icon)?
pub fn is_desktop_item(target: &str) -> bool {
    with(|e| e.all.contains(&target.to_lowercase())).unwrap_or(false)
}

/// Icons about to appear on the layer (taken out of a container) go to
/// this screen point.
pub fn put_at(targets: &[String], x: i32, y: i32) {
    with(|e| {
        let keys: Vec<String> = targets.iter().map(|t| t.to_lowercase()).collect();
        e.place_new_at(&keys, x, y);
    });
}

/// Union of the displays (not of the layer windows): `Span` wallpapers.
fn virtual_screen(layers: &[Layer]) -> Rect {
    let mut r = layers
        .first()
        .map(|l| l.monitor)
        .unwrap_or(Rect::new(0, 0, 1, 1));
    for l in layers {
        let m = l.monitor;
        let x1 = (r.x + r.width).max(m.x + m.width);
        let y1 = (r.y + r.height).max(m.y + m.height);
        r.x = r.x.min(m.x);
        r.y = r.y.min(m.y);
        r.width = x1 - r.x;
        r.height = y1 - r.y;
    }
    r
}

fn d2d(r: Rect, ox: i32, oy: i32) -> D2D_RECT_F {
    D2D_RECT_F {
        left: (r.x - ox) as f32,
        top: (r.y - oy) as f32,
        right: (r.right() - ox) as f32,
        bottom: (r.bottom() - oy) as f32,
    }
}

fn inset(r: D2D_RECT_F, by: f32) -> D2D_RECT_F {
    D2D_RECT_F {
        left: r.left + by,
        top: r.top + by,
        right: r.right - by,
        bottom: r.bottom - by,
    }
}

fn intersects(a: Rect, b: Rect) -> bool {
    a.x < b.right() && b.x < a.right() && a.y < b.bottom() && b.y < a.bottom()
}

impl Engine {
    fn build_layers(&mut self) -> Result<(), String> {
        let displays = super::monitors::displays();
        if displays.is_empty() {
            return Err("aucun écran".into());
        }
        let instance = app::instance();
        for d in &displays {
            let autohide = super::monitors::autohide_edges(d.rect);
            let rect = super::monitors::layer_rect(d.rect, d.work, &autohide);
            let hwnd = unsafe {
                CreateWindowExW(
                    WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE,
                    CLASS,
                    w!("NEST desktop"),
                    WS_POPUP,
                    rect.x,
                    rect.y,
                    rect.width,
                    rect.height,
                    None,
                    None,
                    instance,
                    None,
                )
            }
            .map_err(|e| format!("fenêtre du bureau NEST : {e}"))?;
            register_drop(hwnd, &self.dirs[0]);
            tracing::info!(
                "desktop layer window on {}: {:?} (display {:?}, work area {:?}, auto-hide {:?})",
                d.device,
                rect,
                d.rect,
                d.work,
                autohide
            );
            self.layers.push(Layer {
                hwnd,
                rect,
                monitor: d.rect,
                screen: Screen {
                    device: d.device.clone(),
                    work: placement::clip(d.work, rect),
                    scale: d.dpi as f32 / 96.0,
                    primary: d.primary,
                },
                surface: Surface::new(),
                wallpaper: Vec::new(),
                shown: false,
            });
        }
        if !self.layers.iter().any(|l| l.screen.primary) {
            self.layers[0].screen.primary = true;
        }
        self.compose_wallpapers();
        Ok(())
    }

    /// Composed for the whole display (same picture as Windows), then cut
    /// to the layer's window area.
    fn compose_wallpapers(&mut self) {
        let virt = virtual_screen(&self.layers);
        for l in &mut self.layers {
            let full = wallpaper::compose(l.monitor, virt, &wallpaper::setting_for(l.monitor));
            l.wallpaper = wallpaper::crop(&full, l.monitor, l.rect);
        }
    }

    /// Diagonal of the displays' union, pixels (drag jump threshold).
    fn diagonal(&self) -> f64 {
        let v = virtual_screen(&self.layers);
        ((v.width as f64).powi(2) + (v.height as f64).powi(2)).sqrt()
    }

    fn screens(&self) -> Vec<Screen> {
        self.layers.iter().map(|l| l.screen.clone()).collect()
    }

    fn reload_icons(&mut self) {
        let opts = provider::ViewOptions::current();
        let mut all = provider::system_icons();
        all.extend(provider::list_folders(&self.dirs, opts));
        self.all = all.iter().map(|i| i.path.to_lowercase()).collect();
        self.icons = provider::free_icons(all, &self.members);
        self.keys = self.icons.iter().map(|i| i.path.to_lowercase()).collect();
        // Files dropped on the layer: place the new icons at the drop point.
        if let Some(mut inc) = self.incoming.take() {
            if inc.at.elapsed() < INCOMING_WINDOW {
                let new: Vec<String> = self
                    .keys
                    .iter()
                    .filter(|k| !inc.known.contains(*k))
                    .cloned()
                    .collect();
                if !new.is_empty() {
                    let g = self.cell_size_at(inc.x, inc.y);
                    let y = inc.y + inc.placed as i32 * g.1;
                    self.place_new_at(&new, inc.x, y);
                    inc.placed += new.len();
                    inc.known.extend(new);
                }
                self.incoming = Some(inc);
            }
        }
        let present: HashSet<&String> = self.keys.iter().collect();
        self.selected.retain(|k| present.contains(k));
        if self.focus.as_ref().is_some_and(|f| !present.contains(f)) {
            self.focus = None;
        }
        self.hover = None;
        self.layout();
    }

    fn layout(&mut self) {
        self.obstacles = container_rects();
        self.spots = placement::place(&self.keys, &self.screens(), &self.arr, &self.obstacles);
    }

    fn save_arrangement(&self) {
        if let Err(e) = self.arr.save(&self.data_dir) {
            tracing::warn!("desktop layout not saved: {e}");
        }
    }

    fn cell_size_at(&self, x: i32, y: i32) -> (i32, i32) {
        let screens = self.screens();
        if screens.is_empty() {
            return (78, 96);
        }
        let g = placement::grid_of(&screens[placement::screen_at(&screens, x, y)]);
        (g.cell_w, g.cell_h)
    }

    /// Positions for icons not drawn yet, from a screen point downwards.
    fn place_new_at(&mut self, keys: &[String], x: i32, y: i32) {
        let (cw, ch) = self.cell_size_at(x, y);
        let want: Vec<(String, i32, i32)> = keys
            .iter()
            .enumerate()
            .map(|(i, k)| (k.clone(), x - cw / 2, y - ch / 2 + i as i32 * ch))
            .collect();
        let fixed: Vec<Spot> = self
            .keys
            .iter()
            .zip(&self.spots)
            .filter(|(k, _)| !keys.contains(k))
            .map(|(_, s)| *s)
            .collect();
        let settled = placement::settle(
            &want,
            &fixed,
            &self.screens(),
            self.arr.snap,
            &self.obstacles,
        );
        self.arr.positions.extend(settled);
        self.save_arrangement();
    }

    /// Icons dragged on the layer by (dx, dy): new positions, saved.
    fn move_icons(&mut self, items: &[(String, Rect)], dx: i32, dy: i32) {
        let moving: HashSet<&String> = items.iter().map(|(k, _)| k).collect();
        let fixed: Vec<Spot> = self
            .keys
            .iter()
            .zip(&self.spots)
            .filter(|(k, _)| !moving.contains(k))
            .map(|(_, s)| *s)
            .collect();
        let want: Vec<(String, i32, i32)> = items
            .iter()
            .map(|(k, r)| (k.clone(), r.x + dx, r.y + dy))
            .collect();
        self.obstacles = container_rects();
        let settled = placement::settle(
            &want,
            &fixed,
            &self.screens(),
            self.arr.snap,
            &self.obstacles,
        );
        tracing::info!(
            "desktop layer: {} icon(s) moved by ({dx}, {dy})",
            settled.len()
        );
        self.arr.positions.extend(settled);
        self.save_arrangement();
        self.layout();
        self.render_all();
    }

    fn index_of(&self, key: &str) -> Option<usize> {
        self.keys.iter().position(|k| k == key)
    }

    /// Selected icons, in display order.
    fn selection(&self) -> Vec<usize> {
        (0..self.keys.len())
            .filter(|i| self.selected.contains(&self.keys[*i]))
            .collect()
    }

    fn render_all(&mut self) {
        let all: Vec<usize> = (0..self.layers.len()).collect();
        self.render(&all);
    }

    /// Re-render the layers showing these icons.
    fn render_icons(&mut self, icons: &[usize]) {
        let mut which: Vec<usize> = icons
            .iter()
            .filter_map(|i| self.spots.get(*i).map(|s| s.screen))
            .collect();
        which.sort_unstable();
        which.dedup();
        self.render(&which);
    }

    fn render(&mut self, which: &[usize]) {
        if which.is_empty() {
            return;
        }
        let started = Instant::now();
        let band = self
            .band
            .as_ref()
            .map(|b| placement::band_rect(b.start, b.current));
        let Engine {
            layers,
            icons,
            keys,
            spots,
            selected,
            focus,
            hover,
            has_focus,
            store,
            ..
        } = self;
        for (li, l) in layers.iter_mut().enumerate() {
            if !which.contains(&li) {
                continue;
            }
            let grid = placement::grid_of(&l.screen);
            let icon_px = grid.icon as u32;
            let mine: Vec<usize> = (0..icons.len())
                .filter(|i| spots.get(*i).is_some_and(|s| s.screen == li))
                .collect();
            for i in &mine {
                store.request(&icons[*i].path, icon_px);
            }
            let (w, h) = (l.rect.width, l.rect.height);
            let (ox, oy) = (l.rect.x, l.rect.y);
            let scale = l.screen.scale;
            let base = std::mem::take(&mut l.wallpaper);
            let band_here = band.filter(|b| intersects(*b, l.rect));
            let r = l.surface.draw_over(w, h, &base, |rt, cache| {
                with_graphics(|gfx| {
                    let p = Painter { rt, g: gfx, scale };
                    let fmt = p.format(typography::CAPTION);
                    let white = Rgb(255, 255, 255);
                    for &i in &mine {
                        let icon = &icons[i];
                        let cell = d2d(spots[i].rect, ox, oy);
                        let is_sel = selected.contains(&keys[i]);
                        if is_sel || *hover == Some(i) {
                            let inner = inset(cell, 2.0 * scale);
                            p.fill_rounded(
                                inner,
                                3.0 * scale,
                                color(white, if is_sel { 0.28 } else { 0.14 }),
                            );
                            if is_sel {
                                p.stroke_rounded(inner, 3.0 * scale, scale, color(white, 0.45));
                            }
                        }
                        if *has_focus && focus.as_deref() == Some(keys[i].as_str()) {
                            p.stroke_rounded(
                                inset(cell, 1.0 * scale),
                                3.0 * scale,
                                scale,
                                color(white, 0.9),
                            );
                        }
                        let ix = cell.left + ((grid.cell_w - grid.icon) as f32 / 2.0).round();
                        let iy = cell.top + (6.0 * scale).round();
                        let ir = D2D_RECT_F {
                            left: ix,
                            top: iy,
                            right: ix + grid.icon as f32,
                            bottom: iy + grid.icon as f32,
                        };
                        if let Some(b) =
                            cache.get(&icon.path, icon_px, || store.get(&icon.path, icon_px))
                        {
                            p.bitmap(&b, ir, 1.0);
                        }
                        if let Some(fmt) = &fmt {
                            let lb = D2D_RECT_F {
                                left: cell.left + 2.0 * scale,
                                top: ir.bottom + 4.0 * scale,
                                right: cell.right - 2.0 * scale,
                                bottom: cell.bottom - 2.0 * scale,
                            };
                            // Desktop text: white with a soft dark shadow,
                            // readable on any wallpaper.
                            let shadow = D2D_RECT_F {
                                left: lb.left + scale,
                                top: lb.top + scale,
                                right: lb.right + scale,
                                bottom: lb.bottom + scale,
                            };
                            p.text_aligned(
                                &icon.name,
                                fmt,
                                shadow,
                                color(Rgb(0, 0, 0), 0.75),
                                Align::Center,
                                true,
                            );
                            p.text_aligned(
                                &icon.name,
                                fmt,
                                lb,
                                color(white, 1.0),
                                Align::Center,
                                true,
                            );
                        }
                    }
                    if let Some(b) = band_here {
                        let r = d2d(b, ox, oy);
                        let accent = Rgb(0, 120, 215);
                        p.fill_rounded(r, 0.0, color(accent, 0.25));
                        p.stroke_rounded(r, 0.0, scale, color(accent, 0.9));
                    }
                });
            });
            l.wallpaper = base;
            if let Err(e) = r {
                tracing::warn!("desktop layer render failed: {e}");
            }
            unsafe {
                let _ = InvalidateRect(l.hwnd, None, false);
            }
        }
        self.last_render_us = started.elapsed().as_micros();
    }

    fn layer_of(&self, hwnd: HWND) -> Option<&Layer> {
        self.layers.iter().find(|l| l.hwnd == hwnd)
    }

    /// Icon under a screen point (the last drawn wins).
    fn hit(&self, x: i32, y: i32) -> Option<usize> {
        (0..self.spots.len()).rev().find(|&i| {
            let s = &self.spots[i];
            let scale = self.layers.get(s.screen).map_or(1.0, |l| l.screen.scale);
            let pad = (2.0 * scale).round() as i32;
            let r = s.rect;
            x >= r.x + pad && x < r.right() - pad && y >= r.y + pad && y < r.bottom() - pad
        })
    }

    /// Replace the selection; re-render what changed.
    fn select(&mut self, keys: HashSet<String>, focus: Option<String>) {
        let changed: Vec<usize> = (0..self.keys.len())
            .filter(|i| {
                let k = &self.keys[*i];
                self.selected.contains(k) != keys.contains(k)
                    || self.focus.as_ref() == Some(k)
                    || focus.as_ref() == Some(k)
            })
            .collect();
        self.selected = keys;
        self.focus = focus;
        self.render_icons(&changed);
    }

    fn uia_focus(&self) {
        let Some(i) = self.focus.as_deref().and_then(|f| self.index_of(f)) else {
            return;
        };
        if let Some(l) = self.spots.get(i).and_then(|s| self.layers.get(s.screen)) {
            uia::focus_changed(l.hwnd, i as i32, &UIA_SOURCE);
        }
    }

    // --- band ------------------------------------------------------------------

    fn band_update(&mut self, x: i32, y: i32) {
        let Some(b) = self.band.as_mut() else { return };
        let old = placement::band_rect(b.start, b.current);
        b.current = (x, y);
        let new = placement::band_rect(b.start, b.current);
        let mut keys = b.base.clone();
        for i in placement::in_band(&self.spots, new) {
            keys.insert(self.keys[i].clone());
        }
        self.selected = keys;
        let which: Vec<usize> = (0..self.layers.len())
            .filter(|i| {
                let r = self.layers[*i].rect;
                intersects(r, old) || intersects(r, new)
            })
            .collect();
        self.render(&which);
    }

    fn band_end(&mut self) {
        if let Some(b) = self.band.take() {
            let r = placement::band_rect(b.start, b.current);
            let which: Vec<usize> = (0..self.layers.len())
                .filter(|i| intersects(self.layers[*i].rect, r))
                .collect();
            self.render(&which);
        }
    }

    // --- keyboard --------------------------------------------------------------

    /// Arrow, Home/End, Ctrl+A, Escape, Space. Returns an action to run
    /// outside the engine borrow (open, rename, menu).
    fn key(&mut self, vk: VIRTUAL_KEY, ctrl: bool, shift: bool) -> Option<KeyAction> {
        let n = self.keys.len();
        if n == 0 {
            return None;
        }
        let current = self.focus.as_deref().and_then(|f| self.index_of(f));
        let dir = match vk {
            VK_LEFT => Some((-1, 0)),
            VK_RIGHT => Some((1, 0)),
            VK_UP => Some((0, -1)),
            VK_DOWN => Some((0, 1)),
            _ => None,
        };
        let target = if let Some((dx, dy)) = dir {
            Some(match current {
                Some(c) => placement::neighbour(&self.spots, c, dx, dy).unwrap_or(c),
                None => 0,
            })
        } else if vk == VK_HOME {
            Some(0)
        } else if vk == VK_END {
            Some(n - 1)
        } else {
            None
        };
        if let Some(t) = target {
            let key = self.keys[t].clone();
            let mut sel = if ctrl || shift {
                self.selected.clone()
            } else {
                HashSet::new()
            };
            if !ctrl {
                sel.insert(key.clone());
            }
            self.select(sel, Some(key));
            self.uia_focus();
            return None;
        }
        match vk {
            VK_A if ctrl => {
                let all: HashSet<String> = self.keys.iter().cloned().collect();
                let focus = self.focus.clone().or_else(|| self.keys.first().cloned());
                self.select(all, focus);
                None
            }
            VK_ESCAPE => {
                let focus = self.focus.clone();
                self.select(HashSet::new(), focus);
                None
            }
            VK_SPACE if ctrl => {
                let f = self.focus.clone()?;
                let mut sel = self.selected.clone();
                if !sel.remove(&f) {
                    sel.insert(f.clone());
                }
                self.select(sel, Some(f));
                None
            }
            VK_N if ctrl && shift => Some(KeyAction::NewFolder),
            VK_F6 => Some(KeyAction::NextPane(shift)),
            VK_RETURN => Some(KeyAction::Open),
            VK_F2 => Some(KeyAction::Rename),
            VK_F5 => Some(KeyAction::Refresh),
            _ => None,
        }
    }
}

enum KeyAction {
    Open,
    Rename,
    Refresh,
    NewFolder,
    /// F6 / Shift+F6: keyboard to the containers (LOT 6).
    NextPane(bool),
}

/// Drop target of a layer: icons dragged from the layer itself are only
/// repositioned (no file operation, effect NONE); anything else goes to
/// the desktop folder's own drop target, as on the Windows desktop.
#[implement(IDropTarget)]
struct LayerDrop {
    inner: Option<IDropTarget>,
    own: Cell<bool>,
}

fn set_effect(effect: *mut DROPEFFECT, value: DROPEFFECT) {
    unsafe {
        if let Some(e) = effect.as_mut() {
            *e = value;
        }
    }
}

impl IDropTarget_Impl for LayerDrop_Impl {
    fn DragEnter(
        &self,
        data: Option<&IDataObject>,
        keys: MODIFIERKEYS_FLAGS,
        pt: &POINTL,
        effect: *mut DROPEFFECT,
    ) -> windows::core::Result<()> {
        self.own.set(self_dragging());
        if self.own.get() {
            note_drag_point(dragcheck::Target::Layer, pt.x, pt.y);
            tracing::debug!("desktop drag enters the layer at ({}, {})", pt.x, pt.y);
            set_effect(effect, DROPEFFECT_MOVE);
            return Ok(());
        }
        match &self.inner {
            Some(t) => unsafe { t.DragEnter(data, keys, *pt, effect) },
            None => {
                set_effect(effect, DROPEFFECT_NONE);
                Ok(())
            }
        }
    }

    fn DragOver(
        &self,
        keys: MODIFIERKEYS_FLAGS,
        pt: &POINTL,
        effect: *mut DROPEFFECT,
    ) -> windows::core::Result<()> {
        if self.own.get() {
            note_drag_point(dragcheck::Target::Layer, pt.x, pt.y);
            set_effect(effect, DROPEFFECT_MOVE);
            return Ok(());
        }
        match &self.inner {
            Some(t) => unsafe { t.DragOver(keys, *pt, effect) },
            None => {
                set_effect(effect, DROPEFFECT_NONE);
                Ok(())
            }
        }
    }

    fn DragLeave(&self) -> windows::core::Result<()> {
        if self.own.replace(false) {
            return Ok(());
        }
        match &self.inner {
            Some(t) => unsafe { t.DragLeave() },
            None => Ok(()),
        }
    }

    fn Drop(
        &self,
        data: Option<&IDataObject>,
        keys: MODIFIERKEYS_FLAGS,
        pt: &POINTL,
        effect: *mut DROPEFFECT,
    ) -> windows::core::Result<()> {
        if self.own.replace(false) {
            // Repositioning only: the files are not touched.
            set_effect(effect, DROPEFFECT_NONE);
            note_drag_point(dragcheck::Target::Layer, pt.x, pt.y);
            if let Some(why) = drag_conflict() {
                // A2: the pointer was moved by something else during the
                // drag. Nothing moves: the icons keep their place.
                tracing::warn!(
                    "desktop drop at ({}, {}) cancelled, icons left in place: {why}",
                    pt.x,
                    pt.y
                );
                set_drag_outcome(format!("cancelled: {why}"));
                return Ok(());
            }
            let Some(origin) = SELF_DRAG.with(|d| d.borrow().as_ref().map(|s| s.origin)) else {
                return Ok(());
            };
            let items = SELF_DRAG.with(|d| d.borrow().as_ref().map(|s| s.items.clone()));
            let (dx, dy) = (pt.x - origin.0, pt.y - origin.1);
            tracing::info!(
                "desktop drop on the layer at ({}, {}), pressed at ({}, {})",
                pt.x,
                pt.y,
                origin.0,
                origin.1
            );
            if let Some(items) = items {
                with(|e| e.move_icons(&items, dx, dy));
            }
            set_drag_outcome(format!("moved by ({dx}, {dy})"));
            return Ok(());
        }
        // New desktop items appearing soon go where they were dropped.
        with(|e| {
            e.incoming = Some(Incoming {
                x: pt.x,
                y: pt.y,
                known: e.keys.iter().cloned().collect(),
                placed: 0,
                at: Instant::now(),
            });
        });
        match &self.inner {
            Some(t) => unsafe { t.Drop(data, keys, *pt, effect) },
            None => {
                set_effect(effect, DROPEFFECT_NONE);
                Ok(())
            }
        }
    }
}

/// The desktop folder's own drop target for a window.
fn folder_drop_target(hwnd: HWND, dir: &std::path::Path) -> Option<IDropTarget> {
    use windows::Win32::UI::Shell::{IShellFolder, SHBindToObject, SHParseDisplayName};
    unsafe {
        let mut pidl = std::ptr::null_mut();
        SHParseDisplayName(&HSTRING::from(dir.as_os_str()), None, &mut pidl, 0, None).ok()?;
        let folder: windows::core::Result<IShellFolder> = SHBindToObject(None, pidl, None);
        windows::Win32::UI::Shell::ILFree(Some(pidl));
        match folder.and_then(|f| f.CreateViewObject::<_, IDropTarget>(hwnd)) {
            Ok(t) => Some(t),
            Err(e) => {
                tracing::warn!("desktop layer: no drop target for the desktop folder ({e})");
                None
            }
        }
    }
}

fn register_drop(hwnd: HWND, dir: &std::path::Path) {
    let target: IDropTarget = LayerDrop {
        inner: folder_drop_target(hwnd, dir),
        own: Cell::new(false),
    }
    .into();
    if let Err(e) = unsafe { RegisterDragDrop(hwnd, &target) } {
        tracing::warn!("desktop layer: drop target not registered ({e})");
    }
}

/// Shell data object for several items (one parent or not).
fn data_object(paths: &[String]) -> Option<IDataObject> {
    use windows::Win32::UI::Shell::Common::ITEMIDLIST;
    use windows::Win32::UI::Shell::{
        BHID_DataObject, ILFree, IShellItemArray, SHCreateShellItemArrayFromIDLists,
        SHParseDisplayName,
    };
    unsafe {
        let mut pidls: Vec<*mut ITEMIDLIST> = Vec::new();
        for p in paths {
            let mut pidl = std::ptr::null_mut();
            if SHParseDisplayName(&HSTRING::from(p.as_str()), None, &mut pidl, 0, None).is_ok() {
                pidls.push(pidl);
            }
        }
        let consts: Vec<*const ITEMIDLIST> = pidls.iter().map(|p| *p as *const _).collect();
        let r = if consts.is_empty() {
            None
        } else {
            SHCreateShellItemArrayFromIDLists(&consts)
                .and_then(|a: IShellItemArray| {
                    a.BindToHandler::<_, IDataObject>(None, &BHID_DataObject)
                })
                .ok()
        };
        for p in pidls {
            ILFree(Some(p));
        }
        r
    }
}

/// Start a shell drag of the selected desktop items. NEST never deletes a
/// source: with a "move" result, the target (Explorer, a folder) moved it.
fn drag(hwnd: HWND, origin: (i32, i32)) {
    use windows::Win32::System::Ole::{DROPEFFECT_COPY, DROPEFFECT_LINK};
    use windows::Win32::UI::Shell::SHDoDragDrop;
    let Some((paths, items, diag)) = with(|e| {
        let sel = e.selection();
        let paths: Vec<String> = sel.iter().map(|i| e.icons[*i].path.clone()).collect();
        let items: Vec<(String, Rect)> = sel
            .iter()
            .map(|i| (e.keys[*i].clone(), e.spots[*i].rect))
            .collect();
        (paths, items, e.diagonal())
    }) else {
        return;
    };
    if paths.is_empty() {
        return;
    }
    let data = data_object(&paths).or_else(|| {
        // Items of different parents not supported by the shell: drag the
        // first one only.
        tracing::info!(
            "desktop drag: one data object for {} items refused",
            paths.len()
        );
        data_object(&paths[..1])
    });
    let Some(data) = data else { return };
    SELF_DRAG.with(|d| *d.borrow_mut() = Some(SelfDrag::new(origin, items, diag, true)));
    let effects: DROPEFFECT = DROPEFFECT_COPY | DROPEFFECT_MOVE | DROPEFFECT_LINK;
    let result = unsafe { SHDoDragDrop(hwnd, &data, None, effects) };
    match &result {
        Ok(e) => tracing::info!("desktop drag of {} item(s): effect {}", paths.len(), e.0),
        Err(e) => tracing::debug!("desktop drag cancelled ({e})"),
    }
    finish_drag(result.map(|e| e.0).unwrap_or(0));
    // The items may have been added to a container or moved by the target.
    app::check_paths();
    refresh();
}

/// End of a drag from the layer: one summary line (A2 instrumentation).
fn finish_drag(effect: u32) {
    let Some(s) = SELF_DRAG.with(|d| d.borrow_mut().take()) else {
        return;
    };
    let last = s.trace.last().map(|p| (p.x, p.y));
    let outcome = s.outcome.clone().unwrap_or_else(|| {
        if effect == 0 {
            "no drop (cancelled or refused): icons left in place".into()
        } else {
            format!("dropped outside NEST (effect {effect})")
        }
    });
    let text = format!(
        "origin=({},{}) items={} points={} path=[{}] last={:?} duration_ms={} effect={} outcome={}",
        s.origin.0,
        s.origin.1,
        s.items.len(),
        s.trace.len(),
        dragcheck::summary(&s.trace),
        last,
        s.started.elapsed().as_millis(),
        effect,
        outcome
    );
    tracing::info!("desktop drag summary: {text}");
    LAST_DRAG.with(|l| *l.borrow_mut() = text);
}

/// Change notifications on the desktop folders, waited on by one thread.
fn watch(dirs: &[PathBuf]) -> Option<Watcher> {
    use windows::Win32::Storage::FileSystem::{
        FindCloseChangeNotification, FindFirstChangeNotificationW, FindNextChangeNotification,
        FILE_NOTIFY_CHANGE_ATTRIBUTES, FILE_NOTIFY_CHANGE_DIR_NAME, FILE_NOTIFY_CHANGE_FILE_NAME,
    };
    use windows::Win32::System::Threading::{CreateEventW, WaitForMultipleObjects, INFINITE};
    unsafe {
        let stop = CreateEventW(None, true, false, None).ok()?;
        let mut handles: Vec<isize> = vec![stop.0 as isize];
        for d in dirs {
            let filter = FILE_NOTIFY_CHANGE_FILE_NAME
                | FILE_NOTIFY_CHANGE_DIR_NAME
                | FILE_NOTIFY_CHANGE_ATTRIBUTES;
            if let Ok(h) =
                FindFirstChangeNotificationW(&HSTRING::from(d.as_os_str()), false, filter)
            {
                handles.push(h.0 as isize);
            }
        }
        let main = app::main_hwnd().0 as isize;
        let thread = std::thread::Builder::new()
            .name("nest-desktop-watch".into())
            .stack_size(64 * 1024)
            .spawn(move || {
                let hs: Vec<HANDLE> = handles.iter().map(|h| HANDLE(*h as *mut _)).collect();
                loop {
                    let r = WaitForMultipleObjects(&hs, false, INFINITE).0 as usize;
                    if r == 0 || r >= hs.len() {
                        break;
                    }
                    let _ = PostMessageW(
                        HWND(main as *mut _),
                        app::WM_APP_DESKTOP_CHANGED,
                        WPARAM(0),
                        LPARAM(0),
                    );
                    if FindNextChangeNotification(hs[r]).is_err() {
                        break;
                    }
                }
                for h in &hs[1..] {
                    let _ = FindCloseChangeNotification(*h);
                }
            })
            .ok()?;
        Some(Watcher {
            stop: stop.0 as isize,
            thread: Some(thread),
        })
    }
}

fn shell_open(target: &str) {
    unsafe {
        windows::Win32::UI::Shell::ShellExecuteW(
            None,
            w!("open"),
            &HSTRING::from(target),
            None,
            None,
            SW_SHOWNORMAL,
        );
    }
}

fn open(path: &str) {
    if path.starts_with("::") {
        shell_open(&format!("shell:{path}"));
    } else {
        crate::shell::launch::open(path);
    }
}

fn open_icons(icons: &[DesktopIcon]) {
    if icons.len() > OPEN_CONFIRM
        && !crate::ui::dialog::confirm(
            None,
            "Ouvrir les éléments",
            &format!("Ouvrir {} éléments en même temps ?", icons.len()),
            "Ouvrir",
        )
    {
        return;
    }
    for i in icons {
        open(&i.path);
    }
}

fn selected_icons() -> Vec<DesktopIcon> {
    with(|e| {
        e.selection()
            .into_iter()
            .map(|i| e.icons[i].clone())
            .collect()
    })
    .unwrap_or_default()
}

/// Rename a desktop item on disk (F2). Never replaces an existing name;
/// the saved position, the selection and container references follow.
pub fn rename_to(path: &str, name: &str) -> Result<String, String> {
    let current = std::path::Path::new(path)
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default();
    if name.trim() == current {
        return Ok(path.to_string());
    }
    let new = crate::shell::fsref::rename_on_disk(path, name)?;
    let new = new.display().to_string();
    let n = app::rebase_items(path, &new);
    let (old_key, new_key) = (path.to_lowercase(), new.to_lowercase());
    with(|e| {
        if let Some(p) = e.arr.positions.remove(&old_key) {
            e.arr.positions.insert(new_key.clone(), p);
            e.save_arrangement();
        }
        if e.selected.remove(&old_key) {
            e.selected.insert(new_key.clone());
        }
        if e.focus.as_deref() == Some(old_key.as_str()) {
            e.focus = Some(new_key.clone());
        }
    });
    tracing::info!(
        "desktop item renamed on disk by NEST: {path:?} -> {new:?} ({n} container item(s) updated)"
    );
    refresh();
    Ok(new)
}

fn rename(icon: &DesktopIcon) {
    if icon.system {
        return;
    }
    let current = std::path::Path::new(&icon.path)
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default();
    let Some(name) = crate::ui::dialog::ask(
        None,
        "Renommer",
        "Nouveau nom du fichier ou dossier (sur le disque). Un nom déjà utilisé est refusé :",
        &current,
    ) else {
        return;
    };
    if let Err(e) = rename_to(&icon.path, &name) {
        app::error("Renommage impossible", &e);
    }
}

fn item_menu(icons: Vec<DesktopIcon>, at: Option<(i32, i32)>) {
    let Some(first) = icons.first().cloned() else {
        return;
    };
    let single = icons.len() == 1;
    let containers = app::containers();
    let add: Vec<MenuEntry> = containers
        .iter()
        .enumerate()
        .map(|(i, (_, title))| MenuEntry::item(ADD_BASE + i as u32, title.clone()))
        .collect();
    let all_fs = icons.iter().all(|i| !i.system);
    let mut entries = vec![
        MenuEntry::item(
            OPEN,
            if single {
                "Ouvrir".to_string()
            } else {
                format!("Ouvrir les {} éléments", icons.len())
            },
        ),
        MenuEntry::separator(),
        if add.is_empty() {
            MenuEntry::disabled(ADD_BASE, "Ranger dans un container")
        } else {
            MenuEntry::submenu("Ranger dans un container", add)
        },
    ];
    if all_fs {
        entries.push(MenuEntry::item(COPY_PATH, "Copier le chemin"));
        if single {
            entries.push(MenuEntry::item(LOCATION, "Ouvrir l'emplacement"));
            entries.push(MenuEntry::item(RENAME, "Renommer\tF2"));
        }
    }
    if single {
        entries.push(MenuEntry::separator());
        entries.push(MenuEntry::item(PROPERTIES, "Propriétés"));
    }
    let Some(choice) = app::track_menu_at(&entries, at) else {
        return;
    };
    match choice {
        OPEN => open_icons(&icons),
        COPY_PATH => {
            let text: Vec<&str> = icons.iter().map(|i| i.path.as_str()).collect();
            let _ = crate::shell::fsref::copy_text(&text.join("\r\n"));
        }
        LOCATION => {
            crate::shell::launch::open_location(&first.path);
        }
        RENAME => rename(&first),
        PROPERTIES => {
            crate::shell::launch::properties(&first.path);
        }
        c if c >= ADD_BASE && ((c - ADD_BASE) as usize) < containers.len() => {
            let id = containers[(c - ADD_BASE) as usize].0;
            let items = icons
                .iter()
                .map(|icon| crate::shell::dragdrop::DroppedItem {
                    target: icon.path.clone(),
                    is_dir: icon.is_dir,
                    name: icon.system.then(|| icon.name.clone()),
                })
                .collect();
            app::add_paths(id, None, items);
        }
        _ => {}
    }
}

/// "Nouveau dossier" (desktop menu, Ctrl+Shift+N): a real folder in the
/// user's Desktop folder, named like Windows does and never replacing
/// anything, its icon at `at` (else the first free cell), selected; then
/// the rename prompt when `prompt` (cancel keeps the default name).
pub fn new_folder(at: Option<(i32, i32)>, prompt: bool) -> Result<String, String> {
    let dir = with(|e| e.dirs[0].clone()).ok_or("desktop layer off")?;
    let path = match crate::shell::fsref::create_unique_folder(&dir, "Nouveau dossier") {
        Ok(p) => p,
        Err(e) => {
            tracing::warn!("new folder not created on the desktop: {e}");
            if prompt {
                app::error("Création du dossier impossible", &e);
            }
            return Err(e);
        }
    };
    let shown = path.display().to_string();
    let key = shown.to_lowercase();
    tracing::info!("folder created on the desktop by NEST: {shown:?}");
    if let Some((x, y)) = at {
        with(|e| e.place_new_at(std::slice::from_ref(&key), x, y));
    }
    refresh();
    with(|e| e.select([key.clone()].into_iter().collect(), Some(key.clone())));
    if prompt {
        let name = path
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_default();
        if let Some(new) = crate::ui::dialog::ask(
            None,
            "Nouveau dossier",
            "Nom du nouveau dossier (sur le disque). Un nom déjà utilisé est refusé :",
            &name,
        ) {
            match rename_to(&shown, &new) {
                Ok(p) => return Ok(p),
                Err(e) => app::error("Renommage impossible", &e),
            }
        }
    }
    Ok(shown)
}

/// Grid snapping on or off (saved).
pub fn set_snap(on: bool) {
    with(|e| {
        e.arr.snap = on;
        e.save_arrangement();
        e.layout();
        e.render_all();
        tracing::info!(
            "desktop layer: grid alignment {}",
            if on { "on" } else { "off" }
        );
    });
}

/// Forget every saved position: icons arranged in columns again.
pub fn arrange() {
    with(|e| {
        e.arr.positions.clear();
        e.save_arrangement();
        e.layout();
        e.render_all();
        tracing::info!("desktop layer: icons arranged");
    });
}

fn background_menu(at: Option<(i32, i32)>) {
    let snap = with(|e| e.arr.snap).unwrap_or(true);
    // Where the menu was asked: the new folder goes there.
    let point = at.or_else(|| {
        let mut pt = POINT::default();
        unsafe { GetCursorPos(&mut pt) }.ok().map(|_| (pt.x, pt.y))
    });
    let entries = vec![
        MenuEntry::item(NEW_FOLDER, "Nouveau dossier\tCtrl+Maj+N"),
        MenuEntry::item(NEW_CONTAINER, "Créer un container"),
        MenuEntry::item(REFRESH, "Actualiser\tF5"),
        MenuEntry::separator(),
        MenuEntry::check(SNAP, "Aligner les icônes sur la grille", snap),
        MenuEntry::item(ARRANGE, "Réorganiser les icônes"),
        MenuEntry::separator(),
        MenuEntry::item(DISPLAY, "Paramètres d'affichage"),
        MenuEntry::item(PERSONALIZE, "Personnaliser"),
        MenuEntry::separator(),
        MenuEntry::item(DISABLE, "Désactiver le bureau NEST"),
    ];
    match app::track_menu_at(&entries, at) {
        Some(NEW_FOLDER) => {
            // Errors are shown to the user by new_folder.
            let _ = new_folder(point, true);
        }
        Some(NEW_CONTAINER) => app::new_container(),
        Some(REFRESH) => refresh(),
        Some(SNAP) => set_snap(!snap),
        Some(ARRANGE) => arrange(),
        Some(DISPLAY) => shell_open("ms-settings:display"),
        Some(PERSONALIZE) => shell_open("ms-settings:personalization-background"),
        Some(DISABLE) => app::set_desktop_layer(false),
        _ => {}
    }
}

/// Menu for the selection, or the background menu without one. `at`:
/// screen point of a keyboard menu (`None`: at the cursor).
fn context_menu(at: Option<(i32, i32)>) {
    let icons = selected_icons();
    if icons.is_empty() {
        background_menu(at);
    } else {
        item_menu(icons, at);
    }
}

/// Where a keyboard menu (Shift+F10, Menu key) opens: the focused icon,
/// like Explorer, else the top-left of the focused layer's work area.
fn keyboard_menu_point(hwnd: HWND) -> Option<(i32, i32)> {
    with(|e| {
        let at_icon = e.focus.as_deref().and_then(|f| e.index_of(f)).map(|i| {
            let r = e.spots[i].rect;
            (r.x + r.width / 2, r.y + r.height / 2)
        });
        at_icon.or_else(|| {
            e.layer_of(hwnd)
                .map(|l| (l.screen.work.x + 24, l.screen.work.y + 24))
        })
    })
    .flatten()
}

fn run_key_action(action: KeyAction) {
    match action {
        KeyAction::Open => open_icons(&selected_icons()),
        KeyAction::Rename => {
            let icons = selected_icons();
            if let [icon] = icons.as_slice() {
                rename(icon);
            }
        }
        KeyAction::Refresh => refresh(),
        KeyAction::NextPane(back) => app::access::next_pane(None, back),
        KeyAction::NewFolder => {
            // At the cursor when it is over the layer, else the first free cell.
            let mut pt = POINT::default();
            let at = unsafe { GetCursorPos(&mut pt) }
                .ok()
                .filter(|_| layer_at(pt.x, pt.y))
                .map(|_| (pt.x, pt.y));
            let _ = new_folder(at, true);
        }
    }
}

/// Keyboard input on a layer (also used by automation).
pub fn key(vk: u16, ctrl: bool, shift: bool) {
    if let Some(a) = with(|e| e.key(VIRTUAL_KEY(vk), ctrl, shift)).flatten() {
        run_key_action(a);
    }
}

fn screen_point(hwnd: HWND, lparam: LPARAM) -> (i32, i32) {
    let mut pt = POINT {
        x: (lparam.0 & 0xFFFF) as i16 as i32,
        y: ((lparam.0 >> 16) & 0xFFFF) as i16 as i32,
    };
    unsafe {
        let _ = ClientToScreen(hwnd, &mut pt);
    }
    (pt.x, pt.y)
}

fn pressed(vk: VIRTUAL_KEY) -> bool {
    unsafe { GetKeyState(vk.0 as i32) < 0 }
}

/// Give the keyboard to the NEST desktop (Escape or F6 from a container):
/// the layer showing the focused icon, else the primary one. `false` when
/// the layer is off.
pub fn take_keyboard() -> bool {
    let hwnd = with(|e| {
        let by_focus = e
            .focus
            .as_deref()
            .and_then(|f| e.index_of(f))
            .and_then(|i| e.layers.get(e.spots[i].screen));
        by_focus
            .or_else(|| e.layers.iter().find(|l| l.screen.primary))
            .map(|l| l.hwnd)
    })
    .flatten();
    match hwnd {
        Some(h) => {
            activate(h);
            with(|e| e.uia_focus());
            true
        }
        None => false,
    }
}

/// Take the keyboard focus (click on the layer). The Z-order does not
/// change: `WM_WINDOWPOSCHANGING` keeps refusing it.
fn activate(hwnd: HWND) {
    unsafe {
        let _ = SetForegroundWindow(hwnd);
        let _ = SetFocus(hwnd);
    }
}

// --- Automation (isolated test instances) ------------------------------------

/// `layer-ctl …`: drive the layer without the user's mouse or keyboard.
pub fn automation(args: &str) -> Result<String, String> {
    let parts: Vec<&str> = args.split_whitespace().collect();
    let num = |i: usize| -> Result<i32, String> {
        parts
            .get(i)
            .and_then(|s| s.parse().ok())
            .ok_or_else(|| format!("argument {i} manquant"))
    };
    let off = || "desktop layer off".to_string();
    match parts.first().copied() {
        Some("spots") => with(|e| {
            (0..e.keys.len())
                .map(|i| {
                    let s = e.spots[i];
                    format!(
                        "{}\t{}\t{}\t{}\t{}",
                        e.icons[i].path,
                        e.layers.get(s.screen).map_or("?", |l| l.screen.device.as_str()),
                        s.rect.x,
                        s.rect.y,
                        if e.selected.contains(&e.keys[i]) { "selected" } else { "" }
                    )
                })
                .collect::<Vec<_>>()
                .join("\n")
        })
        .ok_or_else(off),
        Some("stats") => with(|e| {
            format!(
                "icons={} layers={} selected={} focus={} snap={} positions={} render_us={}",
                e.icons.len(),
                e.layers.len(),
                e.selected.len(),
                e.focus.as_deref().unwrap_or("-"),
                e.arr.snap,
                e.arr.positions.len(),
                e.last_render_us
            )
        })
        .ok_or_else(off),
        Some("key") => {
            let raw = parts.get(1).copied().unwrap_or("");
            let vk = match raw.strip_prefix("0x") {
                Some(hex) => u16::from_str_radix(hex, 16).ok(),
                None => raw.parse().ok(),
            }
            .ok_or("usage: key <vk> [ctrl] [shift]")?;
            let ctrl = parts.contains(&"ctrl");
            let shift = parts.contains(&"shift");
            key(vk, ctrl, shift);
            Ok("ok".into())
        }
        Some("band") => {
            let (x0, y0, x1, y1) = (num(1)?, num(2)?, num(3)?, num(4)?);
            with(|e| {
                e.band = Some(Band {
                    start: (x0, y0),
                    current: (x0, y0),
                    base: HashSet::new(),
                });
                e.band_update(x1, y1);
                e.band_end();
                e.selected.len().to_string()
            })
            .ok_or_else(off)
        }
        Some("click") => {
            // click <x> <y> [ctrl]: selection logic of a click (no drag).
            let (x, y) = (num(1)?, num(2)?);
            let ctrl = parts.contains(&"ctrl");
            with(|e| {
                click_select(e, x, y, ctrl);
                e.selected.len().to_string()
            })
            .ok_or_else(off)
        }
        Some("drag") => {
            // drag <path> <x> <y>: move the icon (and the selection it is
            // part of) so that its cell's top-left lands on (x, y).
            let path = parts.get(1).ok_or("chemin manquant")?.to_lowercase();
            let (x, y) = (num(2)?, num(3)?);
            with(|e| {
                let i = e.index_of(&path).ok_or("icône introuvable")?;
                let r = e.spots[i].rect;
                let items: Vec<(String, Rect)> = if e.selected.contains(&path) {
                    e.selection()
                        .iter()
                        .map(|j| (e.keys[*j].clone(), e.spots[*j].rect))
                        .collect()
                } else {
                    vec![(path.clone(), r)]
                };
                e.move_icons(&items, x - r.x, y - r.y);
                Ok("ok".to_string())
            })
            .unwrap_or_else(|| Err(off()))
        }
        Some("drop-at") => {
            // drop-at <x> <y>: as if files were dropped there from elsewhere.
            let (x, y) = (num(1)?, num(2)?);
            with(|e| {
                e.incoming = Some(Incoming {
                    x,
                    y,
                    known: e.keys.iter().cloned().collect(),
                    placed: 0,
                    at: Instant::now(),
                });
            })
            .map(|_| "ok".to_string())
            .ok_or_else(off)
        }
        Some("snap") => {
            set_snap(parts.get(1) != Some(&"off"));
            Ok("ok".into())
        }
        Some("arrange") => {
            arrange();
            Ok("ok".into())
        }
        Some("rename") => {
            // rename <path>|<new name>
            let rest = args.trim_start().strip_prefix("rename").unwrap_or("").trim();
            let (path, name) = rest.split_once('|').ok_or("usage: rename <chemin>|<nom>")?;
            rename_to(path.trim(), name.trim())
        }
        Some("ole-drop") => {
            // ole-drop <x> <y> self|ext <path>: a real OLE drop on the
            // layer's drop target, with a shell data object (no mouse).
            let (x, y) = (num(1)?, num(2)?);
            let own = parts.get(3) == Some(&"self");
            let path = parts.get(4..).map(|p| p.join(" ")).unwrap_or_default();
            ole_drop(x, y, own, &path)
        }
        Some("last-drag") => Ok(LAST_DRAG.with(|l| l.borrow().clone())),
        Some("new-folder") => {
            // new-folder [x y]: what the menu does, without the prompt.
            let at = num(1).ok().zip(num(2).ok());
            new_folder(at, false)
        }
        Some("obstacles") => with(|e| {
            e.obstacles
                .iter()
                .map(|r| format!("{},{},{},{}", r.x, r.y, r.width, r.height))
                .collect::<Vec<_>>()
                .join("\n")
        })
        .ok_or_else(off),
        Some("wallpaper-check") => {
            check_wallpaper();
            Ok("ok".into())
        }
        Some("displays") => Ok(super::monitors::displays()
            .iter()
            .map(|d| format!("{} {:?} work={:?} dpi={} primary={}", d.device, d.rect, d.work, d.dpi, d.primary))
            .collect::<Vec<_>>()
            .join("\n")),
        Some("layers") => with(|e| {
            // layers: window rectangle of each layer (A1: never a display).
            e.layers
                .iter()
                .map(|l| {
                    let mut r = windows::Win32::Foundation::RECT::default();
                    unsafe {
                        let _ = GetWindowRect(l.hwnd, &mut r);
                    }
                    format!(
                        "{} window={},{},{},{} display={},{},{},{} work={},{},{},{}",
                        l.screen.device,
                        r.left,
                        r.top,
                        r.right - r.left,
                        r.bottom - r.top,
                        l.monitor.x,
                        l.monitor.y,
                        l.monitor.width,
                        l.monitor.height,
                        l.screen.work.x,
                        l.screen.work.y,
                        l.screen.work.width,
                        l.screen.work.height
                    )
                })
                .collect::<Vec<_>>()
                .join("\n")
        })
        .ok_or_else(off),
        _ => Err("usage: layer-ctl spots|stats|key <vk> [ctrl] [shift]|band x0 y0 x1 y1|click x y [ctrl]|drag <path> x y|drop-at x y|snap on|off|arrange|rename <path>|<name>|wallpaper-check|displays".into()),
    }
}

/// Automation: drive a layer drop target like OLE does during a drag.
fn ole_drop(x: i32, y: i32, own: bool, path: &str) -> Result<String, String> {
    use windows::Win32::System::Ole::{DROPEFFECT_COPY, DROPEFFECT_LINK};
    let (hwnd, dir, item, diag) = with(|e| {
        let li = placement::screen_at(&e.screens(), x, y);
        let key = path.to_lowercase();
        let item = e.index_of(&key).map(|i| (key, e.spots[i].rect));
        (e.layers[li].hwnd, e.dirs[0].clone(), item, e.diagonal())
    })
    .ok_or("desktop layer off")?;
    let data = data_object(&[path.to_string()]).ok_or("objet de données impossible")?;
    let target: IDropTarget = LayerDrop {
        inner: folder_drop_target(hwnd, &dir),
        own: Cell::new(false),
    }
    .into();
    if own {
        let (key, r) = item.ok_or("icône introuvable sur le calque")?;
        let origin = (r.x + 10, r.y + 10);
        SELF_DRAG
            .with(|d| *d.borrow_mut() = Some(SelfDrag::new(origin, vec![(key, r)], diag, false)));
    }
    let allowed = if own {
        DROPEFFECT_COPY | DROPEFFECT_MOVE | DROPEFFECT_LINK
    } else {
        DROPEFFECT_COPY
    };
    let keys = MODIFIERKEYS_FLAGS(1); // MK_LBUTTON
    let pt = POINTL { x, y };
    let r = unsafe {
        let mut e = allowed;
        target
            .DragEnter(&data, keys, pt, &mut e)
            .and_then(|_| {
                e = allowed;
                target.DragOver(keys, pt, &mut e)
            })
            .and_then(|_| {
                e = allowed;
                target.Drop(&data, keys, pt, &mut e)
            })
            .map(|_| e)
    };
    if own {
        finish_drag(r.as_ref().map(|e| e.0).unwrap_or(0));
    }
    r.map(|e| format!("effect {}", e.0))
        .map_err(|e| e.to_string())
}

/// Selection change of a click at a screen point (button down, no drag).
fn click_select(e: &mut Engine, x: i32, y: i32, ctrl: bool) -> Option<usize> {
    let hit = e.hit(x, y);
    match hit {
        Some(i) => {
            let key = e.keys[i].clone();
            let mut sel = if ctrl {
                e.selected.clone()
            } else if e.selected.contains(&key) {
                // Keep a multiple selection: it may be dragged.
                e.selected.clone()
            } else {
                HashSet::new()
            };
            if ctrl && sel.contains(&key) {
                sel.remove(&key);
            } else {
                sel.insert(key.clone());
            }
            e.select(sel, Some(key));
        }
        None => {
            if !ctrl {
                let focus = e.focus.clone();
                e.select(HashSet::new(), focus);
            }
        }
    }
    hit
}

// --- UI Automation ----------------------------------------------------------

fn uia_nodes(hwnd: HWND) -> Vec<uia::Node> {
    with(|e| {
        let Some(li) = e.layers.iter().position(|l| l.hwnd == hwnd) else {
            return Vec::new();
        };
        let (ox, oy) = (e.layers[li].rect.x, e.layers[li].rect.y);
        (0..e.icons.len())
            .filter(|i| e.spots.get(*i).is_some_and(|s| s.screen == li))
            .map(|i| {
                let icon = &e.icons[i];
                let r = e.spots[i].rect;
                uia::Node {
                    key: i as i32,
                    id: format!("desktop-{i}"),
                    name: icon.name.clone(),
                    help: if icon.system {
                        String::new()
                    } else {
                        icon.path.clone()
                    },
                    control: windows::Win32::UI::Accessibility::UIA_ListItemControlTypeId,
                    rect: crate::render::design::metrics::RectF::new(
                        (r.x - ox) as f32,
                        (r.y - oy) as f32,
                        (r.right() - ox) as f32,
                        (r.bottom() - oy) as f32,
                    ),
                    focusable: true,
                    focused: e.has_focus && e.focus.as_deref() == Some(e.keys[i].as_str()),
                    enabled: true,
                    kind: uia::Kind::Item {
                        selected: e.selected.contains(&e.keys[i]),
                        item_type: if icon.system {
                            "Élément système".to_string()
                        } else {
                            crate::container::item::ItemKind::classify(&icon.path, icon.is_dir)
                                .label()
                                .to_string()
                        },
                        offscreen: false,
                    },
                }
            })
            .collect()
    })
    .unwrap_or_default()
}

fn uia_act(hwnd: HWND, key: i32, act: uia::Act) {
    let path = with(|e| e.icons.get(key as usize).map(|i| i.path.clone())).flatten();
    match (path, act.clone()) {
        (Some(p), uia::Act::Invoke) => open(&p),
        (Some(_), uia::Act::Select | uia::Act::AddToSelection | uia::Act::RemoveFromSelection) => {
            with(|e| {
                let k = e.keys[key as usize].clone();
                let mut sel = match act {
                    uia::Act::Select => HashSet::new(),
                    _ => e.selected.clone(),
                };
                if matches!(act, uia::Act::RemoveFromSelection) {
                    sel.remove(&k);
                } else {
                    sel.insert(k.clone());
                }
                e.select(sel, Some(k));
            });
            uia::selection_changed(hwnd, key, &UIA_SOURCE);
        }
        (Some(_), uia::Act::Focus) => {
            activate(hwnd);
            with(|e| {
                let k = e.keys[key as usize].clone();
                e.select([k.clone()].into_iter().collect(), Some(k));
            });
        }
        _ => {}
    }
}

fn uia_root(
    _: HWND,
) -> (
    String,
    windows::Win32::UI::Accessibility::UIA_CONTROLTYPE_ID,
) {
    (
        "Bureau NEST".into(),
        windows::Win32::UI::Accessibility::UIA_ListControlTypeId,
    )
}

static UIA_SOURCE: uia::Source = uia::Source {
    nodes: uia_nodes,
    act: uia_act,
    root: Some(uia_root),
};

// --- Window procedure -------------------------------------------------------

unsafe extern "system" fn wndproc(hwnd: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    match msg {
        WM_MOUSEACTIVATE => LRESULT(MA_NOACTIVATE as isize),
        WM_ERASEBKGND => LRESULT(1),
        // Alt+F4 on the focused layer must not destroy it.
        WM_CLOSE => LRESULT(0),
        WM_PAINT => {
            let mut ps = PAINTSTRUCT::default();
            let hdc = BeginPaint(hwnd, &mut ps);
            let painted = with(|e| {
                if let Some(l) = e.layer_of(hwnd) {
                    l.surface.blit(hdc, l.rect.width, l.rect.height);
                }
            });
            let _ = EndPaint(hwnd, &ps);
            if painted.is_none() {
                // State busy (menu, drag): paint again shortly.
                let _ = InvalidateRect(hwnd, None, false);
            }
            LRESULT(0)
        }
        WM_WINDOWPOSCHANGING => {
            // Like the containers: only NEST changes the layer's Z-order.
            let pos = &mut *(lparam.0 as *mut WINDOWPOS);
            if !super::integration::is_restacking() {
                pos.flags |= SWP_NOZORDER;
            }
            LRESULT(0)
        }
        WM_SETFOCUS | WM_KILLFOCUS => {
            let on = msg == WM_SETFOCUS;
            with(|e| {
                if e.has_focus != on {
                    e.has_focus = on;
                    if let Some(i) = e.focus.as_deref().and_then(|f| e.index_of(f)) {
                        e.render_icons(&[i]);
                    }
                }
            });
            LRESULT(0)
        }
        WM_MOUSEMOVE => {
            let (x, y) = screen_point(hwnd, lparam);
            with(|e| {
                if e.band.is_some() {
                    e.band_update(x, y);
                    return;
                }
                let h = e.hit(x, y);
                if h != e.hover {
                    let old = e.hover;
                    e.hover = h;
                    let changed: Vec<usize> = old.into_iter().chain(h).collect();
                    e.render_icons(&changed);
                }
            });
            let mut tme = TRACKMOUSEEVENT {
                cbSize: std::mem::size_of::<TRACKMOUSEEVENT>() as u32,
                dwFlags: TME_LEAVE,
                hwndTrack: hwnd,
                dwHoverTime: 0,
            };
            let _ = TrackMouseEvent(&mut tme);
            LRESULT(0)
        }
        0x02A3 /* WM_MOUSELEAVE */ => {
            with(|e| {
                if let Some(h) = e.hover.take() {
                    e.render_icons(&[h]);
                }
            });
            LRESULT(0)
        }
        WM_LBUTTONDOWN => {
            activate(hwnd);
            let (x, y) = screen_point(hwnd, lparam);
            let ctrl = wparam.0 & 0x0008 != 0; // MK_CONTROL
            let before = with(|e| e.selected.clone()).unwrap_or_default();
            let hit = with(|e| click_select(e, x, y, ctrl)).flatten();
            match hit {
                Some(i) => {
                    let pt = POINT { x, y };
                    let selected = with(|e| e.keys.get(i).is_some_and(|k| e.selected.contains(k))).unwrap_or(false);
                    if selected && DragDetect(hwnd, pt).as_bool() {
                        drag(hwnd, (x, y));
                    } else if !ctrl {
                        // A plain click on a member of a multiple selection
                        // keeps only that icon.
                        with(|e| {
                            if let Some(k) = e.keys.get(i).cloned() {
                                if before.len() > 1 {
                                    e.select([k.clone()].into_iter().collect(), Some(k));
                                }
                            }
                        });
                    }

                }
                None => {
                    // Rubber band from an empty spot.
                    with(|e| {
                        e.band = Some(Band {
                            start: (x, y),
                            current: (x, y),
                            base: if ctrl { e.selected.clone() } else { HashSet::new() },
                        });
                    });
                    SetCapture(hwnd);
                }
            }
            LRESULT(0)
        }
        WM_LBUTTONUP => {
            if with(|e| e.band.is_some()).unwrap_or(false) {
                let _ = ReleaseCapture();
            }
            LRESULT(0)
        }
        WM_CAPTURECHANGED => {
            with(|e| e.band_end());
            LRESULT(0)
        }
        WM_LBUTTONDBLCLK => {
            let (x, y) = screen_point(hwnd, lparam);
            let path = with(|e| e.hit(x, y).map(|i| e.icons[i].path.clone())).flatten();
            if let Some(p) = path {
                open(&p);
            }
            LRESULT(0)
        }
        WM_RBUTTONDOWN => {
            activate(hwnd);
            LRESULT(0)
        }
        WM_RBUTTONUP => {
            let (x, y) = screen_point(hwnd, lparam);
            with(|e| match e.hit(x, y) {
                Some(i) => {
                    let k = e.keys[i].clone();
                    if !e.selected.contains(&k) {
                        e.select([k.clone()].into_iter().collect(), Some(k));
                    }
                }
                None => {
                    let focus = e.focus.clone();
                    e.select(HashSet::new(), focus);
                }
            });
            context_menu(None);
            LRESULT(0)
        }
        WM_CONTEXTMENU => {
            // Shift+F10 or the menu key (lParam -1), else a mouse point.
            let at = if lparam.0 as i32 == -1 {
                keyboard_menu_point(hwnd)
            } else {
                None
            };
            context_menu(at);
            LRESULT(0)
        }
        WM_KEYDOWN => {
            let vk = wparam.0 as u16;
            if vk == VK_APPS.0 || (vk == VK_F10.0 && pressed(VK_SHIFT)) {
                context_menu(keyboard_menu_point(hwnd));
            } else {
                key(vk, pressed(VK_CONTROL), pressed(VK_SHIFT));
            }
            LRESULT(0)
        }
        WM_GETOBJECT => {
            uia::on_get_object(hwnd, wparam, lparam, &UIA_SOURCE)
                .unwrap_or_else(|| DefWindowProcW(hwnd, msg, wparam, lparam))
        }
        uia::WM_UIA_ACT => {
            uia::run_pending(hwnd, &UIA_SOURCE);
            LRESULT(0)
        }
        WM_SETTINGCHANGE => {
            if wparam.0 as u32 == SPI_SETDESKWALLPAPER.0 {
                on_wallpaper_change();
            }
            DefWindowProcW(hwnd, msg, wparam, lparam)
        }
        _ => DefWindowProcW(hwnd, msg, wparam, lparam),
    }
}
