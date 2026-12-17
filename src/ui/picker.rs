//! GRID picker popup: an 8 × 8 matrix (like "Insert table" in Word/Excel).
//!
//! A layered top-most tool window drawn with Direct2D. Hovering a cell
//! previews the size on the container in real time; a click or Enter commits;
//! Escape, a click outside (focus lost) or closing cancels and restores the
//! grid and the rectangle the container had when the picker opened. The
//! interaction logic lives in [`crate::container::grid_picker`].

use std::cell::RefCell;

use windows::core::{w, Result, PCWSTR};
use windows::Win32::Foundation::{HINSTANCE, HWND, LPARAM, LRESULT, POINT, RECT, WPARAM};
use windows::Win32::UI::HiDpi::GetDpiForWindow;
use windows::Win32::UI::Input::KeyboardAndMouse::{
    TrackMouseEvent, TME_LEAVE, TRACKMOUSEEVENT, VK_DOWN, VK_ESCAPE, VK_LEFT, VK_RETURN, VK_RIGHT,
    VK_SPACE, VK_UP,
};
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, DestroyWindow, GetCursorPos, IsWindow, LoadCursorW,
    PostMessageW, RegisterClassExW, SetForegroundWindow, SetWindowPos, ShowWindow, HICON,
    HWND_TOPMOST, IDC_HAND, SWP_NOACTIVATE, SWP_NOSIZE, SW_SHOW, SW_SHOWNOACTIVATE, WA_INACTIVE,
    WM_ACTIVATE, WM_APP, WM_CLOSE, WM_DESTROY, WM_DPICHANGED, WM_KEYDOWN, WM_LBUTTONUP,
    WM_MOUSEMOVE, WNDCLASSEXW, WS_EX_LAYERED, WS_EX_TOOLWINDOW, WS_EX_TOPMOST, WS_POPUP,
};

use crate::app;
use crate::container::grid::GridConfig;
use crate::container::grid_picker::{GridPicker, PickerGeometry, PickerKey, PickerOutcome};
use crate::container::model::{ContainerId, Rect};
use crate::desktop::monitors;
use crate::render::draw::draw_picker;
use crate::render::surface::Surface;
use crate::render::with_graphics;

const CLASS: PCWSTR = w!("NEST.GridPicker");
const WM_MOUSELEAVE: u32 = 0x02A3;
/// Posted to close the popup outside of the message that decided it.
const WM_PICKER_CLOSE: u32 = WM_APP + 60;

struct PickerWindow {
    hwnd: HWND,
    id: ContainerId,
    owner: Option<HWND>,
    picker: GridPicker,
    original_grid: GridConfig,
    original_rect: Rect,
    surface: Surface,
    tracking: bool,
    /// Set once committed or cancelled (ignore further events).
    done: bool,
}

thread_local! {
    static PICKER: RefCell<Option<PickerWindow>> = const { RefCell::new(None) };
}

pub fn register_class(instance: HINSTANCE, small: HICON) -> Result<()> {
    let class = WNDCLASSEXW {
        cbSize: std::mem::size_of::<WNDCLASSEXW>() as u32,
        lpfnWndProc: Some(wndproc),
        hInstance: instance,
        hIconSm: small,
        hCursor: unsafe { LoadCursorW(None, IDC_HAND)? },
        lpszClassName: CLASS,
        ..Default::default()
    };
    if unsafe { RegisterClassExW(&class) } == 0 {
        return Err(windows::core::Error::from_win32());
    }
    Ok(())
}

/// Open the picker for a container. `anchor` (screen rectangle, e.g. the
/// "GRID" button of the settings panel) places the popup below it; without
/// it the popup opens at the mouse position (context menu).
pub fn open(id: ContainerId, owner: Option<HWND>, anchor: Option<RECT>) {
    open_with(id, owner, anchor, true);
}

fn open_with(id: ContainerId, owner: Option<HWND>, anchor: Option<RECT>, activate: bool) {
    // A single picker at a time: cancel the previous one.
    if let Some(hwnd) = PICKER.with(|p| p.borrow().as_ref().map(|w| w.hwnd)) {
        finish(PickerOutcome::Cancelled);
        unsafe {
            let _ = DestroyWindow(hwnd);
        }
    }
    let Some(c) = app::container(id) else { return };
    let hwnd = unsafe {
        CreateWindowExW(
            WS_EX_LAYERED | WS_EX_TOOLWINDOW | WS_EX_TOPMOST,
            CLASS,
            w!("Grille"),
            WS_POPUP,
            0,
            0,
            1,
            1,
            owner.unwrap_or_else(app::main_hwnd),
            None,
            app::instance(),
            None,
        )
    };
    let Ok(hwnd) = hwnd else {
        tracing::error!("GRID picker creation failed");
        return;
    };
    PICKER.with(|p| {
        *p.borrow_mut() = Some(PickerWindow {
            hwnd,
            id,
            owner,
            picker: GridPicker::open(c.grid.size()),
            original_grid: c.grid,
            original_rect: c.rect,
            surface: Surface::new(),
            tracking: false,
            done: false,
        })
    });
    let dpi = unsafe { GetDpiForWindow(hwnd) };
    let geo = PickerGeometry::for_dpi(dpi);
    let (w, h) = geo.size();
    let (x, y) = match anchor {
        Some(r) => (r.left - geo.inset, r.bottom - geo.inset + geo.gap),
        None => {
            let mut pt = POINT::default();
            unsafe {
                let _ = GetCursorPos(&mut pt);
            }
            (pt.x - geo.inset, pt.y - geo.inset)
        }
    };
    let (x, y) = clamp_to_work_area(x, y, w, h);
    unsafe {
        let _ = SetWindowPos(hwnd, HWND_TOPMOST, x, y, w, h, SWP_NOACTIVATE);
    }
    render();
    unsafe {
        if activate {
            let _ = ShowWindow(hwnd, SW_SHOW);
            let _ = SetForegroundWindow(hwnd);
        } else {
            let _ = ShowWindow(hwnd, SW_SHOWNOACTIVATE);
        }
    }
    tracing::info!("GRID picker opened for container {id} ({})", c.grid.size());
}

/// Redraw with the current theme; returns the number of windows redrawn.
pub fn on_theme_changed() -> usize {
    if PICKER.with(|p| p.borrow().is_some()) {
        render();
        1
    } else {
        0
    }
}

fn clamp_to_work_area(x: i32, y: i32, w: i32, h: i32) -> (i32, i32) {
    let areas = monitors::work_areas();
    let work = areas
        .iter()
        .map(|a| a.work)
        .find(|wk| x + w / 2 >= wk.x && x + w / 2 < wk.right() && y >= wk.y && y < wk.bottom())
        .or_else(|| areas.iter().find(|a| a.primary).map(|a| a.work));
    match work {
        Some(wk) => (
            x.clamp(wk.x, (wk.right() - w).max(wk.x)),
            y.clamp(wk.y, (wk.bottom() - h).max(wk.y)),
        ),
        None => (x, y),
    }
}

fn render() {
    PICKER.with(|p| {
        let mut guard = p.borrow_mut();
        let Some(win) = guard.as_mut() else { return };
        let dpi = unsafe { GetDpiForWindow(win.hwnd) };
        let geo = PickerGeometry::for_dpi(dpi);
        let (w, h) = geo.size();
        let picker = win.picker;
        let drawn = with_graphics(|g| {
            win.surface
                .draw(w, h, |rt, _| draw_picker(rt, g, &picker, &geo, dpi))
        });
        if let Some(Ok(())) = drawn {
            if let Err(e) = win.surface.present(win.hwnd) {
                tracing::warn!("GRID picker present failed: {e}");
            }
        }
    });
}

/// Apply an outcome of the state machine to the container.
fn handle(outcome: PickerOutcome) {
    match outcome {
        PickerOutcome::Previewing => {
            preview();
            render();
        }
        done => {
            finish(done);
            if let Some(hwnd) = PICKER.with(|p| p.borrow().as_ref().map(|w| w.hwnd)) {
                unsafe {
                    let _ = PostMessageW(hwnd, WM_PICKER_CLOSE, WPARAM(0), LPARAM(0));
                }
            }
        }
    }
}

fn preview() {
    let Some((id, size)) = PICKER.with(|p| {
        p.borrow()
            .as_ref()
            .filter(|w| !w.done)
            .map(|w| (w.id, w.picker.preview()))
    }) else {
        return;
    };
    if app::container(id).is_some_and(|c| c.grid.size() != size) {
        app::update_container(id, |c| c.grid.set_size(size));
        super::settings::refresh(id);
    }
}

/// Commit or cancel (once).
fn finish(outcome: PickerOutcome) {
    let Some((id, grid, rect, owner)) = PICKER.with(|p| {
        let mut guard = p.borrow_mut();
        let w = guard.as_mut().filter(|w| !w.done)?;
        w.done = true;
        Some((w.id, w.original_grid, w.original_rect, w.owner))
    }) else {
        return;
    };
    match outcome {
        PickerOutcome::Committed(size) => {
            app::update_container(id, |c| c.grid.set_size(size));
            tracing::info!("GRID {size} applied to container {id}");
        }
        _ => {
            app::update_container(id, |c| {
                c.grid = grid;
                c.rect = rect;
            });
            tracing::info!("GRID picker cancelled for container {id}");
        }
    }
    super::settings::refresh(id);
    if let Some(owner) = owner {
        if unsafe { IsWindow(owner).as_bool() } {
            unsafe {
                let _ = SetForegroundWindow(owner);
            }
        }
    }
}

fn with_picker<R>(f: impl FnOnce(&mut PickerWindow) -> R) -> Option<R> {
    PICKER.with(|p| p.borrow_mut().as_mut().filter(|w| !w.done).map(f))
}

fn cell_at(hwnd: HWND, lparam: LPARAM) -> Option<(u8, u8)> {
    let x = (lparam.0 & 0xFFFF) as i16 as i32;
    let y = ((lparam.0 >> 16) & 0xFFFF) as i16 as i32;
    PickerGeometry::for_dpi(unsafe { GetDpiForWindow(hwnd) }).cell_at(x, y)
}

unsafe extern "system" fn wndproc(hwnd: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    match msg {
        WM_MOUSEMOVE => {
            let start_tracking =
                with_picker(|w| !std::mem::replace(&mut w.tracking, true)).unwrap_or(false);
            if start_tracking {
                let mut tme = TRACKMOUSEEVENT {
                    cbSize: std::mem::size_of::<TRACKMOUSEEVENT>() as u32,
                    dwFlags: TME_LEAVE,
                    hwndTrack: hwnd,
                    dwHoverTime: 0,
                };
                let _ = TrackMouseEvent(&mut tme);
            }
            let cell = cell_at(hwnd, lparam);
            let outcome = with_picker(|w| {
                let before = w.picker.preview();
                let out = match cell {
                    Some((c, r)) => w.picker.hover(c, r),
                    None => w.picker.leave(),
                };
                (out, before != w.picker.preview())
            });
            if let Some((out, true)) = outcome {
                handle(out);
            }
            LRESULT(0)
        }
        WM_MOUSELEAVE => {
            if let Some(out) = with_picker(|w| {
                w.tracking = false;
                w.picker.leave()
            }) {
                handle(out);
            }
            LRESULT(0)
        }
        WM_LBUTTONUP => {
            if let Some((c, r)) = cell_at(hwnd, lparam) {
                if let Some(out) = with_picker(|w| w.picker.click(c, r)) {
                    handle(out);
                }
            }
            LRESULT(0)
        }
        WM_KEYDOWN => {
            let key = match wparam.0 as u16 {
                k if k == VK_LEFT.0 => Some(PickerKey::Left),
                k if k == VK_RIGHT.0 => Some(PickerKey::Right),
                k if k == VK_UP.0 => Some(PickerKey::Up),
                k if k == VK_DOWN.0 => Some(PickerKey::Down),
                k if k == VK_RETURN.0 || k == VK_SPACE.0 => Some(PickerKey::Enter),
                k if k == VK_ESCAPE.0 => Some(PickerKey::Escape),
                _ => None,
            };
            if let Some(out) = key.and_then(|k| with_picker(|w| w.picker.key(k))) {
                handle(out);
            }
            LRESULT(0)
        }
        WM_ACTIVATE => {
            // Click outside / another window activated: cancel.
            if (wparam.0 & 0xFFFF) as u32 == WA_INACTIVE {
                if let Some(out) = with_picker(|w| w.picker.dismiss()) {
                    handle(out);
                }
            }
            LRESULT(0)
        }
        WM_DPICHANGED => {
            let suggested = &*(lparam.0 as *const RECT);
            let _ = SetWindowPos(
                hwnd,
                None,
                suggested.left,
                suggested.top,
                0,
                0,
                SWP_NOSIZE | SWP_NOACTIVATE | windows::Win32::UI::WindowsAndMessaging::SWP_NOZORDER,
            );
            render();
            LRESULT(0)
        }
        WM_PICKER_CLOSE => {
            let _ = DestroyWindow(hwnd);
            LRESULT(0)
        }
        WM_CLOSE => {
            if let Some(out) = with_picker(|w| w.picker.dismiss()) {
                finish(out);
            }
            let _ = DestroyWindow(hwnd);
            LRESULT(0)
        }
        WM_DESTROY => {
            // Destroyed without a decision (owner closed, app exit): cancel.
            if let Some(out) = with_picker(|w| w.picker.dismiss()) {
                finish(out);
            }
            PICKER.with(|p| {
                let mut guard = p.borrow_mut();
                if guard.as_ref().is_some_and(|w| w.hwnd == hwnd) {
                    *guard = None;
                }
            });
            LRESULT(0)
        }
        _ => DefWindowProcW(hwnd, msg, wparam, lparam),
    }
}

// --- automation (tests without mouse/keyboard simulation) ----------------------

/// `picker <id>`, `picker-hover <c> <r>`, `picker-leave`,
/// `picker-click <c> <r>`, `picker-key <left|right|up|down|enter|escape>`,
/// `picker-dismiss`, `picker-shot <path.bmp>`, `picker-state`.
/// These feed the same state machine as real input.
pub fn automation(cmd: &str, args: &[&str], rest: &str) -> std::result::Result<String, String> {
    let n = |i: usize| args.get(i).and_then(|s| s.parse::<u8>().ok());
    match cmd {
        "picker" => {
            let id = args
                .first()
                .and_then(|s| s.parse::<ContainerId>().ok())
                .ok_or("usage: picker <id>")?;
            let c = app::container(id).ok_or("no such container")?;
            let anchor = RECT {
                left: c.rect.x,
                top: c.rect.y,
                right: c.rect.right(),
                bottom: c.rect.y + 40,
            };
            open_with(id, None, Some(anchor), false);
            Ok("ok".into())
        }
        "picker-state" => Ok(PICKER.with(|p| match p.borrow().as_ref() {
            Some(w) => format!(
                "open container={} preview={} label={:?} done={}",
                w.id,
                w.picker.preview(),
                w.picker.label(),
                w.done
            ),
            None => "closed".into(),
        })),
        "picker-shot" => {
            let path = rest.trim();
            PICKER.with(|p| {
                let guard = p.borrow();
                let w = guard.as_ref().ok_or("no picker")?;
                let (sw, sh) = w.surface.size();
                crate::app::automation::write_bmp(path, sw, sh, w.surface.pixels())?;
                Ok(format!("picker {sw}x{sh} -> {path}"))
            })
        }
        _ => {
            let out = match cmd {
                "picker-hover" => {
                    let (c, r) = (n(0).ok_or("c")?, n(1).ok_or("r")?);
                    with_picker(|w| w.picker.hover(c, r))
                }
                "picker-click" => {
                    let (c, r) = (n(0).ok_or("c")?, n(1).ok_or("r")?);
                    with_picker(|w| w.picker.click(c, r))
                }
                "picker-leave" => with_picker(|w| w.picker.leave()),
                "picker-dismiss" => with_picker(|w| w.picker.dismiss()),
                "picker-key" => {
                    let key = match args.first().copied() {
                        Some("left") => PickerKey::Left,
                        Some("right") => PickerKey::Right,
                        Some("up") => PickerKey::Up,
                        Some("down") => PickerKey::Down,
                        Some("enter") => PickerKey::Enter,
                        Some("escape") => PickerKey::Escape,
                        _ => return Err("key: left|right|up|down|enter|escape".into()),
                    };
                    with_picker(|w| w.picker.key(key))
                }
                _ => return Err(format!("unknown command {cmd:?}")),
            };
            let out = out.ok_or("no picker open")?;
            handle(out);
            Ok(format!("{out:?}"))
        }
    }
}
