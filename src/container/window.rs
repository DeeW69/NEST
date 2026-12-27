//! Native HWND of a container: layered window class, hit-testing, input
//! forwarding, tooltips and render requests.
//!
//! Application state lives in `crate::app`; this module only translates Win32
//! messages into calls on it. Handlers that can be re-entered synchronously
//! (WM_WINDOWPOSCHANGING, WM_GETMINMAXINFO, ...) never need that state.

use std::cell::RefCell;
use std::collections::HashSet;

use windows::core::{w, Result, PCWSTR, PWSTR};
use windows::Win32::Foundation::{HINSTANCE, HWND, LPARAM, LRESULT, POINT, RECT, WPARAM};
use windows::Win32::UI::Controls::{
    TOOLTIPS_CLASSW, TTF_SUBCLASS, TTM_ADDTOOLW, TTM_NEWTOOLRECTW, TTM_UPDATETIPTEXTW,
    TTS_ALWAYSTIP, TTS_NOPREFIX, TTTOOLINFOW, WM_MOUSELEAVE,
};
use windows::Win32::UI::HiDpi::GetDpiForWindow;
use windows::Win32::UI::Input::KeyboardAndMouse::{
    GetKeyState, TrackMouseEvent, TME_LEAVE, TRACKMOUSEEVENT, VK_APPS, VK_CONTROL, VK_SHIFT,
};
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, GetWindowLongPtrW, GetWindowRect, LoadCursorW, PostMessageW,
    RegisterClassExW, SendMessageW, SetWindowLongPtrW, SetWindowPos, CREATESTRUCTW, CS_DBLCLKS,
    CW_USEDEFAULT, GWLP_USERDATA, HICON, HTCAPTION, HTCLIENT, HTNOWHERE, IDC_ARROW, MA_NOACTIVATE,
    MINMAXINFO, SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOSIZE, SWP_NOZORDER, WINDOWPOS, WM_APP,
    WM_CAPTURECHANGED, WM_CLOSE, WM_CONTEXTMENU, WM_DPICHANGED, WM_GETMINMAXINFO, WM_GETOBJECT,
    WM_KEYDOWN, WM_KILLFOCUS, WM_LBUTTONDBLCLK, WM_LBUTTONDOWN, WM_LBUTTONUP, WM_MOUSEACTIVATE,
    WM_MOUSEMOVE, WM_MOUSEWHEEL, WM_NCCREATE, WM_NCDESTROY, WM_NCHITTEST, WM_NCLBUTTONDBLCLK,
    WM_NCLBUTTONDOWN, WM_NCRBUTTONDOWN, WM_NCRBUTTONUP, WM_RBUTTONDOWN, WM_RBUTTONUP, WM_SETFOCUS,
    WM_TIMER, WM_WINDOWPOSCHANGED, WM_WINDOWPOSCHANGING, WNDCLASSEXW, WS_EX_LAYERED,
    WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW, WS_EX_TOPMOST, WS_POPUP,
};

use super::geometry::{Bounds, Hit, Metrics};
use super::model::{ContainerId, Rect};
use crate::app;
use crate::desktop::integration;

pub const CLASS_NAME: PCWSTR = w!("NEST.Container");
/// Posted to a container to redraw it (coalesced).
pub const WM_NEST_RENDER: u32 = WM_APP + 40;

/// Mouse input forwarded to the application, in window coordinates.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Mouse {
    Move {
        x: i32,
        y: i32,
    },
    Leave,
    Down {
        x: i32,
        y: i32,
        ctrl: bool,
        shift: bool,
    },
    Double {
        x: i32,
        y: i32,
    },
    Up {
        x: i32,
        y: i32,
    },
    Context {
        x: i32,
        y: i32,
    },
    Wheel {
        delta: i32,
    },
    CaptureLost,
}

pub fn metrics(hwnd: HWND) -> Metrics {
    Metrics::for_dpi(unsafe { GetDpiForWindow(hwnd) })
}

pub fn register_class(instance: HINSTANCE, icon: HICON) -> Result<()> {
    let class = WNDCLASSEXW {
        cbSize: std::mem::size_of::<WNDCLASSEXW>() as u32,
        style: CS_DBLCLKS,
        lpfnWndProc: Some(wndproc),
        hInstance: instance,
        hIcon: icon,
        hCursor: unsafe { LoadCursorW(None, IDC_ARROW)? },
        lpszClassName: CLASS_NAME,
        ..Default::default()
    };
    if unsafe { RegisterClassExW(&class) } == 0 {
        return Err(windows::core::Error::from_win32());
    }
    Ok(())
}

/// Create the (hidden) layered window of a container.
pub fn create(instance: HINSTANCE, id: ContainerId, rect: Rect) -> Result<HWND> {
    unsafe {
        CreateWindowExW(
            WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE | WS_EX_LAYERED,
            CLASS_NAME,
            w!("NEST container"),
            WS_POPUP,
            rect.x,
            rect.y,
            rect.width,
            rect.height,
            HWND::default(),
            None,
            instance,
            Some(id as usize as *const std::ffi::c_void),
        )
    }
}

/// Apply a size/position computed by the app, without touching the Z-order.
pub fn apply_rect(hwnd: HWND, rect: Rect) {
    unsafe {
        let _ = SetWindowPos(
            hwnd,
            None,
            rect.x,
            rect.y,
            rect.width,
            rect.height,
            SWP_NOZORDER | SWP_NOACTIVATE,
        );
    }
}

pub fn window_size(hwnd: HWND) -> (i32, i32) {
    let mut r = RECT::default();
    unsafe {
        let _ = GetWindowRect(hwnd, &mut r);
    }
    (r.right - r.left, r.bottom - r.top)
}

thread_local! {
    static PENDING: RefCell<HashSet<isize>> = RefCell::new(HashSet::new());
}

/// Ask for a redraw; several requests before the next pump are merged.
pub fn request_render(hwnd: HWND) {
    let first = PENDING.with(|p| p.borrow_mut().insert(hwnd.0 as isize));
    if first {
        unsafe {
            let _ = PostMessageW(hwnd, WM_NEST_RENDER, WPARAM(0), LPARAM(0));
        }
    }
}

// --- Tooltips ---------------------------------------------------------------

const TIP_SETTINGS: usize = 1;
const TIP_MINIMIZE: usize = 2;

fn tool_info(owner: HWND, id: usize, rect: Bounds, text: &mut [u16]) -> TTTOOLINFOW {
    TTTOOLINFOW {
        cbSize: std::mem::size_of::<TTTOOLINFOW>() as u32,
        uFlags: TTF_SUBCLASS,
        hwnd: owner,
        uId: id,
        rect: RECT {
            left: rect.left,
            top: rect.top,
            right: rect.right,
            bottom: rect.bottom,
        },
        lpszText: PWSTR(text.as_mut_ptr()),
        ..Default::default()
    }
}

/// Tooltip control for the title-bar buttons (works on inactive windows).
pub fn create_tooltip(instance: HINSTANCE, owner: HWND) -> HWND {
    unsafe {
        let tip = CreateWindowExW(
            WS_EX_TOPMOST | WS_EX_TOOLWINDOW,
            TOOLTIPS_CLASSW,
            None,
            windows::Win32::UI::WindowsAndMessaging::WINDOW_STYLE(TTS_ALWAYSTIP | TTS_NOPREFIX),
            CW_USEDEFAULT,
            CW_USEDEFAULT,
            CW_USEDEFAULT,
            CW_USEDEFAULT,
            owner,
            None,
            instance,
            None,
        )
        .unwrap_or_default();
        if !tip.is_invalid() {
            for (id, text) in [(TIP_SETTINGS, "Paramètres"), (TIP_MINIMIZE, "Minimiser")] {
                let mut t: Vec<u16> = text.encode_utf16().chain(Some(0)).collect();
                let info = tool_info(owner, id, Bounds::default(), &mut t);
                SendMessageW(
                    tip,
                    TTM_ADDTOOLW,
                    WPARAM(0),
                    LPARAM(&info as *const _ as isize),
                );
            }
        }
        tip
    }
}

/// Keep tooltip rectangles and texts in sync with the title bar.
pub fn update_tooltip(tip: HWND, owner: HWND, settings: Bounds, minimize: Bounds, minimized: bool) {
    if tip.is_invalid() {
        return;
    }
    let min_text = if minimized { "Déployer" } else { "Minimiser" };
    for (id, rect, text) in [
        (TIP_SETTINGS, settings, "Paramètres"),
        (TIP_MINIMIZE, minimize, min_text),
    ] {
        let mut t: Vec<u16> = text.encode_utf16().chain(Some(0)).collect();
        let info = tool_info(owner, id, rect, &mut t);
        unsafe {
            SendMessageW(
                tip,
                TTM_NEWTOOLRECTW,
                WPARAM(0),
                LPARAM(&info as *const _ as isize),
            );
            SendMessageW(
                tip,
                TTM_UPDATETIPTEXTW,
                WPARAM(0),
                LPARAM(&info as *const _ as isize),
            );
        }
    }
}

// --- Window procedure -------------------------------------------------------

fn id_of(hwnd: HWND) -> ContainerId {
    unsafe { GetWindowLongPtrW(hwnd, GWLP_USERDATA) as ContainerId }
}

fn point_from_lparam(lparam: LPARAM) -> (i32, i32) {
    (
        (lparam.0 & 0xFFFF) as u16 as i16 as i32,
        ((lparam.0 >> 16) & 0xFFFF) as u16 as i16 as i32,
    )
}

fn modifiers() -> (bool, bool) {
    unsafe {
        (
            GetKeyState(VK_CONTROL.0 as i32) < 0,
            GetKeyState(VK_SHIFT.0 as i32) < 0,
        )
    }
}

fn track_leave(hwnd: HWND) {
    let mut t = TRACKMOUSEEVENT {
        cbSize: std::mem::size_of::<TRACKMOUSEEVENT>() as u32,
        dwFlags: TME_LEAVE,
        hwndTrack: hwnd,
        dwHoverTime: 0,
    };
    unsafe {
        let _ = TrackMouseEvent(&mut t);
    }
}

/// Hit-test a point in window coordinates using the container's state.
pub fn hit(hwnd: HWND, x: i32, y: i32) -> Hit {
    let (w, h) = window_size(hwnd);
    let m = metrics(hwnd);
    match app::hit_state(id_of(hwnd)) {
        Some((style, state)) => super::geometry::hit_test(x, y, w, h, &m, &style, state),
        None => Hit::Body,
    }
}

unsafe extern "system" fn wndproc(hwnd: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    match msg {
        WM_NCCREATE => {
            let cs = &*(lparam.0 as *const CREATESTRUCTW);
            SetWindowLongPtrW(hwnd, GWLP_USERDATA, cs.lpCreateParams as isize);
            DefWindowProcW(hwnd, msg, wparam, lparam)
        }
        WM_NCDESTROY => {
            PENDING.with(|p| p.borrow_mut().remove(&(hwnd.0 as isize)));
            crate::ui::uia::on_destroy(hwnd);
            DefWindowProcW(hwnd, msg, wparam, lparam)
        }
        // --- screen readers and keyboard (LOT 6) ---
        WM_GETOBJECT => {
            crate::ui::uia::on_get_object(hwnd, wparam, lparam, &app::access::CONTAINER_UIA)
                .unwrap_or_else(|| DefWindowProcW(hwnd, msg, wparam, lparam))
        }
        crate::ui::uia::WM_UIA_ACT => {
            crate::ui::uia::run_pending(hwnd, &app::access::CONTAINER_UIA);
            LRESULT(0)
        }
        WM_SETFOCUS | WM_KILLFOCUS => {
            app::access::on_focus(id_of(hwnd), msg == WM_SETFOCUS);
            LRESULT(0)
        }
        WM_KEYDOWN => {
            let (ctrl, shift) = modifiers();
            app::access::on_key(id_of(hwnd), wparam.0 as u16, ctrl, shift);
            LRESULT(0)
        }
        WM_CONTEXTMENU if lparam.0 as i32 == -1 => {
            // Shift+F10 or the Menu key: menu of the focused item.
            let (ctrl, _) = modifiers();
            app::access::on_key(id_of(hwnd), VK_APPS.0, ctrl, false);
            LRESULT(0)
        }
        // Alt+F4 on a focused container must not destroy it.
        WM_CLOSE => LRESULT(0),
        WM_NEST_RENDER => {
            PENDING.with(|p| p.borrow_mut().remove(&(hwnd.0 as isize)));
            app::render(id_of(hwnd));
            LRESULT(0)
        }
        // Never activate on click: containers must stay behind applications.
        WM_MOUSEACTIVATE => LRESULT(MA_NOACTIVATE as isize),
        WM_NCHITTEST => {
            let (sx, sy) = point_from_lparam(lparam);
            let mut wr = RECT::default();
            let _ = GetWindowRect(hwnd, &mut wr);
            LRESULT(match hit(hwnd, sx - wr.left, sy - wr.top) {
                Hit::Caption => HTCAPTION,
                Hit::Edge(code) => code,
                Hit::Nowhere => HTNOWHERE,
                Hit::Title | Hit::Settings | Hit::Minimize | Hit::Body => HTCLIENT,
            } as isize)
        }
        WM_NCLBUTTONDOWN | WM_NCRBUTTONDOWN | WM_RBUTTONDOWN => {
            app::focus_container(id_of(hwnd));
            DefWindowProcW(hwnd, msg, wparam, lparam)
        }
        WM_MOUSEMOVE => {
            track_leave(hwnd);
            let (x, y) = point_from_lparam(lparam);
            app::on_mouse(id_of(hwnd), Mouse::Move { x, y });
            LRESULT(0)
        }
        WM_MOUSELEAVE => {
            app::on_mouse(id_of(hwnd), Mouse::Leave);
            LRESULT(0)
        }
        WM_LBUTTONDOWN => {
            app::focus_container(id_of(hwnd));
            let (x, y) = point_from_lparam(lparam);
            let (ctrl, shift) = modifiers();
            app::on_mouse(id_of(hwnd), Mouse::Down { x, y, ctrl, shift });
            // A click in the item area gives the keyboard to the container
            // (arrows, Enter, Menu key), as on the NEST desktop.
            if matches!(hit(hwnd, x, y), Hit::Body) {
                app::access::on_click(id_of(hwnd), x, y);
            }
            LRESULT(0)
        }
        WM_LBUTTONDBLCLK => {
            let (x, y) = point_from_lparam(lparam);
            app::on_mouse(id_of(hwnd), Mouse::Double { x, y });
            LRESULT(0)
        }
        WM_LBUTTONUP => {
            let (x, y) = point_from_lparam(lparam);
            app::on_mouse(id_of(hwnd), Mouse::Up { x, y });
            LRESULT(0)
        }
        WM_CAPTURECHANGED => {
            app::on_mouse(id_of(hwnd), Mouse::CaptureLost);
            LRESULT(0)
        }
        WM_MOUSEWHEEL => {
            let delta = ((wparam.0 >> 16) & 0xFFFF) as u16 as i16 as i32;
            app::on_mouse(id_of(hwnd), Mouse::Wheel { delta });
            LRESULT(0)
        }
        WM_NCLBUTTONDBLCLK if wparam.0 as u32 == HTCAPTION => {
            app::toggle_minimized(id_of(hwnd));
            LRESULT(0)
        }
        WM_RBUTTONUP => {
            let (x, y) = point_from_lparam(lparam);
            app::on_mouse(id_of(hwnd), Mouse::Context { x, y });
            LRESULT(0)
        }
        WM_NCRBUTTONUP => {
            app::on_mouse(id_of(hwnd), Mouse::Context { x: 0, y: 0 });
            LRESULT(0)
        }
        WM_WINDOWPOSCHANGING => {
            // Refuse Z-order changes that NEST did not initiate.
            let pos = &mut *(lparam.0 as *mut WINDOWPOS);
            if !integration::is_restacking() {
                pos.flags |= SWP_NOZORDER;
            }
            LRESULT(0)
        }
        WM_WINDOWPOSCHANGED => {
            let pos = &*(lparam.0 as *const WINDOWPOS);
            if !(pos.flags.contains(SWP_NOMOVE) && pos.flags.contains(SWP_NOSIZE)) {
                app::on_window_rect_changed(id_of(hwnd), Rect::new(pos.x, pos.y, pos.cx, pos.cy));
            }
            if !pos.flags.contains(SWP_NOSIZE) {
                request_render(hwnd);
            }
            LRESULT(0)
        }
        WM_GETMINMAXINFO => {
            let info = &mut *(lparam.0 as *mut MINMAXINFO);
            let m = metrics(hwnd);
            info.ptMinTrackSize = POINT {
                x: m.min_width(),
                y: m.title_height,
            };
            LRESULT(0)
        }
        WM_TIMER => {
            app::drag::on_timer(id_of(hwnd), wparam.0);
            LRESULT(0)
        }
        WM_DPICHANGED => {
            let s = &*(lparam.0 as *const RECT);
            app::on_dpi_changed(
                id_of(hwnd),
                Rect::new(s.left, s.top, s.right - s.left, s.bottom - s.top),
            );
            LRESULT(0)
        }
        _ => DefWindowProcW(hwnd, msg, wparam, lparam),
    }
}
