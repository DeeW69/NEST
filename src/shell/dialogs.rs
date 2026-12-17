//! File / folder pickers for manual adding (Lot 4).

use super::dragdrop::DroppedItem;

pub const CMD_ADD_FILES: u32 = 300;
pub const CMD_ADD_FOLDER: u32 = 301;

pub fn pick(_folders: bool) -> Vec<DroppedItem> {
    Vec::new()
}
