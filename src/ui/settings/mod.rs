//! Per-container settings window, drawn with the NEST Design System.
//!
//! * Custom frame: the whole window is client area (`WM_NCCALCSIZE`), with a
//!   title bar drawn by NEST, native resizing borders and DWM shadow,
//!   rounded corners where Windows supports them (Windows 11).
//! * Side navigation: Général, Apparence, Disposition, Comportement.
//! * Custom Direct2D controls (toggles, sliders, colour picker, segmented
//!   controls, inline GRID matrix, buttons); text fields stay native EDIT
//!   controls so IME, the emoji panel (Win + .), clipboard and screen
//!   readers keep working.
//! * Every change is applied to the container immediately. "Terminé"
//!   validates and saves, "Annuler" restores the state captured at opening,
//!   "Réinitialiser" restores the default appearance after confirmation.
//! * Redrawn in place when the interface theme changes.

mod access;
pub mod layout;
pub(crate) use access::parse_grid;
pub mod model;
mod render;

use std::cell::{Cell, RefCell};
use std::collections::HashMap;

use windows::core::{w, Result, HSTRING, PCWSTR};
use windows::Win32::Foundation::{
    BOOL, COLORREF, HINSTANCE, HWND, LPARAM, LRESULT, POINT, RECT, WPARAM,
};
use windows::Win32::Graphics::Dwm::{
    DwmExtendFrameIntoClientArea, DwmSetWindowAttribute, DWMWA_BORDER_COLOR,
    DWMWA_USE_IMMERSIVE_DARK_MODE, DWMWA_WINDOW_CORNER_PREFERENCE, DWMWCP_ROUND,
};
use windows::Win32::Graphics::Gdi::{
    BeginPaint, CreateSolidBrush, DeleteObject, EndPaint, InvalidateRect, ScreenToClient,
    SetBkColor, SetTextColor, HBRUSH, HDC, HFONT, PAINTSTRUCT,
};
use windows::Win32::UI::Controls::{MARGINS, WC_EDITW};
use windows::Win32::UI::HiDpi::GetDpiForWindow;
use windows::Win32::UI::Input::KeyboardAndMouse::{
    GetKeyState, ReleaseCapture, SetCapture, SetFocus, TrackMouseEvent, TME_LEAVE, TRACKMOUSEEVENT,
    VIRTUAL_KEY, VK_CONTROL, VK_DOWN, VK_END, VK_ESCAPE, VK_HOME, VK_LEFT, VK_NEXT, VK_PRIOR,
    VK_RETURN, VK_RIGHT, VK_SHIFT, VK_SPACE, VK_TAB, VK_UP,
};
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, DestroyWindow, GetClientRect, GetForegroundWindow,
    GetWindowRect, IsChild, LoadCursorW, RegisterClassExW, SendMessageW, SetForegroundWindow,
    SetWindowPos, ShowWindow, EN_CHANGE, EN_KILLFOCUS, EN_SETFOCUS, ES_AUTOHSCROLL, ES_NUMBER,
    HICON, HTBOTTOM, HTBOTTOMLEFT, HTBOTTOMRIGHT, HTCAPTION, HTCLIENT, HTLEFT, HTRIGHT, HTTOP,
    HTTOPLEFT, HTTOPRIGHT, IDC_ARROW, MINMAXINFO, MSG, SWP_NOACTIVATE, SWP_NOZORDER, SW_HIDE,
    SW_SHOW, SW_SHOWNOACTIVATE, WINDOW_EX_STYLE, WM_ACTIVATE, WM_CAPTURECHANGED, WM_CLOSE,
    WM_COMMAND, WM_CTLCOLOREDIT, WM_DESTROY, WM_DPICHANGED, WM_ERASEBKGND, WM_GETMINMAXINFO,
    WM_GETOBJECT, WM_KEYDOWN, WM_KILLFOCUS, WM_LBUTTONDBLCLK, WM_LBUTTONDOWN, WM_LBUTTONUP,
    WM_MOUSEMOVE, WM_MOUSEWHEEL, WM_NCACTIVATE, WM_NCCALCSIZE, WM_NCHITTEST, WM_PAINT, WM_SETFOCUS,
    WM_SIZE, WNDCLASSEXW, WS_CLIPCHILDREN, WS_POPUP, WS_SYSMENU, WS_THICKFRAME,
};

use self::layout::{grid_cell_at, grid_cell_rect, layout, Layout, Section, WidgetId, GRID_N};
use self::model::{ColorTarget, Model, SliderId, ToggleId};
use super::{control, delete_font, get_text, set_font, set_text};
use crate::app;
use crate::container::grid::GridConfig;
use crate::container::grid_picker::{GridPicker, PickerKey, PickerOutcome};
use crate::container::model::{Container, ContainerId, Rect};
use crate::container::style::Rgb;
use crate::desktop::monitors;
use crate::render::design::components::color_picker::{self, Hsv};
use crate::render::design::components::{segmented, slider, text_input, Interaction};
use crate::render::design::metrics::Scale;
use crate::render::design::painter::Painter;
use crate::render::design::{tokens, typography};
use crate::render::surface::Surface;
use crate::render::theme::{self, ThemeMode};
use crate::render::with_graphics;
use crate::ui::uia;

const CLASS: PCWSTR = w!("NEST.Settings");
const WM_MOUSELEAVE: u32 = 0x02A3;
const EM_LIMITTEXT: u32 = 0x00C5;
const PRESET_COLUMNS: usize = 8;

// Native edit control ids.
const ID_TITLE: u16 = 301;
const ID_HEX: u16 = 302;
const ID_RED: u16 = 303;
const ID_GREEN: u16 = 304;
const ID_BLUE: u16 = 305;

const EDITS: [(WidgetId, u16); 5] = [
    (WidgetId::TitleInput, ID_TITLE),
    (WidgetId::HexInput, ID_HEX),
    (WidgetId::RedInput, ID_RED),
    (WidgetId::GreenInput, ID_GREEN),
    (WidgetId::BlueInput, ID_BLUE),
];

struct Panel {
    id: ContainerId,
    /// State at opening ("Annuler").
    snapshot: Model,
    model: Model,
    section: Section,
    target: ColorTarget,
    hsv: Hsv,
    hover: Option<WidgetId>,
    hover_part: Option<usize>,
    pressed: Option<WidgetId>,
    pressed_part: Option<usize>,
    /// Slider, saturation/value square or hue bar being dragged.
    dragging: bool,
    focus: Option<WidgetId>,
    /// Focus ring visible (keyboard navigation in progress).
    cues: bool,
    edit_focus: Option<WidgetId>,
    preset_cursor: usize,
    grid: GridPicker,
    /// Container grid and rectangle before an inline GRID preview.
    grid_base: Option<(GridConfig, Rect)>,
    edits: HashMap<u16, HWND>,
    font: HFONT,
    brushes: HashMap<u32, HBRUSH>,
    surface: Surface,
    tracking: bool,
    /// Last control announced to UI Automation as focused.
    uia_focus: Option<i32>,
}

thread_local! {
    static PANELS: RefCell<HashMap<isize, Panel>> = RefCell::new(HashMap::new());
    /// Set while edit texts are filled programmatically.
    static LOADING: Cell<bool> = const { Cell::new(false) };
}

fn key(hwnd: HWND) -> isize {
    hwnd.0 as isize
}

fn with_panel<R>(hwnd: HWND, f: impl FnOnce(&mut Panel) -> R) -> Option<R> {
    PANELS.with(|p| {
        let mut panels = p.try_borrow_mut().ok()?;
        panels.get_mut(&key(hwnd)).map(f)
    })
}

pub fn register_class(instance: HINSTANCE, big: HICON, small: HICON) -> Result<()> {
    let class = WNDCLASSEXW {
        cbSize: std::mem::size_of::<WNDCLASSEXW>() as u32,
        lpfnWndProc: Some(wndproc),
        hInstance: instance,
        hIcon: big,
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

pub fn open_windows() -> Vec<HWND> {
    PANELS.with(|p| {
        p.try_borrow()
            .map(|p| p.keys().map(|h| HWND(*h as *mut _)).collect())
            .unwrap_or_default()
    })
}

fn panel_hwnd(id: ContainerId) -> Option<HWND> {
    PANELS.with(|p| {
        p.try_borrow()
            .ok()?
            .iter()
            .find(|(_, panel)| panel.id == id)
            .map(|(h, _)| HWND(*h as *mut _))
    })
}

fn scale_of(hwnd: HWND) -> Scale {
    Scale::new(unsafe { GetDpiForWindow(hwnd) })
}

fn client_size(hwnd: HWND) -> (i32, i32) {
    let mut r = RECT::default();
    unsafe {
        let _ = GetClientRect(hwnd, &mut r);
    }
    (r.right - r.left, r.bottom - r.top)
}

fn current_layout(hwnd: HWND) -> Option<(Layout, Scale)> {
    let section = with_panel(hwnd, |p| p.section)?;
    let (w, h) = client_size(hwnd);
    let s = scale_of(hwnd);
    Some((layout(section, w, h, s), s))
}

fn invalidate(hwnd: HWND) {
    unsafe {
        let _ = InvalidateRect(hwnd, None, false);
    }
}

fn edit_font(dpi: u32) -> HFONT {
    super::ui_font_pt(dpi, typography::EDIT_PT)
}

/// Open (or bring forward) the settings window of a container.
pub fn open(id: ContainerId) {
    open_with(id, true);
}

/// `activate = false` (automation tests): shown without taking the
/// foreground from the user's current window.
fn open_with(id: ContainerId, activate: bool) {
    if let Some(hwnd) = panel_hwnd(id) {
        if activate {
            unsafe {
                let _ = SetForegroundWindow(hwnd);
            }
        }
        return;
    }
    let Some(c) = app::container(id) else { return };
    let hwnd = unsafe {
        CreateWindowExW(
            WINDOW_EX_STYLE(0),
            CLASS,
            &HSTRING::from(format!("Paramètres — {}", c.title)),
            WS_POPUP | WS_THICKFRAME | WS_SYSMENU | WS_CLIPCHILDREN,
            0,
            0,
            100,
            100,
            app::main_hwnd(),
            None,
            app::instance(),
            None,
        )
    };
    let Ok(hwnd) = hwnd else {
        tracing::error!("settings window creation failed");
        return;
    };
    let dpi = unsafe { GetDpiForWindow(hwnd) };
    let font = edit_font(dpi);
    let mut edits = HashMap::new();
    for (wid, cid) in EDITS {
        let numeric = matches!(
            wid,
            WidgetId::RedInput | WidgetId::GreenInput | WidgetId::BlueInput
        );
        let style = ES_AUTOHSCROLL as u32 | if numeric { ES_NUMBER as u32 } else { 0 };
        let e = control(hwnd, WC_EDITW, "", style, cid, true);
        let limit = match wid {
            WidgetId::TitleInput => 120,
            WidgetId::HexInput => 7,
            _ => 3,
        };
        unsafe {
            SendMessageW(e, EM_LIMITTEXT, WPARAM(limit), LPARAM(0));
        }
        set_font(e, font);
        crate::ui::uia::name_native(e, &wid.name());
        edits.insert(cid, e);
    }
    let model = Model::from_container(&c);
    let panel = Panel {
        id,
        snapshot: model.clone(),
        hsv: Hsv::from_rgb(model.color(ColorTarget::Background)),
        grid: GridPicker::open(model.grid.size()),
        model,
        section: Section::General,
        target: ColorTarget::Background,
        hover: None,
        hover_part: None,
        pressed: None,
        pressed_part: None,
        dragging: false,
        focus: None,
        cues: false,
        edit_focus: None,
        preset_cursor: 0,
        grid_base: None,
        edits,
        font,
        brushes: HashMap::new(),
        surface: Surface::new(),
        tracking: false,
        uia_focus: None,
    };
    PANELS.with(|p| p.borrow_mut().insert(key(hwnd), panel));
    apply_dwm(hwnd);
    load_edits(hwnd, true);
    position(hwnd, &c, dpi);
    relayout_edits(hwnd);
    unsafe {
        if activate {
            let _ = ShowWindow(hwnd, SW_SHOW);
            let _ = SetForegroundWindow(hwnd);
            if let Some(e) = edit_hwnd(hwnd, WidgetId::TitleInput) {
                let _ = SetFocus(e);
            }
        } else {
            let _ = ShowWindow(hwnd, SW_SHOWNOACTIVATE);
        }
    }
    tracing::info!("settings opened for container {id}");
}

/// Reload the model from the container (e.g. the GRID popup committed).
pub fn refresh(id: ContainerId) {
    let (Some(hwnd), Some(c)) = (panel_hwnd(id), app::container(id)) else {
        return;
    };
    with_panel(hwnd, |p| {
        p.model = Model::from_container(&c);
        p.grid = GridPicker::open(p.model.grid.size());
        p.grid_base = None;
        p.hsv = Hsv::from_rgb_keep_hue(p.model.color(p.target), p.hsv.h);
    });
    load_edits(hwnd, true);
    invalidate(hwnd);
}

pub fn close_for(id: ContainerId) {
    if let Some(hwnd) = panel_hwnd(id) {
        unsafe {
            let _ = DestroyWindow(hwnd);
        }
    }
}

pub fn close_all() {
    for hwnd in open_windows() {
        unsafe {
            let _ = DestroyWindow(hwnd);
        }
    }
}

/// The interface theme changed: new DWM attributes, colours, redraw.
pub fn on_theme_changed() -> usize {
    let windows = open_windows();
    for &hwnd in &windows {
        let brushes = with_panel(hwnd, |p| std::mem::take(&mut p.brushes)).unwrap_or_default();
        for b in brushes.into_values() {
            unsafe {
                let _ = DeleteObject(b);
            }
        }
        apply_dwm(hwnd);
        invalidate(hwnd);
        for (_, cid) in EDITS {
            if let Some(e) = with_panel(hwnd, |p| p.edits.get(&cid).copied()).flatten() {
                unsafe {
                    let _ = InvalidateRect(e, None, true);
                }
            }
        }
    }
    windows.len()
}

// --- window frame -----------------------------------------------------------

/// Rounded corners, dark/light frame, border colour and DWM shadow of a
/// borderless NEST window (settings, dialogs).
pub(crate) fn apply_dwm(hwnd: HWND) {
    let t = theme::current();
    unsafe {
        let corner = DWMWCP_ROUND;
        let _ = DwmSetWindowAttribute(
            hwnd,
            DWMWA_WINDOW_CORNER_PREFERENCE,
            &corner as *const _ as *const _,
            std::mem::size_of_val(&corner) as u32,
        );
        let dark = BOOL::from(t.is_dark());
        let _ = DwmSetWindowAttribute(
            hwnd,
            DWMWA_USE_IMMERSIVE_DARK_MODE,
            &dark as *const _ as *const _,
            std::mem::size_of::<BOOL>() as u32,
        );
        let border = COLORREF(t.palette.border.to_colorref());
        let _ = DwmSetWindowAttribute(
            hwnd,
            DWMWA_BORDER_COLOR,
            &border as *const _ as *const _,
            std::mem::size_of::<COLORREF>() as u32,
        );
        // A one-pixel frame keeps the DWM shadow of the borderless window.
        let margins = MARGINS {
            cxLeftWidth: 0,
            cxRightWidth: 0,
            cyTopHeight: 0,
            cyBottomHeight: 1,
        };
        let _ = DwmExtendFrameIntoClientArea(hwnd, &margins);
    }
}

/// Size for the DPI and place next to the container, inside its monitor.
fn position(hwnd: HWND, c: &Container, dpi: u32) {
    let s = Scale::new(dpi);
    let (w, h) = (s.i(layout::DEFAULT_W), s.i(layout::DEFAULT_H));
    let areas = monitors::work_areas();
    let center = (c.rect.x + c.rect.width / 2, c.rect.y + c.rect.height / 2);
    let work = areas
        .iter()
        .map(|a| a.work)
        .find(|wk| {
            center.0 >= wk.x && center.0 < wk.right() && center.1 >= wk.y && center.1 < wk.bottom()
        })
        .or_else(|| areas.iter().find(|a| a.primary).map(|a| a.work))
        .unwrap_or(Rect::new(0, 0, 1280, 720));
    let gap = s.i(12);
    let mut x = c.rect.right() + gap;
    if x + w > work.right() {
        x = c.rect.x - gap - w;
    }
    let x = x.clamp(work.x, (work.right() - w).max(work.x));
    let y = c.rect.y.clamp(work.y, (work.bottom() - h).max(work.y));
    unsafe {
        let _ = SetWindowPos(hwnd, None, x, y, w, h, SWP_NOZORDER | SWP_NOACTIVATE);
    }
}

fn edit_hwnd(hwnd: HWND, id: WidgetId) -> Option<HWND> {
    let cid = EDITS.iter().find(|(w, _)| *w == id)?.1;
    with_panel(hwnd, |p| p.edits.get(&cid).copied()).flatten()
}

fn edit_widget(hwnd: HWND, edit: HWND) -> Option<WidgetId> {
    with_panel(hwnd, |p| {
        p.edits
            .iter()
            .find(|(_, e)| **e == edit)
            .and_then(|(cid, _)| EDITS.iter().find(|(_, c)| c == cid).map(|(w, _)| *w))
    })
    .flatten()
}

/// Place and show the native edits of the current section.
fn relayout_edits(hwnd: HWND) {
    let Some((l, s)) = current_layout(hwnd) else {
        return;
    };
    let line_h = (typography::EDIT_PT as f32 * s.dpi as f32 / 72.0 * 1.36).ceil();
    for (wid, _) in EDITS {
        let Some(e) = edit_hwnd(hwnd, wid) else {
            continue;
        };
        match l.widget(wid) {
            Some(w) => {
                let (x, y, ww, hh) = text_input::edit_rect(w.rect, s.factor(), line_h).to_pixels();
                unsafe {
                    let _ = SetWindowPos(e, None, x, y, ww, hh, SWP_NOZORDER | SWP_NOACTIVATE);
                    let _ = ShowWindow(e, SW_SHOW);
                }
            }
            None => unsafe {
                let _ = ShowWindow(e, SW_HIDE);
            },
        }
    }
}

/// Fill the edits from the model (without triggering live apply).
/// `title`: also the title edit (not while the user types in it).
fn load_edits(hwnd: HWND, title: bool) {
    let Some((t, c)) = with_panel(hwnd, |p| (p.model.title.clone(), p.model.color(p.target)))
    else {
        return;
    };
    LOADING.with(|l| l.set(true));
    if title {
        if let Some(e) = edit_hwnd(hwnd, WidgetId::TitleInput) {
            set_text(e, &t);
        }
    }
    set_color_texts(hwnd, c, None);
    LOADING.with(|l| l.set(false));
}

/// Write `c` into the HEX and RGB edits, except the one being typed in.
fn set_color_texts(hwnd: HWND, c: Rgb, except: Option<ColorSource>) {
    let was = LOADING.with(|l| l.replace(true));
    if except != Some(ColorSource::Hex) {
        if let Some(e) = edit_hwnd(hwnd, WidgetId::HexInput) {
            set_text(e, &c.to_hex());
        }
    }
    if except != Some(ColorSource::Rgb) {
        for (id, v) in [
            (WidgetId::RedInput, c.0),
            (WidgetId::GreenInput, c.1),
            (WidgetId::BlueInput, c.2),
        ] {
            if let Some(e) = edit_hwnd(hwnd, id) {
                set_text(e, &v.to_string());
            }
        }
    }
    LOADING.with(|l| l.set(was));
}

// --- applying changes -------------------------------------------------------

/// Model → container (live preview), then redraw.
fn commit(hwnd: HWND) {
    let Some((id, model)) = with_panel(hwnd, |p| {
        if p.grid_base.take().is_some() {
            p.grid = GridPicker::open(p.model.grid.size());
        }
        (p.id, p.model.clone())
    }) else {
        return;
    };
    app::update_container(id, |c| model.apply_to(c));
    if app::container(id).is_some_and(|c| c.minimized != model.minimized) {
        app::toggle_minimized(id);
    }
    set_text(hwnd, &format!("Paramètres — {}", model.title));
    invalidate(hwnd);
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum ColorSource {
    Picker,
    Hex,
    Rgb,
    Other,
}

fn set_color(hwnd: HWND, c: Rgb, source: ColorSource) {
    let changed = with_panel(hwnd, |p| {
        let changed = p.model.color(p.target) != c;
        p.model.set_color(p.target, c);
        if source != ColorSource::Picker {
            p.hsv = Hsv::from_rgb_keep_hue(c, p.hsv.h);
        }
        changed
    })
    .unwrap_or(false);
    set_color_texts(hwnd, c, Some(source));
    if changed {
        commit(hwnd);
    } else {
        invalidate(hwnd);
    }
}

fn set_target(hwnd: HWND, target: ColorTarget) {
    with_panel(hwnd, |p| {
        p.target = target;
        p.hsv = Hsv::from_rgb_keep_hue(p.model.color(target), p.hsv.h);
    });
    load_edits(hwnd, false);
    invalidate(hwnd);
}

fn set_section(hwnd: HWND, section: Section) {
    grid_leave(hwnd);
    let changed = with_panel(hwnd, |p| {
        let changed = p.section != section;
        p.section = section;
        p.hover = None;
        p.pressed = None;
        changed
    })
    .unwrap_or(false);
    if changed {
        relayout_edits(hwnd);
        invalidate(hwnd);
    }
}

fn set_slider(hwnd: HWND, id: SliderId, v: u16) {
    if with_panel(hwnd, |p| id.set(&mut p.model, v)).unwrap_or(false) {
        commit(hwnd);
    }
}

fn set_toggle(hwnd: HWND, id: ToggleId, on: bool) {
    with_panel(hwnd, |p| id.set(&mut p.model, on));
    commit(hwnd);
}

fn set_auto_resize(hwnd: HWND, auto: bool) {
    with_panel(hwnd, |p| p.model.grid.auto_resize = auto);
    commit(hwnd);
}

/// Live GRID preview from the inline matrix (picker state machine).
fn grid_preview(hwnd: HWND) {
    let Some((id, size, need_base)) =
        with_panel(hwnd, |p| (p.id, p.grid.preview(), p.grid_base.is_none()))
    else {
        return;
    };
    let Some(c) = app::container(id) else { return };
    if need_base {
        with_panel(hwnd, |p| p.grid_base = Some((c.grid, c.rect)));
    }
    if c.grid.size() != size {
        app::update_container(id, |c| c.grid.set_size(size));
    }
    invalidate(hwnd);
}

/// Leave the matrix: back to the committed grid.
fn grid_leave(hwnd: HWND) {
    let Some((id, base)) = with_panel(hwnd, |p| {
        p.grid = GridPicker::open(p.model.grid.size());
        (p.id, p.grid_base.take())
    }) else {
        return;
    };
    if let Some((grid, rect)) = base {
        app::update_container(id, |c| {
            c.grid = grid;
            c.rect = rect;
        });
    }
    invalidate(hwnd);
}

fn grid_commit(hwnd: HWND, size: crate::container::grid::GridSize) {
    with_panel(hwnd, |p| {
        p.model.grid.set_size(size);
        p.grid_base = None;
        p.grid = GridPicker::open(size);
    });
    commit(hwnd);
    tracing::info!("GRID {size} applied from the settings window");
}

fn handle_grid(hwnd: HWND, outcome: PickerOutcome) {
    match outcome {
        PickerOutcome::Previewing => grid_preview(hwnd),
        PickerOutcome::Committed(size) => grid_commit(hwnd, size),
        PickerOutcome::Cancelled => grid_leave(hwnd),
    }
}

fn done(hwnd: HWND) {
    grid_leave(hwnd);
    commit(hwnd);
    app::save_now();
    unsafe {
        let _ = DestroyWindow(hwnd);
    }
}

fn cancel(hwnd: HWND) {
    grid_leave(hwnd);
    with_panel(hwnd, |p| p.model = p.snapshot.clone());
    commit(hwnd);
    unsafe {
        let _ = DestroyWindow(hwnd);
    }
}

/// "Réinitialiser" is enabled only when it would change something.
fn reset_allowed(m: &Model) -> bool {
    let mut d = m.clone();
    d.reset_defaults();
    d != *m
}

fn reset(hwnd: HWND, ask: bool) {
    if !with_panel(hwnd, |p| reset_allowed(&p.model)).unwrap_or(false) {
        return;
    }
    if ask
        && !crate::ui::dialog::confirm(
            Some(hwnd),
            "Réinitialiser ce container ?",
            "L'apparence et la disposition reprennent leurs valeurs par défaut. Le titre, la grille et le comportement sont conservés.",
            "Réinitialiser",
        )
    {
        return;
    }
    grid_leave(hwnd);
    with_panel(hwnd, |p| {
        p.model.reset_defaults();
        p.hsv = Hsv::from_rgb_keep_hue(p.model.color(p.target), p.hsv.h);
    });
    load_edits(hwnd, false);
    commit(hwnd);
}

// --- input --------------------------------------------------------------------

/// Sub-part under a point: segment, preset swatch or grid cell index.
fn part_at(l: &Layout, s: Scale, id: WidgetId, x: f32, y: f32) -> Option<usize> {
    let w = l.widget(id)?;
    match id {
        WidgetId::Theme => segmented::segment_at(w.rect, 3, x, y),
        WidgetId::ColorTarget => segmented::segment_at(w.rect, 4, x, y),
        WidgetId::ResizeMode => segmented::segment_at(w.rect, 2, x, y),
        WidgetId::Presets => color_picker::preset_at(w.rect, PRESET_COLUMNS, s.factor(), x, y),
        WidgetId::Grid => grid_cell_at(w.rect, s.factor(), x, y)
            .map(|(c, r)| usize::from(r - 1) * usize::from(GRID_N) + usize::from(c - 1)),
        _ => None,
    }
}

fn cell_of(part: usize) -> (u8, u8) {
    let n = usize::from(GRID_N);
    ((part % n) as u8 + 1, (part / n) as u8 + 1)
}

/// Drag of a continuous control at (x, y).
fn drag_to(hwnd: HWND, l: &Layout, id: WidgetId, x: f32, y: f32, s: Scale) {
    let Some(w) = l.widget(id) else { return };
    match id {
        WidgetId::Slider(sid) => {
            let (min, max) = sid.range();
            let v = slider::value_at(w.rect, tokens::SLIDER_THUMB * s.factor(), x, min, max);
            set_slider(hwnd, sid, v);
        }
        WidgetId::Sv => {
            let (sat, val) = color_picker::sv_at(w.rect, x, y);
            let Some(hsv) = with_panel(hwnd, |p| {
                p.hsv.s = sat;
                p.hsv.v = val;
                p.hsv
            }) else {
                return;
            };
            set_color(hwnd, hsv.to_rgb(), ColorSource::Picker);
        }
        WidgetId::Hue => {
            let h = color_picker::hue_at(w.rect, x);
            let Some(hsv) = with_panel(hwnd, |p| {
                p.hsv.h = h;
                p.hsv
            }) else {
                return;
            };
            set_color(hwnd, hsv.to_rgb(), ColorSource::Picker);
        }
        _ => {}
    }
}

fn on_mouse_move(hwnd: HWND, x: f32, y: f32) {
    let Some((l, s)) = current_layout(hwnd) else {
        return;
    };
    let start_tracking =
        with_panel(hwnd, |p| !std::mem::replace(&mut p.tracking, true)).unwrap_or(false);
    if start_tracking {
        let mut tme = TRACKMOUSEEVENT {
            cbSize: std::mem::size_of::<TRACKMOUSEEVENT>() as u32,
            dwFlags: TME_LEAVE,
            hwndTrack: hwnd,
            dwHoverTime: 0,
        };
        unsafe {
            let _ = TrackMouseEvent(&mut tme);
        }
    }
    let dragging = with_panel(hwnd, |p| p.dragging.then_some(p.pressed).flatten()).flatten();
    if let Some(id) = dragging {
        drag_to(hwnd, &l, id, x, y, s);
        return;
    }
    let hit = l.hit(x, y);
    let part = hit.and_then(|id| part_at(&l, s, id, x, y));
    let Some((changed, was_grid)) = with_panel(hwnd, |p| {
        let changed = p.hover != hit || p.hover_part != part;
        let was_grid = p.hover == Some(WidgetId::Grid);
        p.hover = hit;
        p.hover_part = part;
        (changed, was_grid)
    }) else {
        return;
    };
    if hit == Some(WidgetId::Grid) {
        if let Some(part) = part {
            let (c, r) = cell_of(part);
            let before = with_panel(hwnd, |p| {
                let before = p.grid.preview();
                p.grid.hover(c, r);
                before != p.grid.preview()
            });
            if before == Some(true) || changed {
                grid_preview(hwnd);
            }
        }
    } else if was_grid {
        grid_leave(hwnd);
    }
    if changed {
        invalidate(hwnd);
    }
}

fn on_mouse_leave(hwnd: HWND) {
    let was_grid = with_panel(hwnd, |p| {
        p.tracking = false;
        let was = p.hover == Some(WidgetId::Grid);
        if !p.dragging {
            p.hover = None;
            p.hover_part = None;
        }
        was && !p.dragging
    })
    .unwrap_or(false);
    if was_grid {
        grid_leave(hwnd);
    }
    invalidate(hwnd);
}

fn on_button_down(hwnd: HWND, x: f32, y: f32) {
    let Some((l, s)) = current_layout(hwnd) else {
        return;
    };
    let hit = l.hit(x, y);
    let part = hit.and_then(|id| part_at(&l, s, id, x, y));
    let continuous = matches!(
        hit,
        Some(WidgetId::Slider(_) | WidgetId::Sv | WidgetId::Hue)
    );
    with_panel(hwnd, |p| {
        p.pressed = hit;
        p.pressed_part = part;
        p.dragging = continuous;
        p.cues = false;
        if let Some(id) = hit {
            p.focus = Some(id);
            if id == WidgetId::Presets {
                if let Some(i) = part {
                    p.preset_cursor = i;
                }
            }
        }
    });
    unsafe {
        SetCapture(hwnd);
    }
    match hit {
        Some(id) if id.is_text_input() => focus_widget(hwnd, id, false),
        _ => focus_window(hwnd),
    }
    access::sync_focus(hwnd);
    if continuous {
        if let Some(id) = hit {
            drag_to(hwnd, &l, id, x, y, s);
        }
    }
    invalidate(hwnd);
}

fn on_button_up(hwnd: HWND, x: f32, y: f32) {
    let Some((l, s)) = current_layout(hwnd) else {
        return;
    };
    let hit = l.hit(x, y);
    let part = hit.and_then(|id| part_at(&l, s, id, x, y));
    let Some((pressed, pressed_part, was_drag)) = with_panel(hwnd, |p| {
        let out = (p.pressed.take(), p.pressed_part.take(), p.dragging);
        p.dragging = false;
        out
    }) else {
        return;
    };
    unsafe {
        let _ = ReleaseCapture();
    }
    if !was_drag && pressed.is_some() && pressed == hit && pressed_part == part {
        if let Some(id) = pressed {
            activate(hwnd, id, part);
        }
    }
    invalidate(hwnd);
}

/// Click / Enter / Space on a widget.
fn activate(hwnd: HWND, id: WidgetId, part: Option<usize>) {
    match id {
        WidgetId::Close | WidgetId::Done => done(hwnd),
        WidgetId::Cancel => cancel(hwnd),
        WidgetId::Reset => reset(hwnd, true),
        WidgetId::Nav(s) => set_section(hwnd, s),
        WidgetId::Theme => {
            if let Some(m) = part.and_then(|i| ThemeMode::ALL.get(i)) {
                app::set_theme_mode(*m);
            }
        }
        WidgetId::Toggle(t) => {
            let on = with_panel(hwnd, |p| t.get(&p.model)).unwrap_or(false);
            set_toggle(hwnd, t, !on);
        }
        WidgetId::ColorTarget => {
            if let Some(t) = part.and_then(|i| ColorTarget::ALL.get(i)) {
                set_target(hwnd, *t);
            }
        }
        WidgetId::Presets => {
            if let Some(i) = part {
                with_panel(hwnd, |p| p.preset_cursor = i);
                set_color(hwnd, color_picker::PRESETS[i].0, ColorSource::Other);
            }
        }
        WidgetId::Grid => {
            if let Some(part) = part {
                let (c, r) = cell_of(part);
                if let Some(out) = with_panel(hwnd, |p| p.grid.click(c, r)) {
                    handle_grid(hwnd, out);
                }
            }
        }
        WidgetId::ResizeMode => {
            if let Some(i) = part {
                set_auto_resize(hwnd, i == 0);
            }
        }
        id if id.is_text_input() => focus_widget(hwnd, id, false),
        WidgetId::Slider(_) | WidgetId::Sv | WidgetId::Hue => {}
        _ => {}
    }
}

/// Give the keyboard focus to the settings window itself (custom widgets).
fn focus_window(hwnd: HWND) {
    if may_take_focus(hwnd) {
        unsafe {
            let _ = SetFocus(hwnd);
        }
    } else {
        with_panel(hwnd, |p| p.edit_focus = None);
    }
}

/// Automation tests never move the real focus of a background window.
fn may_take_focus(hwnd: HWND) -> bool {
    !app::automation_enabled() || unsafe { GetForegroundWindow() } == hwnd
}

/// Move the keyboard focus to a widget; `cues`: from the keyboard.
fn focus_widget(hwnd: HWND, id: WidgetId, cues: bool) {
    with_panel(hwnd, |p| {
        p.focus = Some(id);
        p.cues = cues;
    });
    if id.is_text_input() {
        match edit_hwnd(hwnd, id) {
            Some(e) if may_take_focus(hwnd) => unsafe {
                let _ = SetFocus(e);
            },
            _ => {
                with_panel(hwnd, |p| p.edit_focus = Some(id));
            }
        }
    } else {
        focus_window(hwnd);
    }
    access::sync_focus(hwnd);
    invalidate(hwnd);
}

fn navigate(hwnd: HWND, backwards: bool) {
    let Some((l, _)) = current_layout(hwnd) else {
        return;
    };
    let can_reset = with_panel(hwnd, |p| reset_allowed(&p.model)).unwrap_or(false);
    let order: Vec<WidgetId> = l
        .focusables()
        .into_iter()
        .filter(|w| can_reset || *w != WidgetId::Reset)
        .collect();
    if order.is_empty() {
        return;
    }
    let current = with_panel(hwnd, |p| p.edit_focus.or(p.focus)).flatten();
    let i = current.and_then(|c| order.iter().position(|w| *w == c));
    let next = match (i, backwards) {
        (None, false) => 0,
        (None, true) => order.len() - 1,
        (Some(i), false) => (i + 1) % order.len(),
        (Some(i), true) => (i + order.len() - 1) % order.len(),
    };
    focus_widget(hwnd, order[next], true);
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Keys {
    vk: VIRTUAL_KEY,
    shift: bool,
    ctrl: bool,
}

/// Keys typed while a text field has the caret: only Tab, Escape, Enter
/// (and Ctrl+Tab) belong to the window; everything else goes to the field.
fn key_from_edit(hwnd: HWND, k: Keys) -> bool {
    match k.vk {
        VK_TAB | VK_ESCAPE | VK_RETURN => on_key(hwnd, k),
        _ => false,
    }
}

/// Keyboard handling of the window; `true` when the key was used.
fn on_key(hwnd: HWND, k: Keys) -> bool {
    let Some((focus, section, in_edit, previewing)) = with_panel(hwnd, |p| {
        (
            p.edit_focus.or(p.focus),
            p.section,
            p.edit_focus.is_some(),
            p.grid_base.is_some(),
        )
    }) else {
        return false;
    };
    match k.vk {
        VK_TAB if k.ctrl => {
            let i = section.index();
            let n = Section::ALL.len();
            let next = if k.shift {
                (i + n - 1) % n
            } else {
                (i + 1) % n
            };
            set_section(hwnd, Section::ALL[next]);
            focus_widget(hwnd, WidgetId::Nav(Section::ALL[next]), true);
            return true;
        }
        VK_TAB => {
            navigate(hwnd, k.shift);
            return true;
        }
        VK_ESCAPE => {
            if previewing {
                grid_leave(hwnd);
            } else {
                cancel(hwnd);
            }
            return true;
        }
        VK_RETURN if in_edit => {
            done(hwnd);
            return true;
        }
        _ => {}
    }
    with_panel(hwnd, |p| p.cues = true);
    let Some(id) = focus else {
        return false;
    };
    let used = match id {
        WidgetId::Nav(s) => match k.vk {
            VK_UP | VK_DOWN => {
                let i = s.index();
                let n = Section::ALL.len();
                let next = if k.vk == VK_UP {
                    (i + n - 1) % n
                } else {
                    (i + 1) % n
                };
                set_section(hwnd, Section::ALL[next]);
                focus_widget(hwnd, WidgetId::Nav(Section::ALL[next]), true);
                true
            }
            VK_RETURN | VK_SPACE => {
                set_section(hwnd, s);
                true
            }
            _ => false,
        },
        WidgetId::Theme | WidgetId::ColorTarget | WidgetId::ResizeMode => {
            let (count, current) = with_panel(hwnd, |p| match id {
                WidgetId::Theme => (
                    3,
                    ThemeMode::ALL
                        .iter()
                        .position(|m| *m == theme::mode())
                        .unwrap_or(0),
                ),
                WidgetId::ColorTarget => (
                    4,
                    ColorTarget::ALL
                        .iter()
                        .position(|t| *t == p.target)
                        .unwrap_or(0),
                ),
                _ => (2, usize::from(!p.model.grid.auto_resize)),
            })
            .unwrap_or((1, 0));
            let next = match k.vk {
                VK_LEFT | VK_UP => Some(current.saturating_sub(1)),
                VK_RIGHT | VK_DOWN => Some((current + 1).min(count - 1)),
                VK_HOME => Some(0),
                VK_END => Some(count - 1),
                _ => None,
            };
            match next {
                Some(n) if n != current => {
                    activate(hwnd, id, Some(n));
                    true
                }
                Some(_) => true,
                None => false,
            }
        }
        WidgetId::Toggle(_)
        | WidgetId::Close
        | WidgetId::Done
        | WidgetId::Cancel
        | WidgetId::Reset => match k.vk {
            VK_RETURN | VK_SPACE => {
                activate(hwnd, id, None);
                true
            }
            _ => false,
        },
        WidgetId::Slider(sid) => {
            let key = match k.vk {
                VK_LEFT | VK_DOWN => Some(slider::SliderKey::Decrease),
                VK_RIGHT | VK_UP => Some(slider::SliderKey::Increase),
                VK_PRIOR => Some(slider::SliderKey::PageIncrease),
                VK_NEXT => Some(slider::SliderKey::PageDecrease),
                VK_HOME => Some(slider::SliderKey::Home),
                VK_END => Some(slider::SliderKey::End),
                _ => None,
            };
            match key {
                Some(key) => {
                    let (min, max) = sid.range();
                    let v = with_panel(hwnd, |p| sid.get(&p.model)).unwrap_or(min);
                    set_slider(hwnd, sid, slider::step(v, key, min, max));
                    true
                }
                None => false,
            }
        }
        WidgetId::Sv | WidgetId::Hue => {
            let (dx, dy) = match k.vk {
                VK_LEFT => (-1.0, 0.0),
                VK_RIGHT => (1.0, 0.0),
                VK_UP => (0.0, 1.0),
                VK_DOWN => (0.0, -1.0),
                _ => return false,
            };
            let Some(hsv) = with_panel(hwnd, |p| {
                if id == WidgetId::Hue {
                    p.hsv.h = (p.hsv.h + dx * 3.0).clamp(0.0, 360.0);
                } else {
                    p.hsv.s = (p.hsv.s + dx * 0.02).clamp(0.0, 1.0);
                    p.hsv.v = (p.hsv.v + dy * 0.02).clamp(0.0, 1.0);
                }
                p.hsv
            }) else {
                return false;
            };
            set_color(hwnd, hsv.to_rgb(), ColorSource::Picker);
            true
        }
        WidgetId::Presets => {
            let n = color_picker::PRESETS.len();
            let cur = with_panel(hwnd, |p| p.preset_cursor).unwrap_or(0);
            let next = match k.vk {
                VK_LEFT => Some(cur.saturating_sub(1)),
                VK_RIGHT => Some((cur + 1).min(n - 1)),
                VK_UP => Some(cur.saturating_sub(PRESET_COLUMNS)),
                VK_DOWN => Some((cur + PRESET_COLUMNS).min(n - 1)),
                VK_HOME => Some(0),
                VK_END => Some(n - 1),
                VK_RETURN | VK_SPACE => {
                    activate(hwnd, id, Some(cur));
                    return true;
                }
                _ => None,
            };
            match next {
                Some(i) => {
                    with_panel(hwnd, |p| p.preset_cursor = i);
                    invalidate(hwnd);
                    true
                }
                None => false,
            }
        }
        WidgetId::Grid => {
            let key = match k.vk {
                VK_LEFT => Some(PickerKey::Left),
                VK_RIGHT => Some(PickerKey::Right),
                VK_UP => Some(PickerKey::Up),
                VK_DOWN => Some(PickerKey::Down),
                VK_RETURN | VK_SPACE => Some(PickerKey::Enter),
                _ => None,
            };
            match key.and_then(|key| with_panel(hwnd, |p| p.grid.key(key))) {
                Some(out) => {
                    handle_grid(hwnd, out);
                    true
                }
                None => false,
            }
        }
        _ => false,
    };
    access::sync_focus(hwnd);
    invalidate(hwnd);
    used
}

/// Pre-translation from the message loop: Tab, Escape, Enter and the
/// navigation keys of the settings windows (and their text fields).
pub fn translate(msg: &MSG) -> bool {
    if msg.message != WM_KEYDOWN {
        return false;
    }
    let windows = open_windows();
    let Some(&hwnd) = windows
        .iter()
        .find(|h| msg.hwnd == **h || unsafe { IsChild(**h, msg.hwnd) }.as_bool())
    else {
        return false;
    };
    let k = Keys {
        vk: VIRTUAL_KEY(msg.wParam.0 as u16),
        shift: unsafe { GetKeyState(VK_SHIFT.0 as i32) } < 0,
        ctrl: unsafe { GetKeyState(VK_CONTROL.0 as i32) } < 0,
    };
    if msg.hwnd == hwnd {
        on_key(hwnd, k)
    } else {
        key_from_edit(hwnd, k)
    }
}

// --- painting -----------------------------------------------------------------

fn paint(hwnd: HWND, hdc: HDC) {
    let (w, h) = client_size(hwnd);
    let s = scale_of(hwnd);
    let drawn = draw_panel(hwnd, w, h, s, |surface| surface.blit(hdc, w, h));
    if drawn.is_none() {
        tracing::debug!("settings paint skipped");
    }
}

/// Draw the panel into its surface at `w`×`h` and scale `s`, then hand the
/// surface to `done` (blit on screen, or read back for a test capture).
fn draw_panel<R>(
    hwnd: HWND,
    w: i32,
    h: i32,
    s: Scale,
    done: impl FnOnce(&mut Surface) -> R,
) -> Option<R> {
    let t = theme::current();
    let active = unsafe { GetForegroundWindow() } == hwnd;
    let has_focus = unsafe { windows::Win32::UI::Input::KeyboardAndMouse::GetFocus() } == hwnd;
    let mode = theme::mode();
    with_panel(hwnd, |p| {
        let l = layout(p.section, w, h, s);
        let view = render::View {
            layout: &l,
            model: &p.model,
            section: p.section,
            target: p.target,
            hsv: p.hsv,
            hover: p.hover,
            hover_part: p.hover_part,
            pressed: p.pressed,
            pressed_part: p.pressed_part,
            focus: p.focus,
            cues: p.cues && (has_focus || app::automation_enabled()),
            edit_focus: p.edit_focus,
            preset_cursor: p.preset_cursor,
            grid: &p.grid,
            reset_enabled: reset_allowed(&p.model),
            theme_mode: mode,
            active: active || app::automation_enabled(),
        };
        let surface = &mut p.surface;
        let drawn = with_graphics(|g| {
            surface.draw(w, h, |rt, _| {
                let painter = Painter {
                    rt,
                    g,
                    scale: s.factor(),
                };
                render::draw(&painter, &t, &view);
            })
        });
        match drawn {
            Some(Ok(())) => Some(done(surface)),
            _ => None,
        }
    })
    .flatten()
}

fn edit_brush(hwnd: HWND, edit: HWND) -> Option<(HBRUSH, Rgb, Rgb)> {
    let id = edit_widget(hwnd, edit)?;
    let t = theme::current();
    let selected = with_panel(hwnd, |p| p.edit_focus == Some(id)).unwrap_or(false);
    let fill = text_input::fill_color(
        &t,
        Interaction {
            selected,
            ..Interaction::default()
        },
    );
    let brush = with_panel(hwnd, |p| {
        *p.brushes
            .entry(fill.to_colorref())
            .or_insert_with(|| unsafe { CreateSolidBrush(COLORREF(fill.to_colorref())) })
    })?;
    Some((brush, fill, t.palette.text))
}

fn hit_test(hwnd: HWND, lparam: LPARAM) -> u32 {
    let mut wr = RECT::default();
    unsafe {
        let _ = GetWindowRect(hwnd, &mut wr);
    }
    let x = (lparam.0 & 0xFFFF) as i16 as i32 - wr.left;
    let y = ((lparam.0 >> 16) & 0xFFFF) as i16 as i32 - wr.top;
    let (w, h) = (wr.right - wr.left, wr.bottom - wr.top);
    let s = scale_of(hwnd);
    let b = s.i(tokens::RESIZE_BORDER);
    let (l, r, t, btm) = (x < b, x >= w - b, y < b, y >= h - b);
    match (l, r, t, btm) {
        (true, _, true, _) => return HTTOPLEFT,
        (_, true, true, _) => return HTTOPRIGHT,
        (true, _, _, true) => return HTBOTTOMLEFT,
        (_, true, _, true) => return HTBOTTOMRIGHT,
        (true, ..) => return HTLEFT,
        (_, true, ..) => return HTRIGHT,
        (_, _, true, _) => return HTTOP,
        (.., true) => return HTBOTTOM,
        _ => {}
    }
    let title_h = s.px(tokens::TITLE_BAR_H) as i32;
    let close_w = s.px(tokens::CAPTION_BUTTON_W) as i32;
    if y < title_h && x < w - close_w {
        HTCAPTION
    } else {
        HTCLIENT
    }
}

fn point(lparam: LPARAM) -> (f32, f32) {
    (
        (lparam.0 & 0xFFFF) as i16 as f32,
        ((lparam.0 >> 16) & 0xFFFF) as i16 as f32,
    )
}

unsafe extern "system" fn wndproc(hwnd: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    match msg {
        WM_NCCALCSIZE if wparam.0 != 0 => LRESULT(0),
        // Keep DefWindowProc from painting a classic frame on activation.
        WM_NCACTIVATE => DefWindowProcW(hwnd, msg, wparam, LPARAM(-1)),
        WM_NCHITTEST => LRESULT(hit_test(hwnd, lparam) as isize),
        WM_ERASEBKGND => LRESULT(1),
        WM_PAINT => {
            let mut ps = PAINTSTRUCT::default();
            let hdc = BeginPaint(hwnd, &mut ps);
            paint(hwnd, hdc);
            let _ = EndPaint(hwnd, &ps);
            LRESULT(0)
        }
        WM_SIZE => {
            relayout_edits(hwnd);
            invalidate(hwnd);
            LRESULT(0)
        }
        WM_SETFOCUS => {
            // Announce the focused drawn control again (screen readers).
            with_panel(hwnd, |p| p.uia_focus = None);
            access::sync_focus(hwnd);
            invalidate(hwnd);
            DefWindowProcW(hwnd, msg, wparam, lparam)
        }
        WM_ACTIVATE | WM_KILLFOCUS => {
            invalidate(hwnd);
            DefWindowProcW(hwnd, msg, wparam, lparam)
        }
        WM_GETOBJECT => match uia::on_get_object(hwnd, wparam, lparam, &access::SOURCE) {
            Some(r) => r,
            None => DefWindowProcW(hwnd, msg, wparam, lparam),
        },
        uia::WM_UIA_ACT => {
            uia::run_pending(hwnd, &access::SOURCE);
            LRESULT(0)
        }
        WM_GETMINMAXINFO => {
            let info = &mut *(lparam.0 as *mut MINMAXINFO);
            let s = scale_of(hwnd);
            info.ptMinTrackSize = POINT {
                x: s.i(layout::DEFAULT_W),
                y: s.i(layout::DEFAULT_H),
            };
            LRESULT(0)
        }
        WM_MOUSEMOVE => {
            let (x, y) = point(lparam);
            on_mouse_move(hwnd, x, y);
            LRESULT(0)
        }
        WM_MOUSELEAVE => {
            on_mouse_leave(hwnd);
            LRESULT(0)
        }
        WM_LBUTTONDOWN | WM_LBUTTONDBLCLK => {
            let (x, y) = point(lparam);
            on_button_down(hwnd, x, y);
            LRESULT(0)
        }
        WM_LBUTTONUP => {
            let (x, y) = point(lparam);
            on_button_up(hwnd, x, y);
            LRESULT(0)
        }
        WM_CAPTURECHANGED => {
            with_panel(hwnd, |p| {
                p.dragging = false;
                p.pressed = None;
            });
            invalidate(hwnd);
            LRESULT(0)
        }
        WM_MOUSEWHEEL => {
            let delta = ((wparam.0 >> 16) & 0xFFFF) as u16 as i16;
            let mut pt = POINT {
                x: (lparam.0 & 0xFFFF) as i16 as i32,
                y: ((lparam.0 >> 16) & 0xFFFF) as i16 as i32,
            };
            let _ = ScreenToClient(hwnd, &mut pt);
            if let Some((l, _)) = current_layout(hwnd) {
                if let Some(WidgetId::Slider(sid)) = l.hit(pt.x as f32, pt.y as f32) {
                    let (min, max) = sid.range();
                    let v = with_panel(hwnd, |p| sid.get(&p.model)).unwrap_or(min);
                    let key = if delta > 0 {
                        slider::SliderKey::Increase
                    } else {
                        slider::SliderKey::Decrease
                    };
                    set_slider(hwnd, sid, slider::step(v, key, min, max));
                }
            }
            LRESULT(0)
        }
        WM_KEYDOWN => {
            let k = Keys {
                vk: VIRTUAL_KEY(wparam.0 as u16),
                shift: GetKeyState(VK_SHIFT.0 as i32) < 0,
                ctrl: GetKeyState(VK_CONTROL.0 as i32) < 0,
            };
            if on_key(hwnd, k) {
                LRESULT(0)
            } else {
                DefWindowProcW(hwnd, msg, wparam, lparam)
            }
        }
        WM_COMMAND => {
            let cid = (wparam.0 & 0xFFFF) as u16;
            let code = ((wparam.0 >> 16) & 0xFFFF) as u32;
            let edit = HWND(lparam.0 as *mut _);
            let wid = EDITS.iter().find(|(_, c)| *c == cid).map(|(w, _)| *w);
            match (wid, code) {
                (Some(id), EN_SETFOCUS) => {
                    with_panel(hwnd, |p| {
                        p.edit_focus = Some(id);
                        p.focus = Some(id);
                    });
                    invalidate(hwnd);
                }
                (Some(_), EN_KILLFOCUS) => {
                    with_panel(hwnd, |p| p.edit_focus = None);
                    invalidate(hwnd);
                }
                (Some(id), EN_CHANGE) if !LOADING.with(Cell::get) => {
                    on_edit_changed(hwnd, id, edit)
                }
                _ => {}
            }
            LRESULT(0)
        }
        WM_CTLCOLOREDIT => {
            let hdc = HDC(wparam.0 as *mut _);
            match edit_brush(hwnd, HWND(lparam.0 as *mut _)) {
                Some((brush, fill, text)) => {
                    SetTextColor(hdc, COLORREF(text.to_colorref()));
                    SetBkColor(hdc, COLORREF(fill.to_colorref()));
                    LRESULT(brush.0 as isize)
                }
                None => DefWindowProcW(hwnd, msg, wparam, lparam),
            }
        }
        WM_DPICHANGED => {
            let dpi = (wparam.0 & 0xFFFF) as u32;
            let suggested = &*(lparam.0 as *const RECT);
            let new_font = edit_font(dpi);
            let (old, edits) = with_panel(hwnd, |p| {
                (
                    std::mem::replace(&mut p.font, new_font),
                    p.edits.values().copied().collect::<Vec<_>>(),
                )
            })
            .unwrap_or_default();
            for e in edits {
                set_font(e, new_font);
            }
            delete_font(old);
            let _ = SetWindowPos(
                hwnd,
                None,
                suggested.left,
                suggested.top,
                suggested.right - suggested.left,
                suggested.bottom - suggested.top,
                SWP_NOZORDER | SWP_NOACTIVATE,
            );
            relayout_edits(hwnd);
            invalidate(hwnd);
            LRESULT(0)
        }
        WM_CLOSE => {
            done(hwnd);
            LRESULT(0)
        }
        WM_DESTROY => {
            // Destroyed without a decision (container deleted, NEST quits):
            // never leave a GRID preview behind.
            grid_leave(hwnd);
            uia::on_destroy(hwnd);
            if let Some(panel) = PANELS.with(|p| p.borrow_mut().remove(&key(hwnd))) {
                for e in panel.edits.values() {
                    uia::clear_native(*e);
                }
                delete_font(panel.font);
                for b in panel.brushes.into_values() {
                    let _ = DeleteObject(b);
                }
                tracing::info!("settings closed for container {}", panel.id);
            }
            LRESULT(0)
        }
        _ => DefWindowProcW(hwnd, msg, wparam, lparam),
    }
}

fn on_edit_changed(hwnd: HWND, id: WidgetId, edit: HWND) {
    let text = get_text(edit);
    match id {
        WidgetId::TitleInput => {
            with_panel(hwnd, |p| p.model.title = text);
            commit(hwnd);
        }
        WidgetId::HexInput => {
            // Only complete colours (#RRGGBB / #RGB) are applied.
            let t = text.trim();
            let digits = t.trim_start_matches('#');
            if (digits.len() == 6 || digits.len() == 3) && !t.contains(',') {
                if let Some(c) = Rgb::parse(t) {
                    set_color(hwnd, c, ColorSource::Hex);
                }
            }
        }
        WidgetId::RedInput | WidgetId::GreenInput | WidgetId::BlueInput => {
            let Ok(v) = text.trim().parse::<u8>() else {
                return;
            };
            let Some(mut c) = with_panel(hwnd, |p| p.model.color(p.target)) else {
                return;
            };
            match id {
                WidgetId::RedInput => c.0 = v,
                WidgetId::GreenInput => c.1 = v,
                _ => c.2 = v,
            }
            set_color(hwnd, c, ColorSource::Rgb);
        }
        _ => {}
    }
}

// --- automation (tests without mouse/keyboard simulation) ----------------------

fn widget_by_name(l: &Layout, name: &str) -> Option<WidgetId> {
    let wanted = name.to_ascii_lowercase();
    l.widgets
        .iter()
        .map(|w| w.id)
        .find(|id| format!("{id:?}").to_ascii_lowercase() == wanted)
}

/// Centre of a widget or of one of its parts, in client pixels.
fn target_point(l: &Layout, s: Scale, id: WidgetId, part: Option<usize>) -> Option<(f32, f32)> {
    let w = l.widget(id)?;
    let r = match (id, part) {
        (WidgetId::Theme, Some(i)) => segmented::segment_rect(w.rect, 3, i),
        (WidgetId::ColorTarget, Some(i)) => segmented::segment_rect(w.rect, 4, i),
        (WidgetId::ResizeMode, Some(i)) => segmented::segment_rect(w.rect, 2, i),
        (WidgetId::Presets, Some(i)) => {
            *color_picker::preset_rects(w.rect, PRESET_COLUMNS, s.factor()).get(i)?
        }
        (WidgetId::Grid, Some(i)) => {
            let (c, r) = cell_of(i);
            grid_cell_rect(w.rect, s.factor(), c, r)
        }
        (WidgetId::Toggle(_), _) => w.aux.unwrap_or(w.rect),
        _ => w.rect,
    };
    Some(r.center())
}

fn send_mouse(hwnd: HWND, msg: u32, x: f32, y: f32) {
    let lp = ((y as i32 & 0xFFFF) << 16) | (x as i32 & 0xFFFF);
    unsafe {
        SendMessageW(hwnd, msg, WPARAM(0), LPARAM(lp as isize));
    }
}

fn key_by_name(name: &str) -> Option<Keys> {
    let (shift, rest) = match name.strip_prefix("shift-") {
        Some(r) => (true, r),
        None => (false, name),
    };
    let (ctrl, rest) = match rest.strip_prefix("ctrl-") {
        Some(r) => (true, r),
        None => (false, rest),
    };
    let vk = match rest {
        "tab" => VK_TAB,
        "esc" | "escape" => VK_ESCAPE,
        "enter" => VK_RETURN,
        "space" => VK_SPACE,
        "left" => VK_LEFT,
        "right" => VK_RIGHT,
        "up" => VK_UP,
        "down" => VK_DOWN,
        "home" => VK_HOME,
        "end" => VK_END,
        "pgup" => VK_PRIOR,
        "pgdn" => VK_NEXT,
        _ => return None,
    };
    Some(Keys { vk, shift, ctrl })
}

/// `panel <id>`, `panel-section|panel-tab <id> <0-3>`, `panel-shot <id> <bmp>`,
/// `panel-title <id> <text>`, `panel-hex <id> <0-3> <colour>`,
/// `panel-rgb <id> <r|g|b> <value>`, `panel-slider <id> <0-6> <value>`,
/// `panel-auto <id> <0|1>`, `panel-target <id> <0-3>`,
/// `panel-click <id> <Widget> [part]`, `panel-hover <id> <Widget> [part]`,
/// `panel-leave <id>`, `panel-drag <id> <Widget> <fx> <fy>`,
/// `panel-key <id> <key>`, `panel-state <id>`,
/// `panel-reset|panel-cancel|panel-close <id>`, `panel-list`.
/// Clicks and drags go through the real mouse handlers (`SendMessage`);
/// keys through the same handler as the message loop.
pub fn automation(cmd: &str, args: &[&str], rest: &str) -> std::result::Result<String, String> {
    let num = |i: usize| args.get(i).and_then(|s| s.parse::<usize>().ok());
    if cmd == "panel-list" {
        let mut out = String::new();
        for hwnd in open_windows() {
            let r = window_rect(hwnd);
            if let Some((id, section)) = with_panel(hwnd, |p| (p.id, p.section)) {
                out.push_str(&format!(
                    "panel container={id} hwnd={} section={section:?} rect={},{},{},{}\n",
                    hwnd.0 as isize,
                    r.left,
                    r.top,
                    r.right - r.left,
                    r.bottom - r.top
                ));
            }
        }
        return Ok(out);
    }
    let id = args
        .first()
        .and_then(|s| s.parse::<ContainerId>().ok())
        .ok_or("missing container id")?;
    if cmd == "panel" {
        open_with(id, false);
        return panel_hwnd(id)
            .map(|h| format!("panel hwnd={}", h.0 as isize))
            .ok_or_else(|| "not opened".into());
    }
    let hwnd = panel_hwnd(id).ok_or("no panel open for this container")?;
    let (l, s) = current_layout(hwnd).ok_or("busy")?;
    match cmd {
        "panel-tab" | "panel-section" => {
            let i = num(1).filter(|p| *p < 4).ok_or("section 0-3")?;
            set_section(hwnd, Section::ALL[i]);
            Ok(format!("{:?}", Section::ALL[i]))
        }
        "panel-shot" => {
            let path = rest.split_once(' ').map(|x| x.1).unwrap_or_default();
            shot(hwnd, path)
        }
        "panel-shot-dpi" => {
            // Off-screen rendering at another DPI: the window size is scaled
            // from its current one. Native fields are not part of it.
            let dpi: u32 = args.get(1).and_then(|s| s.parse().ok()).ok_or("dpi")?;
            let path = rest.splitn(3, ' ').nth(2).unwrap_or_default().trim();
            let cur = scale_of(hwnd);
            let (cw, ch) = client_size(hwnd);
            let k = dpi as f32 / cur.factor() / 96.0;
            let (w, h) = ((cw as f32 * k).round() as i32, (ch as f32 * k).round() as i32);
            let pixels = draw_panel(hwnd, w, h, Scale::new(dpi), |s| s.pixels().to_vec())
                .ok_or("no graphics")?;
            crate::app::automation::write_bmp(path, w, h, &pixels)?;
            unsafe {
                let _ = InvalidateRect(hwnd, None, false);
            }
            Ok(format!("panel {w}x{h} @{dpi} -> {path}"))
        }
        "panel-title" => {
            let text = rest.split_once(' ').map(|x| x.1).unwrap_or_default();
            set_text(
                edit_hwnd(hwnd, WidgetId::TitleInput).ok_or("no title field")?,
                text,
            );
            Ok("ok".into())
        }
        "panel-target" => {
            let i = num(1).filter(|i| *i < 4).ok_or("target 0-3")?;
            set_target(hwnd, ColorTarget::ALL[i]);
            Ok("ok".into())
        }
        "panel-hex" => {
            let i = num(1).filter(|i| *i < 4).ok_or("color 0-3")?;
            set_target(hwnd, ColorTarget::ALL[i]);
            let text = rest.splitn(3, ' ').nth(2).unwrap_or_default();
            set_text(
                edit_hwnd(hwnd, WidgetId::HexInput).ok_or("no hex field")?,
                text,
            );
            Ok("ok".into())
        }
        "panel-rgb" => {
            let field = match args.get(1).copied() {
                Some("r") => WidgetId::RedInput,
                Some("g") => WidgetId::GreenInput,
                Some("b") => WidgetId::BlueInput,
                _ => return Err("r|g|b".into()),
            };
            let text = args.get(2).copied().unwrap_or_default();
            set_text(edit_hwnd(hwnd, field).ok_or("no field")?, text);
            Ok("ok".into())
        }
        "panel-slider" => {
            let i = num(1).filter(|i| *i < SliderId::ALL.len()).ok_or("slider 0-6")?;
            let v = num(2).ok_or("value")? as u16;
            let sid = SliderId::ALL[i];
            set_slider(hwnd, sid, v);
            Ok(with_panel(hwnd, |p| render::slider_text(sid, &p.model)).unwrap_or_default())
        }
        "panel-auto" => {
            set_auto_resize(hwnd, num(1) == Some(1));
            Ok("ok".into())
        }
        "panel-click" | "panel-hover" => {
            let name = args.get(1).copied().ok_or("widget name")?;
            let wid = widget_by_name(&l, name).ok_or_else(|| format!("no widget {name:?} here"))?;
            let (x, y) = target_point(&l, s, wid, num(2)).ok_or("no such part")?;
            send_mouse(hwnd, WM_MOUSEMOVE, x, y);
            if cmd == "panel-click" {
                send_mouse(hwnd, WM_LBUTTONDOWN, x, y);
                send_mouse(hwnd, WM_LBUTTONUP, x, y);
            }
            // Read back before the queued WM_MOUSELEAVE (the real cursor is
            // elsewhere during automation) resets the hover state.
            // The panel may be gone (Done, Cancel, Close).
            let after = with_panel(hwnd, |p| {
                format!(" hover={:?} preview={}", p.hover, p.grid.preview())
            })
            .unwrap_or_else(|| " (panel closed)".into());
            Ok(format!("{wid:?} at {x:.0},{y:.0}{after}"))
        }
        "panel-drag" => {
            let name = args.get(1).copied().ok_or("widget name")?;
            let wid = widget_by_name(&l, name).ok_or_else(|| format!("no widget {name:?} here"))?;
            let w = l.widget(wid).ok_or("no widget")?;
            let fx: f32 = args.get(2).and_then(|v| v.parse().ok()).ok_or("fx")?;
            let fy: f32 = args.get(3).and_then(|v| v.parse().ok()).ok_or("fy")?;
            let (cx, cy) = w.rect.center();
            let x = w.rect.left + fx * w.rect.width();
            let y = w.rect.top + fy * w.rect.height();
            send_mouse(hwnd, WM_MOUSEMOVE, cx, cy);
            send_mouse(hwnd, WM_LBUTTONDOWN, cx, cy);
            send_mouse(hwnd, WM_MOUSEMOVE, x, y);
            send_mouse(hwnd, WM_LBUTTONUP, x, y);
            Ok(format!("{wid:?} dragged to {x:.0},{y:.0}"))
        }
        "panel-leave" => {
            on_mouse_leave(hwnd);
            Ok("ok".into())
        }
        "panel-key" => {
            let k = args
                .get(1)
                .and_then(|n| key_by_name(n))
                .ok_or("key: tab|shift-tab|ctrl-tab|esc|enter|space|left|right|up|down|home|end|pgup|pgdn")?;
            let in_edit = with_panel(hwnd, |p| p.edit_focus.is_some()).unwrap_or(false);
            let used = if in_edit {
                key_from_edit(hwnd, k)
            } else {
                on_key(hwnd, k)
            };
            Ok(format!("used={used}"))
        }
        "panel-state" => Ok(with_panel(hwnd, |p| {
            format!(
                "section={:?} focus={:?} edit={:?} target={:?} title={:?} bg={} title_color={} opacity={} border={} radius={} shadow={} show_title={} grid={} auto={} icon={} spx={} spy={} pad={} labels={} locked={} minimized={} preview={} theme={:?}",
                p.section,
                p.focus,
                p.edit_focus,
                p.target,
                p.model.title,
                p.model.style.background,
                p.model.style.title_color,
                p.model.style.background_opacity,
                p.model.style.border_width,
                p.model.style.corner_radius,
                p.model.style.shadow,
                p.model.style.show_title,
                p.model.grid.size(),
                p.model.grid.auto_resize,
                p.model.grid.icon_size(),
                p.model.grid.spacing_x,
                p.model.grid.spacing_y,
                p.model.grid.padding,
                p.model.grid.show_labels,
                p.model.locked,
                p.model.minimized,
                p.grid.preview(),
                theme::current().kind,
            )
        })
        .unwrap_or_default()),
        "panel-reset" => {
            reset(hwnd, false);
            Ok("ok".into())
        }
        "panel-cancel" => {
            cancel(hwnd);
            Ok("ok".into())
        }
        "panel-close" => {
            done(hwnd);
            Ok("ok".into())
        }
        _ => Err(format!("unknown command {cmd:?}")),
    }
}

fn window_rect(hwnd: HWND) -> RECT {
    let mut r = RECT::default();
    unsafe {
        let _ = GetWindowRect(hwnd, &mut r);
    }
    r
}

/// Capture the window with PrintWindow (works even when covered).
pub(crate) fn shot(hwnd: HWND, path: &str) -> std::result::Result<String, String> {
    use windows::Win32::Graphics::Gdi::{
        CreateCompatibleDC, CreateDIBSection, DeleteDC, SelectObject, BITMAPINFO, BITMAPINFOHEADER,
        DIB_RGB_COLORS,
    };
    use windows::Win32::Storage::Xps::{PrintWindow, PRINT_WINDOW_FLAGS};
    let r = window_rect(hwnd);
    let (w, h) = (r.right - r.left, r.bottom - r.top);
    if w <= 0 || h <= 0 {
        return Err("empty window".into());
    }
    unsafe {
        let dc = CreateCompatibleDC(None);
        let bmi = BITMAPINFO {
            bmiHeader: BITMAPINFOHEADER {
                biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
                biWidth: w,
                biHeight: -h,
                biPlanes: 1,
                biBitCount: 32,
                ..Default::default()
            },
            ..Default::default()
        };
        let mut bits: *mut std::ffi::c_void = std::ptr::null_mut();
        let bmp = CreateDIBSection(dc, &bmi, DIB_RGB_COLORS, &mut bits, None, 0)
            .map_err(|e| e.to_string())?;
        let old = SelectObject(dc, bmp);
        // PW_RENDERFULLCONTENT = 2
        let ok = PrintWindow(hwnd, dc, PRINT_WINDOW_FLAGS(2)).as_bool();
        let mut px = std::slice::from_raw_parts(bits as *const u8, (w * h * 4) as usize).to_vec();
        SelectObject(dc, old);
        let _ = DeleteObject(bmp);
        let _ = DeleteDC(dc);
        if !ok {
            return Err("PrintWindow failed".into());
        }
        for p in px.as_chunks_mut::<4>().0 {
            p[3] = 255;
        }
        crate::app::automation::write_bmp(path, w, h, &px)?;
    }
    Ok(format!("panel {w}x{h} -> {path}"))
}
