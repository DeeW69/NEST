//! Launching items through the Shell, like a double-click in Explorer.
//!
//! File-system paths go through `ShellExecuteExW` with the default verb
//! (applications, `.lnk` with their arguments and working directory, `.url`,
//! documents with their associated program, folders). Virtual shell items
//! (`::{GUID}…`) are resolved to a PIDL first. NEST never modifies the target.

use windows::core::{w, HSTRING, PCWSTR};
use windows::Win32::System::Com::{CoTaskMemFree, IBindCtx};
use windows::Win32::UI::Shell::Common::ITEMIDLIST;
use windows::Win32::UI::Shell::{
    SHOpenFolderAndSelectItems, SHParseDisplayName, ShellExecuteExW, SEE_MASK_IDLIST,
    SEE_MASK_INVOKEIDLIST, SEE_MASK_NOASYNC, SHELLEXECUTEINFOW,
};
use windows::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;

/// A path to a file or folder (as opposed to a virtual shell item).
pub fn is_file_system(path: &str) -> bool {
    let p = path.as_bytes();
    (p.len() >= 3 && p[1] == b':' && (p[2] == b'\\' || p[2] == b'/')) || path.starts_with("\\\\")
}

/// Does the target still exist? Virtual shell items are assumed to.
pub fn exists(path: &str) -> bool {
    !is_file_system(path) || std::path::Path::new(path).exists()
}

/// Folder of a program file (.exe, .bat, .cmd, .com).
fn program_dir(path: &str) -> Option<String> {
    let p = std::path::Path::new(path);
    let ext = p.extension()?.to_string_lossy().to_ascii_lowercase();
    matches!(ext.as_str(), "exe" | "bat" | "cmd" | "com")
        .then(|| p.parent().map(|d| d.display().to_string()))
        .flatten()
}

struct Pidl(*mut ITEMIDLIST);

impl Pidl {
    fn parse(path: &str) -> Option<Self> {
        let mut pidl = std::ptr::null_mut();
        unsafe {
            SHParseDisplayName(&HSTRING::from(path), None::<&IBindCtx>, &mut pidl, 0, None).ok()?;
        }
        (!pidl.is_null()).then_some(Self(pidl))
    }
}

impl Drop for Pidl {
    fn drop(&mut self) {
        unsafe { CoTaskMemFree(Some(self.0 as *const _)) };
    }
}

fn execute(path: &str, verb: Option<PCWSTR>) -> bool {
    let file = HSTRING::from(path);
    let pidl = if is_file_system(path) {
        None
    } else {
        Pidl::parse(path)
    };
    let mut info = SHELLEXECUTEINFOW {
        cbSize: std::mem::size_of::<SHELLEXECUTEINFOW>() as u32,
        fMask: SEE_MASK_NOASYNC,
        hwnd: crate::app::main_hwnd(),
        lpVerb: verb.unwrap_or(PCWSTR::null()),
        nShow: SW_SHOWNORMAL.0,
        ..Default::default()
    };
    match &pidl {
        Some(p) => {
            info.fMask |= SEE_MASK_IDLIST;
            info.lpIDList = p.0 as *mut _;
        }
        None => info.lpFile = PCWSTR(file.as_ptr()),
    }
    // Like Explorer: a program starts in its own folder (shortcuts keep theirs).
    let dir = program_dir(path).map(HSTRING::from);
    if let Some(d) = &dir {
        info.lpDirectory = PCWSTR(d.as_ptr());
    }
    if verb.is_some() {
        info.fMask |= SEE_MASK_INVOKEIDLIST;
    }
    match unsafe { ShellExecuteExW(&mut info) } {
        Ok(()) => true,
        Err(e) => {
            // ERROR_CANCELLED: the user closed a UAC or "open with" prompt.
            if e.code().0 as u32 != 0x8007_04C7 {
                tracing::warn!("ShellExecuteEx failed for {path:?}: {e}");
            }
            false
        }
    }
}

/// Open an item (default verb). Reports a missing target instead of failing
/// silently; the item is never removed automatically.
pub fn open(path: &str) -> bool {
    if !exists(path) {
        tracing::warn!("launch: target not found {path:?}");
        crate::app::error(
            "Élément introuvable",
            &format!(
                "{path}\n\nIl a peut-être été déplacé, renommé ou supprimé. \
             Vous pouvez le retirer du container (clic droit › Retirer du container)."
            ),
        );
        return false;
    }
    let ok = execute(path, None);
    if ok {
        tracing::info!("launched {path:?}");
    }
    ok
}

/// "Open file location": the parent folder with the item selected.
pub fn open_location(path: &str) -> bool {
    let Some(pidl) = Pidl::parse(path) else {
        tracing::warn!("open location: cannot resolve {path:?}");
        return false;
    };
    match unsafe { SHOpenFolderAndSelectItems(pidl.0, None, 0) } {
        Ok(()) => true,
        Err(e) => {
            tracing::warn!("SHOpenFolderAndSelectItems failed for {path:?}: {e}");
            false
        }
    }
}

/// The Shell "Properties" sheet of the original item.
pub fn properties(path: &str) -> bool {
    execute(path, Some(w!("properties")))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn file_system_paths_and_shell_items() {
        assert!(is_file_system(r"C:\Windows\notepad.exe"));
        assert!(is_file_system(r"\\server\share\doc.txt"));
        assert!(!is_file_system("::{20D04FE0-3AEA-1069-A2D8-08002B30309D}"));
        assert!(!is_file_system(
            r"shell:AppsFolder\Microsoft.WindowsCalculator_8wekyb3d8bbwe!App"
        ));
        assert!(exists("::{20D04FE0-3AEA-1069-A2D8-08002B30309D}"));
        assert!(!exists(r"C:\definitely\missing\nest-test.exe"));
    }
}
