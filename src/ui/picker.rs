//! GRID picker popup (Lot 3).

use windows::core::Result;
use windows::Win32::Foundation::{HINSTANCE, HWND};
use windows::Win32::UI::WindowsAndMessaging::HICON;

use crate::container::model::ContainerId;

pub fn register_class(_instance: HINSTANCE, _small: HICON) -> Result<()> {
    Ok(())
}

pub fn open(_id: ContainerId, _owner: Option<HWND>) {}
