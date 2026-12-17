//! Notification-area (tray) icon.

use windows::Win32::Foundation::HWND;
use windows::Win32::UI::Shell::{
    Shell_NotifyIconW, NIF_ICON, NIF_MESSAGE, NIF_TIP, NIM_ADD, NIM_DELETE, NOTIFYICONDATAW,
};
use windows::Win32::UI::WindowsAndMessaging::HICON;

const TRAY_ID: u32 = 1;

pub struct TrayIcon {
    hwnd: HWND,
    icon: HICON,
    callback_message: u32,
}

impl TrayIcon {
    pub fn new(hwnd: HWND, icon: HICON, callback_message: u32) -> Self {
        Self {
            hwnd,
            icon,
            callback_message,
        }
    }

    fn data(&self) -> NOTIFYICONDATAW {
        let mut data = NOTIFYICONDATAW {
            cbSize: std::mem::size_of::<NOTIFYICONDATAW>() as u32,
            hWnd: self.hwnd,
            uID: TRAY_ID,
            uFlags: NIF_ICON | NIF_MESSAGE | NIF_TIP,
            uCallbackMessage: self.callback_message,
            hIcon: self.icon,
            ..Default::default()
        };
        let tip: Vec<u16> = "NEST — Your desktop. Your territory."
            .encode_utf16()
            .collect();
        let n = tip.len().min(data.szTip.len() - 1);
        data.szTip[..n].copy_from_slice(&tip[..n]);
        data
    }

    /// Add the icon. Also used after Explorer restarts (`TaskbarCreated`).
    pub fn add(&self) -> bool {
        let ok = unsafe { Shell_NotifyIconW(NIM_ADD, &self.data()).as_bool() };
        if !ok {
            tracing::warn!("Shell_NotifyIconW(NIM_ADD) failed (no notification area yet?)");
        }
        ok
    }

    pub fn remove(&self) {
        unsafe {
            let _ = Shell_NotifyIconW(NIM_DELETE, &self.data());
        }
    }
}
