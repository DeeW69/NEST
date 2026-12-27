//! File-system side of container items: identity, re-finding an original
//! renamed or moved outside NEST, and the explicit file operations offered
//! by the item and container menus.
//!
//! * Identity: the file ID (`FileIdInfo`, 128 bits, NTFS and ReFS) and the
//!   volume serial number, read when an item is added. When the stored path
//!   no longer exists, `OpenFileById` + `GetFinalPathNameByHandleW` give the
//!   current path of the same file or folder (rename or move on the same
//!   volume), the way Windows' own link tracking works. No folder is
//!   watched and no handle is kept open: NEST never prevents the user from
//!   renaming, moving or deleting anything.
//! * Operations (only on an explicit user action): create a folder (never
//!   over an existing one), rename on disk (never over an existing name),
//!   send to the Recycle Bin, copy the path to the clipboard.

use std::path::{Path, PathBuf};

use windows::core::{HSTRING, PCWSTR};
use windows::Win32::Foundation::{CloseHandle, HANDLE};
use windows::Win32::Storage::FileSystem::{
    CreateFileW, ExtendedFileIdType, FileIdInfo, GetFileInformationByHandleEx,
    GetFinalPathNameByHandleW, MoveFileExW, OpenFileById, FILE_FLAG_BACKUP_SEMANTICS, FILE_ID_128,
    FILE_ID_DESCRIPTOR, FILE_ID_DESCRIPTOR_0, FILE_ID_INFO, FILE_NAME_NORMALIZED,
    FILE_READ_ATTRIBUTES, FILE_SHARE_DELETE, FILE_SHARE_READ, FILE_SHARE_WRITE,
    GETFINALPATHNAMEBYHANDLE_FLAGS, MOVE_FILE_FLAGS, OPEN_EXISTING, VOLUME_NAME_DOS,
};

use crate::container::item::FileRef;

struct Handle(HANDLE);

impl Drop for Handle {
    fn drop(&mut self) {
        unsafe {
            let _ = CloseHandle(self.0);
        }
    }
}

/// Open for attribute reading only, sharing everything (files and folders).
fn open_attributes(path: &str) -> Option<Handle> {
    unsafe {
        CreateFileW(
            &HSTRING::from(path),
            FILE_READ_ATTRIBUTES.0,
            FILE_SHARE_READ | FILE_SHARE_WRITE | FILE_SHARE_DELETE,
            None,
            OPEN_EXISTING,
            FILE_FLAG_BACKUP_SEMANTICS,
            None,
        )
        .ok()
        .map(Handle)
    }
}

fn id_info(h: &Handle) -> Option<FILE_ID_INFO> {
    let mut info = FILE_ID_INFO::default();
    unsafe {
        GetFileInformationByHandleEx(
            h.0,
            FileIdInfo,
            &mut info as *mut _ as *mut _,
            std::mem::size_of::<FILE_ID_INFO>() as u32,
        )
        .ok()?;
    }
    Some(info)
}

fn hex(id: &FILE_ID_128) -> String {
    id.Identifier.iter().map(|b| format!("{b:02x}")).collect()
}

fn unhex(s: &str) -> Option<FILE_ID_128> {
    if s.len() != 32 || !s.is_ascii() {
        return None;
    }
    let mut id = FILE_ID_128::default();
    for (i, b) in id.Identifier.iter_mut().enumerate() {
        *b = u8::from_str_radix(&s[2 * i..2 * i + 2], 16).ok()?;
    }
    Some(id)
}

/// Identity of an existing file or folder (`None` for shell items, missing
/// paths or file systems without file IDs, e.g. some network shares).
pub fn file_ref(path: &str) -> Option<FileRef> {
    if !crate::container::item::is_fs_path(path) {
        return None;
    }
    let h = open_attributes(path)?;
    let info = id_info(&h)?;
    if info.FileId.Identifier.iter().all(|b| *b == 0) {
        return None;
    }
    Some(FileRef {
        volume: info.VolumeSerialNumber,
        id: hex(&info.FileId),
    })
}

/// `\\?\C:\x` → `C:\x`, `\\?\UNC\srv\share\x` → `\\srv\share\x`.
pub fn strip_verbatim(p: &str) -> String {
    if let Some(rest) = p.strip_prefix(r"\\?\UNC\") {
        format!(r"\\{rest}")
    } else if let Some(rest) = p.strip_prefix(r"\\?\") {
        rest.to_string()
    } else {
        p.to_string()
    }
}

/// Root of the volume a path is on (`C:\`, `\\srv\share\`).
pub fn volume_root(path: &str) -> Option<String> {
    let b = path.as_bytes();
    if b.len() >= 3 && b[0].is_ascii_alphabetic() && b[1] == b':' {
        return Some(format!("{}\\", &path[..2]));
    }
    let rest = path.strip_prefix(r"\\")?;
    let mut parts = rest.split(['\\', '/']).filter(|s| !s.is_empty());
    let (srv, share) = (parts.next()?, parts.next()?);
    Some(format!(r"\\{srv}\{share}\"))
}

/// In the Recycle Bin (a deleted original is not "moved").
pub fn in_recycle_bin(path: &str) -> bool {
    path.to_ascii_lowercase().contains(r"\$recycle.bin\")
}

/// Current path of the file or folder `r`, looked up on the volume of
/// `old_path`. `None` when it was deleted, sent to the Recycle Bin or moved
/// to another volume.
pub fn resolve(r: &FileRef, old_path: &str) -> Option<String> {
    let root = volume_root(old_path)?;
    let hint = open_attributes(&root)?;
    if id_info(&hint)?.VolumeSerialNumber != r.volume {
        return None;
    }
    let desc = FILE_ID_DESCRIPTOR {
        dwSize: std::mem::size_of::<FILE_ID_DESCRIPTOR>() as u32,
        Type: ExtendedFileIdType,
        Anonymous: FILE_ID_DESCRIPTOR_0 {
            ExtendedFileId: unhex(&r.id)?,
        },
    };
    let h = unsafe {
        OpenFileById(
            hint.0,
            &desc,
            FILE_READ_ATTRIBUTES.0,
            FILE_SHARE_READ | FILE_SHARE_WRITE | FILE_SHARE_DELETE,
            None,
            FILE_FLAG_BACKUP_SEMANTICS,
        )
    }
    .ok()
    .map(Handle)?;
    let mut buf = vec![0u16; 1024];
    let n = unsafe {
        GetFinalPathNameByHandleW(
            h.0,
            &mut buf,
            GETFINALPATHNAMEBYHANDLE_FLAGS(FILE_NAME_NORMALIZED.0 | VOLUME_NAME_DOS.0),
        )
    } as usize;
    if n == 0 || n >= buf.len() {
        return None;
    }
    let path = strip_verbatim(&String::from_utf16_lossy(&buf[..n]));
    (!in_recycle_bin(&path)).then_some(path)
}

/// Why a file or folder name is not acceptable on Windows.
pub fn validate_name(name: &str) -> Result<(), String> {
    let n = name.trim();
    if n.is_empty() || n == "." || n == ".." {
        return Err("Le nom est vide.".into());
    }
    if n.chars().count() > 255 {
        return Err("Le nom est trop long (255 caractères au plus).".into());
    }
    if let Some(c) = n.chars().find(|c| {
        matches!(c, '<' | '>' | ':' | '"' | '/' | '\\' | '|' | '?' | '*') || (*c as u32) < 32
    }) {
        return Err(format!(
            "Le caractère « {c} » n'est pas autorisé dans un nom Windows (< > : \" / \\ | ? *)."
        ));
    }
    if n.ends_with('.') {
        return Err("Un nom Windows ne peut pas se terminer par un point.".into());
    }
    let stem = n
        .split('.')
        .next()
        .unwrap_or("")
        .trim()
        .to_ascii_uppercase();
    let reserved = matches!(stem.as_str(), "CON" | "PRN" | "AUX" | "NUL")
        || ((stem.starts_with("COM") || stem.starts_with("LPT"))
            && stem.len() == 4
            && stem.as_bytes()[3].is_ascii_digit()
            && stem.as_bytes()[3] != b'0');
    if reserved {
        return Err(format!("« {n} » est un nom réservé par Windows."));
    }
    Ok(())
}

#[derive(Debug, PartialEq, Eq)]
pub enum CreateError {
    /// A file or folder of that name is already there (nothing was changed).
    Exists(PathBuf),
    Other(String),
}

/// Create a real folder `parent\name`. Never replaces anything.
pub fn create_folder(parent: &Path, name: &str) -> Result<PathBuf, CreateError> {
    validate_name(name).map_err(CreateError::Other)?;
    if !parent.is_dir() {
        return Err(CreateError::Other(format!(
            "L'emplacement n'existe pas : {}",
            parent.display()
        )));
    }
    let path = parent.join(name.trim());
    match std::fs::create_dir(&path) {
        Ok(()) => Ok(path),
        Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => Err(CreateError::Exists(path)),
        Err(e) => Err(CreateError::Other(e.to_string())),
    }
}

/// Create a real folder named `base`, or `base (2)`, `base (3)`… when the
/// name is taken, like Windows' "New folder". Never replaces anything.
pub fn create_unique_folder(parent: &Path, base: &str) -> Result<PathBuf, String> {
    for i in 1..=999 {
        let name = if i == 1 {
            base.to_string()
        } else {
            format!("{base} ({i})")
        };
        match create_folder(parent, &name) {
            Ok(p) => return Ok(p),
            Err(CreateError::Exists(_)) => continue,
            Err(CreateError::Other(e)) => return Err(e),
        }
    }
    Err(format!("Aucun nom libre pour « {base} »."))
}

/// Rename a file or folder in place. Fails, without changing anything, when
/// the new name is already taken (no replacement, unlike `std::fs::rename`).
pub fn rename_on_disk(path: &str, new_name: &str) -> Result<PathBuf, String> {
    validate_name(new_name)?;
    let old = Path::new(path);
    let parent = old.parent().ok_or("chemin sans dossier parent")?;
    let new = parent.join(new_name.trim());
    if new.as_os_str().eq_ignore_ascii_case(old.as_os_str()) && new != old {
        // Case-only change: allowed (same entry).
    } else if new.exists() {
        return Err(format!(
            "« {} » existe déjà : rien n'a été renommé.",
            new.display()
        ));
    }
    unsafe {
        MoveFileExW(
            &HSTRING::from(path),
            &HSTRING::from(new.as_os_str()),
            MOVE_FILE_FLAGS(0),
        )
    }
    .map_err(|e| e.message().to_string())?;
    Ok(new)
}

/// Send a file or folder to the Recycle Bin. When the volume has no Recycle
/// Bin, Windows asks before a permanent deletion (FOF_WANTNUKEWARNING).
pub fn recycle(path: &str) -> Result<(), String> {
    use windows::Win32::UI::Shell::{
        SHFileOperationW, FOF_ALLOWUNDO, FOF_NOCONFIRMATION, FOF_WANTNUKEWARNING, FO_DELETE,
        SHFILEOPSTRUCTW,
    };
    let mut from: Vec<u16> = path.encode_utf16().collect();
    from.extend([0, 0]);
    let mut op = SHFILEOPSTRUCTW {
        hwnd: crate::app::main_hwnd(),
        wFunc: FO_DELETE,
        pFrom: PCWSTR(from.as_ptr()),
        fFlags: (FOF_ALLOWUNDO.0 | FOF_NOCONFIRMATION.0 | FOF_WANTNUKEWARNING.0) as u16,
        ..Default::default()
    };
    let rc = unsafe { SHFileOperationW(&mut op) };
    if rc != 0 {
        return Err(format!("code {rc:#x}"));
    }
    if op.fAnyOperationsAborted.as_bool() {
        return Err("opération annulée".into());
    }
    Ok(())
}

/// Put text on the clipboard (CF_UNICODETEXT).
pub fn copy_text(text: &str) -> bool {
    use windows::Win32::Foundation::GlobalFree;
    use windows::Win32::System::DataExchange::{
        CloseClipboard, EmptyClipboard, OpenClipboard, SetClipboardData,
    };
    use windows::Win32::System::Memory::{GlobalAlloc, GlobalLock, GlobalUnlock, GMEM_MOVEABLE};
    const CF_UNICODETEXT: u32 = 13;
    let wide: Vec<u16> = text.encode_utf16().chain(std::iter::once(0)).collect();
    unsafe {
        if OpenClipboard(crate::app::main_hwnd()).is_err() {
            return false;
        }
        let ok = (|| {
            EmptyClipboard().ok()?;
            let mem = GlobalAlloc(GMEM_MOVEABLE, wide.len() * 2).ok()?;
            let dst = GlobalLock(mem) as *mut u16;
            if dst.is_null() {
                let _ = GlobalFree(mem);
                return None;
            }
            std::ptr::copy_nonoverlapping(wide.as_ptr(), dst, wide.len());
            let _ = GlobalUnlock(mem);
            if SetClipboardData(CF_UNICODETEXT, HANDLE(mem.0)).is_err() {
                let _ = GlobalFree(mem);
                return None;
            }
            Some(())
        })()
        .is_some();
        let _ = CloseClipboard();
        ok
    }
}

/// Text currently on the clipboard (automation read-back).
pub fn clipboard_text() -> Option<String> {
    use windows::Win32::Foundation::HGLOBAL;
    use windows::Win32::System::DataExchange::{CloseClipboard, GetClipboardData, OpenClipboard};
    use windows::Win32::System::Memory::{GlobalLock, GlobalUnlock};
    unsafe {
        OpenClipboard(crate::app::main_hwnd()).ok()?;
        let text = (|| {
            let h = GetClipboardData(13).ok()?;
            let p = GlobalLock(HGLOBAL(h.0)) as *const u16;
            if p.is_null() {
                return None;
            }
            let mut n = 0;
            while *p.add(n) != 0 {
                n += 1;
            }
            let s = String::from_utf16_lossy(std::slice::from_raw_parts(p, n));
            let _ = GlobalUnlock(HGLOBAL(h.0));
            Some(s)
        })();
        let _ = CloseClipboard();
        text
    }
}

/// Items to re-attach after one of them was re-linked from `old_parent` to
/// `new_parent`: the other missing items that were in `old_parent` and whose
/// file name now exists in `new_parent` (nothing is moved, only references).
pub fn candidates(
    missing: &[(crate::container::item::ItemId, String)],
    old_parent: &Path,
    new_parent: &Path,
    exists: impl Fn(&Path) -> bool,
) -> Vec<(crate::container::item::ItemId, String)> {
    let same = |a: &Path, b: &Path| {
        a.as_os_str()
            .to_string_lossy()
            .trim_end_matches('\\')
            .to_lowercase()
            == b.as_os_str()
                .to_string_lossy()
                .trim_end_matches('\\')
                .to_lowercase()
    };
    missing
        .iter()
        .filter_map(|(id, target)| {
            let t = Path::new(target);
            let parent = t.parent()?;
            if !same(parent, old_parent) {
                return None;
            }
            let candidate = new_parent.join(t.file_name()?);
            exists(&candidate).then(|| (*id, candidate.display().to_string()))
        })
        .collect()
}

/// Nearest existing folder at or above `path` (initial folder of a picker).
pub fn nearest_existing_dir(path: &str) -> Option<PathBuf> {
    let mut p = Path::new(path).parent();
    while let Some(d) = p {
        if d.is_dir() {
            return Some(d.to_path_buf());
        }
        p = d.parent();
    }
    None
}

/// Bring an item up to date with the file system: present, followed to its
/// new path (renamed or moved on the same volume), or missing. Returns
/// (repaint needed, configuration changed).
pub fn check_item(it: &mut crate::container::item::Item) -> (bool, bool) {
    if !it.is_tracked() {
        let missing = !crate::shell::launch::exists(it.effective_path());
        let changed = missing != it.missing;
        it.missing = missing;
        return (changed, false);
    }
    if Path::new(&it.target).exists() {
        let current = file_ref(&it.target);
        let save = current.is_some() && current != it.file_ref;
        if save {
            it.file_ref = current;
        }
        let repaint = it.missing;
        it.missing = false;
        return (repaint, save);
    }
    if let Some(r) = it.file_ref.clone() {
        if let Some(new) = resolve(&r, &it.target) {
            tracing::info!(
                "item {} found again after a change outside NEST: {:?} -> {new:?}",
                it.id,
                it.target
            );
            let is_dir = Path::new(&new).is_dir();
            it.retarget(&new, is_dir);
            return (true, true);
        }
    }
    let repaint = !it.missing;
    if repaint {
        tracing::warn!("item {} not found: {:?}", it.id, it.target);
    }
    it.missing = true;
    (repaint, false)
}
#[cfg(test)]
mod tests {
    use super::*;

    fn temp(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("nest-fsref-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    #[test]
    fn names() {
        assert!(validate_name("__Jeux").is_ok());
        assert!(validate_name("🎮 Jeux vidéo").is_ok());
        assert!(validate_name("rapport.2026.docx").is_ok());
        for bad in [
            "", "  ", ".", "..", "a/b", "a\\b", "a:b", "a?", "a*", "a<b", "a|b", "fin.", "CON",
            "nul.txt", "COM1", "lpt9.log",
        ] {
            assert!(validate_name(bad).is_err(), "{bad:?} should be refused");
        }
        assert!(validate_name("COM0").is_ok());
        assert!(validate_name("CONSOLE").is_ok());
    }

    #[test]
    fn paths() {
        assert_eq!(strip_verbatim(r"\\?\C:\a\b"), r"C:\a\b");
        assert_eq!(strip_verbatim(r"\\?\UNC\srv\sh\x"), r"\\srv\sh\x");
        assert_eq!(volume_root(r"C:\a\b").as_deref(), Some(r"C:\"));
        assert_eq!(volume_root(r"\\srv\sh\x\y").as_deref(), Some(r"\\srv\sh\"));
        assert_eq!(volume_root("::{GUID}"), None);
        assert!(in_recycle_bin(r"C:\$Recycle.Bin\S-1-5\$RABC"));
        assert!(!in_recycle_bin(r"C:\Users\u\Documents\x"));
    }

    #[test]
    fn create_never_replaces() {
        let d = temp("create");
        let p = create_folder(&d, "__Jeux").unwrap();
        assert!(p.is_dir());
        std::fs::write(p.join("keep.txt"), "x").unwrap();
        assert_eq!(
            create_folder(&d, "__Jeux"),
            Err(CreateError::Exists(p.clone()))
        );
        assert!(p.join("keep.txt").exists(), "existing content untouched");
        assert!(matches!(
            create_folder(&d, "a:b"),
            Err(CreateError::Other(_))
        ));
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn unique_folder_takes_the_next_free_name() {
        let d = temp("unique");
        let a = create_unique_folder(&d, "Nouveau dossier").unwrap();
        assert_eq!(a, d.join("Nouveau dossier"));
        std::fs::write(a.join("keep.txt"), "x").unwrap();
        // A file may hold the next name: skipped, never replaced.
        std::fs::write(d.join("Nouveau dossier (2)"), "file").unwrap();
        let b = create_unique_folder(&d, "Nouveau dossier").unwrap();
        assert_eq!(b, d.join("Nouveau dossier (3)"));
        assert!(a.join("keep.txt").exists());
        assert_eq!(
            std::fs::read_to_string(d.join("Nouveau dossier (2)")).unwrap(),
            "file"
        );
        assert!(create_unique_folder(&d.join("absent"), "x").is_err());
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn rename_never_overwrites() {
        let d = temp("rename");
        std::fs::create_dir(d.join("A")).unwrap();
        std::fs::create_dir(d.join("B")).unwrap();
        std::fs::write(d.join("B").join("b.txt"), "b").unwrap();
        let a = d.join("A").display().to_string();
        assert!(rename_on_disk(&a, "B").is_err());
        assert!(d.join("A").is_dir() && d.join("B").join("b.txt").exists());
        let c = rename_on_disk(&a, "C").unwrap();
        assert!(c.is_dir() && !d.join("A").exists());
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn identity_follows_rename_and_move() {
        let d = temp("identity");
        let folder = d.join("__JEUX");
        std::fs::create_dir(&folder).unwrap();
        let old = folder.display().to_string();
        let Some(r) = file_ref(&old) else {
            // File system without file IDs (not NTFS / ReFS): nothing to test.
            let _ = std::fs::remove_dir_all(&d);
            return;
        };
        // Moved to another folder of the same volume.
        std::fs::create_dir(d.join("Sauvegarde")).unwrap();
        let moved = d.join("Sauvegarde").join("__JEUX");
        std::fs::rename(&folder, &moved).unwrap();
        let found = resolve(&r, &old).expect("found after move");
        assert!(
            found.eq_ignore_ascii_case(&moved.display().to_string()),
            "{found}"
        );
        // Renamed.
        let renamed = d.join("Sauvegarde").join("Jeux 2");
        std::fs::rename(&moved, &renamed).unwrap();
        // Windows may briefly report the former name after a directory rename.
        // Keep checking until the file ID lookup reflects the new path.
        let expected = renamed.display().to_string();
        let mut found = resolve(&r, &old).expect("found after rename");
        for _ in 0..20 {
            if found.eq_ignore_ascii_case(&expected) {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(50));
            found = resolve(&r, &old).expect("found after rename");
        }
        assert!(found.eq_ignore_ascii_case(&expected), "{found}");
        // Deleted.
        std::fs::remove_dir(&renamed).unwrap();
        assert_eq!(resolve(&r, &old), None);
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn candidates_from_the_same_old_folder() {
        let missing = vec![
            (2, r"C:\Users\u\Desktop\__COURS".to_string()),
            (3, r"C:\Users\u\Desktop\Discord.lnk".to_string()),
            (4, r"C:\Users\u\Desktop\Gone.lnk".to_string()),
            (5, r"C:\Elsewhere\__YDAYS".to_string()),
        ];
        let present = [
            r"C:\Docs\Sauvegarde\__COURS",
            r"C:\Docs\Sauvegarde\Discord.lnk",
            r"C:\Docs\Sauvegarde\__YDAYS",
        ];
        let got = candidates(
            &missing,
            Path::new(r"c:\users\u\desktop"),
            Path::new(r"C:\Docs\Sauvegarde"),
            |p| present.iter().any(|x| Path::new(x) == p),
        );
        assert_eq!(
            got,
            vec![
                (2, r"C:\Docs\Sauvegarde\__COURS".to_string()),
                (3, r"C:\Docs\Sauvegarde\Discord.lnk".to_string()),
            ]
        );
    }

    #[test]
    fn no_identity_for_shell_items_or_missing_paths() {
        assert_eq!(file_ref("::{20D04FE0-3AEA-1069-A2D8-08002B30309D}"), None);
        assert_eq!(file_ref(r"C:\definitely\missing\nest"), None);
        assert_eq!(
            nearest_existing_dir(r"C:\Windows\definitely\missing\x").as_deref(),
            Some(Path::new(r"C:\Windows"))
        );
    }
}
