//! Drawing of the settings window with the NEST Design System.

use super::layout::{grid_cell_rect, Layout, Section, Widget, WidgetId, GRID_N};
use super::model::{ColorTarget, Model, SliderId};
use crate::container::grid_picker::GridPicker;
use crate::render::color;
use crate::render::design::components::color_picker::{self, Hsv};
use crate::render::design::components::segmented::{self, Segment};
use crate::render::design::components::{
    button, card, focus_ring, navigation, slider, text_input, toggle, Interaction,
};
use crate::render::design::metrics::RectF;
use crate::render::design::painter::{rf, Align, Painter};
use crate::render::design::{tokens, typography};
use crate::render::theme::{Theme, ThemeMode};

/// Everything needed to draw one frame.
pub struct View<'a> {
    pub layout: &'a Layout,
    pub model: &'a Model,
    pub section: Section,
    pub target: ColorTarget,
    pub hsv: Hsv,
    pub hover: Option<WidgetId>,
    pub hover_part: Option<usize>,
    pub pressed: Option<WidgetId>,
    pub pressed_part: Option<usize>,
    /// Keyboard focus, shown only with focus cues (keyboard navigation).
    pub focus: Option<WidgetId>,
    pub cues: bool,
    /// Text input holding the caret.
    pub edit_focus: Option<WidgetId>,
    pub preset_cursor: usize,
    pub grid: &'a GridPicker,
    /// "Réinitialiser" would change something.
    pub reset_enabled: bool,
    pub theme_mode: ThemeMode,
    pub active: bool,
}

impl View<'_> {
    fn state(&self, id: WidgetId) -> Interaction {
        Interaction {
            hover: self.hover == Some(id),
            pressed: self.pressed == Some(id) && self.hover == Some(id),
            focused: self.cues && self.focus == Some(id),
            selected: false,
            disabled: id == WidgetId::Reset && !self.reset_enabled,
        }
    }

    fn part(&self, id: WidgetId, v: Option<usize>) -> Option<usize> {
        if self.hover == Some(id) || self.pressed == Some(id) {
            v
        } else {
            None
        }
    }
}

pub fn draw(p: &Painter, t: &Theme, v: &View) {
    let pal = &t.palette;
    let l = v.layout;
    let whole = RectF::new(0.0, 0.0, l.title_bar.right, l.sidebar.bottom);
    p.fill_rounded(rf(whole), 0.0, color(pal.background, 1.0));

    // Title bar.
    if let Some(fmt) = p.format(typography::WINDOW_TITLE) {
        let r = l
            .title_bar
            .with_left(tokens::SPACE_L * p.scale)
            .with_right(l.title_bar.right - tokens::CAPTION_BUTTON_W * p.scale);
        let fg = if v.active {
            pal.text
        } else {
            pal.text_secondary
        };
        p.text_aligned(
            "Paramètres du container",
            &fmt,
            rf(r),
            color(fg, 1.0),
            Align::Leading,
            false,
        );
    }

    // Sidebar header: the container being edited (title with emoji).
    if let Some(fmt) = p.format(typography::SUBTITLE) {
        let title = if v.model.title.is_empty() {
            "(sans titre)"
        } else {
            &v.model.title
        };
        p.text_aligned(
            title,
            &fmt,
            rf(l.sidebar_title),
            color(pal.text, 1.0),
            Align::Leading,
            false,
        );
    }

    // Section header, cards, static labels.
    if let Some(fmt) = p.format(typography::SECTION) {
        p.text_aligned(
            v.section.label(),
            &fmt,
            rf(l.section_title),
            color(pal.text, 1.0),
            Align::Leading,
            false,
        );
    }
    for c in &l.cards {
        card(p, t, *c);
    }
    for lab in &l.labels {
        if let Some(fmt) = p.format(lab.style) {
            let fg = if lab.secondary {
                pal.text_secondary
            } else {
                pal.text
            };
            p.text_aligned(
                lab.text,
                &fmt,
                rf(lab.rect),
                color(fg, 1.0),
                Align::Leading,
                lab.wrap,
            );
        }
    }
    if let Some(r) = l.preview {
        draw_preview(p, t, r, v.model);
    }

    // Footer separator.
    p.line(
        (l.footer.left, l.footer.top + 0.5),
        (l.footer.right, l.footer.top + 0.5),
        1.0,
        color(pal.border, 1.0),
    );
    p.line(
        (l.sidebar.right - 0.5, l.sidebar.top),
        (l.sidebar.right - 0.5, l.sidebar.bottom),
        1.0,
        color(pal.border, 0.6),
    );

    for w in &l.widgets {
        draw_widget(p, t, v, w);
    }
}

fn draw_widget(p: &Painter, t: &Theme, v: &View, w: &Widget) {
    let pal = &t.palette;
    let st = v.state(w.id);
    match w.id {
        WidgetId::Close => button::caption(p, t, w.rect, '\u{E8BB}', true, st),
        WidgetId::Nav(s) => navigation::draw_item(
            p,
            t,
            w.rect,
            s.glyph(),
            s.label(),
            Interaction {
                selected: v.section == s,
                ..st
            },
        ),
        WidgetId::Theme => {
            let segs: Vec<Segment> = ThemeMode::ALL
                .iter()
                .map(|m| Segment {
                    label: m.label(),
                    dot: None,
                })
                .collect();
            let sel = ThemeMode::ALL
                .iter()
                .position(|m| *m == v.theme_mode)
                .unwrap_or(0);
            segmented::draw(
                p,
                t,
                w.rect,
                &segs,
                sel,
                v.part(w.id, v.hover_part).filter(|_| v.hover == Some(w.id)),
                v.part(w.id, v.pressed_part)
                    .filter(|_| v.pressed == Some(w.id)),
                st,
            );
        }
        WidgetId::TitleInput
        | WidgetId::HexInput
        | WidgetId::RedInput
        | WidgetId::GreenInput
        | WidgetId::BlueInput => {
            let selected = v.edit_focus == Some(w.id);
            text_input::draw(
                p,
                t,
                w.rect,
                Interaction {
                    selected,
                    focused: false,
                    ..st
                },
            );
            if let (WidgetId::HexInput, Some(sw)) = (w.id, w.aux) {
                color_picker::draw_swatch(
                    p,
                    t,
                    sw,
                    v.model.color(v.target),
                    Interaction::default(),
                );
            }
        }
        WidgetId::Toggle(id) => {
            if let Some(track) = w.aux {
                toggle::draw(p, t, track, id.get(v.model), st);
            }
        }
        WidgetId::ColorTarget => {
            let segs: Vec<Segment> = ColorTarget::ALL
                .iter()
                .map(|c| Segment {
                    label: c.label(),
                    dot: Some(v.model.color(*c)),
                })
                .collect();
            let sel = ColorTarget::ALL
                .iter()
                .position(|c| *c == v.target)
                .unwrap_or(0);
            segmented::draw(
                p,
                t,
                w.rect,
                &segs,
                sel,
                v.part(w.id, v.hover_part).filter(|_| v.hover == Some(w.id)),
                v.part(w.id, v.pressed_part)
                    .filter(|_| v.pressed == Some(w.id)),
                st,
            );
        }
        WidgetId::Sv => color_picker::draw_sv(p, t, w.rect, v.hsv, st),
        WidgetId::Hue => color_picker::draw_hue(p, t, w.rect, v.hsv.h, st),
        WidgetId::Presets => {
            let current = v.model.color(v.target);
            for (i, r) in color_picker::preset_rects(w.rect, 8, p.scale)
                .into_iter()
                .enumerate()
            {
                let (c, _) = color_picker::PRESETS[i];
                color_picker::draw_swatch(
                    p,
                    t,
                    r,
                    c,
                    Interaction {
                        hover: v.hover == Some(w.id) && v.hover_part == Some(i),
                        pressed: st.pressed && v.pressed_part == Some(i),
                        selected: c == current,
                        focused: st.focused && v.preset_cursor == i,
                        ..Interaction::default()
                    },
                );
            }
        }
        WidgetId::Slider(id) => {
            let (min, max) = id.range();
            let value = id.get(v.model);
            slider::draw(p, t, w.rect, value, min, max, st);
            if let (Some(aux), Some(fmt)) = (w.aux, p.format(typography::BODY)) {
                p.text_aligned(
                    &format!("{value}{}", id.unit()),
                    &fmt,
                    rf(aux),
                    color(pal.text_secondary, 1.0),
                    Align::Trailing,
                    false,
                );
            }
        }
        WidgetId::Grid => draw_grid(p, t, v, w, st),
        WidgetId::ResizeMode => {
            let segs = [
                Segment {
                    label: "Auto Resize",
                    dot: None,
                },
                Segment {
                    label: "Fixed Size",
                    dot: None,
                },
            ];
            let sel = usize::from(!v.model.grid.auto_resize);
            segmented::draw(
                p,
                t,
                w.rect,
                &segs,
                sel,
                v.part(w.id, v.hover_part).filter(|_| v.hover == Some(w.id)),
                v.part(w.id, v.pressed_part)
                    .filter(|_| v.pressed == Some(w.id)),
                st,
            );
            if let (Some(aux), Some(fmt)) = (w.aux, p.format(typography::CAPTION)) {
                let text = if v.model.grid.auto_resize {
                    "La taille du container suit la grille."
                } else {
                    "Le container garde sa taille ; défilement si les éléments dépassent."
                };
                p.text_aligned(
                    text,
                    &fmt,
                    rf(aux),
                    color(pal.text_secondary, 1.0),
                    Align::Leading,
                    true,
                );
            }
        }
        WidgetId::Reset => button::draw(
            p,
            t,
            w.rect,
            "Réinitialiser",
            button::ButtonKind::Secondary,
            st,
        ),
        WidgetId::Cancel => {
            button::draw(p, t, w.rect, "Annuler", button::ButtonKind::Secondary, st)
        }
        WidgetId::Done => button::draw(p, t, w.rect, "Terminé", button::ButtonKind::Primary, st),
    }
}

/// Inline GRID matrix: same look as the GRID picker popup.
fn draw_grid(p: &Painter, t: &Theme, v: &View, w: &Widget, st: Interaction) {
    let pal = &t.palette;
    let original = v.grid.original();
    let radius = tokens::RADIUS_SMALL * p.scale;
    for r in 1..=GRID_N {
        for c in 1..=GRID_N {
            let b = grid_cell_rect(w.rect, p.scale, c, r);
            if v.grid.is_highlighted(c, r) {
                p.fill_rounded(rf(b), radius, color(pal.accent, 0.90));
            } else {
                p.fill_rounded(rf(b), radius, color(pal.interactive, 1.0));
                if c <= original.columns() && r <= original.rows() {
                    p.stroke_rounded(rf(b.inset(0.5)), radius, 1.0, color(pal.accent, 0.75));
                }
            }
        }
    }
    if let (Some(aux), Some(fmt)) = (w.aux, p.format(typography::BODY)) {
        p.text_aligned(
            &v.grid.label(),
            &fmt,
            rf(aux),
            color(pal.text, 1.0),
            Align::Leading,
            false,
        );
    }
    if st.focused {
        focus_ring(p, t, w.rect, radius);
    }
}

/// Live preview of the container title bar, in the container's own colours.
fn draw_preview(p: &Painter, t: &Theme, r: RectF, m: &Model) {
    let style = &m.style;
    let radius = (f32::from(style.corner_radius) * p.scale).min(r.height() / 2.0);
    let alpha = (f32::from(style.background_opacity) / 100.0).max(1.0 / 255.0);
    // Checker-free neutral backdrop so a transparent title stays readable.
    p.fill_rounded(rf(r), radius, color(t.palette.interactive, 1.0));
    p.fill_rounded(rf(r), radius, color(style.background.shade(-0.30), alpha));
    let bw = f32::from(style.border_width) * p.scale;
    if bw > 0.0 {
        p.stroke_rounded(
            rf(r.inset(bw / 2.0)),
            (radius - bw / 2.0).max(0.0),
            bw,
            color(style.border_color, 1.0),
        );
    }
    let buttons = 2.0 * 30.0 * p.scale;
    if style.show_title {
        if let Ok(fmt) = p.g.text_format(
            "Segoe UI",
            13.0 * p.scale,
            windows::Win32::Graphics::DirectWrite::DWRITE_FONT_WEIGHT_SEMI_BOLD,
        ) {
            let b = r
                .with_left(r.left + 10.0 * p.scale)
                .with_right(r.right - buttons);
            p.text_aligned(
                &m.title,
                &fmt,
                rf(b),
                color(style.title_color, 1.0),
                Align::Leading,
                false,
            );
        }
    }
    let k = 30.0 * p.scale;
    let gear = RectF::new(r.right - 2.0 * k, r.top, r.right - k, r.bottom);
    let min = RectF::new(r.right - k, r.top, r.right, r.bottom);
    let fg = color(style.title_color, 1.0);
    p.glyph('\u{E713}', 11.0, rf(gear), fg);
    p.glyph('\u{E921}', 11.0, rf(min), fg);
}

/// Value of a slider for automation/accessibility.
pub fn slider_text(id: SliderId, m: &Model) -> String {
    format!("{}{}", id.get(m), id.unit())
}
