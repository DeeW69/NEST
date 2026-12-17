//! OLE drag-and-drop target (Lot 4).

use windows::Win32::Foundation::HWND;

use crate::container::model::ContainerId;

/// An element dropped or picked: path or shell parsing name.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DroppedItem {
    pub target: String,
    pub is_dir: bool,
    pub name: Option<String>,
}

pub fn register(_hwnd: HWND, _id: ContainerId) {}

pub fn revoke(_hwnd: HWND) {}
