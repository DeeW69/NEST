//! Desktop integration: keep containers at the bottom of the Z-order, directly
//! above the desktop window, behind every ordinary application window.
//!
//! Strategy (see docs/ARCHITECTURE.md, "Desktop integration"):
//!
//! * Containers are top-level `WS_POPUP` windows with `WS_EX_TOOLWINDOW |
//!   WS_EX_NOACTIVATE`: no taskbar button, no Alt+Tab entry, never activated.
//! * They are NOT reparented into Progman/WorkerW (undocumented) and NOT owned
//!   by an Explorer window (a cross-process owner relationship would attach
//!   our input queue to Explorer's).
//! * "Desktop" mode: the window that hosts `SHELLDLL_DefView` is only used as
//!   a Z-order *anchor*; containers are stacked directly above it. If the
//!   anchor cannot be found (alternative shell, Explorer restarting) we fall
//!   back to "Compatibility" mode: `HWND_BOTTOM`, independent of Explorer.
//! * External Z-order changes are refused in `WM_WINDOWPOSCHANGING` unless
//!   NEST itself is restacking (see [`is_restacking`]).
//! * Win+D / "Show desktop" raises the desktop window; a foreground
//!   `SetWinEventHook` notices it and NEST restacks above the new anchor.

use std::cell::Cell;

use windows::core::{w, PCWSTR};
use windows::Win32::Foundation::{BOOL, HWND, LPARAM, TRUE};
use windows::Win32::UI::WindowsAndMessaging::{
    EnumWindows, FindWindowExW, FindWindowW, GetClassNameW, GetWindow, GetWindowLongW,
    SetWindowPos, GWL_EXSTYLE, GW_HWNDPREV, HWND_BOTTOM, HWND_TOP, SWP_NOACTIVATE, SWP_NOMOVE,
    SWP_NOOWNERZORDER, SWP_NOSIZE, WS_EX_TOPMOST,
};

thread_local! {
    static RESTACKING: Cell<bool> = const { Cell::new(false) };
}

/// `true` while NEST itself is changing the Z-order of its containers.
pub fn is_restacking() -> bool {
    RESTACKING.with(Cell::get)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum IntegrationMode {
    /// Anchored directly above the shell desktop window.
    Desktop(HWND),
    /// No usable desktop window: plain bottom of the Z-order.
    Compatibility,
}

impl IntegrationMode {
    pub fn detect() -> Self {
        find_desktop_window().map_or(Self::Compatibility, Self::Desktop)
    }

    pub fn label(&self) -> &'static str {
        match self {
            Self::Desktop(_) => "desktop",
            Self::Compatibility => "compatibility",
        }
    }
}

/// Top-level window that hosts the desktop icon view (`SHELLDLL_DefView`),
/// normally `Progman`, sometimes a `WorkerW`. Returns `None` under a shell
/// that does not provide one.
pub fn find_desktop_window() -> Option<HWND> {
    unsafe extern "system" fn callback(hwnd: HWND, data: LPARAM) -> BOOL {
        let found = &mut *(data.0 as *mut HWND);
        if let Ok(view) = FindWindowExW(hwnd, HWND::default(), w!("SHELLDLL_DefView"), None) {
            if !view.is_invalid() {
                *found = hwnd;
                return BOOL(0);
            }
        }
        TRUE
    }

    let mut found = HWND::default();
    unsafe {
        let _ = EnumWindows(Some(callback), LPARAM(&mut found as *mut HWND as isize));
    }
    if !found.is_invalid() {
        return Some(found);
    }
    unsafe { FindWindowW(w!("Progman"), PCWSTR::null()) }
        .ok()
        .filter(|h| !h.is_invalid())
}

/// Class name of a window (empty on failure).
pub fn class_name(hwnd: HWND) -> String {
    let mut buf = [0u16; 128];
    let len = unsafe { GetClassNameW(hwnd, &mut buf) };
    String::from_utf16_lossy(&buf[..len.max(0) as usize])
}

/// Is this window part of the shell desktop (wallpaper / icon host)?
pub fn is_desktop_class(hwnd: HWND) -> bool {
    matches!(class_name(hwnd).as_str(), "Progman" | "WorkerW")
}

fn is_topmost(hwnd: HWND) -> bool {
    unsafe { GetWindowLongW(hwnd, GWL_EXSTYLE) as u32 & WS_EX_TOPMOST.0 != 0 }
}

/// Re-apply the stacking order. `front_to_back` lists container windows,
/// front-most first. Only windows that actually need to move are touched.
pub fn restack(front_to_back: &[HWND], mode: IntegrationMode) {
    RESTACKING.with(|r| r.set(true));
    let flags = SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE | SWP_NOOWNERZORDER;
    unsafe {
        match mode {
            IntegrationMode::Desktop(anchor) => {
                // Walk from the back-most container upwards, placing each one
                // directly above the previous anchor.
                let mut below = anchor;
                for &hwnd in front_to_back.iter().rev() {
                    let above = GetWindow(below, GW_HWNDPREV).unwrap_or_default();
                    if above != hwnd {
                        // Never insert after a topmost window: that would make
                        // the container topmost. HWND_TOP is the top of the
                        // normal band, which is where the anchor then is.
                        let insert_after = if above.is_invalid() || is_topmost(above) {
                            HWND_TOP
                        } else {
                            above
                        };
                        if let Err(e) = SetWindowPos(hwnd, insert_after, 0, 0, 0, 0, flags) {
                            tracing::warn!("restack SetWindowPos failed: {e}");
                        }
                    }
                    below = hwnd;
                }
            }
            IntegrationMode::Compatibility => {
                for &hwnd in front_to_back {
                    if let Err(e) = SetWindowPos(hwnd, HWND_BOTTOM, 0, 0, 0, 0, flags) {
                        tracing::warn!("restack SetWindowPos failed: {e}");
                    }
                }
            }
        }
    }
    RESTACKING.with(|r| r.set(false));
}
