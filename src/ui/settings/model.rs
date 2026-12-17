//! Values edited by the settings window. Pure: built from a container,
//! applied back to it; the window keeps a snapshot for "Annuler".

use crate::container::grid::{GridConfig, MAX_ICON_SIZE, MAX_SPACING, MIN_ICON_SIZE};
use crate::container::model::Container;
use crate::container::style::{Rgb, Style, MAX_BORDER_WIDTH, MAX_CORNER_RADIUS};

#[derive(Debug, Clone, PartialEq)]
pub struct Model {
    pub title: String,
    pub style: Style,
    pub grid: GridConfig,
    pub locked: bool,
    pub minimized: bool,
}

impl Model {
    pub fn from_container(c: &Container) -> Self {
        Self {
            title: c.title.clone(),
            style: c.style,
            grid: c.grid,
            locked: c.locked,
            minimized: c.minimized,
        }
    }

    /// Write everything except `minimized` (changed through the app, which
    /// keeps the expanded height) into the container.
    pub fn apply_to(&self, c: &mut Container) {
        c.title = self.title.clone();
        c.style = self.style.sanitized();
        c.grid = self.grid;
        c.locked = self.locked;
    }

    pub fn color(&self, target: ColorTarget) -> Rgb {
        match target {
            ColorTarget::Background => self.style.background,
            ColorTarget::Title => self.style.title_color,
            ColorTarget::Text => self.style.text_color,
            ColorTarget::Border => self.style.border_color,
        }
    }

    pub fn set_color(&mut self, target: ColorTarget, c: Rgb) {
        match target {
            ColorTarget::Background => self.style.background = c,
            ColorTarget::Title => self.style.title_color = c,
            ColorTarget::Text => self.style.text_color = c,
            ColorTarget::Border => self.style.border_color = c,
        }
    }

    /// "Réinitialiser": default appearance and layout, grid size, title and
    /// behaviour kept.
    pub fn reset_defaults(&mut self) {
        self.style = Style::default();
        let size = self.grid.size();
        self.grid = GridConfig::default();
        self.grid.set_size(size);
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ColorTarget {
    Background,
    Title,
    Text,
    Border,
}

impl ColorTarget {
    pub const ALL: [ColorTarget; 4] = [Self::Background, Self::Title, Self::Text, Self::Border];

    pub fn label(self) -> &'static str {
        match self {
            Self::Background => "Fond",
            Self::Title => "Titre",
            Self::Text => "Texte",
            Self::Border => "Bordure",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum SliderId {
    Opacity,
    BorderWidth,
    Radius,
    IconSize,
    SpacingX,
    SpacingY,
    Padding,
}

impl SliderId {
    /// Automation index order (same as V0.2.0).
    pub const ALL: [SliderId; 7] = [
        Self::Opacity,
        Self::BorderWidth,
        Self::Radius,
        Self::IconSize,
        Self::SpacingX,
        Self::SpacingY,
        Self::Padding,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Self::Opacity => "Opacité du fond",
            Self::BorderWidth => "Épaisseur de la bordure",
            Self::Radius => "Rayon des angles",
            Self::IconSize => "Taille des icônes",
            Self::SpacingX => "Espacement horizontal",
            Self::SpacingY => "Espacement vertical",
            Self::Padding => "Marges internes",
        }
    }

    pub fn range(self) -> (u16, u16) {
        match self {
            Self::Opacity => (0, 100),
            Self::BorderWidth => (0, u16::from(MAX_BORDER_WIDTH)),
            Self::Radius => (0, u16::from(MAX_CORNER_RADIUS)),
            Self::IconSize => (MIN_ICON_SIZE, MAX_ICON_SIZE),
            Self::SpacingX | Self::SpacingY | Self::Padding => (0, MAX_SPACING),
        }
    }

    pub fn unit(self) -> &'static str {
        match self {
            Self::Opacity => " %",
            _ => " px",
        }
    }

    pub fn get(self, m: &Model) -> u16 {
        match self {
            Self::Opacity => u16::from(m.style.background_opacity),
            Self::BorderWidth => u16::from(m.style.border_width),
            Self::Radius => u16::from(m.style.corner_radius),
            Self::IconSize => m.grid.icon_size(),
            Self::SpacingX => m.grid.spacing_x,
            Self::SpacingY => m.grid.spacing_y,
            Self::Padding => m.grid.padding,
        }
    }

    /// Set a value (clamped to the range); returns whether it changed.
    pub fn set(self, m: &mut Model, v: u16) -> bool {
        let (min, max) = self.range();
        let v = v.clamp(min, max);
        if self.get(m) == v {
            return false;
        }
        match self {
            Self::Opacity => m.style.background_opacity = v as u8,
            Self::BorderWidth => m.style.border_width = v as u8,
            Self::Radius => m.style.corner_radius = v as u8,
            Self::IconSize => {
                let _ = m.grid.set_icon_size(v);
            }
            Self::SpacingX => m.grid.spacing_x = v,
            Self::SpacingY => m.grid.spacing_y = v,
            Self::Padding => m.grid.padding = v,
        }
        true
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ToggleId {
    ShowTitle,
    Shadow,
    ShowLabels,
    Locked,
    Minimized,
}

impl ToggleId {
    pub fn label(self) -> &'static str {
        match self {
            Self::ShowTitle => "Afficher le titre",
            Self::Shadow => "Ombre",
            Self::ShowLabels => "Afficher le nom des éléments",
            Self::Locked => "Verrouiller la position et la taille",
            Self::Minimized => "Réduire au titre",
        }
    }

    pub fn description(self) -> Option<&'static str> {
        match self {
            Self::ShowTitle => Some("Les boutons ⚙ et ― restent visibles."),
            Self::Locked => Some("Empêche le déplacement et le redimensionnement."),
            Self::Minimized => {
                Some("Le container n'affiche que sa barre de titre (ou double-clic sur le titre).")
            }
            Self::Shadow | Self::ShowLabels => None,
        }
    }

    pub fn get(self, m: &Model) -> bool {
        match self {
            Self::ShowTitle => m.style.show_title,
            Self::Shadow => m.style.shadow,
            Self::ShowLabels => m.grid.show_labels,
            Self::Locked => m.locked,
            Self::Minimized => m.minimized,
        }
    }

    pub fn set(self, m: &mut Model, on: bool) {
        match self {
            Self::ShowTitle => m.style.show_title = on,
            Self::Shadow => m.style.shadow = on,
            Self::ShowLabels => m.grid.show_labels = on,
            Self::Locked => m.locked = on,
            Self::Minimized => m.minimized = on,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::container::grid::GridSize;
    use crate::container::model::Rect;

    fn sample() -> Container {
        let mut c = Container::new(1, "🎮 Gaming", Rect::new(10, 10, 300, 200));
        c.style.background = Rgb(1, 2, 3);
        c.grid.set_size(GridSize::new(3, 4).unwrap());
        c
    }

    #[test]
    fn round_trip_through_a_container() {
        let c = sample();
        let mut m = Model::from_container(&c);
        m.title = "Projets".into();
        m.set_color(ColorTarget::Border, Rgb(9, 9, 9));
        assert!(SliderId::Opacity.set(&mut m, 40));
        ToggleId::Locked.set(&mut m, true);
        let mut c2 = c.clone();
        m.apply_to(&mut c2);
        assert_eq!(c2.title, "Projets");
        assert_eq!(c2.style.border_color, Rgb(9, 9, 9));
        assert_eq!(c2.style.background_opacity, 40);
        assert!(c2.locked);
        assert_eq!(
            Model::from_container(&c2).color(ColorTarget::Background),
            Rgb(1, 2, 3)
        );
    }

    #[test]
    fn sliders_clamp_and_report_changes() {
        let mut m = Model::from_container(&sample());
        for s in SliderId::ALL {
            let (min, max) = s.range();
            assert!(min < max);
            s.set(&mut m, max + 50);
            assert_eq!(s.get(&m), max, "{s:?}");
            s.set(&mut m, 0);
            assert_eq!(s.get(&m), min, "{s:?}");
            assert!(!s.set(&mut m, min));
        }
    }

    #[test]
    fn reset_keeps_title_grid_size_and_behaviour() {
        let mut m = Model::from_container(&sample());
        m.locked = true;
        m.style.background_opacity = 10;
        m.grid.spacing_x = 30;
        m.reset_defaults();
        assert_eq!(m.style, Style::default());
        assert_eq!(m.grid.size(), GridSize::new(3, 4).unwrap());
        assert_eq!(m.grid.spacing_x, GridConfig::default().spacing_x);
        assert!(m.locked);
        assert_eq!(m.title, "🎮 Gaming");
    }

    #[test]
    fn toggles_round_trip() {
        let mut m = Model::from_container(&sample());
        for t in [
            ToggleId::ShowTitle,
            ToggleId::Shadow,
            ToggleId::ShowLabels,
            ToggleId::Locked,
            ToggleId::Minimized,
        ] {
            let v = t.get(&m);
            t.set(&mut m, !v);
            assert_eq!(t.get(&m), !v, "{t:?}");
        }
    }
}
