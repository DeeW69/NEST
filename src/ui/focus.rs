//! Keyboard focus around NEST's modal UI: menus and dialogs (A4).
//!
//! `TrackPopupMenu` needs its owner in the foreground, so NEST puts its
//! hidden main window there for the time of a menu. Closed with Escape (or
//! after a command that opens nothing), the hidden window kept the
//! foreground: the next key presses went nowhere (PC-CLI01, T31: after
//! Shift+F10 then Escape, the Menu key did nothing). The window that had
//! the keyboard before the menu or dialog is therefore given it back.

use windows::Win32::Foundation::HWND;
use windows::Win32::System::Threading::GetCurrentThreadId;
use windows::Win32::UI::Input::KeyboardAndMouse::{GetFocus, SetFocus};
use windows::Win32::UI::WindowsAndMessaging::{
    GetForegroundWindow, GetWindowThreadProcessId, IsWindow, IsWindowVisible, SetForegroundWindow,
};

/// Foreground window and keyboard focus before a menu or dialog.
#[derive(Debug, Clone, Copy)]
pub struct Saved {
    foreground: HWND,
    focus: HWND,
}

impl Saved {
    pub fn now() -> Self {
        unsafe {
            Self {
                foreground: GetForegroundWindow(),
                focus: GetFocus(),
            }
        }
    }

    /// `holder` (the hidden main window for a menu, the dialog itself)
    /// has the foreground and is done with it: give it back.
    ///
    /// * Nothing happens if another window took the foreground meanwhile
    ///   (click elsewhere, a window opened by the command).
    /// * A NEST window of this thread (desktop layer, settings) always gets
    ///   it back, with its keyboard focus.
    /// * Another program's window gets it back only when no command was
    ///   chosen: a chosen command may open a window that must come first.
    pub fn restore(&self, holder: HWND, chosen: bool) {
        unsafe {
            if GetForegroundWindow() != holder {
                return;
            }
            let fg = self.foreground;
            if fg.is_invalid()
                || fg == holder
                || !IsWindow(fg).as_bool()
                || !IsWindowVisible(fg).as_bool()
            {
                return;
            }
            let ours = GetWindowThreadProcessId(fg, None) == GetCurrentThreadId();
            if !ours && chosen {
                return;
            }
            let _ = SetForegroundWindow(fg);
            if ours && !self.focus.is_invalid() && IsWindow(self.focus).as_bool() {
                let _ = SetFocus(self.focus);
            }
            tracing::debug!(
                "keyboard focus given back to {:?} ({})",
                fg.0,
                if ours { "NEST" } else { "other program" }
            );
        }
    }
}
