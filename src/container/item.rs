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

    pub fn label(self) -> &'static str {
        match self {
            Self::Application => "Application",
            Self::Shortcut => "Raccourci",
            Self::InternetShortcut => "Raccourci Internet",
            Self::Folder => "Dossier",
            Self::File => "Fichier",
            Self::ShellItem => "Élément du Shell",
        }
    }
}

fn extension(target: &str) -> Option<String> {
    Path::new(target)
        .extension()
        .map(|e| e.to_string_lossy().to_ascii_lowercase())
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
        }
    }

    pub fn display_name(&self) -> &str {
        self.custom_name.as_deref().unwrap_or(&self.name)
    }

    /// Path to open / extract the icon from (the stored copy when organised).
    pub fn effective_path(&self) -> &str {
        self.organized
            .as_ref()
            .map_or(self.target.as_str(), |o| o.stored_path.as_str())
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
