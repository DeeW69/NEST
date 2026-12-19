//! Persistence of the containers in `%LOCALAPPDATA%\NEST\containers.json`.
//!
//! * Versioned schema (`version`), containers stored front-most first (the
//!   stacking order), every field with a default so older files still load.
//! * Atomic write: the new content goes to `containers.json.tmp` (flushed to
//!   disk), the previous good file is kept as `containers.json.bak`, then the
//!   temporary file replaces the main one (`MoveFileEx` replace semantics).
//! * One timestamped copy per session in `backups\` (the 5 newest are kept).
//! * Corruption: an unreadable file is moved aside (`containers.corrupt-…`),
//!   never overwritten, and the newest readable backup is used instead.

use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::container::grid::GridConfig;
use crate::container::item::Item;
use crate::container::model::{Container, ContainerId, Rect};
use crate::container::slots::Slots;
use crate::container::style::Style;
use crate::render::theme::ThemeMode;

pub const FILE_NAME: &str = "containers.json";
pub const SCHEMA_VERSION: u32 = 1;
const KEEP_BACKUPS: usize = 5;

#[derive(Debug, Serialize, Deserialize)]
struct FileDto {
    version: u32,
    #[serde(default)]
    app: String,
    #[serde(default)]
    containers: Vec<ContainerDto>,
    #[serde(default)]
    preferences: Preferences,
}

/// Application-wide preferences (added after V0.2.0: absent = defaults).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Preferences {
    pub theme: ThemeMode,
    /// NEST desktop layer (D17), off unless the user turns it on.
    #[serde(skip_serializing_if = "is_false")]
    pub desktop_layer: bool,
}

fn is_false(b: &bool) -> bool {
    !*b
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
struct RectDto {
    x: i32,
    y: i32,
    width: i32,
    height: i32,
}

impl Default for RectDto {
    fn default() -> Self {
        Self {
            x: 100,
            y: 100,
            width: 360,
            height: 320,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
struct ContainerDto {
    id: ContainerId,
    title: String,
    rect: RectDto,
    expanded_height: i32,
    minimized: bool,
    locked: bool,
    grid: GridConfig,
    style: Style,
    slots: Slots,
    items: Vec<Item>,
}

impl Default for ContainerDto {
    fn default() -> Self {
        Self {
            id: 0,
            title: String::new(),
            rect: RectDto::default(),
            expanded_height: 0,
            minimized: false,
            locked: false,
            grid: GridConfig::default(),
            style: Style::default(),
            slots: Slots::new(),
            items: Vec::new(),
        }
    }
}

impl From<&Container> for ContainerDto {
    fn from(c: &Container) -> Self {
        Self {
            id: c.id,
            title: c.title.clone(),
            rect: RectDto {
                x: c.rect.x,
                y: c.rect.y,
                width: c.rect.width,
                height: c.rect.height,
            },
            expanded_height: c.expanded_height,
            minimized: c.minimized,
            locked: c.locked,
            grid: c.grid,
            style: c.style,
            slots: c.slots.clone(),
            items: c.items.clone(),
        }
    }
}

impl ContainerDto {
    fn into_container(self) -> Container {
        let rect = Rect::new(
            self.rect.x,
            self.rect.y,
            self.rect.width.max(1),
            self.rect.height.max(1),
        );
        let mut c = Container::new(self.id, self.title, rect);
        c.expanded_height = if self.expanded_height > 0 {
            self.expanded_height
        } else {
            rect.height
        };
        c.minimized = self.minimized;
        c.locked = self.locked;
        c.grid = self.grid;
        c.style = self.style.sanitized();
        c.slots = self.slots;
        c.items = self.items;
        c
    }
}

/// Serialise containers given front-most first, with the preferences.
pub fn to_json(front_to_back: &[Container], preferences: Preferences) -> String {
    let file = FileDto {
        version: SCHEMA_VERSION,
        app: format!("NEST {}", env!("CARGO_PKG_VERSION")),
        containers: front_to_back.iter().map(ContainerDto::from).collect(),
        preferences,
    };
    serde_json::to_string_pretty(&file).unwrap_or_default()
}

/// Parse a file; containers come back front-most first. Duplicate container
/// ids are renumbered so nothing is lost.
pub fn from_json(text: &str) -> Result<Vec<Container>, String> {
    parse(text).map(|(containers, _)| containers)
}

/// Containers and preferences of a file.
pub fn parse(text: &str) -> Result<(Vec<Container>, Preferences), String> {
    let file: FileDto = serde_json::from_str(text).map_err(|e| e.to_string())?;
    if file.version > SCHEMA_VERSION {
        tracing::warn!(
            "containers.json has schema {} (this NEST knows {SCHEMA_VERSION}): loading what is understood",
            file.version
        );
    }
    let preferences = file.preferences;
    let mut seen = std::collections::HashSet::new();
    let mut next = file.containers.iter().map(|c| c.id).max().unwrap_or(0) + 1;
    let containers = file
        .containers
        .into_iter()
        .map(|mut dto| {
            if dto.id == 0 || !seen.insert(dto.id) {
                dto.id = next;
                seen.insert(next);
                next += 1;
            }
            dto.into_container()
        })
        .collect();
    Ok((containers, preferences))
}

/// Write `text` to `dir/containers.json` atomically, keeping the previous
/// file as `.bak`.
pub fn save_atomic(dir: &Path, text: &str) -> std::io::Result<()> {
    fs::create_dir_all(dir)?;
    let main = dir.join(FILE_NAME);
    let tmp = dir.join(format!("{FILE_NAME}.tmp"));
    {
        let mut f = fs::File::create(&tmp)?;
        f.write_all(text.as_bytes())?;
        f.sync_all()?;
    }
    if main.exists() {
        // Only a readable file becomes the backup.
        if fs::read_to_string(&main)
            .ok()
            .is_some_and(|t| from_json(&t).is_ok())
        {
            let _ = fs::copy(&main, dir.join(format!("{FILE_NAME}.bak")));
        }
    }
    fs::rename(&tmp, &main)
}

/// Where the loaded configuration came from.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Source {
    /// No file yet (first run).
    Fresh,
    Main,
    /// The main file was unreadable; this backup was used.
    Backup(PathBuf),
    /// Nothing readable at all: start empty (corrupt files kept aside).
    Unrecoverable,
}

#[derive(Debug)]
pub struct Loaded {
    pub containers: Vec<Container>,
    pub preferences: Preferences,
    pub source: Source,
    /// Where an unreadable main file was moved.
    pub corrupt_moved_to: Option<PathBuf>,
}

fn timestamp() -> String {
    let secs = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    format!("{secs}")
}

fn backups_dir(dir: &Path) -> PathBuf {
    dir.join("backups")
}

/// Backup candidates, best first: `.bak`, then `backups\` newest first.
fn candidates(dir: &Path) -> Vec<PathBuf> {
    let mut out = vec![dir.join(format!("{FILE_NAME}.bak"))];
    if let Ok(entries) = fs::read_dir(backups_dir(dir)) {
        let mut files: Vec<PathBuf> = entries
            .filter_map(|e| e.ok().map(|e| e.path()))
            .filter(|p| p.extension().is_some_and(|x| x == "json"))
            .collect();
        files.sort();
        files.reverse();
        out.extend(files);
    }
    out
}

/// Load the configuration, recovering from corruption.
pub fn load(dir: &Path) -> Loaded {
    let main = dir.join(FILE_NAME);
    let text = match fs::read_to_string(&main) {
        Ok(t) => t,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
            // A crash between the temporary write and the rename leaves a
            // complete .tmp only if it parses.
            return match recover_from(&candidates(dir)) {
                Some((containers, preferences, from)) => Loaded {
                    containers,
                    preferences,
                    source: Source::Backup(from),
                    corrupt_moved_to: None,
                },
                None => Loaded {
                    containers: Vec::new(),
                    preferences: Preferences::default(),
                    source: Source::Fresh,
                    corrupt_moved_to: None,
                },
            };
        }
        Err(_) => String::new(),
    };
    match parse(&text) {
        Ok((containers, preferences)) => Loaded {
            containers,
            preferences,
            source: Source::Main,
            corrupt_moved_to: None,
        },
        Err(e) => {
            tracing::error!("containers.json unreadable: {e}");
            let aside = dir.join(format!("containers.corrupt-{}.json", timestamp()));
            let moved = fs::rename(&main, &aside).ok().map(|_| aside);
            match recover_from(&candidates(dir)) {
                Some((containers, preferences, from)) => Loaded {
                    containers,
                    preferences,
                    source: Source::Backup(from),
                    corrupt_moved_to: moved,
                },
                None => Loaded {
                    containers: Vec::new(),
                    preferences: Preferences::default(),
                    source: Source::Unrecoverable,
                    corrupt_moved_to: moved,
                },
            }
        }
    }
}

fn recover_from(candidates: &[PathBuf]) -> Option<(Vec<Container>, Preferences, PathBuf)> {
    candidates.iter().find_map(|p| {
        let text = fs::read_to_string(p).ok()?;
        parse(&text).ok().map(|(c, prefs)| (c, prefs, p.clone()))
    })
}

/// Copy the current file to `backups\containers-<time>.json` (once per
/// session) and keep the newest [`KEEP_BACKUPS`].
pub fn session_backup(dir: &Path) {
    let main = dir.join(FILE_NAME);
    if !main.exists() {
        return;
    }
    let bdir = backups_dir(dir);
    if fs::create_dir_all(&bdir).is_err() {
        return;
    }
    let _ = fs::copy(&main, bdir.join(format!("containers-{}.json", timestamp())));
    if let Ok(entries) = fs::read_dir(&bdir) {
        let mut files: Vec<PathBuf> = entries.filter_map(|e| e.ok().map(|e| e.path())).collect();
        files.sort();
        while files.len() > KEEP_BACKUPS {
            let _ = fs::remove_file(files.remove(0));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::container::grid::GridSize;

    fn temp_dir(name: &str) -> PathBuf {
        let d =
            std::env::temp_dir().join(format!("nest-storage-test-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&d);
        fs::create_dir_all(&d).unwrap();
        d
    }

    fn sample() -> Vec<Container> {
        let mut a = Container::new(3, "🎮 Gaming", Rect::new(10, 20, 300, 200));
        a.grid.set_size(GridSize::new(3, 4).unwrap());
        a.grid.auto_resize = false;
        a.style.background_opacity = 42;
        a.locked = true;
        a.add_items(
            vec![Item::new(7, r"C:\Windows\notepad.exe", false, None)],
            Some(2),
        );
        let mut b = Container::new(1, "💻 Dev", Rect::new(400, 20, 300, 60));
        b.minimized = true;
        b.expanded_height = 280;
        vec![a, b]
    }

    #[test]
    fn round_trip_keeps_everything_and_the_order() {
        let text = to_json(&sample(), Preferences::default());
        let back = from_json(&text).unwrap();
        assert_eq!(back, sample());
        assert!(text.contains("\"columns\": 3") && text.contains("\"rows\": 4"));
        assert!(text.contains("\"version\": 1"));
    }

    #[test]
    fn missing_fields_get_defaults_and_duplicate_ids_are_renumbered() {
        let text = r#"{"version":1,"containers":[
            {"id":5,"title":"A","grid":{"columns":4,"rows":3,"auto_resize":true}},
            {"id":5,"title":"B"}]}"#;
        let c = from_json(text).unwrap();
        assert_eq!(c.len(), 2);
        assert_ne!(c[0].id, c[1].id);
        assert_eq!(c[0].style, Style::default());
        assert_eq!(c[1].title, "B");
    }

    #[test]
    fn preferences_round_trip_and_default_when_absent() {
        let prefs = Preferences {
            theme: ThemeMode::Light,
            desktop_layer: true,
        };
        let text = to_json(&sample(), prefs);
        assert!(text.contains("\"theme\": \"light\""));
        assert_eq!(parse(&text).unwrap().1, prefs);
        // Files written by V0.2.0 have no preferences: System theme.
        let old = r#"{"version":1,"containers":[]}"#;
        assert_eq!(parse(old).unwrap().1.theme, ThemeMode::System);
    }
    #[test]
    fn invalid_grid_is_rejected_not_silently_changed() {
        let text = r#"{"version":1,"containers":[{"id":1,"grid":{"columns":9,"rows":3}}]}"#;
        assert!(from_json(text).is_err());
    }

    #[test]
    fn atomic_save_keeps_a_backup_and_loads() {
        let dir = temp_dir("atomic");
        save_atomic(&dir, &to_json(&sample()[..1], Preferences::default())).unwrap();
        save_atomic(&dir, &to_json(&sample(), Preferences::default())).unwrap();
        assert!(!dir.join("containers.json.tmp").exists());
        let bak = fs::read_to_string(dir.join("containers.json.bak")).unwrap();
        assert_eq!(from_json(&bak).unwrap().len(), 1);
        let loaded = load(&dir);
        assert_eq!(loaded.source, Source::Main);
        assert_eq!(loaded.containers, sample());
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn corrupt_file_is_moved_aside_and_the_backup_is_used() {
        let dir = temp_dir("corrupt");
        save_atomic(&dir, &to_json(&sample(), Preferences::default())).unwrap();
        save_atomic(&dir, &to_json(&sample(), Preferences::default())).unwrap();
        fs::write(dir.join(FILE_NAME), "{ not json").unwrap();
        let loaded = load(&dir);
        assert!(matches!(loaded.source, Source::Backup(_)));
        assert_eq!(loaded.containers, sample());
        let aside = loaded.corrupt_moved_to.expect("corrupt file kept");
        assert_eq!(fs::read_to_string(aside).unwrap(), "{ not json");
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn first_run_and_unrecoverable() {
        let dir = temp_dir("fresh");
        assert_eq!(load(&dir).source, Source::Fresh);
        fs::write(dir.join(FILE_NAME), "garbage").unwrap();
        let loaded = load(&dir);
        assert_eq!(loaded.source, Source::Unrecoverable);
        assert!(loaded.containers.is_empty());
        assert!(loaded.corrupt_moved_to.is_some());
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn session_backups_are_capped() {
        let dir = temp_dir("backups");
        save_atomic(&dir, &to_json(&sample(), Preferences::default())).unwrap();
        for i in 0..8 {
            fs::create_dir_all(backups_dir(&dir)).unwrap();
            fs::write(
                backups_dir(&dir).join(format!("containers-{i:04}.json")),
                "{}",
            )
            .unwrap();
        }
        session_backup(&dir);
        assert_eq!(
            fs::read_dir(backups_dir(&dir)).unwrap().count(),
            KEEP_BACKUPS
        );
        let _ = fs::remove_dir_all(&dir);
    }
}
