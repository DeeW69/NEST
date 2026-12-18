//! Desktop filter: the list of desktop items that NEST currently shows in a
//! container, published for the program that draws the desktop icons.
//!
//! Container membership is purely visual (see D16 in `docs/ARCHITECTURE.md`):
//! NEST never moves, hides (no Hidden / System attribute) or changes an item
//! to take it off the desktop. Leaving an item out of the *free desktop
//! icons* is the job of the desktop renderer (WinRust's desktop, a future
//! NEST desktop layer, …). NEST only tells it which items are in a container:
//!
//! * file `desktop-filter.txt` in NEST's data folder
//!   (`%LOCALAPPDATA%\NEST\desktop-filter.txt`), UTF-8 without BOM, CRLF;
//! * lines starting with `#` are comments; `# pid=<n>` names the NEST
//!   process that wrote it: a reader must ignore the list when that process
//!   is not running (crash, power loss), so nothing stays hidden without
//!   NEST on screen to show it;
//! * every other line is the absolute path of an item located directly in
//!   the user's or the public Desktop folder and shown in a container;
//! * the list must only filter the desktop icons, never a folder listing,
//!   an Open / Save dialog or any enumeration of the Desktop folder;
//! * the file is rewritten atomically (temporary file + rename) only when
//!   its content changes, and emptied when NEST quits.

use std::path::{Path, PathBuf};

use crate::container::item::Item;

pub const FILE_NAME: &str = "desktop-filter.txt";
const HEADER: &str = "# NEST desktop filter v1";

pub fn path() -> PathBuf {
    crate::data_dir().join(FILE_NAME)
}

/// Desktop folders whose direct children are desktop icons: the user's and
/// the public one (`NEST_DESKTOP_DIR` alone during isolated automation).
pub fn desktop_dirs() -> Vec<PathBuf> {
    if crate::app::automation_enabled() && std::env::var_os("NEST_DESKTOP_DIR").is_some() {
        return super::organize::desktop_dir().into_iter().collect();
    }
    let mut dirs: Vec<PathBuf> = super::organize::desktop_dir().into_iter().collect();
    if let Some(public) = public_desktop() {
        dirs.push(public);
    }
    dirs
}

fn public_desktop() -> Option<PathBuf> {
    use windows::Win32::System::Com::CoTaskMemFree;
    use windows::Win32::UI::Shell::{
        FOLDERID_PublicDesktop, SHGetKnownFolderPath, KF_FLAG_DEFAULT,
    };
    unsafe {
        let p = SHGetKnownFolderPath(&FOLDERID_PublicDesktop, KF_FLAG_DEFAULT, None).ok()?;
        let s = p.to_string().ok();
        CoTaskMemFree(Some(p.0 as *const _));
        s.map(PathBuf::from)
    }
}

fn norm(p: &Path) -> String {
    p.to_string_lossy()
        .trim_end_matches(['\\', '/'])
        .to_lowercase()
}

/// Is `target` directly inside one of `desktops`?
pub fn on_desktop(target: &str, desktops: &[PathBuf]) -> bool {
    let Some(parent) = Path::new(target).parent() else {
        return false;
    };
    let parent = norm(parent);
    !parent.is_empty() && desktops.iter().any(|d| norm(d) == parent)
}

/// The file content for these items (sorted, without duplicates; shell
/// items, items stored by the old Organisation mode and items outside the
/// desktop folders are left out).
pub fn build<'a>(items: impl Iterator<Item = &'a Item>, desktops: &[PathBuf], pid: u32) -> String {
    let mut paths: Vec<&str> = items
        .filter(|i| i.is_tracked() && on_desktop(&i.target, desktops))
        .map(|i| i.target.as_str())
        .collect();
    paths.sort_by_key(|p| p.to_lowercase());
    paths.dedup_by(|a, b| a.eq_ignore_ascii_case(b));
    let mut text = format!(
        "{HEADER}\r\n\
         # Desktop items shown in a NEST container. For desktop icon rendering only:\r\n\
         # never filter folder listings or file dialogs with it.\r\n\
         # Ignore this list when process pid is not running.\r\n\
         # pid={pid}\r\n"
    );
    for p in paths {
        text.push_str(p);
        text.push_str("\r\n");
    }
    text
}

/// Paths listed in a filter file (comments skipped).
pub fn parse(text: &str) -> Vec<String> {
    text.lines()
        .map(str::trim)
        .filter(|l| !l.is_empty() && !l.starts_with('#'))
        .map(str::to_string)
        .collect()
}

/// Write `text` to `file` atomically, only when it changed. Returns whether
/// the file was written.
pub fn publish(file: &Path, text: &str) -> std::io::Result<bool> {
    if std::fs::read_to_string(file).is_ok_and(|old| old == text) {
        return Ok(false);
    }
    if let Some(dir) = file.parent() {
        std::fs::create_dir_all(dir)?;
    }
    let tmp = file.with_extension("txt.tmp");
    std::fs::write(&tmp, text)?;
    std::fs::rename(&tmp, file)?;
    Ok(true)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::container::item::{Item, Organized};

    fn item(target: &str) -> Item {
        Item::new(1, target, true, None)
    }

    #[test]
    fn only_direct_desktop_children() {
        let desk = vec![
            PathBuf::from(r"C:\Users\U\Desktop"),
            PathBuf::from(r"C:\Users\Public\Desktop\"),
        ];
        assert!(on_desktop(r"C:\Users\U\Desktop\__JEUX", &desk));
        assert!(on_desktop(r"c:\users\u\desktop\Steam.lnk", &desk));
        assert!(on_desktop(r"C:\Users\Public\Desktop\Steam.lnk", &desk));
        assert!(!on_desktop(r"C:\Users\U\Desktop\__JEUX\sub", &desk));
        assert!(!on_desktop(r"C:\Users\U\Documents\__JEUX", &desk));
        assert!(!on_desktop(r"C:\Users\U\Desktop", &desk));
        assert!(!on_desktop(
            "::{645FF040-5081-101B-9F08-00AA002F954E}",
            &desk
        ));
    }

    #[test]
    fn build_sorts_dedups_and_skips_untracked() {
        let desk = vec![PathBuf::from(r"C:\D")];
        let mut organized = item(r"C:\D\b.lnk");
        organized.organized = Some(Organized {
            original_path: r"C:\D\b.lnk".into(),
            stored_path: r"C:\N\b.lnk".into(),
        });
        let items = [
            item(r"C:\D\zeta"),
            item(r"C:\D\Alpha"),
            item(r"c:\d\alpha"),
            item(r"C:\Elsewhere\x"),
            item("::{20D04FE0-3AEA-1069-A2D8-08002B30309D}"),
            organized,
        ];
        let text = build(items.iter(), &desk, 42);
        assert!(text.starts_with(HEADER));
        assert!(text.contains("# pid=42\r\n"));
        assert_eq!(parse(&text), vec![r"C:\D\Alpha", r"C:\D\zeta"]);
        assert!(text.ends_with("\r\n"));
    }

    #[test]
    fn publish_only_when_changed() {
        let dir = std::env::temp_dir().join(format!("nest-filter-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let file = dir.join(FILE_NAME);
        assert!(publish(&file, "a\r\n").unwrap());
        assert!(!publish(&file, "a\r\n").unwrap());
        assert!(publish(&file, "b\r\n").unwrap());
        assert_eq!(std::fs::read_to_string(&file).unwrap(), "b\r\n");
        assert!(!dir.join("desktop-filter.txt.tmp").exists());
        let _ = std::fs::remove_dir_all(&dir);
    }
}
