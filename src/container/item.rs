//! Items shown in a container: references to applications, shortcuts, files,
//! folders or shell items. NEST never copies nor deletes the original.

use std::path::Path;

use serde::{Deserialize, Serialize};

pub use super::slots::ItemId;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ItemKind {
    Application,
    Shortcut,
    InternetShortcut,
    Folder,
    File,
    /// Non-file-system shell item (e.g. `shell:AppsFolder\…`, `::{GUID}`).
    ShellItem,
}

impl ItemKind {
    /// Type read by screen readers (UIA ItemType).
    pub fn label(self) -> &'static str {
        match self {
            Self::Application => "Application",
            Self::Shortcut => "Raccourci",
            Self::InternetShortcut => "Raccourci Internet",
            Self::Folder => "Dossier",
            Self::File => "Fichier",
            Self::ShellItem => "Élément système",
        }
    }

    /// Classify a target. `is_dir` is passed in so the function stays pure.
    pub fn classify(target: &str, is_dir: bool) -> Self {
        if is_dir {
            return Self::Folder;
        }
        if target.starts_with("::") || target.to_ascii_lowercase().starts_with("shell:") {
            return Self::ShellItem;
        }
        match extension(target).as_deref() {
            Some("exe") => Self::Application,
            Some("lnk") => Self::Shortcut,
            Some("url") => Self::InternetShortcut,
            _ => Self::File,
        }
    }
}

fn extension(target: &str) -> Option<String> {
    Path::new(target)
        .extension()
        .map(|e| e.to_string_lossy().to_ascii_lowercase())
}

/// Identity of the original in the file system (NTFS / ReFS file ID and the
/// volume serial number). Lets NEST find an item again after it was renamed
/// or moved on the same volume outside NEST, without watching any folder.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FileRef {
    pub volume: u64,
    /// 128-bit file ID, 32 hexadecimal digits.
    pub id: String,
}

/// "Organisation" mode: a desktop shortcut physically moved into NEST's store.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Organized {
    /// Where the shortcut was on the desktop (restored there on demand).
    pub original_path: String,
    /// Where it lives now, inside `%LOCALAPPDATA%\NEST\shortcuts\`.
    pub stored_path: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Item {
    pub id: ItemId,
    /// File-system path or shell parsing name of the original element.
    pub target: String,
    pub kind: ItemKind,
    /// Name given by the shell when added.
    pub name: String,
    /// Name given by the user inside NEST (the original is never renamed).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub custom_name: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub organized: Option<Organized>,
    /// Absent in configurations written before 0.2.x: filled in lazily.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub file_ref: Option<FileRef>,
    /// Runtime only: the original cannot be found (never saved).
    #[serde(skip)]
    pub missing: bool,
}

impl Item {
    pub fn new(
        id: ItemId,
        target: impl Into<String>,
        is_dir: bool,
        shell_name: Option<String>,
    ) -> Self {
        let target = target.into();
        let kind = ItemKind::classify(&target, is_dir);
        let name = shell_name
            .filter(|n| !n.trim().is_empty())
            .unwrap_or_else(|| default_name(&target, kind));
        Self {
            id,
            target,
            kind,
            name,
            custom_name: None,
            organized: None,
            file_ref: None,
            missing: false,
        }
    }

    pub fn display_name(&self) -> &str {
        self.custom_name.as_deref().unwrap_or(&self.name)
    }

    /// The original is a file-system path NEST can track (not a virtual
    /// shell item, not a shortcut stored by the Organisation mode).
    pub fn is_tracked(&self) -> bool {
        self.organized.is_none() && is_fs_path(&self.target)
    }

    /// Point the item at a new path. The shell name follows when the user
    /// has not chosen a name of their own in NEST.
    pub fn retarget(&mut self, path: &str, is_dir: bool) {
        let follows = self.name == default_name(&self.target, self.kind);
        self.target = path.to_string();
        self.kind = ItemKind::classify(path, is_dir);
        if follows {
            self.name = default_name(path, self.kind);
        }
        self.missing = false;
    }

    /// Path to open / extract the icon from (the stored copy when organised).
    pub fn effective_path(&self) -> &str {
        self.organized
            .as_ref()
            .map_or(self.target.as_str(), |o| o.stored_path.as_str())
    }
}

/// Drive-letter or UNC path (as opposed to `::{GUID}` / `shell:` items).
pub fn is_fs_path(path: &str) -> bool {
    let p = path.as_bytes();
    (p.len() >= 3 && p[0].is_ascii_alphabetic() && p[1] == b':' && (p[2] == b'\\' || p[2] == b'/'))
        || path.starts_with("\\\\")
}

/// `target` moved from `old` to `new` (a rename of `old` itself or of one of
/// its parent folders): the new path, or `None` when `target` is elsewhere.
/// Case-insensitive, on whole path components.
pub fn rebase(target: &str, old: &str, new: &str) -> Option<String> {
    let old = old.trim_end_matches(['\\', '/']);
    let new = new.trim_end_matches(['\\', '/']);
    if target.len() < old.len() || !target.is_char_boundary(old.len()) {
        return None;
    }
    let (head, tail) = target.split_at(old.len());
    if !head.eq_ignore_ascii_case(old) && head.to_lowercase() != old.to_lowercase() {
        return None;
    }
    if tail.is_empty() {
        Some(new.to_string())
    } else if tail.starts_with(['\\', '/']) {
        Some(format!("{new}{tail}"))
    } else {
        None
    }
}

/// File name without the extension for launchers (`.exe`, `.lnk`, `.url`),
/// full file name otherwise.
pub fn default_name(target: &str, kind: ItemKind) -> String {
    let p = Path::new(target.trim_end_matches(['\\', '/']));
    let name = match kind {
        ItemKind::Application | ItemKind::Shortcut | ItemKind::InternetShortcut => p.file_stem(),
        _ => p.file_name(),
    };
    name.map(|n| n.to_string_lossy().into_owned())
        .filter(|n| !n.is_empty())
        .unwrap_or_else(|| target.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn classify_by_extension_and_kind() {
        assert_eq!(
            ItemKind::classify(r"C:\a\Steam.EXE", false),
            ItemKind::Application
        );
        assert_eq!(
            ItemKind::classify(r"C:\a\Code.lnk", false),
            ItemKind::Shortcut
        );
        assert_eq!(
            ItemKind::classify(r"C:\a\site.url", false),
            ItemKind::InternetShortcut
        );
        assert_eq!(ItemKind::classify(r"C:\a\notes.txt", false), ItemKind::File);
        assert_eq!(ItemKind::classify(r"C:\a\Projets", true), ItemKind::Folder);
        assert_eq!(
            ItemKind::classify(r"::{20D04FE0-3AEA-1069-A2D8-08002B30309D}", false),
            ItemKind::ShellItem
        );
        assert_eq!(
            ItemKind::classify(r"shell:AppsFolder\Microsoft.WindowsCalculator", false),
            ItemKind::ShellItem
        );
    }

    #[test]
    fn default_names() {
        assert_eq!(
            Item::new(1, r"C:\x\Visual Studio Code.lnk", false, None).name,
            "Visual Studio Code"
        );
        assert_eq!(
            Item::new(1, r"C:\x\rapport.pdf", false, None).name,
            "rapport.pdf"
        );
        assert_eq!(Item::new(1, r"C:\x\Projets\", true, None).name, "Projets");
        assert_eq!(Item::new(1, r"C:\", true, None).name, r"C:\");
        assert_eq!(
            Item::new(1, "::{GUID}", false, Some("Ce PC".into())).name,
            "Ce PC"
        );
    }

    #[test]
    fn rebase_whole_components_only() {
        let t = r"C:\Users\u\Desktop\__JEUX";
        assert_eq!(
            rebase(
                t,
                r"C:\Users\u\Desktop\__JEUX",
                r"C:\Users\u\Desktop\__Jeux2"
            )
            .as_deref(),
            Some(r"C:\Users\u\Desktop\__Jeux2")
        );
        assert_eq!(
            rebase(
                r"C:\Users\u\Desktop\__JEUX\a.docx",
                r"c:\users\u\desktop\__jeux",
                r"D:\J"
            )
            .as_deref(),
            Some(r"D:\J\a.docx")
        );
        assert_eq!(rebase(r"C:\Users\u\Desktop\__JEUX2", t, r"C:\X"), None);
        assert_eq!(rebase(r"C:\Other", t, r"C:\X"), None);
    }

    #[test]
    fn retarget_keeps_custom_names() {
        let mut i = Item::new(1, r"C:\d\__JEUX", true, None);
        i.missing = true;
        i.retarget(r"C:\Docs\Sauvegarde\__JEUX", true);
        assert_eq!(i.target, r"C:\Docs\Sauvegarde\__JEUX");
        assert_eq!(i.name, "__JEUX");
        assert!(!i.missing);
        i.retarget(r"C:\Docs\Jeux vidéo", true);
        assert_eq!(i.name, "Jeux vidéo");
        i.custom_name = Some("🎮 Jeux".into());
        i.name = "nom du shell".into();
        i.retarget(r"C:\Docs\Autre", true);
        assert_eq!(i.name, "nom du shell");
        assert_eq!(i.display_name(), "🎮 Jeux");
        assert_eq!(i.kind, ItemKind::Folder);
    }

    #[test]
    fn old_configurations_load_without_file_ref() {
        let json = r#"{"id":8,"target":"C:\\Users\\User\\Desktop\\__JEUX","kind":"folder","name":"__JEUX"}"#;
        let i: Item = serde_json::from_str(json).unwrap();
        assert_eq!(i.file_ref, None);
        assert!(!i.missing);
        let mut j = i.clone();
        j.missing = true;
        assert_eq!(
            serde_json::to_string(&j).unwrap(),
            json,
            "runtime flag never saved"
        );
    }

    #[test]
    fn tracked_items() {
        assert!(Item::new(1, r"C:\a\b.txt", false, None).is_tracked());
        assert!(Item::new(1, r"\\srv\share\b", true, None).is_tracked());
        assert!(!Item::new(1, "::{GUID}", false, None).is_tracked());
    }

    #[test]
    fn custom_name_and_organized_path() {
        let mut i = Item::new(7, r"C:\Users\u\Desktop\Jeu.lnk", false, None);
        assert_eq!(i.display_name(), "Jeu");
        i.custom_name = Some("🎮 Mon jeu".into());
        assert_eq!(i.display_name(), "🎮 Mon jeu");
        assert_eq!(i.effective_path(), r"C:\Users\u\Desktop\Jeu.lnk");
        i.organized = Some(Organized {
            original_path: i.target.clone(),
            stored_path: r"C:\L\NEST\shortcuts\7_Jeu.lnk".into(),
        });
        assert_eq!(i.effective_path(), r"C:\L\NEST\shortcuts\7_Jeu.lnk");
        let json = serde_json::to_string(&i).unwrap();
        assert_eq!(serde_json::from_str::<Item>(&json).unwrap(), i);
    }
}
