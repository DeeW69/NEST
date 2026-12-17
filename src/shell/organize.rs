//! "Organisation" mode: tidy a **desktop shortcut** into NEST.
//!
//! Reference mode (the default) never touches files. Organisation mode is
//! opt-in per shortcut, with an explicit confirmation each time:
//!
//! * only `.lnk` / `.url` files located directly in the user's Desktop
//!   folder qualify (never executables, documents, folders, nor the public
//!   desktop);
//! * the shortcut file is **moved** (not copied, not deleted) to
//!   `%LOCALAPPDATA%\NEST\shortcuts\`, so it leaves the desktop and the
//!   container keeps it;
//! * every move is written to `organize-journal.log` before and after it
//!   happens;
//! * it is reversible at any time: "Restaurer sur le bureau", removing the
//!   item, deleting the container or the tray's "restore all" put the file
//!   back on the desktop (a free name is chosen if needed, nothing is
//!   overwritten);
//! * at start-up [`reconcile`] repairs any interrupted operation: a stored
//!   file that no item references goes back to the desktop, an item whose
//!   stored file is gone but whose desktop file exists is turned back into a
//!   plain reference.
//!
//! It is only offered once persistence works (the configuration must record
//! where each shortcut went).

use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};

use crate::container::item::{Item, ItemKind, Organized};
use crate::container::model::Container;

/// The user's Desktop folder (`NEST_DESKTOP_DIR` overrides it for isolated
/// automation tests, so tests never touch the real desktop).
pub fn desktop_dir() -> Option<PathBuf> {
    if crate::app::automation_enabled() {
        if let Some(d) = std::env::var_os("NEST_DESKTOP_DIR") {
            return Some(PathBuf::from(d));
        }
    }
    known_desktop()
}

fn known_desktop() -> Option<PathBuf> {
    use windows::Win32::System::Com::CoTaskMemFree;
    use windows::Win32::UI::Shell::{FOLDERID_Desktop, SHGetKnownFolderPath, KF_FLAG_DEFAULT};
    unsafe {
        let p = SHGetKnownFolderPath(&FOLDERID_Desktop, KF_FLAG_DEFAULT, None).ok()?;
        let s = p.to_string().ok();
        CoTaskMemFree(Some(p.0 as *const _));
        s.map(PathBuf::from)
    }
}

pub fn store_dir() -> PathBuf {
    crate::data_dir().join("shortcuts")
}

fn journal_path() -> PathBuf {
    // Unit tests never write into the user's real data folder.
    if cfg!(test) {
        return std::env::temp_dir().join("nest-test-organize-journal.log");
    }
    crate::data_dir().join("organize-journal.log")
}

fn same_dir(a: &Path, b: &Path) -> bool {
    let norm = |p: &Path| {
        p.to_string_lossy()
            .trim_end_matches(['\\', '/'])
            .to_lowercase()
    };
    norm(a) == norm(b)
}

/// Can this item be organised (desktop shortcut, still a plain reference)?
pub fn eligible(item: &Item, desktop: &Path) -> bool {
    if item.organized.is_some()
        || !matches!(item.kind, ItemKind::Shortcut | ItemKind::InternetShortcut)
    {
        return false;
    }
    let p = Path::new(&item.target);
    p.is_file() && p.parent().is_some_and(|parent| same_dir(parent, desktop))
}

/// A path in `dir` named like `name` that does not exist yet
/// (`Steam.lnk`, `Steam (2).lnk`, …).
pub fn free_name(dir: &Path, name: &str) -> PathBuf {
    let first = dir.join(name);
    if !first.exists() {
        return first;
    }
    let p = Path::new(name);
    let stem = p
        .file_stem()
        .map(|s| s.to_string_lossy().into_owned())
        .unwrap_or_default();
    let ext = p
        .extension()
        .map(|e| format!(".{}", e.to_string_lossy()))
        .unwrap_or_default();
    (2..10_000)
        .map(|n| dir.join(format!("{stem} ({n}){ext}")))
        .find(|c| !c.exists())
        .unwrap_or(first)
}

fn journal(op: &str, phase: &str, from: &Path, to: &Path, detail: &str) {
    let secs = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    let line = serde_json::json!({
        "time": secs, "op": op, "phase": phase,
        "from": from.display().to_string(), "to": to.display().to_string(),
        "detail": detail,
    });
    if let Ok(mut f) = fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(journal_path())
    {
        let _ = writeln!(f, "{line}");
        let _ = f.sync_all();
    }
    tracing::info!("organize journal: {op} {phase} {from:?} -> {to:?} {detail}");
}

/// Move a file; across volumes it is copied then the source removed only
/// once the copy is complete (`MoveFileEx` with copy allowed).
fn move_file(from: &Path, to: &Path) -> Result<(), String> {
    use windows::core::HSTRING;
    use windows::Win32::Storage::FileSystem::{
        MoveFileExW, MOVEFILE_COPY_ALLOWED, MOVEFILE_WRITE_THROUGH,
    };
    if to.exists() {
        return Err(format!("{} existe déjà", to.display()));
    }
    unsafe {
        MoveFileExW(
            &HSTRING::from(from.as_os_str()),
            &HSTRING::from(to.as_os_str()),
            MOVEFILE_COPY_ALLOWED | MOVEFILE_WRITE_THROUGH,
        )
    }
    .map_err(|e| e.to_string())
}

/// Move a desktop shortcut into the NEST store. The caller has obtained the
/// user's explicit confirmation and records the result in the configuration.
pub fn organize(item: &Item) -> Result<Organized, String> {
    let desktop = desktop_dir().ok_or("Bureau introuvable")?;
    if !eligible(item, &desktop) {
        return Err("Seuls les raccourcis présents sur le bureau peuvent être rangés.".into());
    }
    let from = PathBuf::from(&item.target);
    let store = store_dir();
    fs::create_dir_all(&store).map_err(|e| e.to_string())?;
    let name = from
        .file_name()
        .ok_or("nom invalide")?
        .to_string_lossy()
        .into_owned();
    let to = free_name(&store, &name);
    journal("organize", "begin", &from, &to, "");
    match move_file(&from, &to) {
        Ok(()) => {
            journal("organize", "done", &from, &to, "");
            Ok(Organized {
                original_path: from.display().to_string(),
                stored_path: to.display().to_string(),
            })
        }
        Err(e) => {
            journal("organize", "failed", &from, &to, &e);
            Err(e)
        }
    }
}

/// Put an organised shortcut back on the desktop; returns where it went.
pub fn restore(org: &Organized) -> Result<PathBuf, String> {
    let from = PathBuf::from(&org.stored_path);
    let original = PathBuf::from(&org.original_path);
    let dir = original
        .parent()
        .map(Path::to_path_buf)
        .or_else(desktop_dir)
        .ok_or("Bureau introuvable")?;
    let name = original
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_else(|| "Raccourci.lnk".into());
    let to = free_name(&dir, &name);
    if !from.exists() {
        return Err(format!("{} est introuvable", from.display()));
    }
    journal("restore", "begin", &from, &to, "");
    match move_file(&from, &to) {
        Ok(()) => {
            journal("restore", "done", &from, &to, "");
            Ok(to)
        }
        Err(e) => {
            journal("restore", "failed", &from, &to, &e);
            Err(e)
        }
    }
}

/// Restore without asking (item removed, container deleted). Plain
/// references are left alone.
pub fn restore_quietly(item: &Item) {
    if let Some(org) = &item.organized {
        if let Err(e) = restore(org) {
            tracing::error!(
                "could not restore {:?} to the desktop: {e}",
                org.stored_path
            );
        }
    }
}

/// Repair interrupted operations at start-up (see module documentation).
/// Returns a description of each repair.
pub fn reconcile(
    containers: &mut [Container],
    store: &Path,
    desktop: Option<&Path>,
) -> Vec<String> {
    let mut report = Vec::new();
    for c in containers.iter_mut() {
        for item in c.items.iter_mut() {
            let Some(org) = item.organized.clone() else {
                continue;
            };
            if Path::new(&org.stored_path).exists() {
                continue;
            }
            if Path::new(&org.original_path).exists() {
                item.organized = None;
                item.target = org.original_path.clone();
                report.push(format!(
                    "déjà restauré sur le bureau : {}",
                    org.original_path
                ));
            } else {
                report.push(format!("raccourci rangé introuvable : {}", org.stored_path));
            }
        }
    }
    let referenced: Vec<String> = containers
        .iter()
        .flat_map(|c| c.items.iter())
        .filter_map(|i| i.organized.as_ref().map(|o| o.stored_path.to_lowercase()))
        .collect();
    if let (Ok(entries), Some(desktop)) = (fs::read_dir(store), desktop) {
        for e in entries.filter_map(Result::ok) {
            let path = e.path();
            if !path.is_file() || referenced.contains(&path.display().to_string().to_lowercase()) {
                continue;
            }
            let name = path
                .file_name()
                .map(|n| n.to_string_lossy().into_owned())
                .unwrap_or_default();
            let to = free_name(desktop, &name);
            journal("recover", "begin", &path, &to, "orphan in the store");
            match move_file(&path, &to) {
                Ok(()) => {
                    journal("recover", "done", &path, &to, "");
                    report.push(format!("remis sur le bureau : {}", to.display()));
                }
                Err(err) => {
                    journal("recover", "failed", &path, &to, &err);
                    report.push(format!(
                        "échec de remise sur le bureau de {} : {err}",
                        path.display()
                    ));
                }
            }
        }
    }
    report
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::container::model::Rect;

    fn dirs(name: &str) -> (PathBuf, PathBuf) {
        let root =
            std::env::temp_dir().join(format!("nest-organize-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        let (desk, store) = (root.join("Desktop"), root.join("store"));
        fs::create_dir_all(&desk).unwrap();
        fs::create_dir_all(&store).unwrap();
        (desk, store)
    }

    #[test]
    fn only_desktop_shortcuts_are_eligible() {
        let (desk, _) = dirs("eligible");
        let lnk = desk.join("Steam.lnk");
        fs::write(&lnk, b"x").unwrap();
        let exe = desk.join("tool.exe");
        fs::write(&exe, b"x").unwrap();
        let lnk_item = Item::new(1, lnk.display().to_string(), false, None);
        assert!(eligible(&lnk_item, &desk));
        assert!(!eligible(
            &Item::new(2, exe.display().to_string(), false, None),
            &desk
        ));
        let elsewhere = std::env::temp_dir().join("x.lnk");
        assert!(!eligible(
            &Item::new(3, elsewhere.display().to_string(), false, None),
            &desk
        ));
        let mut organised = lnk_item.clone();
        organised.organized = Some(Organized {
            original_path: String::new(),
            stored_path: String::new(),
        });
        assert!(!eligible(&organised, &desk));
    }

    #[test]
    fn free_names_never_overwrite() {
        let (desk, _) = dirs("free");
        assert_eq!(free_name(&desk, "A.lnk"), desk.join("A.lnk"));
        fs::write(desk.join("A.lnk"), b"1").unwrap();
        fs::write(desk.join("A (2).lnk"), b"2").unwrap();
        assert_eq!(free_name(&desk, "A.lnk"), desk.join("A (3).lnk"));
    }

    #[test]
    fn move_and_restore_round_trip_never_overwrites() {
        let (desk, store) = dirs("roundtrip");
        let original = desk.join("Game.lnk");
        fs::write(&original, b"link").unwrap();
        let stored = store.join("Game.lnk");
        move_file(&original, &stored).unwrap();
        assert!(!original.exists() && stored.exists());
        // Something else took the name on the desktop meanwhile.
        fs::write(&original, b"other").unwrap();
        let org = Organized {
            original_path: original.display().to_string(),
            stored_path: stored.display().to_string(),
        };
        let back = restore(&org).unwrap();
        assert_eq!(back, desk.join("Game (2).lnk"));
        assert_eq!(fs::read(&back).unwrap(), b"link");
        assert_eq!(fs::read(&original).unwrap(), b"other");
        assert!(move_file(&back, &original).is_err(), "never overwrites");
    }

    #[test]
    fn reconcile_repairs_interrupted_operations() {
        let (desk, store) = dirs("reconcile");
        // 1. Orphan in the store (crash before the configuration was saved).
        fs::write(store.join("Orphan.lnk"), b"o").unwrap();
        // 2. Item says organised, but the file is already back on the desktop.
        fs::write(desk.join("Back.lnk"), b"b").unwrap();
        // 3. Item organised and stored: untouched.
        fs::write(store.join("Kept.lnk"), b"k").unwrap();
        let mut c = Container::new(1, "t", Rect::new(0, 0, 10, 10));
        let mut back = Item::new(1, desk.join("Back.lnk").display().to_string(), false, None);
        back.organized = Some(Organized {
            original_path: desk.join("Back.lnk").display().to_string(),
            stored_path: store.join("Back.lnk").display().to_string(),
        });
        let mut kept = Item::new(2, desk.join("Kept.lnk").display().to_string(), false, None);
        kept.organized = Some(Organized {
            original_path: desk.join("Kept.lnk").display().to_string(),
            stored_path: store.join("Kept.lnk").display().to_string(),
        });
        c.add_items(vec![back, kept], None);
        let mut cs = vec![c];
        let report = reconcile(&mut cs, &store, Some(&desk));
        assert_eq!(report.len(), 2, "{report:?}");
        assert!(desk.join("Orphan.lnk").exists() && !store.join("Orphan.lnk").exists());
        assert!(cs[0].items[0].organized.is_none());
        assert!(cs[0].items[1].organized.is_some() && store.join("Kept.lnk").exists());
    }
}
