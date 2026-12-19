//! DesktopIconProvider: what the free desktop shows.
//!
//! The real content of the desktop folders (the user's and the public one,
//! like Windows merges them), the system icons the user chose in Windows
//! ("Paramètres des icônes du bureau"), minus every item shown in a NEST
//! container. Read-only: nothing here changes a file, an attribute or a
//! setting.

use std::collections::HashSet;
use std::os::windows::fs::MetadataExt;
use std::path::{Path, PathBuf};

/// One free desktop icon.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DesktopIcon {
    /// Absolute path, or `::{CLSID}` for a system icon.
    pub path: String,
    pub name: String,
    pub is_dir: bool,
    /// System icon (Recycle Bin, This PC, …): listed first.
    pub system: bool,
}

const FILE_ATTRIBUTE_HIDDEN: u32 = 0x2;
const FILE_ATTRIBUTE_SYSTEM: u32 = 0x4;

/// System desktop icons, in Windows' order: (CLSID, shown when the setting is absent).
const SYSTEM_ICONS: [(&str, bool); 5] = [
    ("{645FF040-5081-101B-9F08-00AA002F954E}", true), // Recycle Bin
    ("{20D04FE0-3AEA-1069-A2D8-08002B30309D}", false), // This PC
    ("{59031a47-3f72-44a7-89c5-5595fe6b30ee}", false), // user's files
    ("{F02C1A0D-BE21-4350-88B0-7367FC96EF3C}", false), // Network
    ("{5399E694-6CE5-4D6C-8FCE-1D8870FDCBA0}", false), // Control Panel
];

/// Explorer view options that change what the desktop lists.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ViewOptions {
    pub show_hidden: bool,
    pub hide_extensions: bool,
}

impl Default for ViewOptions {
    fn default() -> Self {
        Self {
            show_hidden: false,
            hide_extensions: true,
        }
    }
}

impl ViewOptions {
    /// Current Explorer settings (registry, read-only; defaults if absent).
    pub fn current() -> Self {
        const ADV: &str = r"Software\Microsoft\Windows\CurrentVersion\Explorer\Advanced";
        Self {
            show_hidden: crate::desktop::reg::dword(ADV, "Hidden") == Some(1),
            hide_extensions: crate::desktop::reg::dword(ADV, "HideFileExt") != Some(0),
        }
    }
}

/// Name Explorer shows for a file: shortcuts never show their extension,
/// other files only when extensions are shown.
pub fn display_name(file_name: &str, is_dir: bool, opts: ViewOptions) -> String {
    if is_dir {
        return file_name.to_string();
    }
    let p = Path::new(file_name);
    let ext = p
        .extension()
        .map(|e| e.to_string_lossy().to_lowercase())
        .unwrap_or_default();
    let stem = p
        .file_stem()
        .map(|s| s.to_string_lossy().into_owned())
        .unwrap_or_default();
    if stem.is_empty() {
        return file_name.to_string();
    }
    if ext == "lnk" || ext == "url" || (opts.hide_extensions && !ext.is_empty()) {
        stem
    } else {
        file_name.to_string()
    }
}

/// Entries of the desktop folders. Hidden entries are skipped unless shown
/// in Explorer; hidden *system* entries (`desktop.ini`) always are.
pub fn list_folders(dirs: &[PathBuf], opts: ViewOptions) -> Vec<DesktopIcon> {
    let mut out = Vec::new();
    let mut seen = HashSet::new();
    for dir in dirs {
        let Ok(entries) = std::fs::read_dir(dir) else {
            continue;
        };
        for e in entries.flatten() {
            let Ok(meta) = e.metadata() else { continue };
            let attrs = meta.file_attributes();
            let hidden = attrs & FILE_ATTRIBUTE_HIDDEN != 0;
            let system = attrs & FILE_ATTRIBUTE_SYSTEM != 0;
            if (hidden && system) || (hidden && !opts.show_hidden) {
                continue;
            }
            let file_name = e.file_name().to_string_lossy().into_owned();
            let path = e.path().to_string_lossy().into_owned();
            if !seen.insert(path.to_lowercase()) {
                continue;
            }
            let is_dir = meta.is_dir();
            out.push(DesktopIcon {
                name: display_name(&file_name, is_dir, opts),
                path,
                is_dir,
                system: false,
            });
        }
    }
    out
}

/// System icons enabled in Windows' desktop icon settings.
pub fn system_icons() -> Vec<DesktopIcon> {
    const KEY: &str =
        r"Software\Microsoft\Windows\CurrentVersion\Explorer\HideDesktopIcons\NewStartPanel";
    SYSTEM_ICONS
        .iter()
        .filter(
            |(clsid, default_shown)| match crate::desktop::reg::dword(KEY, clsid) {
                Some(v) => v == 0,
                None => *default_shown,
            },
        )
        .filter_map(|(clsid, _)| {
            let path = format!("::{clsid}");
            let name = shell_display_name(&path)?;
            Some(DesktopIcon {
                path,
                name,
                is_dir: true,
                system: true,
            })
        })
        .collect()
}

/// Localised name of a shell item ("Corbeille", "Ce PC", …).
fn shell_display_name(parsing: &str) -> Option<String> {
    use windows::core::HSTRING;
    use windows::Win32::System::Com::CoTaskMemFree;
    use windows::Win32::UI::Shell::{IShellItem, SHCreateItemFromParsingName, SIGDN_NORMALDISPLAY};
    unsafe {
        let item: IShellItem = SHCreateItemFromParsingName(&HSTRING::from(parsing), None).ok()?;
        let p = item.GetDisplayName(SIGDN_NORMALDISPLAY).ok()?;
        let s = p.to_string().ok();
        CoTaskMemFree(Some(p.0 as *const _));
        s
    }
}

/// Leave out the items shown in a container (`members`: lower-case
/// targets) and sort like an arranged desktop: system icons, folders, then
/// files, by name (natural order).
pub fn free_icons(mut all: Vec<DesktopIcon>, members: &HashSet<String>) -> Vec<DesktopIcon> {
    all.retain(|i| !members.contains(&i.path.to_lowercase()));
    all.sort_by(|a, b| {
        (!a.system, !a.is_dir)
            .cmp(&(!b.system, !b.is_dir))
            .then_with(|| natural_cmp(&a.name, &b.name))
    });
    all
}

/// Case-insensitive comparison where digit runs compare as numbers
/// ("Doc 2" before "Doc 10"), like Explorer.
pub fn natural_cmp(a: &str, b: &str) -> std::cmp::Ordering {
    use std::cmp::Ordering;
    let (a, b) = (a.to_lowercase(), b.to_lowercase());
    let (mut x, mut y) = (a.chars().peekable(), b.chars().peekable());
    loop {
        match (x.peek().copied(), y.peek().copied()) {
            (None, None) => return Ordering::Equal,
            (None, _) => return Ordering::Less,
            (_, None) => return Ordering::Greater,
            (Some(c), Some(d)) if c.is_ascii_digit() && d.is_ascii_digit() => {
                let mut na = String::new();
                while let Some(c) = x.peek().copied().filter(char::is_ascii_digit) {
                    na.push(c);
                    x.next();
                }
                let mut nb = String::new();
                while let Some(d) = y.peek().copied().filter(char::is_ascii_digit) {
                    nb.push(d);
                    y.next();
                }
                let (ta, tb) = (na.trim_start_matches('0'), nb.trim_start_matches('0'));
                let o = ta.len().cmp(&tb.len()).then_with(|| ta.cmp(tb));
                if o != Ordering::Equal {
                    return o;
                }
            }
            (Some(c), Some(d)) => {
                if c != d {
                    return c.cmp(&d);
                }
                x.next();
                y.next();
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn icon(path: &str, name: &str, is_dir: bool, system: bool) -> DesktopIcon {
        DesktopIcon {
            path: path.into(),
            name: name.into(),
            is_dir,
            system,
        }
    }

    #[test]
    fn names_like_explorer() {
        let o = ViewOptions::default();
        assert_eq!(display_name("Steam.lnk", false, o), "Steam");
        assert_eq!(display_name("CS2.url", false, o), "CS2");
        assert_eq!(display_name("rapport.docx", false, o), "rapport");
        assert_eq!(display_name("a.b.folder", true, o), "a.b.folder");
        assert_eq!(display_name(".gitignore", false, o), ".gitignore");
        let shown = ViewOptions {
            hide_extensions: false,
            ..o
        };
        assert_eq!(display_name("rapport.docx", false, shown), "rapport.docx");
        assert_eq!(display_name("Steam.lnk", false, shown), "Steam");
    }

    #[test]
    fn members_are_left_out_and_order_is_arranged() {
        let all = vec![
            icon(r"C:\D\zeta.txt", "zeta", false, false),
            icon(r"C:\D\Doc 10", "Doc 10", true, false),
            icon(r"C:\D\__JEUX", "__JEUX", true, false),
            icon(
                "::{645FF040-5081-101B-9F08-00AA002F954E}",
                "Corbeille",
                true,
                true,
            ),
            icon(r"C:\D\Doc 2", "Doc 2", true, false),
            icon(r"C:\D\alpha.txt", "alpha", false, false),
        ];
        let members: HashSet<String> = [r"c:\d\__jeux".to_string()].into();
        let names: Vec<String> = free_icons(all, &members)
            .into_iter()
            .map(|i| i.name)
            .collect();
        assert_eq!(names, ["Corbeille", "Doc 2", "Doc 10", "alpha", "zeta"]);
    }

    #[test]
    fn folders_listing_skips_hidden_system_files() {
        let dir = std::env::temp_dir().join(format!("nest-provider-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("Jeux")).unwrap();
        std::fs::write(dir.join("notes.txt"), "x").unwrap();
        std::fs::write(dir.join("desktop.ini"), "x").unwrap();
        let ini = crate::render::wide(&dir.join("desktop.ini").to_string_lossy());
        let ini: Vec<u16> = ini.into_iter().chain([0]).collect();
        unsafe {
            windows::Win32::Storage::FileSystem::SetFileAttributesW(
                windows::core::PCWSTR(ini.as_ptr()),
                windows::Win32::Storage::FileSystem::FILE_FLAGS_AND_ATTRIBUTES(
                    FILE_ATTRIBUTE_HIDDEN | FILE_ATTRIBUTE_SYSTEM,
                ),
            )
            .unwrap();
        }
        let mut names: Vec<String> =
            list_folders(&[dir.clone(), dir.clone()], ViewOptions::default())
                .into_iter()
                .map(|i| i.name)
                .collect();
        names.sort();
        assert_eq!(names, ["Jeux", "notes"]);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn natural_order() {
        use std::cmp::Ordering::*;
        assert_eq!(natural_cmp("a2", "a10"), Less);
        assert_eq!(natural_cmp("A", "a"), Equal);
        assert_eq!(natural_cmp("b", "a10"), Greater);
        assert_eq!(natural_cmp("x007", "x7"), Equal);
    }
}
