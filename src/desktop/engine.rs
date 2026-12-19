//! DesktopEngine: the optional NEST desktop layer (D17).
//!
//! When enabled, NEST draws the desktop itself — the Windows wallpaper and
//! the *free* desktop icons, i.e. every desktop item that is not shown in a
//! container — in one window per display, stacked directly above the
//! shell's desktop window (Explorer, WinRust or any other shell) and below
//! the containers. The shell is never modified: no attribute, no setting,
//! no injection, no file moved. Its desktop is only covered.
//!
//! Recovery is structural: the layer exists only while NEST runs. If NEST
//! quits, crashes or is uninstalled, its windows vanish with the process
//! and the shell's own desktop, with every icon, is visible again. Nothing
//! has to be restored.
//!
//! * Icons: [`super::provider`] (content of the desktop folders, system
//!   icons, minus container members), arranged by [`super::layout`].
//! * Wallpaper: [`super::wallpaper`], recomposed when Windows announces a
//!   change (`SPI_SETDESKWALLPAPER`) or the displays change.
//! * Changes made outside NEST: one change-notification handle per desktop
//!   folder, waited on by one thread while the layer is on (no polling).
//! * Interaction: click selects, double-click opens, right-click menus,
//!   drag to a container / folder / application (shell data object, the
//!   target decides; NEST never deletes after a drag), drop on the layer is
//!   handed to the desktop folder (same result as a drop on the Windows
//!   desktop). UI Automation exposes the icons as list items.

use std::cell::RefCell;
use std::collections::HashSet;
use std::path::PathBuf;

use windows::core::{w, HSTRING, PCWSTR};
use windows::Win32::Foundation::{HANDLE, HINSTANCE, HWND, LPARAM, LRESULT, POINT, WPARAM};
use windows::Win32::Graphics::Gdi::{BeginPaint, EndPaint, InvalidateRect, PAINTSTRUCT};
use windows::Win32::System::Ole::{RegisterDragDrop, RevokeDragDrop, DROPEFFECT};
use windows::Win32::UI::Input::KeyboardAndMouse::{
    DragDetect, TrackMouseEvent, TME_LEAVE, TRACKMOUSEEVENT,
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

use super::layout::{self, Grid};
use super::provider::{self, DesktopIcon};
use super::wallpaper;

pub const CLASS: PCWSTR = w!("NEST.DesktopLayer");

const OPEN: u32 = 600;
const COPY_PATH: u32 = 601;
const PROPERTIES: u32 = 602;
const LOCATION: u32 = 603;
const NEW_CONTAINER: u32 = 610;
const REFRESH: u32 = 611;
const DISPLAY: u32 = 612;
const PERSONALIZE: u32 = 613;
const DISABLE: u32 = 614;
const ADD_BASE: u32 = 700;

struct Layer {
    hwnd: HWND,
    /// Display area, screen pixels.
    rect: Rect,
    /// Work area in client pixels (primary display only draws icons).
    work: Rect,
    primary: bool,
    scale: f32,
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

struct Engine {
    layers: Vec<Layer>,
    icons: Vec<DesktopIcon>,
    members: HashSet<String>,
    selected: Option<String>,
    hover: Option<usize>,
    store: IconStore,
    dirs: Vec<PathBuf>,
    _watcher: Option<Watcher>,
}

thread_local! {
    static ENGINE: RefCell<Option<Engine>> = const { RefCell::new(None) };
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
    let mut engine = Engine {
        layers: Vec::new(),
        icons: Vec::new(),
        members,
        selected: None,
        hover: None,
        store: IconStore::start(app::main_hwnd()),
        _watcher: watch(&dirs),
        dirs,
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

/// Displays or work areas changed: rebuild the windows.
pub fn on_display_change() {
    let rebuilt = with(|e| {
        for l in &e.layers {
            destroy_layer(l.hwnd);
        }
        e.layers.clear();
        if let Err(err) = e.build_layers() {
            tracing::warn!("desktop layer: {err}");
        }
        e.render_all();
    });
    if rebuilt.is_some() {
        app::restack_all();
        show_pending();
    }
}

/// Windows changed the wallpaper.
pub fn on_wallpaper_change() {
    with(|e| {
        let virt = virtual_screen(&e.layers);
        for l in &mut e.layers {
            l.wallpaper = wallpaper::compose(l.rect, virt, &wallpaper::setting_for(l.rect));
        }
        e.render_all();
    });
}

/// Free icons currently drawn (automation, tests).
pub fn visible_items() -> Vec<String> {
    with(|e| {
        let cap = e.grid().map_or(0, |g| g.capacity());
        e.icons.iter().take(cap).map(|i| i.path.clone()).collect()
    })
    .unwrap_or_default()
}

/// Save the primary layer's last frame as a BMP (automation).
pub fn snapshot(path: &str) -> Result<String, String> {
    with(|e| {
        e.render_all();
        let l = e.layers.iter().find(|l| l.primary).ok_or("no layer")?;
        let (w, h) = l.surface.size();
        crate::app::write_bmp_pub(path, w, h, l.surface.pixels())?;
        Ok(format!("layer {w}x{h}, {} icon(s)", e.icons.len()))
    })
    .unwrap_or(Err("desktop layer off".into()))
}

fn virtual_screen(layers: &[Layer]) -> Rect {
    let mut r = layers
        .first()
        .map(|l| l.rect)
        .unwrap_or(Rect::new(0, 0, 1, 1));
    for l in layers {
        let x1 = (r.x + r.width).max(l.rect.x + l.rect.width);
        let y1 = (r.y + r.height).max(l.rect.y + l.rect.height);
        r.x = r.x.min(l.rect.x);
        r.y = r.y.min(l.rect.y);
        r.width = x1 - r.x;
        r.height = y1 - r.y;
    }
    r
}

impl Engine {
    fn build_layers(&mut self) -> Result<(), String> {
        let displays = super::monitors::displays();
        if displays.is_empty() {
            return Err("aucun écran".into());
        }
        let instance = app::instance();
        for d in &displays {
            let hwnd = unsafe {
                CreateWindowExW(
                    WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE,
                    CLASS,
                    w!("NEST desktop"),
                    WS_POPUP,
                    d.rect.x,
                    d.rect.y,
                    d.rect.width,
                    d.rect.height,
                    None,
                    None,
                    instance,
                    None,
                )
            }
            .map_err(|e| format!("fenêtre du bureau NEST : {e}"))?;
            if d.primary {
                register_drop(hwnd, &self.dirs[0]);
            }
            self.layers.push(Layer {
                hwnd,
                rect: d.rect,
                work: Rect::new(
                    d.work.x - d.rect.x,
                    d.work.y - d.rect.y,
                    d.work.width,
                    d.work.height,
                ),
                primary: d.primary,
                scale: d.dpi as f32 / 96.0,
                surface: Surface::new(),
                wallpaper: Vec::new(),
                shown: false,
            });
        }
        if !self.layers.iter().any(|l| l.primary) {
            self.layers[0].primary = true;
        }
        let virt = virtual_screen(&self.layers);
        for l in &mut self.layers {
            l.wallpaper = wallpaper::compose(l.rect, virt, &wallpaper::setting_for(l.rect));
        }
        Ok(())
    }

    fn reload_icons(&mut self) {
        let opts = provider::ViewOptions::current();
        let mut all = provider::system_icons();
        all.extend(provider::list_folders(&self.dirs, opts));
        self.icons = provider::free_icons(all, &self.members);
        if let Some(sel) = &self.selected {
            if !self.icons.iter().any(|i| &i.path == sel) {
                self.selected = None;
            }
        }
        self.hover = None;
    }

    fn primary(&self) -> Option<&Layer> {
        self.layers.iter().find(|l| l.primary)
    }

    fn grid(&self) -> Option<Grid> {
        self.primary().map(|l| layout::grid(l.work, l.scale))
    }

    fn render_all(&mut self) {
        let grid = self.grid();
        let icon_px = grid.map_or(48, |g| g.icon) as u32;
        for i in &self.icons {
            self.store.request(&i.path, icon_px);
        }
        let Engine {
            layers,
            icons,
            selected,
            hover,
            store,
            ..
        } = self;
        for l in layers.iter_mut() {
            let (w, h) = (l.rect.width, l.rect.height);
            let base = std::mem::take(&mut l.wallpaper);
            let primary = l.primary;
            let scale = l.scale;
            let r = l.surface.draw_over(w, h, &base, |rt, cache| {
                if !primary {
                    return;
                }
                let Some(g) = grid else { return };
                with_graphics(|gfx| {
                    let p = Painter { rt, g: gfx, scale };
                    let fmt = p.format(typography::CAPTION);
                    for (idx, icon) in icons.iter().take(g.capacity()).enumerate() {
                        let c = g.cell(idx);
                        let cell = crate::render::design::painter::rf(
                            crate::render::design::metrics::RectF::new(
                                c.x as f32,
                                c.y as f32,
                                (c.x + c.width) as f32,
                                (c.y + c.height) as f32,
                            ),
                        );
                        let is_sel = selected.as_deref() == Some(icon.path.as_str());
                        if is_sel || *hover == Some(idx) {
                            let inner = windows::Win32::Graphics::Direct2D::Common::D2D_RECT_F {
                                left: cell.left + 2.0 * scale,
                                top: cell.top + 2.0 * scale,
                                right: cell.right - 2.0 * scale,
                                bottom: cell.bottom - 2.0 * scale,
                            };
                            let white = Rgb(255, 255, 255);
                            p.fill_rounded(
                                inner,
                                3.0 * scale,
                                color(white, if is_sel { 0.28 } else { 0.14 }),
                            );
                            if is_sel {
                                p.stroke_rounded(inner, 3.0 * scale, scale, color(white, 0.45));
                            }
                        }
                        let ix = cell.left + ((g.cell_w - g.icon) as f32 / 2.0).round();
                        let iy = cell.top + (6.0 * scale).round();
                        let ir = windows::Win32::Graphics::Direct2D::Common::D2D_RECT_F {
                            left: ix,
                            top: iy,
                            right: ix + g.icon as f32,
                            bottom: iy + g.icon as f32,
                        };
                        if let Some(b) =
                            cache.get(&icon.path, icon_px, || store.get(&icon.path, icon_px))
                        {
                            p.bitmap(&b, ir, 1.0);
                        }
                        if let Some(fmt) = &fmt {
                            let lb = windows::Win32::Graphics::Direct2D::Common::D2D_RECT_F {
                                left: cell.left + 2.0 * scale,
                                top: ir.bottom + 4.0 * scale,
                                right: cell.right - 2.0 * scale,
                                bottom: cell.bottom - 2.0 * scale,
                            };
                            // Desktop text: white with a soft dark shadow,
                            // readable on any wallpaper.
                            let shadow = windows::Win32::Graphics::Direct2D::Common::D2D_RECT_F {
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
                                color(Rgb(255, 255, 255), 1.0),
                                Align::Center,
                                true,
                            );
                        }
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
    }

    fn layer_of(&self, hwnd: HWND) -> Option<&Layer> {
        self.layers.iter().find(|l| l.hwnd == hwnd)
    }

    fn hit(&self, hwnd: HWND, x: i32, y: i32) -> Option<usize> {
        let l = self.layer_of(hwnd)?;
        if !l.primary {
            return None;
        }
        self.grid()?.hit(self.icons.len(), x, y)
    }
}

/// Drop on the layer = drop on the desktop folder (the shell decides: copy,
/// move or link, exactly like on the Windows desktop).
fn register_drop(hwnd: HWND, dir: &std::path::Path) {
    use windows::Win32::System::Ole::IDropTarget;
    use windows::Win32::UI::Shell::{IShellFolder, SHBindToObject, SHParseDisplayName};
    unsafe {
        let mut pidl = std::ptr::null_mut();
        if SHParseDisplayName(&HSTRING::from(dir.as_os_str()), None, &mut pidl, 0, None).is_err() {
            return;
        }
        let folder: windows::core::Result<IShellFolder> = SHBindToObject(None, pidl, None);
        windows::Win32::UI::Shell::ILFree(Some(pidl));
        let target = folder.and_then(|f| f.CreateViewObject::<_, IDropTarget>(hwnd));
        match target {
            Ok(t) => {
                if let Err(e) = RegisterDragDrop(hwnd, &t) {
                    tracing::warn!("desktop layer: drop target not registered ({e})");
                }
            }
            Err(e) => tracing::warn!("desktop layer: no drop target for the desktop folder ({e})"),
        }
    }
}

/// Start a shell drag of one desktop item. NEST never deletes the source:
/// with a "move" result, the target (Explorer, a folder) has moved it.
fn drag(hwnd: HWND, path: &str) {
    use windows::Win32::System::Com::IDataObject;
    use windows::Win32::System::Ole::{DROPEFFECT_COPY, DROPEFFECT_LINK, DROPEFFECT_MOVE};
    use windows::Win32::UI::Shell::{
        BHID_DataObject, IShellItem, SHCreateItemFromParsingName, SHDoDragDrop,
    };
    unsafe {
        let Ok(item) = SHCreateItemFromParsingName::<_, _, IShellItem>(&HSTRING::from(path), None)
        else {
            return;
        };
        let Ok(data) = item.BindToHandler::<_, IDataObject>(None, &BHID_DataObject) else {
            return;
        };
        let effects: DROPEFFECT = DROPEFFECT_COPY | DROPEFFECT_MOVE | DROPEFFECT_LINK;
        match SHDoDragDrop(hwnd, &data, None, effects) {
            Ok(e) => tracing::info!("desktop drag of {path:?}: effect {}", e.0),
            Err(e) => tracing::debug!("desktop drag cancelled ({e})"),
        }
    }
    // The item may have been added to a container or moved by the target.
    app::check_paths();
    refresh();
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

fn item_menu(icon: DesktopIcon) {
    let containers = app::containers();
    let add: Vec<MenuEntry> = containers
        .iter()
        .enumerate()
        .map(|(i, (_, title))| MenuEntry::item(ADD_BASE + i as u32, title.clone()))
        .collect();
    let fs = !icon.system;
    let mut entries = vec![
        MenuEntry::item(OPEN, "Ouvrir"),
        MenuEntry::separator(),
        if add.is_empty() {
            MenuEntry::disabled(ADD_BASE, "Ranger dans un container")
        } else {
            MenuEntry::submenu("Ranger dans un container", add)
        },
    ];
    if fs {
        entries.push(MenuEntry::item(COPY_PATH, "Copier le chemin"));
        entries.push(MenuEntry::item(LOCATION, "Ouvrir l'emplacement"));
    }
    entries.push(MenuEntry::separator());
    entries.push(MenuEntry::item(PROPERTIES, "Propriétés"));
    let Some(choice) = app::track_menu(&entries) else {
        return;
    };
    match choice {
        OPEN => open(&icon.path),
        COPY_PATH => {
            let _ = crate::shell::fsref::copy_text(&icon.path);
        }
        LOCATION => {
            crate::shell::launch::open_location(&icon.path);
        }
        PROPERTIES => {
            crate::shell::launch::properties(&icon.path);
        }
        c if c >= ADD_BASE && ((c - ADD_BASE) as usize) < containers.len() => {
            let id = containers[(c - ADD_BASE) as usize].0;
            let item = crate::shell::dragdrop::DroppedItem {
                target: icon.path.clone(),
                is_dir: icon.is_dir,
                name: icon.system.then(|| icon.name.clone()),
            };
            app::add_paths(id, None, vec![item]);
        }
        _ => {}
    }
}

fn background_menu() {
    let entries = vec![
        MenuEntry::item(NEW_CONTAINER, "Créer un container"),
        MenuEntry::item(REFRESH, "Actualiser"),
        MenuEntry::separator(),
        MenuEntry::item(DISPLAY, "Paramètres d'affichage"),
        MenuEntry::item(PERSONALIZE, "Personnaliser"),
        MenuEntry::separator(),
        MenuEntry::item(DISABLE, "Désactiver le bureau NEST"),
    ];
    match app::track_menu(&entries) {
        Some(NEW_CONTAINER) => app::new_container(),
        Some(REFRESH) => refresh(),
        Some(DISPLAY) => shell_open("ms-settings:display"),
        Some(PERSONALIZE) => shell_open("ms-settings:personalization-background"),
        Some(DISABLE) => app::set_desktop_layer(false),
        _ => {}
    }
}

fn client_point(lparam: LPARAM) -> (i32, i32) {
    (
        (lparam.0 & 0xFFFF) as i16 as i32,
        ((lparam.0 >> 16) & 0xFFFF) as i16 as i32,
    )
}

// --- UI Automation ----------------------------------------------------------

fn uia_nodes(hwnd: HWND) -> Vec<uia::Node> {
    with(|e| {
        let Some(l) = e.layer_of(hwnd) else {
            return Vec::new();
        };
        if !l.primary {
            return Vec::new();
        }
        let Some(g) = e.grid() else {
            return Vec::new();
        };
        e.icons
            .iter()
            .take(g.capacity())
            .enumerate()
            .map(|(i, icon)| {
                let c = g.cell(i);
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
                        c.x as f32,
                        c.y as f32,
                        (c.x + c.width) as f32,
                        (c.y + c.height) as f32,
                    ),
                    focusable: false,
                    focused: false,
                    enabled: true,
                    kind: uia::Kind::Button,
                }
            })
            .collect()
    })
    .unwrap_or_default()
}

fn uia_act(_hwnd: HWND, key: i32, act: uia::Act) {
    let path = with(|e| e.icons.get(key as usize).map(|i| i.path.clone())).flatten();
    if let (Some(p), uia::Act::Invoke) = (path, act) {
        open(&p);
    }
}

static UIA_SOURCE: uia::Source = uia::Source {
    nodes: uia_nodes,
    act: uia_act,
};

// --- Window procedure -------------------------------------------------------

unsafe extern "system" fn wndproc(hwnd: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    match msg {
        WM_MOUSEACTIVATE => LRESULT(MA_NOACTIVATE as isize),
        WM_ERASEBKGND => LRESULT(1),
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
        WM_MOUSEMOVE => {
            let (x, y) = client_point(lparam);
            with(|e| {
                let h = e.hit(hwnd, x, y);
                if h != e.hover {
                    e.hover = h;
                    e.render_all();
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
                if e.hover.take().is_some() {
                    e.render_all();
                }
            });
            LRESULT(0)
        }
        WM_LBUTTONDOWN => {
            let (x, y) = client_point(lparam);
            let path = with(|e| {
                let hit = e.hit(hwnd, x, y);
                let path = hit.and_then(|i| e.icons.get(i)).map(|i| i.path.clone());
                if e.selected != path {
                    e.selected = path.clone();
                    e.render_all();
                }
                path
            })
            .flatten();
            if let Some(path) = path {
                let mut pt = POINT { x, y };
                let _ = windows::Win32::Graphics::Gdi::ClientToScreen(hwnd, &mut pt);
                if DragDetect(hwnd, pt).as_bool() {
                    drag(hwnd, &path);
                }
            }
            LRESULT(0)
        }
        WM_LBUTTONDBLCLK => {
            let (x, y) = client_point(lparam);
            let path = with(|e| e.hit(hwnd, x, y).and_then(|i| e.icons.get(i)).map(|i| i.path.clone())).flatten();
            if let Some(p) = path {
                open(&p);
            }
            LRESULT(0)
        }
        WM_RBUTTONUP => {
            let (x, y) = client_point(lparam);
            let icon = with(|e| {
                let icon = e.hit(hwnd, x, y).and_then(|i| e.icons.get(i)).cloned();
                let path = icon.as_ref().map(|i| i.path.clone());
                if e.selected != path {
                    e.selected = path;
                    e.render_all();
                }
                icon
            })
            .flatten();
            match icon {
                Some(i) => item_menu(i),
                None => background_menu(),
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
