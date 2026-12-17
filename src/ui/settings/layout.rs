//! Layout of the settings window: every widget and static text of a section
//! for a client size and a DPI. Pure (no Win32), unit-tested: the order of
//! `widgets` is the keyboard (Tab) order.

use super::model::{SliderId, ToggleId};
use crate::render::design::components::{color_picker, toggle};
use crate::render::design::metrics::{RectF, Scale};
use crate::render::design::tokens as tk;
use crate::render::design::typography::{self, TextStyle};

/// Default (and minimum) client size, logical pixels.
pub const DEFAULT_W: i32 = 760;
pub const DEFAULT_H: i32 = 640;

/// GRID matrix inside the Disposition section.
pub const GRID_CELL: f32 = 20.0;
pub const GRID_GAP: f32 = 4.0;
pub const GRID_N: u8 = 8;
const PRESET_COLUMNS: usize = 8;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Section {
    General,
    Appearance,
    Layout,
    Behavior,
}

impl Section {
    pub const ALL: [Section; 4] = [
        Self::General,
        Self::Appearance,
        Self::Layout,
        Self::Behavior,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Self::General => "Général",
            Self::Appearance => "Apparence",
            Self::Layout => "Disposition",
            Self::Behavior => "Comportement",
        }
    }

    /// Segoe Fluent Icons / MDL2 Assets glyph.
    pub fn glyph(self) -> char {
        match self {
            Self::General => '\u{E80F}',    // Home
            Self::Appearance => '\u{E790}', // Color
            Self::Layout => '\u{E8A9}',     // ViewAll
            Self::Behavior => '\u{E713}',   // Setting
        }
    }

    pub fn index(self) -> usize {
        Self::ALL.iter().position(|s| *s == self).unwrap_or(0)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum WidgetId {
    Close,
    Nav(Section),
    Theme,
    TitleInput,
    Toggle(ToggleId),
    ColorTarget,
    Sv,
    Hue,
    Presets,
    HexInput,
    RedInput,
    GreenInput,
    BlueInput,
    Slider(SliderId),
    Grid,
    ResizeMode,
    Reset,
    Cancel,
    Done,
}

impl WidgetId {
    pub fn is_text_input(self) -> bool {
        matches!(
            self,
            Self::TitleInput | Self::HexInput | Self::RedInput | Self::GreenInput | Self::BlueInput
        )
    }

    /// Accessible name.
    #[allow(dead_code)] // TODO(lot 4): UI Automation provider.
    pub fn name(self) -> String {
        match self {
            Self::Close => "Fermer".into(),
            Self::Nav(s) => s.label().into(),
            Self::Theme => "Thème de l'interface".into(),
            Self::TitleInput => "Titre du container".into(),
            Self::Toggle(t) => t.label().into(),
            Self::ColorTarget => "Couleur à modifier".into(),
            Self::Sv => "Saturation et luminosité".into(),
            Self::Hue => "Teinte".into(),
            Self::Presets => "Couleurs prédéfinies".into(),
            Self::HexInput => "Couleur hexadécimale".into(),
            Self::RedInput => "Rouge".into(),
            Self::GreenInput => "Vert".into(),
            Self::BlueInput => "Bleu".into(),
            Self::Slider(s) => s.label().into(),
            Self::Grid => "Grille (colonnes × lignes)".into(),
            Self::ResizeMode => "Mode de dimensionnement".into(),
            Self::Reset => "Réinitialiser".into(),
            Self::Cancel => "Annuler".into(),
            Self::Done => "Terminé".into(),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Widget {
    pub id: WidgetId,
    pub rect: RectF,
    /// Secondary area: slider value, toggle track, grid size label,
    /// resize-mode description, colour swatch of the HEX row.
    pub aux: Option<RectF>,
}

/// Static text of the layout.
#[derive(Debug, Clone, PartialEq)]
pub struct Label {
    pub rect: RectF,
    pub text: &'static str,
    pub style: TextStyle,
    pub secondary: bool,
    pub wrap: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Layout {
    pub title_bar: RectF,
    pub sidebar: RectF,
    pub content: RectF,
    pub footer: RectF,
    /// Container title shown at the top of the sidebar.
    pub sidebar_title: RectF,
    pub section_title: RectF,
    /// Live title-bar preview (Général).
    pub preview: Option<RectF>,
    pub cards: Vec<RectF>,
    pub labels: Vec<Label>,
    pub widgets: Vec<Widget>,
}

impl Layout {
    pub fn widget(&self, id: WidgetId) -> Option<&Widget> {
        self.widgets.iter().find(|w| w.id == id)
    }

    pub fn hit(&self, x: f32, y: f32) -> Option<WidgetId> {
        self.widgets
            .iter()
            .find(|w| w.rect.contains(x, y))
            .map(|w| w.id)
    }

    /// Widgets reachable with Tab, in order.
    pub fn focusables(&self) -> Vec<WidgetId> {
        self.widgets.iter().map(|w| w.id).collect()
    }
}

/// Grid matrix cell (column, row), 1-based, inside `matrix`.
pub fn grid_cell_rect(matrix: RectF, scale: f32, column: u8, row: u8) -> RectF {
    let step = (GRID_CELL + GRID_GAP) * scale;
    let x = matrix.left + f32::from(column - 1) * step;
    let y = matrix.top + f32::from(row - 1) * step;
    RectF::xywh(x, y, GRID_CELL * scale, GRID_CELL * scale)
}

/// Cell under a point; gaps belong to the cell before them.
pub fn grid_cell_at(matrix: RectF, scale: f32, x: f32, y: f32) -> Option<(u8, u8)> {
    if !matrix.contains(x, y) {
        return None;
    }
    let step = (GRID_CELL + GRID_GAP) * scale;
    let c = (((x - matrix.left) / step) as u8 + 1).clamp(1, GRID_N);
    let r = (((y - matrix.top) / step) as u8 + 1).clamp(1, GRID_N);
    Some((c, r))
}

pub fn grid_side(scale: f32) -> f32 {
    (f32::from(GRID_N) * GRID_CELL + f32::from(GRID_N - 1) * GRID_GAP) * scale
}

struct Builder {
    s: f32,
    labels: Vec<Label>,
    widgets: Vec<Widget>,
    cards: Vec<RectF>,
}

impl Builder {
    fn px(&self, v: f32) -> f32 {
        v * self.s
    }

    fn label(&mut self, rect: RectF, text: &'static str, style: TextStyle, secondary: bool) {
        self.labels.push(Label {
            rect,
            text,
            style,
            secondary,
            wrap: false,
        });
    }

    fn para(&mut self, rect: RectF, text: &'static str) {
        self.labels.push(Label {
            rect,
            text,
            style: typography::CAPTION,
            secondary: true,
            wrap: true,
        });
    }

    fn widget(&mut self, id: WidgetId, rect: RectF, aux: Option<RectF>) {
        self.widgets.push(Widget { id, rect, aux });
    }

    /// Toggle row inside a card; returns the bottom.
    fn toggle_row(&mut self, x0: f32, x1: f32, y: f32, id: ToggleId) -> f32 {
        let pad = self.px(tk::SPACE_L);
        let desc = id.description();
        let h = self.px(if desc.is_some() { 56.0 } else { tk::ROW_H });
        let row = RectF::new(x0, y, x1, y + h);
        let inner = row.inset_xy(pad, 0.0);
        let track = toggle::track(inner, self.s);
        let text_right = track.left - pad;
        match desc {
            Some(d) => {
                let mid = y + h / 2.0;
                self.label(
                    RectF::new(inner.left, mid - self.px(20.0), text_right, mid),
                    id.label(),
                    typography::BODY,
                    false,
                );
                self.label(
                    RectF::new(inner.left, mid, text_right, mid + self.px(18.0)),
                    d,
                    typography::CAPTION,
                    true,
                );
            }
            None => self.label(
                RectF::new(inner.left, y, text_right, y + h),
                id.label(),
                typography::BODY,
                false,
            ),
        }
        self.widget(WidgetId::Toggle(id), row, Some(track));
        y + h
    }

    /// Slider row inside a card; returns the bottom.
    fn slider_row(&mut self, x0: f32, x1: f32, y: f32, id: SliderId) -> f32 {
        let pad = self.px(tk::SPACE_L);
        let h = self.px(tk::ROW_H);
        let label_w = self.px(176.0);
        let value_w = self.px(56.0);
        let left = x0 + pad;
        let right = x1 - pad;
        self.label(
            RectF::new(left, y, left + label_w, y + h),
            id.label(),
            typography::BODY,
            false,
        );
        let slider = RectF::new(
            left + label_w + self.px(tk::SPACE_S),
            y,
            right - value_w - self.px(tk::SPACE_S),
            y + h,
        );
        let value = RectF::new(right - value_w, y, right, y + h);
        self.widget(WidgetId::Slider(id), slider, Some(value));
        y + h
    }
}

/// Layout of `section` for a client of `w`×`h` physical pixels.
pub fn layout(section: Section, w: i32, h: i32, scale: Scale) -> Layout {
    let s = scale.factor();
    let px = |v: f32| v * s;
    let (w, h) = (w as f32, h as f32);
    let title_bar = RectF::new(0.0, 0.0, w, px(tk::TITLE_BAR_H));
    let sidebar = RectF::new(0.0, title_bar.bottom, px(tk::SIDEBAR_W), h);
    let footer = RectF::new(sidebar.right, h - px(tk::FOOTER_H), w, h);
    let content = RectF::new(sidebar.right, title_bar.bottom, w, footer.top);
    let x0 = content.left + px(tk::SPACE_XXL);
    let x1 = content.right - px(tk::SPACE_XXL);
    let mut b = Builder {
        s,
        labels: Vec::new(),
        widgets: Vec::new(),
        cards: Vec::new(),
    };

    // Window chrome: close button, navigation, theme selector.
    let close_w = px(tk::CAPTION_BUTTON_W);
    b.widget(
        WidgetId::Close,
        RectF::new(w - close_w, 0.0, w, title_bar.bottom),
        None,
    );
    let side_pad = px(tk::SPACE_M);
    b.label(
        RectF::xywh(
            side_pad + px(4.0),
            title_bar.bottom + px(tk::SPACE_M),
            sidebar.width() - 2.0 * side_pad,
            px(16.0),
        ),
        "CONTAINER",
        typography::CAPTION,
        true,
    );
    let sidebar_title = RectF::xywh(
        side_pad + px(4.0),
        title_bar.bottom + px(30.0),
        sidebar.width() - 2.0 * side_pad - px(4.0),
        px(24.0),
    );
    let mut y = title_bar.bottom + px(68.0);
    for sec in Section::ALL {
        let r = RectF::xywh(
            side_pad,
            y,
            sidebar.width() - 2.0 * side_pad,
            px(tk::NAV_ITEM_H),
        );
        b.widget(WidgetId::Nav(sec), r, None);
        y += px(tk::NAV_ITEM_H + tk::SPACE_XS);
    }

    // Section body.
    let section_title = RectF::new(
        x0,
        title_bar.bottom + px(tk::SPACE_L),
        x1,
        title_bar.bottom + px(56.0),
    );
    let top = title_bar.bottom + px(72.0);
    let pad = px(tk::SPACE_L);
    let mut preview = None;
    match section {
        Section::General => {
            let card_top = top;
            let mut y = card_top + pad;
            b.label(
                RectF::new(x0 + pad, y, x1 - pad, y + px(20.0)),
                "Titre du container",
                typography::BODY_STRONG,
                false,
            );
            y += px(28.0);
            b.widget(
                WidgetId::TitleInput,
                RectF::new(x0 + pad, y, x1 - pad, y + px(tk::CONTROL_H)),
                None,
            );
            y += px(tk::CONTROL_H + 6.0);
            b.label(
                RectF::new(x0 + pad, y, x1 - pad, y + px(18.0)),
                "Emojis : touche Windows + . (point) pendant la saisie",
                typography::CAPTION,
                true,
            );
            y += px(30.0);
            b.label(
                RectF::new(x0 + pad, y, x1 - pad, y + px(18.0)),
                "Aperçu",
                typography::CAPTION,
                true,
            );
            y += px(22.0);
            preview = Some(RectF::new(x0 + pad, y, x1 - pad, y + px(40.0)));
            y += px(40.0) + pad;
            b.cards.push(RectF::new(x0, card_top, x1, y));
            let card_top = y + px(tk::SPACE_M);
            let bottom = b.toggle_row(x0, x1, card_top, ToggleId::ShowTitle);
            b.cards.push(RectF::new(x0, card_top, x1, bottom));
        }
        Section::Appearance => {
            b.widget(
                WidgetId::ColorTarget,
                RectF::new(x0, top, x1, top + px(tk::SEGMENT_H)),
                None,
            );
            let card_top = top + px(tk::SEGMENT_H + tk::SPACE_M);
            let y = card_top + pad;
            let sv = RectF::xywh(x0 + pad, y, px(220.0), px(132.0));
            let hue = RectF::xywh(sv.left, sv.bottom + px(10.0), sv.width(), px(tk::HUE_BAR_H));
            let rx = sv.right + px(tk::SPACE_XL);
            let rw = (x1 - pad - rx).max(px(200.0));
            let swatch = RectF::xywh(rx, y, px(tk::CONTROL_H), px(tk::CONTROL_H));
            b.widget(WidgetId::Sv, sv, None);
            b.widget(WidgetId::Hue, hue, None);
            b.widget(
                WidgetId::HexInput,
                RectF::new(
                    swatch.right + px(tk::SPACE_S),
                    y,
                    rx + rw,
                    y + px(tk::CONTROL_H),
                ),
                Some(swatch),
            );
            let cap_y = y + px(tk::CONTROL_H + 6.0);
            let in_y = cap_y + px(18.0);
            let gap = px(tk::SPACE_S);
            let iw = (rw - 2.0 * gap) / 3.0;
            for (i, (id, cap)) in [
                (WidgetId::RedInput, "Rouge"),
                (WidgetId::GreenInput, "Vert"),
                (WidgetId::BlueInput, "Bleu"),
            ]
            .into_iter()
            .enumerate()
            {
                let x = rx + i as f32 * (iw + gap);
                b.label(
                    RectF::xywh(x, cap_y, iw, px(16.0)),
                    cap,
                    typography::CAPTION,
                    true,
                );
                b.widget(id, RectF::xywh(x, in_y, iw, px(tk::CONTROL_H)), None);
            }
            let presets_y = in_y + px(tk::CONTROL_H + tk::SPACE_M);
            let (pw, ph) = color_picker::presets_size(PRESET_COLUMNS, s);
            b.widget(WidgetId::Presets, RectF::xywh(rx, presets_y, pw, ph), None);
            let bottom = (hue.bottom).max(presets_y + ph) + pad;
            b.cards.push(RectF::new(x0, card_top, x1, bottom));

            let card_top = bottom + px(tk::SPACE_M);
            let mut y = card_top + px(tk::SPACE_XS);
            for id in [SliderId::Opacity, SliderId::BorderWidth, SliderId::Radius] {
                y = b.slider_row(x0, x1, y, id);
            }
            y = b.toggle_row(x0, x1, y, ToggleId::Shadow);
            b.cards
                .push(RectF::new(x0, card_top, x1, y + px(tk::SPACE_XS)));
        }
        Section::Layout => {
            let card_top = top;
            let side = grid_side(s);
            let matrix = RectF::xywh(x0 + pad, card_top + pad, side, side);
            let rx = matrix.right + px(tk::SPACE_XL);
            let rw = x1 - pad - rx;
            b.label(
                RectF::xywh(rx, matrix.top, rw, px(20.0)),
                "Grille",
                typography::BODY_STRONG,
                false,
            );
            let size_label = RectF::xywh(rx, matrix.top + px(22.0), rw, px(20.0));
            b.widget(WidgetId::Grid, matrix, Some(size_label));
            b.para(
                RectF::xywh(rx, matrix.top + px(46.0), rw, px(36.0)),
                "Survolez pour prévisualiser, cliquez (ou Entrée) pour appliquer.",
            );
            let seg = RectF::xywh(rx, matrix.top + px(96.0), rw, px(tk::SEGMENT_H));
            let desc = RectF::xywh(rx, seg.bottom + px(tk::SPACE_S), rw, px(36.0));
            b.widget(WidgetId::ResizeMode, seg, Some(desc));
            let bottom = matrix.bottom + pad;
            b.cards.push(RectF::new(x0, card_top, x1, bottom));

            let card_top = bottom + px(tk::SPACE_M);
            let mut y = card_top + px(tk::SPACE_XS);
            for id in [
                SliderId::IconSize,
                SliderId::SpacingX,
                SliderId::SpacingY,
                SliderId::Padding,
            ] {
                y = b.slider_row(x0, x1, y, id);
            }
            y = b.toggle_row(x0, x1, y, ToggleId::ShowLabels);
            b.cards
                .push(RectF::new(x0, card_top, x1, y + px(tk::SPACE_XS)));
        }
        Section::Behavior => {
            let card_top = top;
            let y = b.toggle_row(x0, x1, card_top + px(tk::SPACE_XS), ToggleId::Locked);
            let y = b.toggle_row(x0, x1, y, ToggleId::Minimized);
            b.cards
                .push(RectF::new(x0, card_top, x1, y + px(tk::SPACE_XS)));
            let card_top = y + px(tk::SPACE_XS + tk::SPACE_M);
            let mut y = card_top + pad;
            b.label(
                RectF::new(x0 + pad, y, x1 - pad, y + px(20.0)),
                "Utilisation",
                typography::BODY_STRONG,
                false,
            );
            y += px(28.0);
            for line in [
                "Déplacer : glisser la barre de titre (sauf si le container est verrouillé).",
                "Redimensionner : bords et coins en Fixed Size ; en Auto Resize, la taille suit la grille.",
                "Réduire ou restaurer : bouton ― ou double-clic sur le titre.",
                "Glisser-déposer : un élément déposé est une référence ; l'original n'est jamais déplacé ni supprimé.",
            ] {
                b.para(RectF::new(x0 + pad, y, x1 - pad, y + px(36.0)), line);
                y += px(38.0);
            }
            b.cards
                .push(RectF::new(x0, card_top, x1, y + pad - px(8.0)));
        }
    }

    // Footer buttons (right to left: Terminé, Annuler; Réinitialiser left).
    let bh = px(tk::CONTROL_H);
    let bw = px(tk::BUTTON_MIN_W + 14.0);
    let by = footer.top + (footer.height() - bh) / 2.0;
    let done = RectF::new(x1 - bw, by, x1, by + bh);
    let cancel = RectF::new(
        done.left - px(tk::SPACE_S) - bw,
        by,
        done.left - px(tk::SPACE_S),
        by + bh,
    );
    let reset = RectF::new(x0, by, x0 + bw + px(16.0), by + bh);
    b.widget(WidgetId::Reset, reset, None);
    b.widget(WidgetId::Cancel, cancel, None);
    b.widget(WidgetId::Done, done, None);

    // Theme selector at the bottom of the sidebar (after the footer in Tab
    // order: it is a NEST-wide preference, not a container setting).
    let seg_h = px(tk::SEGMENT_H);
    let theme = RectF::new(
        side_pad,
        h - px(tk::SPACE_L) - seg_h,
        sidebar.width() - side_pad,
        h - px(tk::SPACE_L),
    );
    b.label(
        RectF::new(
            theme.left + px(4.0),
            theme.top - px(22.0),
            theme.right,
            theme.top - px(4.0),
        ),
        "Thème de l'interface",
        typography::CAPTION,
        true,
    );
    b.widget(WidgetId::Theme, theme, None);

    // Tab order: chrome first (navigation), then the section, then the
    // footer, theme and close button.
    let mut order: Vec<Widget> = Vec::new();
    let take = |pred: &dyn Fn(&WidgetId) -> bool, from: &mut Vec<Widget>, to: &mut Vec<Widget>| {
        let (yes, no): (Vec<Widget>, Vec<Widget>) = from.drain(..).partition(|w| pred(&w.id));
        to.extend(yes);
        *from = no;
    };
    let mut all = std::mem::take(&mut b.widgets);
    take(&|id| matches!(id, WidgetId::Nav(_)), &mut all, &mut order);
    take(
        &|id| {
            !matches!(
                id,
                WidgetId::Reset
                    | WidgetId::Cancel
                    | WidgetId::Done
                    | WidgetId::Theme
                    | WidgetId::Close
            )
        },
        &mut all,
        &mut order,
    );
    for id in [
        WidgetId::Reset,
        WidgetId::Cancel,
        WidgetId::Done,
        WidgetId::Theme,
        WidgetId::Close,
    ] {
        take(&|w| *w == id, &mut all, &mut order);
    }

    Layout {
        title_bar,
        sidebar,
        content,
        footer,
        sidebar_title,
        section_title,
        preview,
        cards: b.cards,
        labels: b.labels,
        widgets: order,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn all_layouts() -> Vec<(Section, u32, Layout)> {
        let mut out = Vec::new();
        for dpi in [96, 120, 144, 192] {
            let sc = Scale::new(dpi);
            for sec in Section::ALL {
                out.push((sec, dpi, layout(sec, sc.i(DEFAULT_W), sc.i(DEFAULT_H), sc)));
            }
        }
        out
    }

    #[test]
    fn everything_fits_in_its_area_at_every_dpi() {
        for (sec, dpi, l) in all_layouts() {
            for w in &l.widgets {
                let area = match w.id {
                    WidgetId::Close => l.title_bar,
                    WidgetId::Nav(_) | WidgetId::Theme => l.sidebar,
                    WidgetId::Reset | WidgetId::Cancel | WidgetId::Done => l.footer,
                    _ => l.content,
                };
                assert!(area.contains_rect(&w.rect), "{sec:?} {dpi} {:?}", w.id);
                if let Some(aux) = w.aux {
                    assert!(area.contains_rect(&aux), "{sec:?} {dpi} aux {:?}", w.id);
                }
            }
            for c in &l.cards {
                assert!(l.content.contains_rect(c), "{sec:?} {dpi} card {c:?}");
            }
            for lab in &l.labels {
                let inside = [l.content, l.sidebar, l.title_bar]
                    .iter()
                    .any(|a| a.contains_rect(&lab.rect));
                assert!(inside, "{sec:?} {dpi} label {:?}", lab.text);
            }
        }
    }

    #[test]
    fn widgets_never_overlap() {
        for (sec, dpi, l) in all_layouts() {
            for (i, a) in l.widgets.iter().enumerate() {
                for b in &l.widgets[i + 1..] {
                    assert!(
                        !a.rect.intersects(&b.rect),
                        "{sec:?} {dpi}: {:?} overlaps {:?}",
                        a.id,
                        b.id
                    );
                }
            }
        }
    }

    #[test]
    fn every_section_has_its_controls() {
        let sc = Scale::new(96);
        let ids = |sec| -> Vec<WidgetId> {
            layout(sec, DEFAULT_W, DEFAULT_H, sc)
                .widgets
                .iter()
                .map(|w| w.id)
                .collect()
        };
        let g = ids(Section::General);
        assert!(
            g.contains(&WidgetId::TitleInput) && g.contains(&WidgetId::Toggle(ToggleId::ShowTitle))
        );
        let a = ids(Section::Appearance);
        for id in [
            WidgetId::ColorTarget,
            WidgetId::Sv,
            WidgetId::Hue,
            WidgetId::Presets,
            WidgetId::HexInput,
            WidgetId::RedInput,
            WidgetId::GreenInput,
            WidgetId::BlueInput,
            WidgetId::Slider(SliderId::Opacity),
            WidgetId::Slider(SliderId::BorderWidth),
            WidgetId::Slider(SliderId::Radius),
            WidgetId::Toggle(ToggleId::Shadow),
        ] {
            assert!(a.contains(&id), "{id:?}");
        }
        let d = ids(Section::Layout);
        for id in [
            WidgetId::Grid,
            WidgetId::ResizeMode,
            WidgetId::Slider(SliderId::IconSize),
            WidgetId::Slider(SliderId::SpacingX),
            WidgetId::Slider(SliderId::SpacingY),
            WidgetId::Slider(SliderId::Padding),
            WidgetId::Toggle(ToggleId::ShowLabels),
        ] {
            assert!(d.contains(&id), "{id:?}");
        }
        let b = ids(Section::Behavior);
        assert!(b.contains(&WidgetId::Toggle(ToggleId::Locked)));
        assert!(b.contains(&WidgetId::Toggle(ToggleId::Minimized)));
        for ids in [g, a, d, b] {
            for common in [
                WidgetId::Close,
                WidgetId::Theme,
                WidgetId::Reset,
                WidgetId::Cancel,
                WidgetId::Done,
                WidgetId::Nav(Section::General),
                WidgetId::Nav(Section::Behavior),
            ] {
                assert!(ids.contains(&common), "{common:?}");
            }
        }
    }

    #[test]
    fn tab_order_starts_with_navigation_and_ends_with_chrome() {
        let l = layout(Section::Appearance, DEFAULT_W, DEFAULT_H, Scale::new(96));
        let order = l.focusables();
        assert_eq!(order[0], WidgetId::Nav(Section::General));
        assert_eq!(order[4], WidgetId::ColorTarget);
        assert_eq!(order[order.len() - 1], WidgetId::Close);
        assert_eq!(order[order.len() - 2], WidgetId::Theme);
        assert_eq!(order[order.len() - 3], WidgetId::Done);
    }

    #[test]
    fn grid_matrix_hit_testing() {
        let m = RectF::xywh(100.0, 100.0, grid_side(1.0), grid_side(1.0));
        assert_eq!(grid_cell_at(m, 1.0, 100.0, 100.0), Some((1, 1)));
        assert_eq!(
            grid_cell_at(m, 1.0, 100.0 + 24.0 * 3.0 + 5.0, 101.0),
            Some((4, 1))
        );
        assert_eq!(
            grid_cell_at(m, 1.0, m.right - 1.0, m.bottom - 1.0),
            Some((8, 8))
        );
        assert_eq!(grid_cell_at(m, 1.0, m.right, m.top), None);
        let r = grid_cell_rect(m, 1.0, 8, 8);
        assert_eq!(r.right, m.right);
        assert_eq!(grid_cell_at(m, 1.5, 0.0, 0.0), None);
    }
}
