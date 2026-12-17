//! Per-container settings panel: General / Appearance / Layout.
//!
//! Native Win32 controls (Common Controls v6). Every change is applied to the
//! container immediately; "Annuler" restores the state captured at opening,
//! "Réinitialiser" restores default appearance and layout, "Fermer" keeps the
//! changes. The panel takes the focus so text input, keyboard shortcuts and
//! the Windows emoji panel (Win + .) work; containers keep their no-focus
//! behaviour.

use std::cell::{Cell, RefCell};
use std::collections::HashMap;

use windows::core::{w, Result, HSTRING, PCWSTR, PWSTR};
use windows::Win32::Foundation::{COLORREF, HINSTANCE, HWND, LPARAM, LRESULT, RECT, WPARAM};
use windows::Win32::Graphics::Gdi::{
    CreateSolidBrush, DeleteObject, FillRect, FrameRect, GetSysColorBrush, InvalidateRect,
    SetBkMode, COLOR_WINDOW, HDC, HFONT, TRANSPARENT,
};
use windows::Win32::UI::Controls::Dialogs::{ChooseColorW, CC_FULLOPEN, CC_RGBINIT, CHOOSECOLORW};
use windows::Win32::UI::Controls::{
    DRAWITEMSTRUCT, NMHDR, TBM_SETPAGESIZE, TBM_SETPOS, TBM_SETRANGE, TBS_HORZ, TBS_NOTICKS,
    TCIF_TEXT, TCITEMW, TCM_GETCURSEL, TCM_INSERTITEMW, TCN_SELCHANGE, TRACKBAR_CLASSW, WC_BUTTONW,
    WC_EDITW, WC_STATICW, WC_TABCONTROLW,
};
use windows::Win32::UI::HiDpi::{AdjustWindowRectExForDpi, GetDpiForWindow};
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, DestroyWindow, GetWindowRect, LoadCursorW, RegisterClassExW,
    SendMessageW, SetForegroundWindow, SetWindowPos, ShowWindow, BM_GETCHECK, BM_SETCHECK,
    BN_CLICKED, BS_AUTOCHECKBOX, BS_AUTORADIOBUTTON, BS_OWNERDRAW, BS_PUSHBUTTON, EN_CHANGE,
    ES_AUTOHSCROLL, HICON, HWND_BOTTOM, IDC_ARROW, SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOSIZE,
    SWP_NOZORDER, SW_HIDE, SW_SHOW, WM_CLOSE, WM_COMMAND, WM_CTLCOLORBTN, WM_CTLCOLORSTATIC,
    WM_DESTROY, WM_DPICHANGED, WM_DRAWITEM, WM_HSCROLL, WM_NOTIFY, WM_USER, WNDCLASSEXW,
    WS_CAPTION, WS_CLIPCHILDREN, WS_CLIPSIBLINGS, WS_EX_CONTROLPARENT, WS_EX_TOOLWINDOW, WS_GROUP,
    WS_POPUP, WS_SYSMENU,
};

use super::{control, delete_font, get_text, set_font, set_text, ui_font};
use crate::app;
use crate::container::grid::{GridConfig, MAX_ICON_SIZE, MAX_SPACING, MIN_ICON_SIZE};
use crate::container::model::{Container, ContainerId};
use crate::container::style::{Rgb, Style, MAX_BORDER_WIDTH, MAX_CORNER_RADIUS};
use crate::desktop::monitors;

const CLASS: PCWSTR = w!("NEST.Settings");
const TBM_GETPOS: u32 = WM_USER;
const EM_LIMITTEXT: u32 = 0x00C5;
const IDOK: u16 = 1;
const IDCANCEL: u16 = 2;

// Control ids.
const ID_TAB: u16 = 100;
const ID_TITLE_LABEL: u16 = 110;
const ID_TITLE: u16 = 111;
const ID_EMOJI_HINT: u16 = 112;
const ID_SHOW_TITLE: u16 = 113;
const ID_LOCK: u16 = 114;
const ID_COLOR_LABEL: u16 = 120; // +0..4
const ID_SWATCH: u16 = 130; // +0..4
const ID_HEX: u16 = 140; // +0..4
const ID_SHADOW: u16 = 159;
const ID_GRID_LABEL: u16 = 160;
const ID_GRID_BTN: u16 = 161;
const ID_AUTO: u16 = 162;
const ID_FIXED: u16 = 163;
const ID_LABELS: u16 = 176;
const ID_RESET: u16 = 190;
const ID_COLOR_HINT: u16 = 191;

const COLOR_NAMES: [&str; 4] = ["Fond", "Titre", "Texte", "Bordure"];

/// Sliders: (label id, trackbar id, value id, label, min, max, unit, page).
struct SliderDef {
    label: u16,
    track: u16,
    value: u16,
    text: &'static str,
    min: u16,
    max: u16,
    unit: &'static str,
    page: usize,
}

const SLIDERS: [SliderDef; 7] = [
    SliderDef {
        label: 150,
        track: 151,
        value: 152,
        text: "Opacité du fond",
        min: 0,
        max: 100,
        unit: " %",
        page: 1,
    },
    SliderDef {
        label: 153,
        track: 154,
        value: 155,
        text: "Bordure",
        min: 0,
        max: MAX_BORDER_WIDTH as u16,
        unit: " px",
        page: 1,
    },
    SliderDef {
        label: 156,
        track: 157,
        value: 158,
        text: "Coins arrondis",
        min: 0,
        max: MAX_CORNER_RADIUS as u16,
        unit: " px",
        page: 1,
    },
    SliderDef {
        label: 164,
        track: 165,
        value: 166,
        text: "Taille des icônes",
        min: MIN_ICON_SIZE,
        max: MAX_ICON_SIZE,
        unit: " px",
        page: 2,
    },
    SliderDef {
        label: 167,
        track: 168,
        value: 169,
        text: "Espacement horizontal",
        min: 0,
        max: MAX_SPACING,
        unit: " px",
        page: 2,
    },
    SliderDef {
        label: 170,
        track: 171,
        value: 172,
        text: "Espacement vertical",
        min: 0,
        max: MAX_SPACING,
        unit: " px",
        page: 2,
    },
    SliderDef {
        label: 173,
        track: 174,
        value: 175,
        text: "Marges internes",
        min: 0,
        max: MAX_SPACING,
        unit: " px",
        page: 2,
    },
];
const S_OPACITY: usize = 0;
const S_BORDER: usize = 1;
const S_RADIUS: usize = 2;
const S_ICON: usize = 3;
const S_SPX: usize = 4;
const S_SPY: usize = 5;
const S_PAD: usize = 6;

const CLIENT_W: i32 = 440;
const CLIENT_H: i32 = 436;

/// State captured when the panel opened ("Annuler").
#[derive(Clone)]
struct Snapshot {
    title: String,
    style: Style,
    grid: GridConfig,
    locked: bool,
}

struct Panel {
    id: ContainerId,
    font: HFONT,
    snapshot: Snapshot,
    colors: [Rgb; 4],
    /// (control id, page, x, y, w, h) in logical pixels; page 3 = always.
    layout: Vec<(u16, usize, i32, i32, i32, i32)>,
    page: usize,
}

thread_local! {
    static PANELS: RefCell<HashMap<isize, Panel>> = RefCell::new(HashMap::new());
    /// Set while controls are filled programmatically (ignore notifications).
    static LOADING: Cell<bool> = const { Cell::new(false) };
    static CUSTOM_COLORS: RefCell<[COLORREF; 16]> = const { RefCell::new([COLORREF(0x00FF_FFFF); 16]) };
}

pub fn register_class(instance: HINSTANCE, big: HICON, small: HICON) -> Result<()> {
    let class = WNDCLASSEXW {
        cbSize: std::mem::size_of::<WNDCLASSEXW>() as u32,
        lpfnWndProc: Some(wndproc),
        hInstance: instance,
        hIcon: big,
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

pub fn open_windows() -> Vec<HWND> {
    PANELS.with(|p| p.borrow().keys().map(|h| HWND(*h as *mut _)).collect())
}

fn panel_hwnd(id: ContainerId) -> Option<HWND> {
    PANELS.with(|p| {
        p.borrow()
            .iter()
            .find(|(_, panel)| panel.id == id)
            .map(|(h, _)| HWND(*h as *mut _))
    })
}

fn item(hwnd: HWND, id: u16) -> HWND {
    unsafe {
        windows::Win32::UI::WindowsAndMessaging::GetDlgItem(hwnd, i32::from(id)).unwrap_or_default()
    }
}

/// Open (or focus) the settings panel of a container.
pub fn open(id: ContainerId) {
    open_with(id, true);
}

/// `activate = false` is used by the automation tests: the panel is shown
/// without taking the foreground from the user's current window.
fn open_with(id: ContainerId, activate: bool) {
    if let Some(hwnd) = panel_hwnd(id) {
        if !activate {
            return;
        }
        unsafe {
            let _ = SetForegroundWindow(hwnd);
        }
        return;
    }
    let Some(c) = app::container(id) else { return };
    let title = format!("Paramètres — {}", c.title);
    let style = WS_POPUP | WS_CAPTION | WS_SYSMENU | WS_CLIPCHILDREN;
    let ex = WS_EX_TOOLWINDOW | WS_EX_CONTROLPARENT;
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
    let panel = Panel {
        id,
        font: ui_font(dpi),
        snapshot: Snapshot {
            title: c.title.clone(),
            style: c.style,
            grid: c.grid,
            locked: c.locked,
        },
        colors: [
            c.style.background,
            c.style.title_color,
            c.style.text_color,
            c.style.border_color,
        ],
        layout: Vec::new(),
        page: 0,
    };
    PANELS.with(|p| p.borrow_mut().insert(hwnd.0 as isize, panel));
    build(hwnd);
    load(hwnd, &c);
    position(hwnd, &c, dpi);
    show_page(hwnd, 0);
    unsafe {
        if activate {
            let _ = ShowWindow(hwnd, SW_SHOW);
            let _ = SetForegroundWindow(hwnd);
            let _ = windows::Win32::UI::Input::KeyboardAndMouse::SetFocus(item(hwnd, ID_TITLE));
        } else {
            let _ = ShowWindow(
                hwnd,
                windows::Win32::UI::WindowsAndMessaging::SW_SHOWNOACTIVATE,
            );
        }
    }
    tracing::info!("settings opened for container {id}");
}

/// Refresh the panel of a container (e.g. after the GRID picker committed).
pub fn refresh(id: ContainerId) {
    if let (Some(hwnd), Some(c)) = (panel_hwnd(id), app::container(id)) {
        load(hwnd, &c);
    }
}

/// Close the panel of a deleted container.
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

// --- construction -------------------------------------------------------------

fn build(hwnd: HWND) {
    let mut layout: Vec<(u16, usize, i32, i32, i32, i32)> = Vec::new();
    let mut add =
        |id: u16, page: usize, x: i32, y: i32, w: i32, h: i32| layout.push((id, page, x, y, w, h));

    // Tab strip (header only; pages are plain controls on the window).
    let tab = control(hwnd, WC_TABCONTROLW, "", WS_CLIPSIBLINGS.0, ID_TAB, true);
    for (i, name) in ["Général", "Apparence", "Disposition"].iter().enumerate() {
        let mut text: Vec<u16> = name.encode_utf16().chain(Some(0)).collect();
        let tci = TCITEMW {
            mask: TCIF_TEXT,
            pszText: PWSTR(text.as_mut_ptr()),
            ..Default::default()
        };
        unsafe {
            SendMessageW(
                tab,
                TCM_INSERTITEMW,
                WPARAM(i),
                LPARAM(&tci as *const _ as isize),
            );
        }
    }
    add(ID_TAB, 3, 12, 10, CLIENT_W - 24, 28);

    // General.
    control(
        hwnd,
        WC_STATICW,
        "Titre (emojis : Win + .)",
        0,
        ID_TITLE_LABEL,
        false,
    );
    add(ID_TITLE_LABEL, 0, 20, 56, 400, 20);
    let title = control(
        hwnd,
        WC_EDITW,
        "",
        ES_AUTOHSCROLL as u32 | 0x0080_0000,
        ID_TITLE,
        true,
    ); // WS_BORDER
    unsafe {
        SendMessageW(title, EM_LIMITTEXT, WPARAM(120), LPARAM(0));
    }
    add(ID_TITLE, 0, 20, 78, 400, 26);
    control(
        hwnd,
        WC_STATICW,
        "Exemples : 🎮 Gaming · 💻 Développement · 🚀 Projets",
        0,
        ID_EMOJI_HINT,
        false,
    );
    add(ID_EMOJI_HINT, 0, 20, 110, 400, 20);
    control(
        hwnd,
        WC_BUTTONW,
        "Afficher le titre",
        BS_AUTOCHECKBOX as u32,
        ID_SHOW_TITLE,
        true,
    );
    add(ID_SHOW_TITLE, 0, 20, 144, 400, 24);
    control(
        hwnd,
        WC_BUTTONW,
        "Verrouiller la position et la taille",
        BS_AUTOCHECKBOX as u32,
        ID_LOCK,
        true,
    );
    add(ID_LOCK, 0, 20, 172, 400, 24);

    // Appearance: colours.
    for (i, name) in COLOR_NAMES.iter().enumerate() {
        let i16_ = i as u16;
        let y = 54 + i as i32 * 34;
        control(
            hwnd,
            WC_STATICW,
            &format!("Couleur {}", name.to_lowercase()),
            0,
            ID_COLOR_LABEL + i16_,
            false,
        );
        add(ID_COLOR_LABEL + i16_, 1, 20, y + 4, 140, 20);
        control(
            hwnd,
            WC_BUTTONW,
            "",
            BS_OWNERDRAW as u32,
            ID_SWATCH + i16_,
            true,
        );
        add(ID_SWATCH + i16_, 1, 166, y, 40, 26);
        control(
            hwnd,
            WC_EDITW,
            "",
            ES_AUTOHSCROLL as u32 | 0x0080_0000,
            ID_HEX + i16_,
            true,
        );
        add(ID_HEX + i16_, 1, 214, y, 130, 26);
    }
    control(
        hwnd,
        WC_STATICW,
        "HEX (#2F8FFF) ou RGB (47, 143, 255)",
        0,
        ID_COLOR_HINT,
        false,
    );
    add(ID_COLOR_HINT, 1, 20, 190, 400, 20);

    // Sliders (appearance and layout).
    let mut y_page = [0, 222, 166];
    for s in &SLIDERS {
        let y = y_page[s.page];
        y_page[s.page] += 36;
        control(hwnd, WC_STATICW, s.text, 0, s.label, false);
        add(s.label, s.page, 20, y + 4, 150, 20);
        let track = control(
            hwnd,
            TRACKBAR_CLASSW,
            "",
            TBS_HORZ | TBS_NOTICKS,
            s.track,
            true,
        );
        unsafe {
            SendMessageW(
                track,
                TBM_SETRANGE,
                WPARAM(1),
                LPARAM((i32::from(s.min) | i32::from(s.max) << 16) as isize),
            );
            SendMessageW(track, TBM_SETPAGESIZE, WPARAM(0), LPARAM(4));
        }
        add(s.track, s.page, 172, y, 190, 28);
        control(hwnd, WC_STATICW, "", 0, s.value, false);
        add(s.value, s.page, 368, y + 4, 60, 20);
    }
    control(
        hwnd,
        WC_BUTTONW,
        "Ombre",
        BS_AUTOCHECKBOX as u32,
        ID_SHADOW,
        true,
    );
    add(ID_SHADOW, 1, 20, y_page[1] + 2, 200, 24);

    // Layout.
    control(
        hwnd,
        WC_STATICW,
        "GRID (colonnes × lignes)",
        0,
        ID_GRID_LABEL,
        false,
    );
    add(ID_GRID_LABEL, 2, 20, 58, 170, 20);
    control(
        hwnd,
        WC_BUTTONW,
        "",
        BS_PUSHBUTTON as u32,
        ID_GRID_BTN,
        true,
    );
    add(ID_GRID_BTN, 2, 196, 52, 224, 30);
    control(
        hwnd,
        WC_BUTTONW,
        "Auto Resize (taille suit la grille)",
        BS_AUTORADIOBUTTON as u32 | WS_GROUP.0,
        ID_AUTO,
        true,
    );
    add(ID_AUTO, 2, 20, 96, 400, 24);
    control(
        hwnd,
        WC_BUTTONW,
        "Fixed Size (taille conservée, défilement)",
        BS_AUTORADIOBUTTON as u32,
        ID_FIXED,
        false,
    );
    add(ID_FIXED, 2, 20, 124, 400, 24);
    control(
        hwnd,
        WC_BUTTONW,
        "Afficher le nom des applications",
        BS_AUTOCHECKBOX as u32 | WS_GROUP.0,
        ID_LABELS,
        true,
    );
    add(ID_LABELS, 2, 20, y_page[2] + 2, 400, 24);

    // Buttons (all pages).
    control(
        hwnd,
        WC_BUTTONW,
        "Réinitialiser",
        BS_PUSHBUTTON as u32 | WS_GROUP.0,
        ID_RESET,
        true,
    );
    add(ID_RESET, 3, 20, CLIENT_H - 44, 110, 30);
    control(
        hwnd,
        WC_BUTTONW,
        "Annuler",
        BS_PUSHBUTTON as u32,
        IDCANCEL,
        true,
    );
    add(IDCANCEL, 3, CLIENT_W - 220, CLIENT_H - 44, 96, 30);
    control(
        hwnd,
        WC_BUTTONW,
        "Fermer",
        BS_PUSHBUTTON as u32 | 1,
        IDOK,
        true,
    ); // BS_DEFPUSHBUTTON
    add(IDOK, 3, CLIENT_W - 116, CLIENT_H - 44, 96, 30);

    unsafe {
        let _ = SetWindowPos(
            tab,
            HWND_BOTTOM,
            0,
            0,
            0,
            0,
            SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE,
        );
    }
    PANELS.with(|p| {
        if let Some(panel) = p.borrow_mut().get_mut(&(hwnd.0 as isize)) {
            panel.layout = layout;
        }
    });
    apply_layout(hwnd);
}

/// Position and size every control for the window's current DPI.
fn apply_layout(hwnd: HWND) {
    let dpi = unsafe { GetDpiForWindow(hwnd) };
    let s = |v: i32| (v * dpi as i32 + 48) / 96;
    let (layout, font) = PANELS.with(|p| {
        p.borrow()
            .get(&(hwnd.0 as isize))
            .map(|panel| (panel.layout.clone(), panel.font))
            .unwrap_or_default()
    });
    for (id, _, x, y, w, h) in layout {
        let ctl = item(hwnd, id);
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
}

/// Size the window for its DPI and place it next to the container.
fn position(hwnd: HWND, c: &Container, dpi: u32) {
    let s = |v: i32| (v * dpi as i32 + 48) / 96;
    let mut r = RECT {
        left: 0,
        top: 0,
        right: s(CLIENT_W),
        bottom: s(CLIENT_H),
    };
    unsafe {
        let _ = AdjustWindowRectExForDpi(
            &mut r,
            WS_POPUP | WS_CAPTION | WS_SYSMENU,
            false,
            WS_EX_TOOLWINDOW | WS_EX_CONTROLPARENT,
            dpi,
        );
    }
    let (w, h) = (r.right - r.left, r.bottom - r.top);
    let areas = monitors::work_areas();
    let center = (c.rect.x + c.rect.width / 2, c.rect.y + c.rect.height / 2);
    let work = areas
        .iter()
        .map(|a| a.work)
        .find(|wk| {
            center.0 >= wk.x && center.0 < wk.right() && center.1 >= wk.y && center.1 < wk.bottom()
        })
        .or_else(|| areas.iter().find(|a| a.primary).map(|a| a.work))
        .unwrap_or(crate::container::model::Rect::new(0, 0, 1280, 720));
    let gap = s(12);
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

fn show_page(hwnd: HWND, page: usize) {
    let layout = PANELS.with(|p| {
        let mut panels = p.borrow_mut();
        let panel = panels.get_mut(&(hwnd.0 as isize))?;
        panel.page = page;
        Some(panel.layout.clone())
    });
    for (id, p, ..) in layout.unwrap_or_default() {
        if p == 3 {
            continue;
        }
        unsafe {
            let _ = ShowWindow(item(hwnd, id), if p == page { SW_SHOW } else { SW_HIDE });
        }
    }
}

// --- load / read / apply ----------------------------------------------------

fn set_check(hwnd: HWND, id: u16, on: bool) {
    unsafe {
        SendMessageW(
            item(hwnd, id),
            BM_SETCHECK,
            WPARAM(usize::from(on)),
            LPARAM(0),
        );
    }
}

fn is_checked(hwnd: HWND, id: u16) -> bool {
    unsafe { SendMessageW(item(hwnd, id), BM_GETCHECK, WPARAM(0), LPARAM(0)).0 == 1 }
}

fn slider(hwnd: HWND, s: usize) -> u16 {
    unsafe {
        SendMessageW(
            item(hwnd, SLIDERS[s].track),
            TBM_GETPOS,
            WPARAM(0),
            LPARAM(0),
        )
        .0 as u16
    }
}

fn set_slider(hwnd: HWND, s: usize, v: u16) {
    unsafe {
        SendMessageW(
            item(hwnd, SLIDERS[s].track),
            TBM_SETPOS,
            WPARAM(1),
            LPARAM(v as isize),
        );
    }
    update_slider_label(hwnd, s);
}

fn update_slider_label(hwnd: HWND, s: usize) {
    let def = &SLIDERS[s];
    set_text(
        item(hwnd, def.value),
        &format!("{}{}", slider(hwnd, s), def.unit),
    );
}

fn load(hwnd: HWND, c: &Container) {
    LOADING.with(|l| l.set(true));
    PANELS.with(|p| {
        if let Some(panel) = p.borrow_mut().get_mut(&(hwnd.0 as isize)) {
            panel.colors = [
                c.style.background,
                c.style.title_color,
                c.style.text_color,
                c.style.border_color,
            ];
        }
    });
    set_text(item(hwnd, ID_TITLE), &c.title);
    set_check(hwnd, ID_SHOW_TITLE, c.style.show_title);
    set_check(hwnd, ID_LOCK, c.locked);
    let colors = [
        c.style.background,
        c.style.title_color,
        c.style.text_color,
        c.style.border_color,
    ];
    for (i, col) in colors.iter().enumerate() {
        set_text(item(hwnd, ID_HEX + i as u16), &col.to_hex());
        unsafe {
            let _ = InvalidateRect(item(hwnd, ID_SWATCH + i as u16), None, true);
        }
    }
    set_slider(hwnd, S_OPACITY, u16::from(c.style.background_opacity));
    set_slider(hwnd, S_BORDER, u16::from(c.style.border_width));
    set_slider(hwnd, S_RADIUS, u16::from(c.style.corner_radius));
    set_check(hwnd, ID_SHADOW, c.style.shadow);
    set_text(
        item(hwnd, ID_GRID_BTN),
        &format!(
            "{} — {} emplacements…",
            c.grid.size(),
            c.grid.size().capacity()
        ),
    );
    set_check(hwnd, ID_AUTO, c.grid.auto_resize);
    set_check(hwnd, ID_FIXED, !c.grid.auto_resize);
    set_slider(hwnd, S_ICON, c.grid.icon_size());
    set_slider(hwnd, S_SPX, c.grid.spacing_x);
    set_slider(hwnd, S_SPY, c.grid.spacing_y);
    set_slider(hwnd, S_PAD, c.grid.padding);
    set_check(hwnd, ID_LABELS, c.grid.show_labels);
    LOADING.with(|l| l.set(false));
}

/// Read every control and apply the result to the container (live).
fn apply(hwnd: HWND) {
    if LOADING.with(Cell::get) {
        return;
    }
    let Some((id, colors)) = PANELS.with(|p| {
        p.borrow()
            .get(&(hwnd.0 as isize))
            .map(|panel| (panel.id, panel.colors))
    }) else {
        return;
    };
    let title = get_text(item(hwnd, ID_TITLE));
    set_text(hwnd, &format!("Paramètres — {title}"));
    let show_title = is_checked(hwnd, ID_SHOW_TITLE);
    let locked = is_checked(hwnd, ID_LOCK);
    let style = Style {
        background: colors[0],
        title_color: colors[1],
        text_color: colors[2],
        border_color: colors[3],
        background_opacity: slider(hwnd, S_OPACITY) as u8,
        border_width: slider(hwnd, S_BORDER) as u8,
        corner_radius: slider(hwnd, S_RADIUS) as u8,
        shadow: is_checked(hwnd, ID_SHADOW),
        show_title,
    };
    let auto = is_checked(hwnd, ID_AUTO);
    let icon = slider(hwnd, S_ICON);
    let (spx, spy, pad) = (
        slider(hwnd, S_SPX),
        slider(hwnd, S_SPY),
        slider(hwnd, S_PAD),
    );
    let labels = is_checked(hwnd, ID_LABELS);
    app::update_container(id, |c| {
        c.title = title;
        c.locked = locked;
        c.style = style;
        c.grid.auto_resize = auto;
        let _ = c.grid.set_icon_size(icon);
        c.grid.spacing_x = spx;
        c.grid.spacing_y = spy;
        c.grid.padding = pad;
        c.grid.show_labels = labels;
    });
}

fn restore_snapshot(hwnd: HWND) {
    let Some((id, snap)) = PANELS.with(|p| {
        p.borrow()
            .get(&(hwnd.0 as isize))
            .map(|panel| (panel.id, panel.snapshot.clone()))
    }) else {
        return;
    };
    app::update_container(id, |c| {
        c.title = snap.title;
        c.style = snap.style;
        c.grid = snap.grid;
        c.locked = snap.locked;
    });
}

fn reset_defaults(hwnd: HWND) {
    let Some(id) = PANELS.with(|p| p.borrow().get(&(hwnd.0 as isize)).map(|panel| panel.id)) else {
        return;
    };
    app::update_container(id, |c| {
        c.style = Style::default();
        let size = c.grid.size();
        c.grid = GridConfig::default();
        c.grid.set_size(size);
    });
    if let Some(c) = app::container(id) {
        load(hwnd, &c);
    }
}

fn pick_color(hwnd: HWND, index: usize) {
    let Some(current) = PANELS.with(|p| {
        p.borrow()
            .get(&(hwnd.0 as isize))
            .map(|panel| panel.colors[index])
    }) else {
        return;
    };
    let chosen = CUSTOM_COLORS.with(|custom| {
        let mut custom = custom.borrow_mut();
        let mut cc = CHOOSECOLORW {
            lStructSize: std::mem::size_of::<CHOOSECOLORW>() as u32,
            hwndOwner: hwnd,
            rgbResult: COLORREF(current.to_colorref()),
            lpCustColors: custom.as_mut_ptr(),
            Flags: CC_RGBINIT | CC_FULLOPEN,
            ..Default::default()
        };
        unsafe { ChooseColorW(&mut cc).as_bool() }.then(|| Rgb::from_colorref(cc.rgbResult.0))
    });
    if let Some(rgb) = chosen {
        PANELS.with(|p| {
            if let Some(panel) = p.borrow_mut().get_mut(&(hwnd.0 as isize)) {
                panel.colors[index] = rgb;
            }
        });
        LOADING.with(|l| l.set(true));
        set_text(item(hwnd, ID_HEX + index as u16), &rgb.to_hex());
        LOADING.with(|l| l.set(false));
        unsafe {
            let _ = InvalidateRect(item(hwnd, ID_SWATCH + index as u16), None, true);
        }
        apply(hwnd);
    }
}

fn on_hex_changed(hwnd: HWND, index: usize) {
    if LOADING.with(Cell::get) {
        return;
    }
    let text = get_text(item(hwnd, ID_HEX + index as u16));
    if let Some(rgb) = Rgb::parse(&text) {
        PANELS.with(|p| {
            if let Some(panel) = p.borrow_mut().get_mut(&(hwnd.0 as isize)) {
                panel.colors[index] = rgb;
            }
        });
        unsafe {
            let _ = InvalidateRect(item(hwnd, ID_SWATCH + index as u16), None, true);
        }
        apply(hwnd);
    }
}

fn draw_swatch(hwnd: HWND, dis: &DRAWITEMSTRUCT) {
    let index = (dis.CtlID as u16).wrapping_sub(ID_SWATCH) as usize;
    let Some(color) = PANELS.with(|p| {
        p.borrow()
            .get(&(hwnd.0 as isize))
            .map(|panel| panel.colors[index.min(3)])
    }) else {
        return;
    };
    unsafe {
        let hdc: HDC = dis.hDC;
        let brush = CreateSolidBrush(COLORREF(color.to_colorref()));
        FillRect(hdc, &dis.rcItem, brush);
        let _ = DeleteObject(brush);
        let frame = CreateSolidBrush(COLORREF(0x0080_8080));
        FrameRect(hdc, &dis.rcItem, frame);
        let _ = DeleteObject(frame);
        if dis.itemState.0 & windows::Win32::UI::Controls::ODS_FOCUS.0 != 0 {
            let mut inner = dis.rcItem;
            inner.left += 3;
            inner.top += 3;
            inner.right -= 3;
            inner.bottom -= 3;
            let _ = windows::Win32::Graphics::Gdi::DrawFocusRect(hdc, &inner);
        }
    }
}

fn close(hwnd: HWND) {
    unsafe {
        let _ = DestroyWindow(hwnd);
    }
}

unsafe extern "system" fn wndproc(hwnd: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    match msg {
        WM_COMMAND => {
            let id = (wparam.0 & 0xFFFF) as u16;
            let code = ((wparam.0 >> 16) & 0xFFFF) as u32;
            match (id, code) {
                (ID_TITLE, EN_CHANGE) => apply(hwnd),
                (i, EN_CHANGE) if (ID_HEX..ID_HEX + 4).contains(&i) => {
                    on_hex_changed(hwnd, usize::from(i - ID_HEX))
                }
                (i, BN_CLICKED) if (ID_SWATCH..ID_SWATCH + 4).contains(&i) => {
                    pick_color(hwnd, usize::from(i - ID_SWATCH))
                }
                (
                    ID_SHOW_TITLE | ID_LOCK | ID_SHADOW | ID_AUTO | ID_FIXED | ID_LABELS,
                    BN_CLICKED,
                ) => apply(hwnd),
                (ID_GRID_BTN, BN_CLICKED) => {
                    if let Some(cid) =
                        PANELS.with(|p| p.borrow().get(&(hwnd.0 as isize)).map(|panel| panel.id))
                    {
                        super::picker::open(
                            cid,
                            Some(hwnd),
                            Some(window_rect(item(hwnd, ID_GRID_BTN))),
                        );
                    }
                }
                (ID_RESET, BN_CLICKED) => reset_defaults(hwnd),
                (IDCANCEL, _) => {
                    restore_snapshot(hwnd);
                    close(hwnd);
                }
                (IDOK, _) => close(hwnd),
                _ => {}
            }
            LRESULT(0)
        }
        WM_HSCROLL => {
            let track = HWND(lparam.0 as *mut _);
            if let Some(s) = SLIDERS.iter().position(|d| item(hwnd, d.track) == track) {
                update_slider_label(hwnd, s);
                apply(hwnd);
            }
            LRESULT(0)
        }
        WM_NOTIFY => {
            let hdr = &*(lparam.0 as *const NMHDR);
            if hdr.idFrom == usize::from(ID_TAB) && hdr.code == TCN_SELCHANGE {
                let page = SendMessageW(hdr.hwndFrom, TCM_GETCURSEL, WPARAM(0), LPARAM(0))
                    .0
                    .max(0) as usize;
                show_page(hwnd, page);
            }
            LRESULT(0)
        }
        WM_DRAWITEM => {
            draw_swatch(hwnd, &*(lparam.0 as *const DRAWITEMSTRUCT));
            LRESULT(1)
        }
        WM_CTLCOLORSTATIC | WM_CTLCOLORBTN => {
            // Controls sit on the window background (no tab page).
            SetBkMode(HDC(wparam.0 as *mut _), TRANSPARENT);
            LRESULT(GetSysColorBrush(COLOR_WINDOW).0 as isize)
        }
        WM_DPICHANGED => {
            let dpi = (wparam.0 & 0xFFFF) as u32;
            let suggested = &*(lparam.0 as *const RECT);
            let new_font = ui_font(dpi);
            let old = PANELS.with(|p| {
                p.borrow_mut()
                    .get_mut(&(hwnd.0 as isize))
                    .map(|panel| std::mem::replace(&mut panel.font, new_font))
            });
            apply_layout(hwnd);
            if let Some(old) = old {
                delete_font(old);
            }
            let _ = SetWindowPos(
                hwnd,
                None,
                suggested.left,
                suggested.top,
                suggested.right - suggested.left,
                suggested.bottom - suggested.top,
                SWP_NOZORDER | SWP_NOACTIVATE,
            );
            LRESULT(0)
        }
        WM_CLOSE => {
            close(hwnd);
            LRESULT(0)
        }
        WM_DESTROY => {
            if let Some(panel) = PANELS.with(|p| p.borrow_mut().remove(&(hwnd.0 as isize))) {
                delete_font(panel.font);
                tracing::info!("settings closed for container {}", panel.id);
            }
            LRESULT(0)
        }
        _ => DefWindowProcW(hwnd, msg, wparam, lparam),
    }
}

// --- automation (tests without mouse/keyboard simulation) ----------------------

/// `panel <id>`, `panel-tab <id> <0-2>`, `panel-shot <id> <path.bmp>`,
/// `panel-title <id> <text>`, `panel-hex <id> <0-3> <color>`,
/// `panel-slider <id> <0-6> <value>`, `panel-auto <id> <0|1>`,
/// `panel-reset|panel-cancel|panel-close <id>`, `panel-list`.
pub fn automation(cmd: &str, args: &[&str], rest: &str) -> std::result::Result<String, String> {
    let id = args.first().and_then(|s| s.parse::<ContainerId>().ok());
    let num = |i: usize| args.get(i).and_then(|s| s.parse::<usize>().ok());
    if cmd == "panel-list" {
        let mut out = String::new();
        PANELS.with(|p| {
            for (h, panel) in p.borrow().iter() {
                let r = window_rect(HWND(*h as *mut _));
                out.push_str(&format!(
                    "panel container={} hwnd={h} page={} rect={},{},{},{}\n",
                    panel.id,
                    panel.page,
                    r.left,
                    r.top,
                    r.right - r.left,
                    r.bottom - r.top
                ));
            }
        });
        return Ok(out);
    }
    let id = id.ok_or("missing container id")?;
    if cmd == "panel" {
        open_with(id, false);
        return panel_hwnd(id)
            .map(|h| format!("panel hwnd={}", h.0 as isize))
            .ok_or_else(|| "not opened".into());
    }
    let hwnd = panel_hwnd(id).ok_or("no panel open for this container")?;
    match cmd {
        "panel-tab" => {
            let page = num(1).filter(|p| *p < 3).ok_or("page 0-2")?;
            unsafe {
                SendMessageW(
                    item(hwnd, ID_TAB),
                    windows::Win32::UI::Controls::TCM_SETCURSEL,
                    WPARAM(page),
                    LPARAM(0),
                );
            }
            show_page(hwnd, page);
            Ok("ok".into())
        }
        "panel-shot" => {
            let path = rest.split_once(' ').map(|x| x.1).unwrap_or_default();
            shot(hwnd, path)
        }
        "panel-title" => {
            let text = rest.split_once(' ').map(|x| x.1).unwrap_or_default();
            set_text(item(hwnd, ID_TITLE), text); // EN_CHANGE → live apply
            Ok("ok".into())
        }
        "panel-hex" => {
            let index = num(1).filter(|i| *i < 4).ok_or("color 0-3")?;
            let text = rest.splitn(3, ' ').nth(2).unwrap_or_default();
            set_text(item(hwnd, ID_HEX + index as u16), text);
            Ok("ok".into())
        }
        "panel-slider" => {
            let s = num(1).filter(|i| *i < SLIDERS.len()).ok_or("slider 0-6")?;
            let v = num(2).ok_or("value")? as u16;
            set_slider(hwnd, s, v);
            apply(hwnd);
            Ok(format!("{}", slider(hwnd, s)))
        }
        "panel-auto" => {
            let on = num(1) == Some(1);
            set_check(hwnd, ID_AUTO, on);
            set_check(hwnd, ID_FIXED, !on);
            apply(hwnd);
            Ok("ok".into())
        }
        "panel-reset" => {
            reset_defaults(hwnd);
            Ok("ok".into())
        }
        "panel-cancel" => {
            restore_snapshot(hwnd);
            close(hwnd);
            Ok("ok".into())
        }
        "panel-close" => {
            close(hwnd);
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

/// Capture the panel with PrintWindow (works even when covered).
fn shot(hwnd: HWND, path: &str) -> std::result::Result<String, String> {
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
        for p in px.chunks_exact_mut(4) {
            p[3] = 255;
        }
        crate::app::automation::write_bmp(path, w, h, &px)?;
    }
    Ok(format!("panel {w}x{h} -> {path}"))
}
