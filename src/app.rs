//! Application state and the hidden main window (tray, menus, system events).
//!
//! All UI runs on one thread. State lives in a thread-local `RefCell`;
//! window procedures reach it through [`with_app`], which uses `try_borrow_mut`
//! so that messages re-entering synchronously (e.g. WM_WINDOWPOSCHANGED sent
//! from inside our own SetWindowPos) are skipped instead of panicking. Modal
//! loops (menus, message boxes) are always run with the state released.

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
    MessageBoxW, PostMessageW, PostQuitMessage, RegisterClassExW, RegisterWindowMessageW,
    SetForegroundWindow, SetTimer, ShowWindow, TrackPopupMenu, TranslateMessage,
    EVENT_SYSTEM_FOREGROUND, HICON, HMENU, IDYES, MB_ICONINFORMATION, MB_ICONWARNING, MB_OK,
    MB_YESNO, MF_GRAYED, MF_SEPARATOR, MF_STRING, MSG, PBT_APMRESUMEAUTOMATIC,
    PBT_APMRESUMESUSPEND, SM_CXICON, SM_CXSMICON, SW_HIDE, SW_SHOWNOACTIVATE, TPM_RETURNCMD,
    TPM_RIGHTBUTTON, WINEVENT_OUTOFCONTEXT, WINEVENT_SKIPOWNPROCESS, WM_APP, WM_CONTEXTMENU,
    WM_DESTROY, WM_DISPLAYCHANGE, WM_LBUTTONDBLCLK, WM_NULL, WM_POWERBROADCAST, WM_RBUTTONUP,
    WM_SETTINGCHANGE, WM_TIMER, WNDCLASSEXW, WS_EX_TOOLWINDOW, WS_OVERLAPPED,
};

use crate::container::manager::ContainerManager;
use crate::container::model::{ContainerId, Rect};
use crate::container::window::{self as cwin, Metrics};
use crate::desktop::integration::{self, IntegrationMode};
use crate::desktop::monitors;
use crate::system::{icon, tray::TrayIcon};

const MAIN_CLASS: PCWSTR = w!("NEST.Main");
const WM_APP_TRAY: u32 = WM_APP + 1;
/// wParam: foreground HWND that triggered the request (0 if none).
const WM_APP_RESTACK: u32 = WM_APP + 2;

const TIMER_RESTACK: usize = 1;
const TIMER_RESCUE: usize = 2;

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
    pub const SETTINGS: u32 = 109;

    pub const TOGGLE_MIN: u32 = 200;
    pub const TOGGLE_LOCK: u32 = 201;
    pub const FRONT: u32 = 202;
    pub const BACK: u32 = 203;
    pub const DUPLICATE: u32 = 204;
    pub const DELETE: u32 = 205;
}

/// Read-only snapshot used by painting and hit-testing.
#[derive(Debug, Clone)]
pub struct ContainerView {
    pub title: String,
    pub minimized: bool,
    pub locked: bool,
}

pub struct App {
    instance: HINSTANCE,
    main: HWND,
    manager: ContainerManager,
    windows: HashMap<ContainerId, HWND>,
    mode: IntegrationMode,
    visible: bool,
    tray: TrayIcon,
    icons: [HICON; 2],
    hook: HWINEVENTHOOK,
    created_count: i32,
}

thread_local! {
    static APP: RefCell<Option<App>> = const { RefCell::new(None) };
    /// Copies of immutable values needed by re-entrant callbacks.
    static MAIN_HWND: Cell<isize> = const { Cell::new(0) };
    static TASKBAR_CREATED: Cell<u32> = const { Cell::new(0) };
}

fn main_hwnd() -> HWND {
    HWND(MAIN_HWND.with(Cell::get) as *mut _)
}

/// Run `f` on the application state, unless it is already borrowed
/// (re-entrant message) or not yet initialised.
fn with_app<R>(f: impl FnOnce(&mut App) -> R) -> Option<R> {
    APP.with(|cell| {
        let mut guard = cell.try_borrow_mut().ok()?;
        guard.as_mut().map(f)
    })
}

// ---------------------------------------------------------------------------
// Entry points used by container windows.
// ---------------------------------------------------------------------------

pub fn container_view(id: ContainerId) -> Option<ContainerView> {
    APP.with(|cell| {
        let guard = cell.try_borrow().ok()?;
        let c = guard.as_ref()?.manager.get(id)?;
        Some(ContainerView {
            title: c.title.clone(),
            minimized: c.minimized,
            locked: c.locked,
        })
    })
}

/// A container was clicked: bring it in front of the other containers
/// (never in front of applications).
pub fn focus_container(id: ContainerId) {
    with_app(|app| {
        if app.manager.bring_to_front(id) {
            app.restack();
        }
    });
}

pub fn toggle_minimized(id: ContainerId) {
    with_app(|app| app.toggle_minimized(id));
}

pub fn on_window_rect_changed(id: ContainerId, rect: Rect) {
    with_app(|app| {
        if let Some(c) = app.manager.get_mut(id) {
            c.set_rect_from_window(rect);
        }
    });
}

pub fn on_dpi_changed(id: ContainerId, suggested: Rect) {
    let hwnd = with_app(|app| app.windows.get(&id).copied()).flatten();
    let Some(hwnd) = hwnd else { return };
    // Title-bar height depends on the new DPI; read it once the window is there.
    cwin::apply_rect(hwnd, suggested);
    with_app(|app| {
        let title_h = Metrics::for_window(hwnd).title_height;
        if let Some(c) = app.manager.get_mut(id) {
            if c.minimized {
                c.rect = Rect {
                    height: title_h,
                    ..suggested
                };
                cwin::apply_rect(hwnd, c.rect);
            } else {
                c.set_rect_from_window(suggested);
            }
        }
    });
}

pub fn show_container_menu(id: ContainerId) {
    let Some(view) = container_view(id) else {
        return;
    };
    let items: [(u32, &str, bool); 8] = [
        (
            cmd::TOGGLE_MIN,
            if view.minimized {
                "Déployer"
            } else {
                "Minimiser"
            },
            true,
        ),
        (
            cmd::TOGGLE_LOCK,
            if view.locked {
                "Déverrouiller"
            } else {
                "Verrouiller"
            },
            true,
        ),
        (0, "", true),
        (cmd::FRONT, "Premier plan (entre containers)", true),
        (cmd::BACK, "Arrière-plan (entre containers)", true),
        (0, "", true),
        (cmd::DUPLICATE, "Dupliquer", true),
        (cmd::DELETE, "Supprimer le container…", true),
    ];
    let Some(choice) = track_menu(&items) else {
        return;
    };
    match choice {
        cmd::TOGGLE_MIN => toggle_minimized(id),
        cmd::TOGGLE_LOCK => {
            with_app(|app| app.update(id, |c| c.locked = !c.locked));
        }
        cmd::FRONT => focus_container(id),
        cmd::BACK => {
            with_app(|app| {
                if app.manager.send_to_back(id) {
                    app.restack();
                }
            });
        }
        cmd::DUPLICATE => {
            with_app(|app| app.duplicate(id));
        }
        cmd::DELETE => {
            let main = with_app(|app| app.main).unwrap_or_default();
            let answer = unsafe {
                MessageBoxW(
                    main,
                    w!("Supprimer ce container ?\n\nSeul le container est supprimé : aucun fichier, raccourci ou application n'est touché."),
                    w!("NEST"),
                    MB_YESNO | MB_ICONWARNING,
                )
            };
            if answer == IDYES {
                with_app(|app| app.delete(id));
            }
        }
        _ => {}
    }
}

// ---------------------------------------------------------------------------
// App implementation.
// ---------------------------------------------------------------------------

impl App {
    fn hwnd_of(&self, id: ContainerId) -> Option<HWND> {
        self.windows.get(&id).copied()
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
            .collect();
        integration::restack(&hwnds, self.mode);
    }

    fn next_default_rect(&mut self) -> Rect {
        let scale = |v: i32| v * unsafe { GetDpiForSystem() } as i32 / 96;
        let areas = monitors::work_areas();
        let work = areas
            .iter()
            .find(|a| a.primary)
            .map(|a| a.work)
            .unwrap_or(Rect::new(0, 0, 1280, 720));
        let step = scale(32) * (self.created_count % 8);
        self.created_count += 1;
        Rect::new(
            work.x + scale(96) + step,
            work.y + scale(96) + step,
            scale(320),
            scale(220),
        )
    }

    fn create_container(&mut self, title: &str, rect: Option<Rect>) -> Option<ContainerId> {
        let rect = rect.unwrap_or_else(|| self.next_default_rect());
        let id = self.manager.create(title, rect);
        self.attach_window(id)
    }

    fn attach_window(&mut self, id: ContainerId) -> Option<ContainerId> {
        let rect = self.manager.get(id)?.rect;
        match cwin::create(self.instance, id, rect) {
            Ok(hwnd) => {
                self.windows.insert(id, hwnd);
                if self.visible {
                    unsafe {
                        let _ = ShowWindow(hwnd, SW_SHOWNOACTIVATE);
                    }
                }
                self.restack();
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
        }
    }

    fn delete(&mut self, id: ContainerId) {
        self.manager.remove(id);
        if let Some(hwnd) = self.windows.remove(&id) {
            unsafe {
                let _ = DestroyWindow(hwnd);
            }
        }
        tracing::info!("container {id} deleted");
    }

    /// Modify a container's model and repaint it.
    fn update(&mut self, id: ContainerId, f: impl FnOnce(&mut crate::container::model::Container)) {
        if let Some(c) = self.manager.get_mut(id) {
            f(c);
        }
        if let Some(hwnd) = self.hwnd_of(id) {
            unsafe {
                let _ = windows::Win32::Graphics::Gdi::InvalidateRect(hwnd, None, true);
            }
        }
    }

    fn set_minimized(&mut self, id: ContainerId, minimized: Option<bool>) {
        let Some(hwnd) = self.hwnd_of(id) else { return };
        let title_h = Metrics::for_window(hwnd).title_height;
        let Some(c) = self.manager.get_mut(id) else {
            return;
        };
        match minimized {
            Some(true) => {
                c.minimize(title_h);
            }
            Some(false) => {
                c.restore();
            }
            None => c.toggle_minimized(title_h),
        }
        let rect = c.rect;
        cwin::apply_rect(hwnd, rect);
        unsafe {
            let _ = windows::Win32::Graphics::Gdi::InvalidateRect(hwnd, None, true);
        }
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
        for hwnd in self.windows.values() {
            unsafe {
                let _ = ShowWindow(*hwnd, if visible { SW_SHOWNOACTIVATE } else { SW_HIDE });
            }
        }
        if visible {
            self.restack();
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
            let m = Metrics::for_window(hwnd);
            let Some(c) = self.manager.get_mut(id) else {
                continue;
            };
            if let Some(new_rect) =
                monitors::rescue_position(c.rect, m.title_height, m.scale(32), &areas)
            {
                tracing::info!("container {id} rescued from {:?} to {new_rect:?}", c.rect);
                c.set_rect_from_window(new_rect);
                cwin::apply_rect(hwnd, new_rect);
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

    fn shutdown(&mut self) {
        self.tray.remove();
        unsafe {
            if !self.hook.is_invalid() {
                let _ = UnhookWinEvent(self.hook);
            }
            let _ = KillTimer(self.main, TIMER_RESTACK);
            let _ = KillTimer(self.main, TIMER_RESCUE);
            for hwnd in self.windows.values() {
                let _ = DestroyWindow(*hwnd);
            }
            for icon in self.icons {
                let _ = DestroyIcon(icon);
            }
        }
        self.windows.clear();
        tracing::info!("NEST stopped");
    }
}

// ---------------------------------------------------------------------------
// Menus.
// ---------------------------------------------------------------------------

/// Show a popup menu at the cursor; returns the chosen command. Must be called
/// without the app state borrowed (modal loop).
fn track_menu(items: &[(u32, &str, bool)]) -> Option<u32> {
    let main = main_hwnd();
    unsafe {
        let menu = CreatePopupMenu().ok()?;
        for &(id, label, enabled) in items {
            if id == 0 {
                let _ = AppendMenuW(menu, MF_SEPARATOR, 0, None);
            } else {
                let wide: Vec<u16> = label.encode_utf16().chain(Some(0)).collect();
                let flags = if enabled {
                    MF_STRING
                } else {
                    MF_STRING | MF_GRAYED
                };
                let _ = AppendMenuW(menu, flags, id as usize, PCWSTR(wide.as_ptr()));
            }
        }
        let mut pt = POINT::default();
        let _ = GetCursorPos(&mut pt);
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
        (chosen != 0).then_some(chosen)
    }
}

fn show_tray_menu() {
    let items: [(u32, &str, bool); 14] = [
        (cmd::NEW, "Créer un container", true),
        (0, "", true),
        (cmd::SHOW_ALL, "Afficher tous les containers", true),
        (cmd::HIDE_ALL, "Masquer tous les containers", true),
        (cmd::EXPAND_ALL, "Déployer tous les containers", true),
        (cmd::MINIMIZE_ALL, "Minimiser tous les containers", true),
        (cmd::LOCK_ALL, "Verrouiller tous les containers", true),
        (cmd::UNLOCK_ALL, "Déverrouiller tous les containers", true),
        (0, "", true),
        (cmd::SETTINGS, "Paramètres généraux (V0.2)", false),
        (0, "", true),
        (cmd::ABOUT, "À propos de NEST", true),
        (0, "", true),
        (cmd::QUIT, "Quitter NEST", true),
    ];
    let Some(choice) = track_menu(&items) else {
        return;
    };
    match choice {
        cmd::ABOUT => {
            let main = with_app(|app| app.main).unwrap_or_default();
            let text = format!(
                "NEST {}\nNative Desktop Container Manager\n\nYour desktop. Your territory.\n\n100 % Rust · local · sans télémétrie",
                env!("CARGO_PKG_VERSION")
            );
            let wide: Vec<u16> = text.encode_utf16().chain(Some(0)).collect();
            unsafe {
                MessageBoxW(
                    main,
                    PCWSTR(wide.as_ptr()),
                    w!("À propos de NEST"),
                    MB_OK | MB_ICONINFORMATION,
                );
            }
        }
        cmd::QUIT => {
            if let Some(main) = with_app(|app| app.main) {
                unsafe {
                    let _ = DestroyWindow(main);
                }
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
            // Explorer may finish its own reordering (Win+D) slightly later:
            // one deferred pass, then the timer is killed. No polling.
            let _ = SetTimer(hwnd, TIMER_RESTACK, 250, None);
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
            LRESULT(0)
        }
        WM_DISPLAYCHANGE | WM_SETTINGCHANGE => {
            let _ = SetTimer(hwnd, TIMER_RESCUE, 500, None);
            DefWindowProcW(hwnd, msg, wparam, lparam)
        }
        WM_POWERBROADCAST => {
            if wparam.0 as u32 == PBT_APMRESUMEAUTOMATIC || wparam.0 as u32 == PBT_APMRESUMESUSPEND
            {
                let _ = SetTimer(hwnd, TIMER_RESCUE, 1000, None);
            }
            LRESULT(1)
        }
        WM_DESTROY => {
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
            windows: HashMap::new(),
            mode,
            visible: true,
            tray,
            icons: [big, small],
            hook,
            created_count: 0,
        };
        MAIN_HWND.with(|c| c.set(main.0 as isize));
        TASKBAR_CREATED.with(|c| c.set(RegisterWindowMessageW(w!("TaskbarCreated"))));
        APP.with(|cell| *cell.borrow_mut() = Some(app));

        // V0.1 prototype: two overlapping demo containers (persistence: V0.4).
        with_app(|app| {
            let scale = |v: i32| v * GetDpiForSystem() as i32 / 96;
            let work = monitors::work_areas()
                .iter()
                .find(|a| a.primary)
                .map(|a| a.work)
                .unwrap_or(Rect::new(0, 0, 1280, 720));
            let (x, y) = (work.x + scale(120), work.y + scale(120));
            app.create_container("🎮 Gaming", Some(Rect::new(x, y, scale(340), scale(240))));
            app.create_container(
                "💻 Développement",
                Some(Rect::new(
                    x + scale(200),
                    y + scale(140),
                    scale(340),
                    scale(240),
                )),
            );
            app.created_count = 2;
        });

        tracing::info!("NEST ready");
        let mut msg = MSG::default();
        while GetMessageW(&mut msg, HWND::default(), 0, 0).as_bool() {
            let _ = TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
        APP.with(|cell| cell.borrow_mut().take());
    }
    Ok(())
}
