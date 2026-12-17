//! File / folder pickers for manual adding (context menu of a container).
//!
//! Common Item Dialog (`IFileOpenDialog`), multi-selection. Shortcuts are
//! not dereferenced (`FOS_NODEREFERENCELINKS`): a `.lnk` is added as the
//! shortcut itself, keeping its custom icon and arguments. Nothing is copied
//! or moved: only references are stored.

use windows::core::{w, Result};
use windows::Win32::System::Com::{CoCreateInstance, CLSCTX_INPROC_SERVER};
use windows::Win32::UI::Shell::{
    FileOpenDialog, IFileOpenDialog, FOS_ALLOWMULTISELECT, FOS_NODEREFERENCELINKS, FOS_PICKFOLDERS,
};

use super::dragdrop::{items_of_array, DroppedItem};

pub const CMD_ADD_FILES: u32 = 300;
pub const CMD_ADD_FOLDER: u32 = 301;

/// Show the picker; an empty list when cancelled.
pub fn pick(folders: bool) -> Vec<DroppedItem> {
    match show(folders) {
        Ok(items) => items,
        Err(e) => {
            // ERROR_CANCELLED (0x800704C7) is the normal "Cancel".
            if e.code().0 as u32 != 0x8007_04C7 {
                tracing::warn!("file dialog failed: {e}");
            }
            Vec::new()
        }
    }
}

fn show(folders: bool) -> Result<Vec<DroppedItem>> {
    unsafe {
        let dialog: IFileOpenDialog =
            CoCreateInstance(&FileOpenDialog, None, CLSCTX_INPROC_SERVER)?;
        let mut options = dialog.GetOptions()?;
        options |= FOS_ALLOWMULTISELECT | FOS_NODEREFERENCELINKS;
        if folders {
            options |= FOS_PICKFOLDERS;
            dialog.SetTitle(w!("NEST — Ajouter des dossiers"))?;
        } else {
            dialog.SetTitle(w!("NEST — Ajouter des fichiers ou applications"))?;
        }
        dialog.SetOptions(options)?;
        dialog.Show(crate::app::main_hwnd())?;
        let results = dialog.GetResults()?;
        Ok(items_of_array(&results))
    }
}
