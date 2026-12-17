//! Confirmation and information boxes shared by NEST windows.
//!
//! Lot 3 keeps the native message box (modal to its owner, accessible,
//! keyboard friendly); lot 6 replaces it with a themed dialog behind the
//! same functions.

use windows::core::HSTRING;
use windows::Win32::Foundation::HWND;
use windows::Win32::UI::WindowsAndMessaging::{MessageBoxW, IDYES, MB_ICONWARNING, MB_YESNO};

/// Ask a yes/no question. `action` names the confirming choice (used by the
/// themed version; the native box shows Oui/Non).
pub fn confirm(owner: Option<HWND>, title: &str, text: &str, action: &str) -> bool {
    let _ = action;
    let owner = owner.unwrap_or_else(crate::app::main_hwnd);
    let body = HSTRING::from(text);
    let caption = HSTRING::from(format!("NEST — {title}"));
    unsafe { MessageBoxW(owner, &body, &caption, MB_YESNO | MB_ICONWARNING) == IDYES }
}
