//! File / folder pickers for manual adding (context menu of a container).
//!
//! Common Item Dialog (`IFileOpenDialog`), multi-selection. Shortcuts are
//! not dereferenced (`FOS_NODEREFERENCELINKS`): a `.lnk` is added as the
//! shortcut itself, keeping its custom icon and arguments. Nothing is copied
//! or moved: only references are stored.

use std::path::Path;

use windows::core::{w, Result, HSTRING};
use windows::Win32::System::Com::{CoCreateInstance, CLSCTX_INPROC_SERVER};
use windows::Win32::UI::Shell::{
    FileOpenDialog, IFileOpenDialog, IShellItem, SHCreateItemFromParsingName, FOS_ALLOWMULTISELECT,
    FOS_FORCEFILESYSTEM, FOS_NODEREFERENCELINKS, FOS_PICKFOLDERS,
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

/// One file-system file or folder (`folders`), starting in `initial`.
/// `None` when cancelled. Used to re-link an item and to choose where a new
/// folder is created.
pub fn pick_one(folders: bool, title: &str, initial: Option<&Path>) -> Option<DroppedItem> {
    let result = (|| -> Result<Vec<DroppedItem>> {
        unsafe {
            let dialog: IFileOpenDialog =
                CoCreateInstance(&FileOpenDialog, None, CLSCTX_INPROC_SERVER)?;
            let mut options = dialog.GetOptions()?;
            options |= FOS_NODEREFERENCELINKS | FOS_FORCEFILESYSTEM;
            if folders {
                options |= FOS_PICKFOLDERS;
            }
            dialog.SetOptions(options)?;
            dialog.SetTitle(&HSTRING::from(title))?;
            if let Some(dir) = initial {
                if let Ok(item) = SHCreateItemFromParsingName::<_, _, IShellItem>(
                    &HSTRING::from(dir.as_os_str()),
                    None,
                ) {
                    let _ = dialog.SetFolder(&item);
                }
            }
            dialog.Show(crate::app::main_hwnd())?;
            let results = dialog.GetResults()?;
            Ok(items_of_array(&results))
        }
    })();
    match result {
        Ok(items) => items.into_iter().next(),
        Err(e) => {
            if e.code().0 as u32 != 0x8007_04C7 {
                tracing::warn!("file dialog failed: {e}");
            }
            None
        }
    }
}
