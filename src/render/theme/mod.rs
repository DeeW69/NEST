//! Adaptive Theme Engine for the NEST interface (settings, GRID picker,
//! dialogs, tooltips). Container colours never come from here: each
//! container keeps its own style.
//!
//! * [`ThemeMode::System`] (default) follows the Windows *app* theme
//!   (`AppsUseLightTheme`, read only); [`ThemeMode::Light`] and
//!   [`ThemeMode::Dark`] force a theme. The choice is persisted.
//! * Fallback when the value is absent or unreadable: `SystemUsesLightTheme`,
//!   then dark (NEST's reference look).
//! * High contrast always wins, whatever the mode: the palette is then built
//!   from the system colours.
//! * Changes are detected through `WM_SETTINGCHANGE` / `WM_SYSCOLORCHANGE`
//!   received by the main window (no polling); open windows are redrawn
//!   in place.

pub mod dark;
pub mod light;
pub mod system;

use std::cell::Cell;

pub use dark::DARK;
pub use light::LIGHT;
use serde::{Deserialize, Serialize};

use super::design::palette::Palette;

/// User preference.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ThemeMode {
    #[default]
    System,
    Light,
    Dark,
}

impl ThemeMode {
    pub fn label(self) -> &'static str {
        match self {
            Self::System => "Système",
            Self::Light => "Clair",
            Self::Dark => "Sombre",
        }
    }

    pub const ALL: [ThemeMode; 3] = [Self::System, Self::Light, Self::Dark];
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ThemeKind {
    Light,
    Dark,
    HighContrast,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Theme {
    pub kind: ThemeKind,
    pub palette: Palette,
}

impl Theme {
    pub const fn dark() -> Self {
        Self {
            kind: ThemeKind::Dark,
            palette: DARK,
        }
    }

    pub const fn light() -> Self {
        Self {
            kind: ThemeKind::Light,
            palette: LIGHT,
        }
    }

    /// Dark background (for DWM dark-mode window attributes).
    #[allow(dead_code)] // TODO(lot 3): used by the settings window.
    pub fn is_dark(&self) -> bool {
        self.palette.background.luminance() < 0.5
    }
}

/// Windows settings the theme depends on.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct SystemTheme {
    pub apps_light: Option<bool>,
    pub system_light: Option<bool>,
    /// High-contrast palette when high contrast is on.
    pub high_contrast: Option<Palette>,
}

/// Pure resolution of the theme to use.
pub fn resolve(mode: ThemeMode, sys: &SystemTheme) -> Theme {
    if let Some(palette) = sys.high_contrast {
        return Theme {
            kind: ThemeKind::HighContrast,
            palette,
        };
    }
    let light = match mode {
        ThemeMode::Light => true,
        ThemeMode::Dark => false,
        ThemeMode::System => sys.apps_light.or(sys.system_light).unwrap_or(false),
    };
    if light {
        Theme::light()
    } else {
        Theme::dark()
    }
}

thread_local! {
    static MODE: Cell<ThemeMode> = const { Cell::new(ThemeMode::System) };
    static SYSTEM: Cell<Option<SystemTheme>> = const { Cell::new(None) };
}

fn system() -> SystemTheme {
    SYSTEM.with(|s| match s.get() {
        Some(v) => v,
        None => {
            let v = system::read();
            s.set(Some(v));
            v
        }
    })
}

/// Theme in effect now.
pub fn current() -> Theme {
    resolve(mode(), &system())
}

pub fn mode() -> ThemeMode {
    MODE.with(Cell::get)
}

/// Change the preference; returns `true` when the visible theme changed.
pub fn set_mode(mode: ThemeMode) -> bool {
    let before = current();
    MODE.with(|m| m.set(mode));
    let after = current();
    tracing::info!("theme mode {mode:?} -> {:?}", after.kind);
    before != after
}

/// Re-read the Windows settings; returns `true` when the theme changed.
pub fn refresh() -> bool {
    let before = current();
    SYSTEM.with(|s| s.set(Some(system::read())));
    let after = current();
    if before != after {
        tracing::info!(
            "Windows theme changed: {:?} -> {:?}",
            before.kind,
            after.kind
        );
    }
    before != after
}

/// Description for logs and automation.
pub fn describe() -> String {
    let sys = system();
    format!(
        "mode={:?} theme={:?} apps_light={:?} system_light={:?} high_contrast={}",
        mode(),
        current().kind,
        sys.apps_light,
        sys.system_light,
        sys.high_contrast.is_some()
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sys(apps: Option<bool>, system: Option<bool>) -> SystemTheme {
        SystemTheme {
            apps_light: apps,
            system_light: system,
            high_contrast: None,
        }
    }

    #[test]
    fn system_mode_follows_apps_use_light_theme() {
        assert_eq!(
            resolve(ThemeMode::System, &sys(Some(true), None)).kind,
            ThemeKind::Light
        );
        assert_eq!(
            resolve(ThemeMode::System, &sys(Some(false), Some(true))).kind,
            ThemeKind::Dark
        );
    }

    #[test]
    fn fallback_when_the_value_is_missing() {
        assert_eq!(
            resolve(ThemeMode::System, &sys(None, Some(true))).kind,
            ThemeKind::Light
        );
        assert_eq!(
            resolve(ThemeMode::System, &sys(None, None)).kind,
            ThemeKind::Dark
        );
    }

    #[test]
    fn forced_modes_ignore_windows() {
        assert_eq!(
            resolve(ThemeMode::Light, &sys(Some(false), None)).kind,
            ThemeKind::Light
        );
        assert_eq!(
            resolve(ThemeMode::Dark, &sys(Some(true), None)).kind,
            ThemeKind::Dark
        );
        assert_eq!(resolve(ThemeMode::Dark, &sys(None, None)).palette, DARK);
        assert_eq!(resolve(ThemeMode::Light, &sys(None, None)).palette, LIGHT);
    }

    #[test]
    fn high_contrast_always_wins() {
        let s = SystemTheme {
            apps_light: Some(true),
            system_light: Some(true),
            high_contrast: Some(DARK),
        };
        for m in ThemeMode::ALL {
            assert_eq!(resolve(m, &s).kind, ThemeKind::HighContrast);
        }
    }

    #[test]
    fn mode_serialises_in_lowercase_with_default() {
        assert_eq!(serde_json::to_string(&ThemeMode::Dark).unwrap(), "\"dark\"");
        assert_eq!(
            serde_json::from_str::<ThemeMode>("\"light\"").unwrap(),
            ThemeMode::Light
        );
        assert_eq!(ThemeMode::default(), ThemeMode::System);
    }
}
