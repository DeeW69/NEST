//! NEST dialogs: confirmations, information, errors and the text prompt,
//! drawn with the design system in the interface theme (System / Light /
//! Dark / high contrast) instead of the classic message box.
//!
//! * Modal to their owner (disabled meanwhile), run in their own message
//!   loop like a message box: callers get the answer synchronously.
//! * Keyboard: Tab / Maj+Tab and ← → between controls, Entrée or Espace on
//!   the focused button, Entrée in the text field validates, Échap or
//!   Alt+F4 cancels. For destructive actions the focus starts on
//!   « Annuler ».
//! * The text field is a native EDIT (IME, Win + ., clipboard, screen
//!   readers); buttons and text are exposed to UI Automation.
//! * No timer, no animation: drawn on demand only.

use std::cell::{Cell, RefCell};
use std::collections::HashMap;

use windows::core::{w, Result, HSTRING, PCWSTR};
use windows::Win32::Foundation::{COLORREF, HINSTANCE, HWND, LPARAM, LRESULT, POINT, RECT, WPARAM};
use windows::Win32::Graphics::DirectWrite::DWRITE_TEXT_METRICS;
use windows::Win32::Graphics::Gdi::{
    BeginPaint, CreateSolidBrush, DeleteObject, EndPaint, InvalidateRect, SetBkColor, SetTextColor,
    HBRUSH, HDC, HFONT, PAINTSTRUCT,
};
use windows::Win32::UI::Controls::WC_EDITW;
use windows::Win32::UI::HiDpi::GetDpiForWindow;
use windows::Win32::UI::Input::KeyboardAndMouse::{
    EnableWindow, GetFocus, GetKeyState, IsWindowEnabled, SetFocus, TrackMouseEvent, TME_LEAVE,
    TRACKMOUSEEVENT, VIRTUAL_KEY, VK_ESCAPE, VK_LEFT, VK_RETURN, VK_RIGHT, VK_SHIFT, VK_SPACE,
    VK_TAB,
};
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, DestroyWindow, DispatchMessageW, GetClientRect, GetCursorPos,
    GetForegroundWindow, GetMessageW, GetWindowRect, IsChild, IsWindow, IsWindowVisible, KillTimer,
    LoadCursorW, PostMessageW, PostQuitMessage, RegisterClassExW, SendMessageW,
    SetForegroundWindow, SetTimer, SetWindowPos, ShowWindow, TranslateMessage, HICON, HTCAPTION,
    HTCLIENT, IDC_ARROW, MSG, SWP_NOACTIVATE, SWP_NOZORDER, SW_SHOW, SW_SHOWNOACTIVATE,
    WINDOW_EX_STYLE, WM_CLOSE, WM_COMMAND, WM_CTLCOLOREDIT, WM_DESTROY, WM_ERASEBKGND,
    WM_GETOBJECT, WM_KEYDOWN, WM_KILLFOCUS, WM_LBUTTONDOWN, WM_LBUTTONUP, WM_MOUSEMOVE,
    WM_NCACTIVATE, WM_NCCALCSIZE, WM_NCHITTEST, WM_NULL, WM_PAINT, WM_SETFOCUS, WNDCLASSEXW,
    WS_POPUP, WS_SYSMENU, WS_THICKFRAME,
};

use crate::container::style::Rgb;
use crate::desktop::monitors;
use crate::render::color;
use crate::render::design::components::{button, focus_ring, text_input, Interaction};
use crate::render::design::metrics::{RectF, Scale};
use crate::render::design::painter::{rf, Align, Painter};
use crate::render::design::tokens;
use crate::render::design::typography::{self, TextStyle};
use crate::render::surface::Surface;
use crate::render::theme;
use crate::render::{with_graphics, Graphics};
use crate::ui::uia::{self, Act, Kind, Node, Source};

const CLASS: PCWSTR = w!("NEST.Dialog");
const WM_MOUSELEAVE: u32 = 0x02A3;
const EM_GETSEL: u32 = 0x00B0;
const EM_SETSEL: u32 = 0x00B1;
const EM_LIMITTEXT: u32 = 0x00C5;
const ID_EDIT: u16 = 401;

/// Logical sizes.
const WIDTH: f32 = 440.0;
const ICON: f32 = 24.0;
const BUTTON_PAD: f32 = 16.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Icon {
    Info,
    Warning,
    Error,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Part {
    Edit,
    Cancel,
    Primary,
}

#[derive(Debug, Clone)]
struct Spec {
    title: String,
    text: String,
    icon: Icon,
    action: String,
    /// `None`: information (single button).
    cancel: Option<String>,
    danger: bool,
    /// Initial text of the input field, when there is one.
    input: Option<String>,
}

struct Dialog {
    spec: Spec,
    /// Measured message height and button widths, logical pixels.
    text_h: f32,
    action_w: f32,
    cancel_w: f32,
    hover: Option<Part>,
    pressed: Option<Part>,
    focus: Part,
    cues: bool,
    tracking: bool,
    edit: Option<HWND>,
    font: HFONT,
    brush: Option<(u32, HBRUSH)>,
    surface: Surface,
    /// Set when decided: `Some(true)` = action, `Some(false)` = cancel.
    outcome: Option<bool>,
    answer: Option<String>,
}

thread_local! {
    static DIALOGS: RefCell<HashMap<isize, Dialog>> = RefCell::new(HashMap::new());
    /// Last decision, for automation tests.
    static LAST: RefCell<String> = const { RefCell::new(String::new()) };
    static DEMO: Cell<u8> = const { Cell::new(0) };
}

fn with_dialog<R>(hwnd: HWND, f: impl FnOnce(&mut Dialog) -> R) -> Option<R> {
    DIALOGS.with(|d| d.try_borrow_mut().ok()?.get_mut(&(hwnd.0 as isize)).map(f))
}

pub fn register_class(instance: HINSTANCE, small: HICON) -> Result<()> {
    let class = WNDCLASSEXW {
        cbSize: std::mem::size_of::<WNDCLASSEXW>() as u32,
        lpfnWndProc: Some(wndproc),
        hInstance: instance,
        hIconSm: small,
        hCursor: unsafe { LoadCursorW(None, IDC_ARROW)? },
        lpszClassName: CLASS,
        ..Default::default()
    };
    if unsafe { RegisterClassExW(&class) } == 0 {
        return Err(windows::core::Error::from_win32());
    }
    Ok(())
}

// --- public API -----------------------------------------------------------------

/// Ask a question; `action` names the confirming button.
pub fn confirm(owner: Option<HWND>, title: &str, text: &str, action: &str) -> bool {
    run(owner, spec(title, text, Icon::Warning, action, false, None)).0
}

/// Like [`confirm`] for a destructive action: red button, focus on
/// « Annuler ».
pub fn confirm_danger(owner: Option<HWND>, title: &str, text: &str, action: &str) -> bool {
    run(owner, spec(title, text, Icon::Warning, action, true, None)).0
}

/// Information with a single « OK » button.
pub fn inform(owner: Option<HWND>, title: &str, text: &str) {
    run(owner, spec_ok(title, text, Icon::Info));
}

/// Error with a single « OK » button.
pub fn error(owner: Option<HWND>, title: &str, text: &str) {
    run(owner, spec_ok(title, text, Icon::Error));
}

/// Ask for a text; `None` when cancelled.
pub fn ask(owner: Option<HWND>, title: &str, label: &str, initial: &str) -> Option<String> {
    let mut s = spec(
        title,
        label,
        Icon::Info,
        "OK",
        false,
        Some(initial.to_string()),
    );
    s.icon = Icon::Info;
    match run(owner, s) {
        (true, answer) => answer,
        _ => None,
    }
}

fn spec(
    title: &str,
    text: &str,
    icon: Icon,
    action: &str,
    danger: bool,
    input: Option<String>,
) -> Spec {
    Spec {
        title: title.into(),
        text: text.into(),
        icon,
        action: action.into(),
        cancel: Some("Annuler".into()),
        danger,
        input,
    }
}

fn spec_ok(title: &str, text: &str, icon: Icon) -> Spec {
    Spec {
        title: title.into(),
        text: text.into(),
        icon,
        action: "OK".into(),
        cancel: None,
        danger: false,
        input: None,
    }
}

// --- geometry -------------------------------------------------------------------

/// Rectangles of a dialog, client pixels.
#[derive(Debug, Clone, PartialEq)]
struct Layout {
    icon: RectF,
    title: RectF,
    text: RectF,
    input: Option<RectF>,
    footer: RectF,
    primary: RectF,
    cancel: Option<RectF>,
}

/// Logical client height for a message of `text_h` pixels.
fn height(text_h: f32, has_input: bool) -> f32 {
    let mut h = tokens::SPACE_XL + 22.0 + tokens::SPACE_S + text_h;
    if has_input {
        h += tokens::SPACE_M + tokens::CONTROL_H;
    }
    h + tokens::SPACE_XL + tokens::FOOTER_H
}

fn layout(d: &Dialog, w: f32, h: f32, s: Scale) -> Layout {
    let k = s.factor();
    let pad = tokens::SPACE_XL * k;
    let icon = RectF::xywh(pad, pad, ICON * k, ICON * k);
    let x = icon.right + tokens::SPACE_M * k;
    let title = RectF::new(x, pad, w - pad, pad + 22.0 * k);
    let text_top = title.bottom + tokens::SPACE_S * k;
    let text = RectF::new(x, text_top, w - pad, text_top + d.text_h * k);
    let input = d.spec.input.as_ref().map(|_| {
        let top = text.bottom + tokens::SPACE_M * k;
        RectF::new(x, top, w - pad, top + tokens::CONTROL_H * k)
    });
    let footer = RectF::new(0.0, h - tokens::FOOTER_H * k, w, h);
    let bh = tokens::CONTROL_H * k;
    let by = footer.top + (footer.height() - bh) / 2.0;
    let primary = RectF::new(w - pad - d.action_w * k, by, w - pad, by + bh);
    let cancel = d.spec.cancel.as_ref().map(|_| {
        let right = primary.left - tokens::SPACE_S * k;
        RectF::new(right - d.cancel_w * k, by, right, by + bh)
    });
    Layout {
        icon,
        title,
        text,
        input,
        footer,
        primary,
        cancel,
    }
}

/// Text height (or width with `width_only`) in logical pixels.
fn measure(g: &Graphics, style: TextStyle, text: &str, max_w: f32) -> (f32, f32) {
    let Ok(fmt) = g.text_format(style.family(g), style.size, style.weight) else {
        return (0.0, 0.0);
    };
    let wide: Vec<u16> = text.encode_utf16().collect();
    unsafe {
        let Ok(l) = g
            .dwrite
            .CreateTextLayout(&wide, &fmt, max_w.max(1.0), 10_000.0)
        else {
            return (0.0, 0.0);
        };
        let mut m = DWRITE_TEXT_METRICS::default();
        if l.GetMetrics(&mut m).is_err() {
            return (0.0, 0.0);
        }
        (m.widthIncludingTrailingWhitespace, m.height)
    }
}

fn client_size(hwnd: HWND) -> (i32, i32) {
    let mut r = RECT::default();
    unsafe {
        let _ = GetClientRect(hwnd, &mut r);
    }
    (r.right - r.left, r.bottom - r.top)
}

fn current_layout(hwnd: HWND) -> Option<(Layout, Scale)> {
    let s = Scale::new(unsafe { GetDpiForWindow(hwnd) });
    let (w, h) = client_size(hwnd);
    with_dialog(hwnd, |d| (layout(d, w as f32, h as f32, s), s))
}

fn part_at(l: &Layout, x: f32, y: f32) -> Option<Part> {
    if l.primary.contains(x, y) {
        Some(Part::Primary)
    } else if l.cancel.is_some_and(|c| c.contains(x, y)) {
        Some(Part::Cancel)
    } else {
        None
    }
}

// --- modal run ------------------------------------------------------------------

/// Show the dialog and wait for the decision: (accepted, text).
fn run(owner: Option<HWND>, spec: Spec) -> (bool, Option<String>) {
    let owner = owner
        .filter(|o| unsafe { IsWindow(*o) }.as_bool())
        .unwrap_or_else(crate::app::main_hwnd);
    let measured = with_graphics(|g| {
        let text_w = WIDTH - 2.0 * tokens::SPACE_XL - ICON - tokens::SPACE_M;
        let (_, text_h) = measure(g, typography::BODY, &spec.text, text_w);
        let bw = |label: &str| {
            (measure(g, typography::BODY, label, 1000.0).0 + 2.0 * BUTTON_PAD)
                .max(tokens::BUTTON_MIN_W)
                .ceil()
        };
        (
            text_h.ceil(),
            bw(&spec.action),
            spec.cancel.as_deref().map(bw).unwrap_or(0.0),
        )
    });
    let Some((text_h, action_w, cancel_w)) = measured else {
        tracing::error!("dialog: no graphics, answer is « cancel »");
        return (false, None);
    };
    // Who had the keyboard (A4): given back when the dialog closes.
    let before = super::focus::Saved::now();
    let hwnd = unsafe {
        CreateWindowExW(
            WINDOW_EX_STYLE(0),
            CLASS,
            &HSTRING::from(spec.title.as_str()),
            WS_POPUP | WS_THICKFRAME | WS_SYSMENU,
            0,
            0,
            100,
            100,
            owner,
            None,
            crate::app::instance(),
            None,
        )
    };
    let Ok(hwnd) = hwnd else {
        tracing::error!("dialog creation failed");
        return (false, None);
    };
    let dpi = unsafe { GetDpiForWindow(hwnd) };
    let s = Scale::new(dpi);
    let font = super::ui_font_pt(dpi, typography::EDIT_PT);
    let edit = spec.input.as_ref().map(|initial| {
        let e = super::control(hwnd, WC_EDITW, initial, 0x0080, ID_EDIT, true); // ES_AUTOHSCROLL
        super::set_font(e, font);
        unsafe {
            SendMessageW(e, EM_LIMITTEXT, WPARAM(260), LPARAM(0));
            SendMessageW(e, EM_SETSEL, WPARAM(0), LPARAM(-1));
        }
        uia::name_native(e, &spec.text);
        e
    });
    let focus = if edit.is_some() {
        Part::Edit
    } else if spec.danger {
        Part::Cancel
    } else {
        Part::Primary
    };
    let has_input = spec.input.is_some();
    let title = spec.title.clone();
    DIALOGS.with(|d| {
        d.borrow_mut().insert(
            hwnd.0 as isize,
            Dialog {
                spec,
                text_h,
                action_w,
                cancel_w,
                hover: None,
                pressed: None,
                focus,
                cues: true,
                tracking: false,
                edit,
                font,
                brush: None,
                surface: Surface::new(),
                outcome: None,
                answer: None,
            },
        )
    });
    super::settings::apply_dwm(hwnd);
    let (w, h) = (
        s.i(WIDTH as i32),
        s.px(height(text_h, has_input)).ceil() as i32,
    );
    let (x, y) = position(owner, w, h);
    unsafe {
        let _ = SetWindowPos(hwnd, None, x, y, w, h, SWP_NOZORDER | SWP_NOACTIVATE);
    }
    relayout_edit(hwnd);

    let automation = crate::app::automation_enabled();
    let owner_enabled = unsafe { IsWindowEnabled(owner) }.as_bool();
    unsafe {
        let _ = EnableWindow(owner, false);
        if automation {
            // Tests never take the foreground from the user's window.
            let _ = ShowWindow(hwnd, SW_SHOWNOACTIVATE);
        } else {
            let _ = ShowWindow(hwnd, SW_SHOW);
            let _ = SetForegroundWindow(hwnd);
            focus_part(hwnd, focus);
        }
    }
    tracing::info!("dialog opened: {title:?}");

    // Modal loop, like a message box.
    let mut msg = MSG::default();
    loop {
        let decided = with_dialog(hwnd, |d| d.outcome.is_some()).unwrap_or(true);
        if decided || !unsafe { IsWindow(hwnd) }.as_bool() {
            break;
        }
        let r = unsafe { GetMessageW(&mut msg, HWND::default(), 0, 0) };
        if r.0 <= 0 {
            // WM_QUIT: give it back to the main loop, answer « cancel ».
            unsafe { PostQuitMessage(msg.wParam.0 as i32) };
            break;
        }
        if translate(hwnd, &msg) {
            continue;
        }
        unsafe {
            let _ = TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
    }

    let (accepted, answer) =
        with_dialog(hwnd, |d| (d.outcome == Some(true), d.answer.take())).unwrap_or((false, None));
    unsafe {
        if owner_enabled {
            let _ = EnableWindow(owner, true);
        }
        // Give the activation back to the owner before the dialog goes away
        // (otherwise Windows activates some other window).
        if !automation && IsWindowVisible(owner).as_bool() {
            let _ = SetForegroundWindow(owner);
        } else {
            // Hidden owner (main window): back to the window that had the
            // keyboard, e.g. the desktop layer after F2.
            before.restore(hwnd, false);
        }
        if IsWindow(hwnd).as_bool() {
            let _ = DestroyWindow(hwnd);
        }
    }
    let summary = format!(
        "{title:?} -> {}{}",
        if accepted { "accepted" } else { "cancelled" },
        answer
            .as_ref()
            .map(|a| format!(" text={a:?}"))
            .unwrap_or_default()
    );
    tracing::info!("dialog closed: {summary}");
    LAST.with(|l| *l.borrow_mut() = summary);
    (accepted, answer)
}

/// Centred on the owner when it is visible, else on the work area under
/// the cursor; always inside a work area.
fn position(owner: HWND, w: i32, h: i32) -> (i32, i32) {
    let areas = monitors::work_areas();
    let (cx, cy) = if unsafe { IsWindowVisible(owner) }.as_bool() {
        let mut r = RECT::default();
        unsafe {
            let _ = GetWindowRect(owner, &mut r);
        }
        ((r.left + r.right) / 2, (r.top + r.bottom) / 2)
    } else {
        let mut pt = POINT::default();
        unsafe {
            let _ = GetCursorPos(&mut pt);
        }
        let work = areas
            .iter()
            .map(|a| a.work)
            .find(|wk| pt.x >= wk.x && pt.x < wk.right() && pt.y >= wk.y && pt.y < wk.bottom())
            .or_else(|| areas.iter().find(|a| a.primary).map(|a| a.work));
        match work {
            Some(wk) => (wk.x + wk.width / 2, wk.y + wk.height / 2),
            None => (pt.x, pt.y),
        }
    };
    let (x, y) = (cx - w / 2, cy - h / 2);
    match areas
        .iter()
        .map(|a| a.work)
        .find(|wk| cx >= wk.x && cx < wk.right() && cy >= wk.y && cy < wk.bottom())
    {
        Some(wk) => (
            x.clamp(wk.x, (wk.right() - w).max(wk.x)),
            y.clamp(wk.y, (wk.bottom() - h).max(wk.y)),
        ),
        None => (x, y),
    }
}

fn relayout_edit(hwnd: HWND) {
    let Some((l, s)) = current_layout(hwnd) else {
        return;
    };
    let (Some(r), Some(e)) = (l.input, with_dialog(hwnd, |d| d.edit).flatten()) else {
        return;
    };
    let line_h = (typography::EDIT_PT as f32 * s.dpi as f32 / 72.0 * 1.36).ceil();
    let (x, y, w, h) = text_input::edit_rect(r, s.factor(), line_h).to_pixels();
    unsafe {
        let _ = SetWindowPos(e, None, x, y, w, h, SWP_NOZORDER | SWP_NOACTIVATE);
    }
    scroll_to_start(e);
}

/// Show the text from its first character, selection kept (A3).
///
/// The field is created small, its text selected (caret at the end), then
/// resized: a single-line EDIT keeps the horizontal scroll it had while
/// small, so only the end of the name was visible ("xt"). Moving the caret
/// to the start scrolls back; selecting again puts the caret at the end
/// of the selection, scrolling only if the name is wider than the field.
fn scroll_to_start(e: HWND) {
    unsafe {
        let (mut start, mut end) = (0u32, 0u32);
        SendMessageW(
            e,
            EM_GETSEL,
            WPARAM(&mut start as *mut u32 as usize),
            LPARAM(&mut end as *mut u32 as isize),
        );
        SendMessageW(e, EM_SETSEL, WPARAM(0), LPARAM(0));
        SendMessageW(e, EM_SETSEL, WPARAM(start as usize), LPARAM(end as isize));
    }
}

// --- decisions, focus, keys -----------------------------------------------------

fn decide(hwnd: HWND, accepted: bool) {
    with_dialog(hwnd, |d| {
        if d.outcome.is_none() {
            d.answer = if accepted {
                d.edit.map(super::get_text)
            } else {
                None
            };
            d.outcome = Some(accepted);
        }
    });
    // Wake the modal loop up.
    unsafe {
        let _ = PostMessageW(hwnd, WM_NULL, WPARAM(0), LPARAM(0));
    }
}

fn activate(hwnd: HWND, part: Part) {
    match part {
        Part::Primary => decide(hwnd, true),
        Part::Cancel => decide(hwnd, false),
        Part::Edit => {}
    }
}

fn order(hwnd: HWND) -> Vec<Part> {
    with_dialog(hwnd, |d| {
        let mut o = Vec::new();
        if d.edit.is_some() {
            o.push(Part::Edit);
        }
        if d.spec.cancel.is_some() {
            o.push(Part::Cancel);
        }
        o.push(Part::Primary);
        o
    })
    .unwrap_or_default()
}

fn focus_part(hwnd: HWND, part: Part) {
    let edit = with_dialog(hwnd, |d| {
        d.focus = part;
        d.edit
    })
    .flatten();
    let may_focus = !crate::app::automation_enabled() || unsafe { GetForegroundWindow() } == hwnd;
    if may_focus {
        unsafe {
            let _ = SetFocus(match (part, edit) {
                (Part::Edit, Some(e)) => e,
                _ => hwnd,
            });
        }
    }
    if part != Part::Edit && unsafe { GetFocus() } == hwnd {
        uia::focus_changed(hwnd, key_of(part), &UIA);
    }
    invalidate(hwnd);
}

fn invalidate(hwnd: HWND) {
    unsafe {
        let _ = InvalidateRect(hwnd, None, false);
    }
}

/// Keyboard of the dialog and of its text field; `true` when used.
fn on_key(hwnd: HWND, vk: VIRTUAL_KEY, shift: bool) -> bool {
    let Some((focus, has_cancel)) = with_dialog(hwnd, |d| {
        d.cues = true;
        (d.focus, d.spec.cancel.is_some())
    }) else {
        return false;
    };
    let order = order(hwnd);
    let i = order.iter().position(|p| *p == focus).unwrap_or(0);
    let n = order.len();
    match vk {
        VK_TAB => {
            let next = if shift { (i + n - 1) % n } else { (i + 1) % n };
            focus_part(hwnd, order[next]);
            true
        }
        VK_LEFT | VK_RIGHT if focus != Part::Edit => {
            let next = if vk == VK_LEFT {
                i.saturating_sub(1)
            } else {
                (i + 1).min(n - 1)
            };
            if order[next] != Part::Edit {
                focus_part(hwnd, order[next]);
            }
            true
        }
        VK_ESCAPE => {
            decide(hwnd, !has_cancel);
            true
        }
        VK_RETURN => {
            activate(
                hwnd,
                if focus == Part::Edit {
                    Part::Primary
                } else {
                    focus
                },
            );
            true
        }
        VK_SPACE if focus != Part::Edit => {
            activate(hwnd, focus);
            true
        }
        _ => false,
    }
}

/// Pre-translation in the modal loop.
fn translate(hwnd: HWND, msg: &MSG) -> bool {
    if msg.message != WM_KEYDOWN
        || !(msg.hwnd == hwnd || unsafe { IsChild(hwnd, msg.hwnd) }.as_bool())
    {
        return false;
    }
    let vk = VIRTUAL_KEY(msg.wParam.0 as u16);
    let in_edit = msg.hwnd != hwnd;
    if in_edit && !matches!(vk, VK_TAB | VK_ESCAPE | VK_RETURN) {
        return false;
    }
    let shift = unsafe { GetKeyState(VK_SHIFT.0 as i32) } < 0;
    on_key(hwnd, vk, shift)
}

// --- painting -------------------------------------------------------------------

fn paint(hwnd: HWND, hdc: HDC) {
    let (w, h) = client_size(hwnd);
    let s = Scale::new(unsafe { GetDpiForWindow(hwnd) });
    let t = theme::current();
    let focused = unsafe { GetFocus() };
    let window_focus = focused == hwnd || crate::app::automation_enabled();
    with_dialog(hwnd, |d| {
        let l = layout(d, w as f32, h as f32, s);
        let pal = t.palette;
        let state = |part: Part| Interaction {
            hover: d.hover == Some(part),
            pressed: d.pressed == Some(part) && d.hover == Some(part),
            focused: d.cues && window_focus && d.focus == part,
            selected: false,
            disabled: false,
        };
        let (st_primary, st_cancel, st_edit) =
            (state(Part::Primary), state(Part::Cancel), state(Part::Edit));
        let spec = d.spec.clone();
        let edit_focus = d.edit.is_some() && d.edit == Some(focused);
        let surface = &mut d.surface;
        let drawn = with_graphics(|g| {
            surface.draw(w, h, |rt, _| {
                let p = Painter {
                    rt,
                    g,
                    scale: s.factor(),
                };
                let all = RectF::new(0.0, 0.0, w as f32, h as f32);
                p.fill_rounded(rf(all), 0.0, color(pal.surface, 1.0));
                p.fill_rounded(rf(l.footer), 0.0, color(pal.background, 1.0));
                p.line(
                    (l.footer.left, l.footer.top + 0.5),
                    (l.footer.right, l.footer.top + 0.5),
                    1.0,
                    color(pal.border, 1.0),
                );
                let (glyph, fg) = match spec.icon {
                    Icon::Info => ('\u{E946}', pal.accent),
                    Icon::Warning => ('\u{E7BA}', pal.accent),
                    Icon::Error => ('\u{EA39}', pal.danger),
                };
                p.glyph(glyph, ICON * 0.83, rf(l.icon), color(fg, 1.0));
                if let Some(fmt) = p.format(typography::SUBTITLE) {
                    p.text_aligned(
                        &spec.title,
                        &fmt,
                        rf(l.title),
                        color(pal.text, 1.0),
                        Align::Leading,
                        false,
                    );
                }
                if let Some(fmt) = p.format(typography::BODY) {
                    p.text_aligned(
                        &spec.text,
                        &fmt,
                        rf(l.text.inset_xy(0.0, -2.0)),
                        color(pal.text_secondary, 1.0),
                        Align::Leading,
                        true,
                    );
                }
                if let Some(r) = l.input {
                    text_input::draw(
                        &p,
                        &t,
                        r,
                        Interaction {
                            selected: edit_focus,
                            ..Interaction::default()
                        },
                    );
                }
                let kind = if spec.danger {
                    button::ButtonKind::Danger
                } else {
                    button::ButtonKind::Primary
                };
                button::draw(&p, &t, l.primary, &spec.action, kind, st_primary);
                if let (Some(r), Some(label)) = (l.cancel, spec.cancel.as_deref()) {
                    button::draw(&p, &t, r, label, button::ButtonKind::Secondary, st_cancel);
                }
                if st_edit.focused && !edit_focus {
                    if let Some(r) = l.input {
                        focus_ring(&p, &t, r, tokens::RADIUS_CONTROL * p.scale);
                    }
                }
            })
        });
        if let Some(Ok(())) = drawn {
            surface.blit(hdc, w, h);
        }
    });
}

fn edit_brush(hwnd: HWND) -> Option<(HBRUSH, Rgb, Rgb)> {
    let t = theme::current();
    let fill = text_input::fill_color(
        &t,
        Interaction {
            selected: true,
            ..Interaction::default()
        },
    );
    let key = fill.to_colorref();
    let brush = with_dialog(hwnd, |d| match d.brush {
        Some((k, b)) if k == key => b,
        old => {
            if let Some((_, b)) = old {
                unsafe {
                    let _ = DeleteObject(b);
                }
            }
            let b = unsafe { CreateSolidBrush(COLORREF(key)) };
            d.brush = Some((key, b));
            b
        }
    })?;
    Some((brush, fill, t.palette.text))
}

/// The interface theme changed while a dialog is open.
pub fn on_theme_changed() -> usize {
    let open: Vec<HWND> = DIALOGS.with(|d| {
        d.try_borrow()
            .map(|d| d.keys().map(|h| HWND(*h as *mut _)).collect())
            .unwrap_or_default()
    });
    for &hwnd in &open {
        super::settings::apply_dwm(hwnd);
        invalidate(hwnd);
        if let Some(e) = with_dialog(hwnd, |d| d.edit).flatten() {
            unsafe {
                let _ = InvalidateRect(e, None, true);
            }
        }
    }
    open.len()
}

unsafe extern "system" fn wndproc(hwnd: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    let point = || {
        (
            (lparam.0 & 0xFFFF) as i16 as f32,
            ((lparam.0 >> 16) & 0xFFFF) as i16 as f32,
        )
    };
    match msg {
        WM_NCCALCSIZE if wparam.0 != 0 => LRESULT(0),
        WM_NCACTIVATE => DefWindowProcW(hwnd, msg, wparam, LPARAM(-1)),
        WM_NCHITTEST => {
            // Drag by the top area; no resizing.
            let mut wr = RECT::default();
            let _ = GetWindowRect(hwnd, &mut wr);
            let y = ((lparam.0 >> 16) & 0xFFFF) as i16 as i32 - wr.top;
            let s = Scale::new(GetDpiForWindow(hwnd));
            if y < s.i(tokens::SPACE_XL as i32 + 22) {
                LRESULT(HTCAPTION as isize)
            } else {
                LRESULT(HTCLIENT as isize)
            }
        }
        WM_ERASEBKGND => LRESULT(1),
        WM_PAINT => {
            let mut ps = PAINTSTRUCT::default();
            let hdc = BeginPaint(hwnd, &mut ps);
            paint(hwnd, hdc);
            let _ = EndPaint(hwnd, &ps);
            LRESULT(0)
        }
        WM_SETFOCUS => {
            // Keyboard focus on the window: keep it on the current part.
            if let Some(Part::Edit) = with_dialog(hwnd, |d| d.focus) {
                if let Some(e) = with_dialog(hwnd, |d| d.edit).flatten() {
                    let _ = SetFocus(e);
                }
            }
            invalidate(hwnd);
            LRESULT(0)
        }
        WM_KILLFOCUS => {
            invalidate(hwnd);
            LRESULT(0)
        }
        WM_MOUSEMOVE => {
            if with_dialog(hwnd, |d| !std::mem::replace(&mut d.tracking, true)).unwrap_or(false) {
                let mut tme = TRACKMOUSEEVENT {
                    cbSize: std::mem::size_of::<TRACKMOUSEEVENT>() as u32,
                    dwFlags: TME_LEAVE,
                    hwndTrack: hwnd,
                    dwHoverTime: 0,
                };
                let _ = TrackMouseEvent(&mut tme);
            }
            if let Some((l, _)) = current_layout(hwnd) {
                let (x, y) = point();
                let hit = part_at(&l, x, y);
                if with_dialog(hwnd, |d| std::mem::replace(&mut d.hover, hit) != hit)
                    .unwrap_or(false)
                {
                    invalidate(hwnd);
                }
            }
            LRESULT(0)
        }
        WM_MOUSELEAVE => {
            with_dialog(hwnd, |d| {
                d.tracking = false;
                d.hover = None;
            });
            invalidate(hwnd);
            LRESULT(0)
        }
        WM_LBUTTONDOWN => {
            if let Some((l, _)) = current_layout(hwnd) {
                let (x, y) = point();
                let hit = part_at(&l, x, y);
                with_dialog(hwnd, |d| {
                    d.pressed = hit;
                    d.cues = false;
                });
                if let Some(p) = hit {
                    focus_part(hwnd, p);
                }
                invalidate(hwnd);
            }
            LRESULT(0)
        }
        WM_LBUTTONUP => {
            if let Some((l, _)) = current_layout(hwnd) {
                let (x, y) = point();
                let hit = part_at(&l, x, y);
                let pressed = with_dialog(hwnd, |d| d.pressed.take()).flatten();
                if pressed.is_some() && pressed == hit {
                    if let Some(p) = hit {
                        activate(hwnd, p);
                    }
                }
                invalidate(hwnd);
            }
            LRESULT(0)
        }
        WM_KEYDOWN => {
            let shift = GetKeyState(VK_SHIFT.0 as i32) < 0;
            if on_key(hwnd, VIRTUAL_KEY(wparam.0 as u16), shift) {
                LRESULT(0)
            } else {
                DefWindowProcW(hwnd, msg, wparam, lparam)
            }
        }
        WM_COMMAND => {
            let code = ((wparam.0 >> 16) & 0xFFFF) as u32;
            // EN_SETFOCUS = 0x100, EN_KILLFOCUS = 0x200
            if code == 0x100 {
                with_dialog(hwnd, |d| d.focus = Part::Edit);
            }
            if code == 0x100 || code == 0x200 {
                invalidate(hwnd);
            }
            LRESULT(0)
        }
        WM_CTLCOLOREDIT => {
            let hdc = HDC(wparam.0 as *mut _);
            match edit_brush(hwnd) {
                Some((brush, fill, text)) => {
                    SetTextColor(hdc, COLORREF(text.to_colorref()));
                    SetBkColor(hdc, COLORREF(fill.to_colorref()));
                    LRESULT(brush.0 as isize)
                }
                None => DefWindowProcW(hwnd, msg, wparam, lparam),
            }
        }
        WM_GETOBJECT => match uia::on_get_object(hwnd, wparam, lparam, &UIA) {
            Some(r) => r,
            None => DefWindowProcW(hwnd, msg, wparam, lparam),
        },
        uia::WM_UIA_ACT => {
            uia::run_pending(hwnd, &UIA);
            LRESULT(0)
        }
        WM_CLOSE => {
            // Alt+F4 / system close: cancel (or OK for an information).
            let has_cancel = with_dialog(hwnd, |d| d.spec.cancel.is_some()).unwrap_or(true);
            decide(hwnd, !has_cancel);
            LRESULT(0)
        }
        WM_DESTROY => {
            uia::on_destroy(hwnd);
            if let Some(d) = DIALOGS.with(|d| d.borrow_mut().remove(&(hwnd.0 as isize))) {
                if let Some(e) = d.edit {
                    uia::clear_native(e);
                }
                super::delete_font(d.font);
                if let Some((_, b)) = d.brush {
                    let _ = DeleteObject(b);
                }
            }
            LRESULT(0)
        }
        _ => DefWindowProcW(hwnd, msg, wparam, lparam),
    }
}

// --- accessibility --------------------------------------------------------------

static UIA: Source = Source {
    nodes: uia_nodes,
    act: uia_act,
    root: None,
};

fn key_of(part: Part) -> i32 {
    match part {
        Part::Edit => 3,
        Part::Cancel => 1,
        Part::Primary => 2,
    }
}

fn uia_nodes(hwnd: HWND) -> Vec<Node> {
    let Some((l, _)) = current_layout(hwnd) else {
        return Vec::new();
    };
    let window_focus = unsafe { GetFocus() } == hwnd;
    with_dialog(hwnd, |d| {
        let mut out = vec![Node {
            key: 0,
            id: "Message".into(),
            name: d.spec.text.clone(),
            help: String::new(),
            control: windows::Win32::UI::Accessibility::UIA_TextControlTypeId,
            rect: l.text,
            focusable: false,
            focused: false,
            enabled: true,
            kind: Kind::Text,
        }];
        let mut button = |part: Part, name: &str, rect: RectF| {
            out.push(Node {
                key: key_of(part),
                id: format!("{part:?}"),
                name: name.to_string(),
                help: String::new(),
                control: windows::Win32::UI::Accessibility::UIA_ButtonControlTypeId,
                rect,
                focusable: true,
                focused: window_focus && d.focus == part,
                enabled: true,
                kind: Kind::Button,
            });
        };
        if let (Some(r), Some(label)) = (l.cancel, d.spec.cancel.as_deref()) {
            button(Part::Cancel, label, r);
        }
        button(Part::Primary, &d.spec.action.clone(), l.primary);
        out
    })
    .unwrap_or_default()
}

fn uia_act(hwnd: HWND, key: i32, act: Act) {
    let part = match key {
        1 => Part::Cancel,
        2 => Part::Primary,
        _ => return,
    };
    match act {
        Act::Invoke => activate(hwnd, part),
        Act::Focus => focus_part(hwnd, part),
        _ => {}
    }
}

// --- automation -----------------------------------------------------------------

fn open_dialogs() -> Vec<HWND> {
    DIALOGS.with(|d| {
        d.try_borrow()
            .map(|d| d.keys().map(|h| HWND(*h as *mut _)).collect())
            .unwrap_or_default()
    })
}

unsafe extern "system" fn demo_timer(_: HWND, _: u32, id: usize, _: u32) {
    let _ = KillTimer(None, id);
    let owner = crate::ui::settings::open_windows().first().copied();
    match DEMO.with(Cell::get) {
        1 => {
            confirm(
                owner,
                "Remettre les raccourcis sur le bureau ?",
                "Ils restent affichés dans leurs containers, comme simples références.",
                "Remettre sur le bureau",
            );
        }
        2 => {
            confirm_danger(
                owner,
                "Supprimer ce container ?",
                "Seul le container est supprimé : aucun fichier, raccourci ou application n'est touché.",
                "Supprimer",
            );
        }
        3 => inform(
            owner,
            "À propos de NEST",
            "NEST — Native Desktop Container Manager. Your desktop. Your territory.",
        ),
        4 => error(
            owner,
            "Élément introuvable",
            "C:\\Exemple\\absent.lnk\n\nIl a peut-être été déplacé, renommé ou supprimé.",
        ),
        5 => {
            ask(
                owner,
                "Renommer dans NEST",
                "Nom affiché dans le container (l'original n'est pas renommé) :",
                "🎮 Steam",
            );
        }
        _ => {}
    }
}

/// `dialog-open <confirm|danger|info|error|ask>` (opened from the message
/// loop, the command returns at once), `dialog-state`, `dialog-shot <bmp>`,
/// `dialog-click <primary|cancel>`, `dialog-key <tab|shift-tab|left|right|
/// enter|space|esc>`, `dialog-text <text>`, `dialog-hwnd`.
pub fn automation(cmd: &str, args: &[&str], rest: &str) -> std::result::Result<String, String> {
    if cmd == "dialog-open" {
        let n = match args.first().copied() {
            Some("confirm") => 1,
            Some("danger") => 2,
            Some("info") => 3,
            Some("error") => 4,
            Some("ask") => 5,
            _ => return Err("confirm|danger|info|error|ask".into()),
        };
        DEMO.with(|d| d.set(n));
        unsafe {
            SetTimer(None, 0, 0, Some(demo_timer));
        }
        return Ok("scheduled".into());
    }
    if cmd == "dialog-state" && open_dialogs().is_empty() {
        return Ok(format!("closed last={}", LAST.with(|l| l.borrow().clone())));
    }
    let hwnd = *open_dialogs().first().ok_or("no dialog open")?;
    match cmd {
        "dialog-hwnd" => Ok(format!("{}", hwnd.0 as isize)),
        "dialog-state" => Ok(with_dialog(hwnd, |d| {
            // A3: index of the first visible character of the field
            // (EM_GETFIRSTVISIBLELINE on a single-line EDIT) and selection.
            let (first, sel) = d.edit.map_or((-1, (0, 0)), |e| unsafe {
                let first = SendMessageW(e, 0x00CE, WPARAM(0), LPARAM(0)).0 as i32;
                let (mut a, mut b) = (0u32, 0u32);
                SendMessageW(
                    e,
                    EM_GETSEL,
                    WPARAM(&mut a as *mut u32 as usize),
                    LPARAM(&mut b as *mut u32 as isize),
                );
                (first, (a, b))
            });
            format!(
                "open title={:?} focus={:?} hover={:?} danger={} first_visible={first} sel={}..{} text={:?} owner_enabled={}",
                d.spec.title,
                d.focus,
                d.hover,
                d.spec.danger,
                sel.0,
                sel.1,
                d.edit.map(super::get_text),
                unsafe {
                    IsWindowEnabled(
                        windows::Win32::UI::WindowsAndMessaging::GetWindow(
                            hwnd,
                            windows::Win32::UI::WindowsAndMessaging::GW_OWNER,
                        )
                        .unwrap_or_default(),
                    )
                }
                .as_bool()
            )
        })
        .unwrap_or_default()),
        "dialog-shot" => super::settings::shot(hwnd, rest.trim()),
        "dialog-click" => {
            let (l, _) = current_layout(hwnd).ok_or("busy")?;
            let r = match args.first().copied() {
                Some("primary") => l.primary,
                Some("cancel") => l.cancel.ok_or("no cancel button")?,
                _ => return Err("primary|cancel".into()),
            };
            let (x, y) = r.center();
            let lp = LPARAM((((y as i32) & 0xFFFF) << 16 | ((x as i32) & 0xFFFF)) as isize);
            unsafe {
                SendMessageW(hwnd, WM_MOUSEMOVE, WPARAM(0), lp);
                SendMessageW(hwnd, WM_LBUTTONDOWN, WPARAM(0), lp);
                SendMessageW(hwnd, WM_LBUTTONUP, WPARAM(0), lp);
            }
            Ok("clicked".into())
        }
        "dialog-key" => {
            let (vk, shift) = match args.first().copied() {
                Some("tab") => (VK_TAB, false),
                Some("shift-tab") => (VK_TAB, true),
                Some("left") => (VK_LEFT, false),
                Some("right") => (VK_RIGHT, false),
                Some("enter") => (VK_RETURN, false),
                Some("space") => (VK_SPACE, false),
                Some("esc") => (VK_ESCAPE, false),
                _ => return Err("tab|shift-tab|left|right|enter|space|esc".into()),
            };
            Ok(format!("used={}", on_key(hwnd, vk, shift)))
        }
        "dialog-text" => {
            let e = with_dialog(hwnd, |d| d.edit)
                .flatten()
                .ok_or("no text field")?;
            super::set_text(e, rest.trim());
            Ok("ok".into())
        }
        _ => Err(format!("unknown command {cmd:?}")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dialog_height_grows_with_text_and_input() {
        let base = height(20.0, false);
        assert!(height(60.0, false) > base);
        assert!(height(20.0, true) > base);
        assert_eq!(
            height(20.0, true) - base,
            tokens::SPACE_M + tokens::CONTROL_H
        );
    }
}
