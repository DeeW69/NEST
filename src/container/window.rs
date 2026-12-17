//! Native HWND of a container: window class, hit-testing, painting, input.
//!
//! Application state lives in `crate::app`; this module only translates Win32
//! messages into calls on it. Handlers that can be re-entered synchronously
//! (WM_WINDOWPOSCHANGING, WM_GETMINMAXINFO, ...) never need that state.

use std::cell::Cell;

use windows::core::{w, Result, PCWSTR};
use windows::Win32::Foundation::{COLORREF, HINSTANCE, HWND, LPARAM, LRESULT, POINT, RECT, WPARAM};
use windows::Win32::Graphics::Gdi::{
    BeginPaint, BitBlt, CreateCompatibleBitmap, CreateCompatibleDC, CreateFontW, CreatePen,
    CreateSolidBrush, DeleteDC, DeleteObject, DrawTextW, EndPaint, FillRect, FrameRect, LineTo,
    MoveToEx, SelectObject, SetBkMode, SetTextColor, CLEARTYPE_QUALITY, CLIP_DEFAULT_PRECIS,
    DEFAULT_CHARSET, DEFAULT_PITCH, DT_CENTER, DT_END_ELLIPSIS, DT_LEFT, DT_NOPREFIX,
    DT_SINGLELINE, DT_VCENTER, DT_WORDBREAK, FF_DONTCARE, FW_NORMAL, FW_SEMIBOLD, HDC,
    OUT_DEFAULT_PRECIS, PAINTSTRUCT, PS_SOLID, SRCCOPY, TRANSPARENT,
};
use windows::Win32::UI::HiDpi::GetDpiForWindow;
use windows::Win32::UI::Input::KeyboardAndMouse::{ReleaseCapture, SetCapture};
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, GetClientRect, GetWindowLongPtrW, GetWindowRect, LoadCursorW,
    RegisterClassExW, SetWindowLongPtrW, SetWindowPos, CREATESTRUCTW, CS_DBLCLKS, CS_HREDRAW,
    CS_VREDRAW, GWLP_USERDATA, HICON, HTBOTTOM, HTBOTTOMLEFT, HTBOTTOMRIGHT, HTCAPTION, HTCLIENT,
    HTLEFT, HTRIGHT, HTTOP, HTTOPLEFT, HTTOPRIGHT, IDC_ARROW, MA_NOACTIVATE, MINMAXINFO,
    SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOSIZE, SWP_NOZORDER, WINDOWPOS, WM_DPICHANGED, WM_ERASEBKGND,
    WM_GETMINMAXINFO, WM_LBUTTONDBLCLK, WM_LBUTTONDOWN, WM_LBUTTONUP, WM_MOUSEACTIVATE,
    WM_NCCREATE, WM_NCHITTEST, WM_NCLBUTTONDBLCLK, WM_NCLBUTTONDOWN, WM_NCRBUTTONDOWN,
    WM_NCRBUTTONUP, WM_PAINT, WM_RBUTTONDOWN, WM_RBUTTONUP, WM_WINDOWPOSCHANGED,
    WM_WINDOWPOSCHANGING, WNDCLASSEXW, WS_CLIPCHILDREN, WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW,
    WS_POPUP,
};

use super::model::{ContainerId, Rect};
use crate::app;
use crate::desktop::integration;

pub const CLASS_NAME: PCWSTR = w!("NEST.Container");

// Industrial, sober palette (COLORREF is 0x00BBGGRR).
const fn rgb(r: u8, g: u8, b: u8) -> COLORREF {
    COLORREF(r as u32 | (g as u32) << 8 | (b as u32) << 16)
}
const BODY: COLORREF = rgb(0x1E, 0x1F, 0x22);
const TITLE_BAR: COLORREF = rgb(0x2B, 0x2D, 0x31);
const BORDER: COLORREF = rgb(0x45, 0x48, 0x50);
const TEXT: COLORREF = rgb(0xE6, 0xE6, 0xE6);
const MUTED: COLORREF = rgb(0x80, 0x84, 0x8C);
const ACCENT: COLORREF = rgb(0x2F, 0x8F, 0xFF);

/// DPI-dependent sizes, in physical pixels.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Metrics {
    pub title_height: i32,
    pub resize_border: i32,
    pub button_width: i32,
    pub scale_percent: i32,
}

impl Metrics {
    pub fn for_dpi(dpi: u32) -> Self {
        let s = |v: i32| (v * dpi as i32 + 48) / 96;
        Self {
            title_height: s(30),
            resize_border: s(6),
            button_width: s(30),
            scale_percent: dpi as i32 * 100 / 96,
        }
    }

    pub fn for_window(hwnd: HWND) -> Self {
        let dpi = unsafe { GetDpiForWindow(hwnd) };
        Self::for_dpi(if dpi == 0 { 96 } else { dpi })
    }

    pub fn scale(&self, v: i32) -> i32 {
        (v * self.scale_percent + 50) / 100
    }

    pub fn min_width(&self) -> i32 {
        self.scale(140)
    }
}

/// Result of hit-testing a point given in window coordinates.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Hit {
    Client,
    Caption,
    MinimizeButton,
    /// One of the HT* resize codes.
    Edge(u32),
}

/// Pure hit-test, unit-tested below.
pub fn hit_test(
    x: i32,
    y: i32,
    width: i32,
    height: i32,
    m: &Metrics,
    locked: bool,
    minimized: bool,
) -> Hit {
    let in_title = y < m.title_height;
    if in_title && x >= width - m.button_width {
        return Hit::MinimizeButton;
    }
    if locked {
        return Hit::Client;
    }
    if !minimized {
        let b = m.resize_border;
        let (l, r, t, btm) = (x < b, x >= width - b, y < b, y >= height - b);
        let code = match (l, r, t, btm) {
            (true, _, true, _) => Some(HTTOPLEFT),
            (_, true, true, _) => Some(HTTOPRIGHT),
            (true, _, _, true) => Some(HTBOTTOMLEFT),
            (_, true, _, true) => Some(HTBOTTOMRIGHT),
            (true, ..) => Some(HTLEFT),
            (_, true, ..) => Some(HTRIGHT),
            (_, _, true, _) => Some(HTTOP),
            (.., true) => Some(HTBOTTOM),
            _ => None,
        };
        if let Some(code) = code {
            return Hit::Edge(code);
        }
    }
    if in_title {
        Hit::Caption
    } else {
        Hit::Client
    }
}

pub fn register_class(instance: HINSTANCE, icon: HICON) -> Result<()> {
    let class = WNDCLASSEXW {
        cbSize: std::mem::size_of::<WNDCLASSEXW>() as u32,
        style: CS_DBLCLKS | CS_HREDRAW | CS_VREDRAW,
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

/// Create the (hidden) native window of a container.
pub fn create(instance: HINSTANCE, id: ContainerId, rect: Rect) -> Result<HWND> {
    unsafe {
        CreateWindowExW(
            WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE,
            CLASS_NAME,
            w!("NEST container"),
            WS_POPUP | WS_CLIPCHILDREN,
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

fn id_of(hwnd: HWND) -> ContainerId {
    unsafe { GetWindowLongPtrW(hwnd, GWLP_USERDATA) as ContainerId }
}

fn point_from_lparam(lparam: LPARAM) -> (i32, i32) {
    (
        (lparam.0 & 0xFFFF) as u16 as i16 as i32,
        ((lparam.0 >> 16) & 0xFFFF) as u16 as i16 as i32,
    )
}

fn client_hit(hwnd: HWND, x: i32, y: i32) -> Hit {
    let mut rc = RECT::default();
    unsafe {
        let _ = GetClientRect(hwnd, &mut rc);
    }
    let (locked, minimized) = app::container_view(id_of(hwnd))
        .map(|v| (v.locked, v.minimized))
        .unwrap_or((false, false));
    hit_test(
        x,
        y,
        rc.right,
        rc.bottom,
        &Metrics::for_window(hwnd),
        locked,
        minimized,
    )
}

thread_local! {
    /// Window whose minimize button is currently pressed (raw HWND value).
    static PRESSED: Cell<isize> = const { Cell::new(0) };
}

unsafe extern "system" fn wndproc(hwnd: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    match msg {
        WM_NCCREATE => {
            let cs = &*(lparam.0 as *const CREATESTRUCTW);
            SetWindowLongPtrW(hwnd, GWLP_USERDATA, cs.lpCreateParams as isize);
            DefWindowProcW(hwnd, msg, wparam, lparam)
        }
        // Never activate on click: containers must stay behind applications.
        WM_MOUSEACTIVATE => LRESULT(MA_NOACTIVATE as isize),
        WM_NCHITTEST => {
            let (sx, sy) = point_from_lparam(lparam);
            let mut wr = RECT::default();
            let _ = GetWindowRect(hwnd, &mut wr);
            let hit = client_hit(hwnd, sx - wr.left, sy - wr.top);
            LRESULT(match hit {
                Hit::Caption => HTCAPTION,
                Hit::Edge(code) => code,
                Hit::Client | Hit::MinimizeButton => HTCLIENT,
            } as isize)
        }
        WM_NCLBUTTONDOWN | WM_NCRBUTTONDOWN | WM_RBUTTONDOWN => {
            app::focus_container(id_of(hwnd));
            DefWindowProcW(hwnd, msg, wparam, lparam)
        }
        WM_LBUTTONDOWN | WM_LBUTTONDBLCLK => {
            let id = id_of(hwnd);
            app::focus_container(id);
            let (x, y) = point_from_lparam(lparam);
            match client_hit(hwnd, x, y) {
                Hit::MinimizeButton => {
                    PRESSED.with(|p| p.set(hwnd.0 as isize));
                    SetCapture(hwnd);
                }
                // Locked containers report their title as client area.
                _ if msg == WM_LBUTTONDBLCLK && y < Metrics::for_window(hwnd).title_height => {
                    app::toggle_minimized(id);
                }
                _ => {}
            }
            LRESULT(0)
        }
        WM_LBUTTONUP => {
            let was_pressed = PRESSED.with(|p| p.replace(0)) == hwnd.0 as isize;
            if was_pressed {
                let _ = ReleaseCapture();
                let (x, y) = point_from_lparam(lparam);
                if client_hit(hwnd, x, y) == Hit::MinimizeButton {
                    app::toggle_minimized(id_of(hwnd));
                }
            }
            LRESULT(0)
        }
        WM_NCLBUTTONDBLCLK if wparam.0 as u32 == HTCAPTION => {
            app::toggle_minimized(id_of(hwnd));
            LRESULT(0)
        }
        WM_RBUTTONUP | WM_NCRBUTTONUP => {
            app::show_container_menu(id_of(hwnd));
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
            LRESULT(0)
        }
        WM_GETMINMAXINFO => {
            let info = &mut *(lparam.0 as *mut MINMAXINFO);
            let m = Metrics::for_window(hwnd);
            info.ptMinTrackSize = POINT {
                x: m.min_width(),
                y: m.title_height,
            };
            LRESULT(0)
        }
        WM_DPICHANGED => {
            let suggested = &*(lparam.0 as *const RECT);
            app::on_dpi_changed(
                id_of(hwnd),
                Rect::new(
                    suggested.left,
                    suggested.top,
                    suggested.right - suggested.left,
                    suggested.bottom - suggested.top,
                ),
            );
            LRESULT(0)
        }
        WM_ERASEBKGND => LRESULT(1),
        WM_PAINT => {
            paint(hwnd);
            LRESULT(0)
        }
        _ => DefWindowProcW(hwnd, msg, wparam, lparam),
    }
}

// ---------------------------------------------------------------------------
// Painting (GDI, double-buffered). Direct2D/DirectWrite replace this in V0.2
// for colour emoji, per-pixel opacity and rounded corners.
// ---------------------------------------------------------------------------

fn paint(hwnd: HWND) {
    let view = app::container_view(id_of(hwnd));
    let m = Metrics::for_window(hwnd);
    unsafe {
        let mut ps = PAINTSTRUCT::default();
        let hdc = BeginPaint(hwnd, &mut ps);
        let mut rc = RECT::default();
        let _ = GetClientRect(hwnd, &mut rc);
        let mem = CreateCompatibleDC(hdc);
        let bmp = CreateCompatibleBitmap(hdc, rc.right.max(1), rc.bottom.max(1));
        let old_bmp = SelectObject(mem, bmp);

        draw(mem, rc, &m, view.as_ref());

        let _ = BitBlt(hdc, 0, 0, rc.right, rc.bottom, mem, 0, 0, SRCCOPY);
        SelectObject(mem, old_bmp);
        let _ = DeleteObject(bmp);
        let _ = DeleteDC(mem);
        let _ = EndPaint(hwnd, &ps);
    }
}

fn fill(hdc: HDC, rc: RECT, color: COLORREF) {
    unsafe {
        let brush = CreateSolidBrush(color);
        FillRect(hdc, &rc, brush);
        let _ = DeleteObject(brush);
    }
}

fn make_font(m: &Metrics, size: i32, weight: u32) -> windows::Win32::Graphics::Gdi::HFONT {
    unsafe {
        CreateFontW(
            -m.scale(size),
            0,
            0,
            0,
            weight as i32,
            0,
            0,
            0,
            DEFAULT_CHARSET.0 as u32,
            OUT_DEFAULT_PRECIS.0 as u32,
            CLIP_DEFAULT_PRECIS.0 as u32,
            CLEARTYPE_QUALITY.0 as u32,
            (DEFAULT_PITCH.0 | FF_DONTCARE.0) as u32,
            w!("Segoe UI"),
        )
    }
}

fn draw_text(
    hdc: HDC,
    text: &str,
    mut rc: RECT,
    format: windows::Win32::Graphics::Gdi::DRAW_TEXT_FORMAT,
) {
    let mut wide: Vec<u16> = text.encode_utf16().collect();
    unsafe {
        DrawTextW(hdc, &mut wide, &mut rc, format);
    }
}

fn line(hdc: HDC, color: COLORREF, width: i32, points: &[(i32, i32)]) {
    unsafe {
        let pen = CreatePen(PS_SOLID, width, color);
        let old = SelectObject(hdc, pen);
        if let Some(&(x, y)) = points.first() {
            let _ = MoveToEx(hdc, x, y, None);
        }
        for &(x, y) in &points[1..] {
            let _ = LineTo(hdc, x, y);
        }
        SelectObject(hdc, old);
        let _ = DeleteObject(pen);
    }
}

fn draw(hdc: HDC, rc: RECT, m: &Metrics, view: Option<&app::ContainerView>) {
    let th = m.title_height.min(rc.bottom);
    fill(hdc, rc, BODY);
    fill(hdc, RECT { bottom: th, ..rc }, TITLE_BAR);

    let (title, minimized, locked) = view
        .map(|v| (v.title.as_str(), v.minimized, v.locked))
        .unwrap_or(("", false, false));

    unsafe {
        SetBkMode(hdc, TRANSPARENT);

        // Title.
        let font = make_font(m, 13, FW_SEMIBOLD.0);
        let old_font = SelectObject(hdc, font);
        SetTextColor(hdc, TEXT);
        let lock_space = if locked { m.button_width } else { 0 };
        let title_rc = RECT {
            left: m.scale(10),
            top: 0,
            right: rc.right - m.button_width - lock_space,
            bottom: th,
        };
        draw_text(
            hdc,
            title,
            title_rc,
            DT_LEFT | DT_VCENTER | DT_SINGLELINE | DT_END_ELLIPSIS | DT_NOPREFIX,
        );
        SelectObject(hdc, old_font);
        let _ = DeleteObject(font);

        // Minimize / restore glyph (geometric, no font dependency).
        let cx = rc.right - m.button_width / 2;
        let cy = th / 2;
        let k = m.scale(5);
        let stroke = m.scale(2).max(1);
        if minimized {
            line(
                hdc,
                TEXT,
                stroke,
                &[(cx - k, cy - k / 2), (cx, cy + k / 2), (cx + k, cy - k / 2)],
            );
        } else {
            line(hdc, TEXT, stroke, &[(cx - k, cy), (cx + k + 1, cy)]);
        }

        // Lock indicator: padlock drawn with lines.
        if locked {
            let lx = rc.right - m.button_width - m.button_width / 2;
            let s = m.scale(4);
            let body = RECT {
                left: lx - s,
                top: cy - s / 2,
                right: lx + s + 1,
                bottom: cy + s + s / 2,
            };
            fill(hdc, body, ACCENT);
            line(
                hdc,
                ACCENT,
                stroke,
                &[
                    (lx - s / 2 - 1, cy - s / 2),
                    (lx - s / 2 - 1, cy - s - 1),
                    (lx + s / 2 + 1, cy - s - 1),
                    (lx + s / 2 + 1, cy - s / 2),
                ],
            );
        }

        // Body placeholder (items arrive in V0.3).
        if !minimized && rc.bottom > th + m.scale(24) {
            let font = make_font(m, 12, FW_NORMAL.0);
            let old_font = SelectObject(hdc, font);
            SetTextColor(hdc, MUTED);
            let body_rc = RECT {
                left: m.scale(12),
                top: th + m.scale(8),
                right: rc.right - m.scale(12),
                bottom: rc.bottom - m.scale(8),
            };
            draw_text(
                hdc,
                "Glissez des éléments ici (V0.3)",
                body_rc,
                DT_CENTER | DT_VCENTER | DT_WORDBREAK | DT_NOPREFIX,
            );
            SelectObject(hdc, old_font);
            let _ = DeleteObject(font);
        }

        // 1-px border.
        let brush = CreateSolidBrush(BORDER);
        FrameRect(hdc, &rc, brush);
        let _ = DeleteObject(brush);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn m() -> Metrics {
        Metrics::for_dpi(96)
    }

    #[test]
    fn metrics_scale_with_dpi() {
        assert_eq!(m().title_height, 30);
        assert_eq!(Metrics::for_dpi(144).title_height, 45);
        assert_eq!(Metrics::for_dpi(192).resize_border, 12);
    }

    #[test]
    fn caption_button_and_client() {
        let m = m();
        assert_eq!(hit_test(100, 15, 300, 200, &m, false, false), Hit::Caption);
        assert_eq!(
            hit_test(290, 15, 300, 200, &m, false, false),
            Hit::MinimizeButton
        );
        assert_eq!(hit_test(150, 100, 300, 200, &m, false, false), Hit::Client);
    }

    #[test]
    fn edges_only_when_unlocked_and_expanded() {
        let m = m();
        assert_eq!(
            hit_test(2, 100, 300, 200, &m, false, false),
            Hit::Edge(HTLEFT)
        );
        assert_eq!(
            hit_test(298, 198, 300, 200, &m, false, false),
            Hit::Edge(HTBOTTOMRIGHT)
        );
        assert_eq!(
            hit_test(150, 2, 300, 200, &m, false, false),
            Hit::Edge(HTTOP)
        );
        assert_eq!(hit_test(2, 100, 300, 200, &m, true, false), Hit::Client);
        assert_eq!(hit_test(2, 10, 300, 30, &m, false, true), Hit::Caption);
    }

    #[test]
    fn locked_title_is_not_draggable_but_button_works() {
        let m = m();
        assert_eq!(hit_test(100, 15, 300, 200, &m, true, false), Hit::Client);
        assert_eq!(
            hit_test(290, 15, 300, 200, &m, true, true),
            Hit::MinimizeButton
        );
    }
}
