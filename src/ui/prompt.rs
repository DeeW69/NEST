//! Small modal text prompt ("Renommer dans NEST").
//!
//! A native window with an edit box, OK and Cancel, run in its own modal
//! loop (Tab, Enter and Escape through `IsDialogMessageW`). It takes the focus
//! so text input and the emoji panel (Win + .) work.

use std::cell::{Cell, RefCell};

use windows::core::{w, Result, HSTRING, PCWSTR};
use windows::Win32::Foundation::{HINSTANCE, HWND, LPARAM, LRESULT, POINT, RECT, WPARAM};
use windows::Win32::Graphics::Gdi::{GetSysColorBrush, COLOR_WINDOW};
use windows::Win32::UI::HiDpi::{AdjustWindowRectExForDpi, GetDpiForWindow};
use windows::Win32::UI::Input::KeyboardAndMouse::SetFocus;
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, DestroyWindow, DispatchMessageW, GetCursorPos, GetDlgItem,
    GetMessageW, IsDialogMessageW, IsWindow, LoadCursorW, PostQuitMessage, RegisterClassExW,
    SendMessageW, SetForegroundWindow, SetWindowPos, ShowWindow, TranslateMessage, HICON,
    IDC_ARROW, MSG, SWP_NOACTIVATE, SWP_NOZORDER, SW_SHOW, WM_CLOSE, WM_COMMAND, WNDCLASSEXW,
    WS_CAPTION, WS_EX_CONTROLPARENT, WS_EX_DLGMODALFRAME, WS_EX_TOOLWINDOW, WS_POPUP, WS_SYSMENU,
};

use super::{control, delete_font, get_text, set_font, ui_font};

const CLASS: PCWSTR = w!("NEST.Prompt");
const EM_SETSEL: u32 = 0x00B1;
const ID_LABEL: u16 = 10;
const ID_EDIT: u16 = 11;
const IDOK: u16 = 1;
const IDCANCEL: u16 = 2;
const CLIENT_W: i32 = 380;

/// (id, class, text, style, x, y, w, h) in logical pixels.
type ControlDef<'a> = (u16, PCWSTR, &'a str, u32, i32, i32, i32, i32);
const CLIENT_H: i32 = 118;

thread_local! {
    static RESULT: RefCell<Option<String>> = const { RefCell::new(None) };
    static DONE: Cell<bool> = const { Cell::new(false) };
}

pub fn register_class(instance: HINSTANCE, small: HICON) -> Result<()> {
    let class = WNDCLASSEXW {
        cbSize: std::mem::size_of::<WNDCLASSEXW>() as u32,
        lpfnWndProc: Some(wndproc),
        hInstance: instance,
        hIconSm: small,
        hCursor: unsafe { LoadCursorW(None, IDC_ARROW)? },
        hbrBackground: unsafe { GetSysColorBrush(COLOR_WINDOW) },
        lpszClassName: CLASS,
        ..Default::default()
    };
    if unsafe { RegisterClassExW(&class) } == 0 {
        return Err(windows::core::Error::from_win32());
    }
    Ok(())
}

/// Ask for a text; `None` when cancelled. Must be called with the
/// application state released.
pub fn ask(title: &str, label: &str, initial: &str) -> Option<String> {
    RESULT.with(|r| *r.borrow_mut() = None);
    DONE.with(|d| d.set(false));
    let ex = WS_EX_DLGMODALFRAME | WS_EX_TOOLWINDOW | WS_EX_CONTROLPARENT;
    let style = WS_POPUP | WS_CAPTION | WS_SYSMENU;
    let hwnd = unsafe {
        CreateWindowExW(
            ex,
            CLASS,
            &HSTRING::from(title),
            style,
            0,
            0,
            100,
            100,
            crate::app::main_hwnd(),
            None,
            crate::app::instance(),
            None,
        )
    }
    .ok()?;
    let dpi = unsafe { GetDpiForWindow(hwnd) };
    let s = |v: i32| (v * dpi as i32 + 48) / 96;
    let font = ui_font(dpi);
    let layout: [ControlDef; 4] = [
        (ID_LABEL, w!("STATIC"), label, 0, 14, 12, CLIENT_W - 28, 20),
        (
            ID_EDIT,
            w!("EDIT"),
            initial,
            0x0080 | 0x0080_0000,
            14,
            36,
            CLIENT_W - 28,
            26,
        ), // ES_AUTOHSCROLL | WS_BORDER
        (IDOK, w!("BUTTON"), "OK", 1, CLIENT_W - 204, 76, 90, 30), // BS_DEFPUSHBUTTON
        (
            IDCANCEL,
            w!("BUTTON"),
            "Annuler",
            0,
            CLIENT_W - 104,
            76,
            90,
            30,
        ),
    ];
    for (id, class, text, st, x, y, w, h) in layout {
        let ctl = control(hwnd, class, text, st, id, id != ID_LABEL);
        set_font(ctl, font);
        unsafe {
            let _ = SetWindowPos(
                ctl,
                None,
                s(x),
                s(y),
                s(w),
                s(h),
                SWP_NOZORDER | SWP_NOACTIVATE,
            );
        }
    }
    // Size for the DPI, near the cursor.
    let mut r = RECT {
        left: 0,
        top: 0,
        right: s(CLIENT_W),
        bottom: s(CLIENT_H),
    };
    let mut pt = POINT::default();
    unsafe {
        let _ = AdjustWindowRectExForDpi(&mut r, style, false, ex, dpi);
        let _ = GetCursorPos(&mut pt);
        let _ = SetWindowPos(
            hwnd,
            None,
            pt.x - (r.right - r.left) / 2,
            pt.y - s(20),
            r.right - r.left,
            r.bottom - r.top,
            SWP_NOZORDER | SWP_NOACTIVATE,
        );
        let _ = ShowWindow(hwnd, SW_SHOW);
        let _ = SetForegroundWindow(hwnd);
        let edit = GetDlgItem(hwnd, i32::from(ID_EDIT)).unwrap_or_default();
        let _ = SetFocus(edit);
        SendMessageW(edit, EM_SETSEL, WPARAM(0), LPARAM(-1));

        // Modal loop.
        let mut msg = MSG::default();
        while !DONE.with(Cell::get) && IsWindow(hwnd).as_bool() {
            let r = GetMessageW(&mut msg, HWND::default(), 0, 0);
            if r.0 <= 0 {
                PostQuitMessage(0);
                break;
            }
            if IsDialogMessageW(hwnd, &msg).as_bool() {
                continue;
            }
            let _ = TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
        if IsWindow(hwnd).as_bool() {
            let _ = DestroyWindow(hwnd);
        }
    }
    delete_font(font);
    RESULT.with(|r| r.borrow_mut().take())
}

unsafe extern "system" fn wndproc(hwnd: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    match msg {
        WM_COMMAND => {
            // Wake the modal loop up once a decision is taken.
            let _ = windows::Win32::UI::WindowsAndMessaging::PostMessageW(
                hwnd,
                windows::Win32::UI::WindowsAndMessaging::WM_NULL,
                WPARAM(0),
                LPARAM(0),
            );
            match (wparam.0 & 0xFFFF) as u16 {
                IDOK => {
                    let edit = GetDlgItem(hwnd, i32::from(ID_EDIT)).unwrap_or_default();
                    let text = get_text(edit);
                    RESULT.with(|r| *r.borrow_mut() = Some(text));
                    DONE.with(|d| d.set(true));
                }
                IDCANCEL => DONE.with(|d| d.set(true)),
                _ => {}
            }
            LRESULT(0)
        }
        WM_CLOSE => {
            DONE.with(|d| d.set(true));
            let _ = windows::Win32::UI::WindowsAndMessaging::PostMessageW(
                hwnd,
                windows::Win32::UI::WindowsAndMessaging::WM_NULL,
                WPARAM(0),
                LPARAM(0),
            );
            LRESULT(0)
        }
        _ => DefWindowProcW(hwnd, msg, wparam, lparam),
    }
}
