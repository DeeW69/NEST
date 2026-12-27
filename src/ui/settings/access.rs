//! UI Automation description of the settings window (see [`crate::ui::uia`]).
//!
//! Every drawn control becomes a node: navigation items and segmented
//! options are selectable items, switches toggle, sliders and the hue bar
//! are ranges, the GRID matrix and the colour square expose a text value
//! ("5 × 4", "#3366CC"), buttons and presets are invokable. The native EDIT
//! fields are named through Dynamic Annotation and stay native.

use windows::Win32::Foundation::HWND;
use windows::Win32::UI::Accessibility::{
    UIA_ButtonControlTypeId, UIA_CustomControlTypeId, UIA_RadioButtonControlTypeId,
    UIA_SliderControlTypeId, UIA_TabItemControlTypeId,
};
use windows::Win32::UI::Input::KeyboardAndMouse::GetFocus;

use super::layout::{Section, WidgetId};
use super::model::{ColorTarget, SliderId, ToggleId};
use super::{
    activate, current_layout, focus_widget, grid_commit, reset_allowed, set_color, set_slider,
    with_panel, ColorSource, PRESET_COLUMNS,
};
use crate::container::grid::GridSize;
use crate::container::style::Rgb;
use crate::render::design::components::{color_picker, segmented};
use crate::render::theme::{self, ThemeMode};
use crate::ui::uia::{self, Act, Kind, Node, Source};

pub(super) static SOURCE: Source = Source {
    nodes,
    act,
    root: None,
};

const TOGGLES: [ToggleId; 5] = [
    ToggleId::ShowTitle,
    ToggleId::Shadow,
    ToggleId::ShowLabels,
    ToggleId::Locked,
    ToggleId::Minimized,
];

/// Stable key of a widget (and part: segment, preset).
pub(super) fn key_of(id: WidgetId, part: Option<usize>) -> i32 {
    let part = part.unwrap_or(0) as i32;
    match id {
        WidgetId::Close => 1,
        WidgetId::Nav(s) => 10 + s.index() as i32,
        WidgetId::Theme => 20 + part,
        WidgetId::Toggle(t) => 30 + TOGGLES.iter().position(|x| *x == t).unwrap_or(0) as i32,
        WidgetId::ColorTarget => 40 + part,
        WidgetId::Sv => 50,
        WidgetId::Hue => 51,
        WidgetId::Presets => 60 + part,
        WidgetId::Slider(s) => 80 + SliderId::ALL.iter().position(|x| *x == s).unwrap_or(0) as i32,
        WidgetId::Grid => 90,
        WidgetId::ResizeMode => 95 + part,
        WidgetId::Reset => 100,
        WidgetId::Cancel => 101,
        WidgetId::Done => 102,
        WidgetId::TitleInput => 110,
        WidgetId::HexInput => 111,
        WidgetId::RedInput => 112,
        WidgetId::GreenInput => 113,
        WidgetId::BlueInput => 114,
    }
}

fn widget_of(key: i32) -> Option<(WidgetId, Option<usize>)> {
    let i = |base: i32| Some((key - base) as usize);
    Some(match key {
        1 => (WidgetId::Close, None),
        10..=13 => (WidgetId::Nav(Section::ALL[(key - 10) as usize]), None),
        20..=22 => (WidgetId::Theme, i(20)),
        30..=34 => (WidgetId::Toggle(TOGGLES[(key - 30) as usize]), None),
        40..=43 => (WidgetId::ColorTarget, i(40)),
        50 => (WidgetId::Sv, None),
        51 => (WidgetId::Hue, None),
        60..=75 => (WidgetId::Presets, i(60)),
        80..=86 => (WidgetId::Slider(SliderId::ALL[(key - 80) as usize]), None),
        90 => (WidgetId::Grid, None),
        95..=96 => (WidgetId::ResizeMode, i(95)),
        100 => (WidgetId::Reset, None),
        101 => (WidgetId::Cancel, None),
        102 => (WidgetId::Done, None),
        _ => return None,
    })
}

/// Key of the control holding the keyboard focus (custom widgets only).
pub(super) fn focus_key(hwnd: HWND) -> Option<i32> {
    with_panel(hwnd, |p| {
        if p.edit_focus.is_some() {
            return None;
        }
        let id = p.focus?;
        let part = match id {
            WidgetId::Presets => Some(p.preset_cursor),
            WidgetId::Theme => ThemeMode::ALL.iter().position(|m| *m == theme::mode()),
            WidgetId::ColorTarget => ColorTarget::ALL.iter().position(|t| *t == p.target),
            WidgetId::ResizeMode => Some(usize::from(!p.model.grid.auto_resize)),
            _ => None,
        };
        Some(key_of(id, part))
    })
    .flatten()
}

/// Raise a UIA focus event when the focused drawn control changed.
pub(super) fn sync_focus(hwnd: HWND) {
    let key = focus_key(hwnd);
    let changed =
        with_panel(hwnd, |p| std::mem::replace(&mut p.uia_focus, key) != key).unwrap_or(false);
    if let (true, Some(key)) = (changed, key) {
        if unsafe { GetFocus() } == hwnd {
            uia::focus_changed(hwnd, key, &SOURCE);
        }
    }
}

fn nodes(hwnd: HWND) -> Vec<Node> {
    let Some((l, s)) = current_layout(hwnd) else {
        return Vec::new();
    };
    let window_focus = unsafe { GetFocus() } == hwnd;
    let mode = theme::mode();
    let focused_key = focus_key(hwnd).filter(|_| window_focus);
    with_panel(hwnd, |p| {
        let mut out = Vec::new();
        let mut push = |id: WidgetId,
                        part: Option<usize>,
                        name: String,
                        help: &str,
                        control,
                        rect,
                        enabled: bool,
                        kind: Kind| {
            let key = key_of(id, part);
            out.push(Node {
                key,
                id: match part {
                    Some(i) => format!("{id:?}.{i}"),
                    None => format!("{id:?}"),
                },
                name,
                help: help.to_string(),
                control,
                rect,
                focusable: true,
                focused: focused_key == Some(key),
                enabled,
                kind,
            });
        };
        for w in &l.widgets {
            let id = w.id;
            match id {
                WidgetId::Close | WidgetId::Cancel | WidgetId::Done | WidgetId::Reset => {
                    let enabled = id != WidgetId::Reset || reset_allowed(&p.model);
                    let help = match id {
                        WidgetId::Done | WidgetId::Close => "Applique et enregistre les réglages.",
                        WidgetId::Cancel => "Rétablit les réglages d'ouverture.",
                        _ => "Apparence et disposition par défaut, après confirmation.",
                    };
                    push(
                        id,
                        None,
                        id.name(),
                        help,
                        UIA_ButtonControlTypeId,
                        w.rect,
                        enabled,
                        Kind::Button,
                    );
                }
                WidgetId::Nav(sec) => push(
                    id,
                    None,
                    id.name(),
                    "",
                    UIA_TabItemControlTypeId,
                    w.rect,
                    true,
                    Kind::Choice {
                        selected: p.section == sec,
                    },
                ),
                WidgetId::Theme => {
                    for (i, m) in ThemeMode::ALL.iter().enumerate() {
                        push(
                            id,
                            Some(i),
                            format!("Thème de l'interface : {}", m.label()),
                            "",
                            UIA_RadioButtonControlTypeId,
                            segmented::segment_rect(w.rect, 3, i),
                            true,
                            Kind::Choice {
                                selected: *m == mode,
                            },
                        );
                    }
                }
                WidgetId::ColorTarget => {
                    for (i, t) in ColorTarget::ALL.iter().enumerate() {
                        push(
                            id,
                            Some(i),
                            format!("Couleur à modifier : {}", t.label()),
                            "",
                            UIA_RadioButtonControlTypeId,
                            segmented::segment_rect(w.rect, 4, i),
                            true,
                            Kind::Choice {
                                selected: *t == p.target,
                            },
                        );
                    }
                }
                WidgetId::ResizeMode => {
                    for (i, label) in ["Auto Resize", "Fixed Size"].iter().enumerate() {
                        push(
                            id,
                            Some(i),
                            format!("Mode de dimensionnement : {label}"),
                            "",
                            UIA_RadioButtonControlTypeId,
                            segmented::segment_rect(w.rect, 2, i),
                            true,
                            Kind::Choice {
                                selected: (i == 0) == p.model.grid.auto_resize,
                            },
                        );
                    }
                }
                WidgetId::Toggle(t) => push(
                    id,
                    None,
                    t.label().to_string(),
                    t.description().unwrap_or(""),
                    UIA_ButtonControlTypeId,
                    w.rect,
                    true,
                    Kind::Toggle(t.get(&p.model)),
                ),
                WidgetId::Sv => push(
                    id,
                    None,
                    format!("{} ({})", id.name(), p.target.label()),
                    "Valeur : couleur hexadécimale, par exemple #3366CC.",
                    UIA_CustomControlTypeId,
                    w.rect,
                    true,
                    Kind::Value(p.model.color(p.target).to_hex()),
                ),
                WidgetId::Hue => push(
                    id,
                    None,
                    id.name(),
                    "",
                    UIA_SliderControlTypeId,
                    w.rect,
                    true,
                    Kind::Range {
                        value: f64::from(p.hsv.h.round()),
                        min: 0.0,
                        max: 360.0,
                        small: 3.0,
                        large: 30.0,
                    },
                ),
                WidgetId::Presets => {
                    let rects = color_picker::preset_rects(w.rect, PRESET_COLUMNS, s.factor());
                    for (i, (c, name)) in color_picker::PRESETS.iter().enumerate() {
                        push(
                            id,
                            Some(i),
                            format!("Couleur prédéfinie : {name} ({})", c.to_hex()),
                            "",
                            UIA_ButtonControlTypeId,
                            rects.get(i).copied().unwrap_or(w.rect),
                            true,
                            Kind::Button,
                        );
                    }
                }
                WidgetId::Slider(sid) => {
                    let (min, max) = sid.range();
                    push(
                        id,
                        None,
                        format!("{} ({})", sid.label(), sid.unit().trim()),
                        "",
                        UIA_SliderControlTypeId,
                        w.rect,
                        true,
                        Kind::Range {
                            value: f64::from(sid.get(&p.model)),
                            min: f64::from(min),
                            max: f64::from(max),
                            small: 1.0,
                            large: f64::from(((max - min) / 10).max(1)),
                        },
                    );
                }
                WidgetId::Grid => {
                    push(
                        id,
                        None,
                        id.name(),
                        "Valeur : colonnes × lignes, de 1 × 1 à 8 × 8 (par exemple 5 × 4).",
                        UIA_CustomControlTypeId,
                        w.rect,
                        true,
                        Kind::Value(p.model.grid.size().to_string()),
                    );
                }
                // Native EDIT controls: exposed by Windows itself.
                WidgetId::TitleInput
                | WidgetId::HexInput
                | WidgetId::RedInput
                | WidgetId::GreenInput
                | WidgetId::BlueInput => {}
            }
        }
        out
    })
    .unwrap_or_default()
}

/// "5 × 4", "5x4", "5 4" → grid size.
pub(crate) fn parse_grid(text: &str) -> Option<GridSize> {
    let mut it = text
        .split(|c: char| c == 'x' || c == 'X' || c == '×' || c == '*' || c.is_whitespace())
        .filter(|s| !s.is_empty())
        .map(|s| s.parse::<u8>());
    let (Some(Ok(c)), Some(Ok(r)), None) = (it.next(), it.next(), it.next()) else {
        return None;
    };
    GridSize::new(c, r).ok()
}

fn act(hwnd: HWND, key: i32, act: Act) {
    let Some((id, part)) = widget_of(key) else {
        return;
    };
    match act {
        Act::Focus => {
            if let (WidgetId::Presets, Some(i)) = (id, part) {
                with_panel(hwnd, |p| p.preset_cursor = i);
            }
            focus_widget(hwnd, id, true);
        }
        Act::Invoke | Act::Toggle | Act::Select => activate(hwnd, id, part),
        // No list item in the settings panel.
        Act::AddToSelection | Act::RemoveFromSelection => {}
        Act::SetRange(v) => match id {
            WidgetId::Slider(sid) => set_slider(hwnd, sid, v.round().max(0.0) as u16),
            WidgetId::Hue => {
                if let Some(hsv) = with_panel(hwnd, |p| {
                    p.hsv.h = (v as f32).clamp(0.0, 360.0);
                    p.hsv
                }) {
                    set_color(hwnd, hsv.to_rgb(), ColorSource::Picker);
                }
            }
            _ => {}
        },
        Act::SetValue(text) => match id {
            WidgetId::Grid => {
                if let Some(size) = parse_grid(&text) {
                    grid_commit(hwnd, size);
                }
            }
            WidgetId::Sv => {
                if let Some(c) = Rgb::parse(text.trim()) {
                    set_color(hwnd, c, ColorSource::Other);
                }
            }
            _ => {}
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keys_round_trip() {
        let mut ids = vec![
            (WidgetId::Close, None),
            (WidgetId::Sv, None),
            (WidgetId::Hue, None),
            (WidgetId::Grid, None),
            (WidgetId::Reset, None),
            (WidgetId::Cancel, None),
            (WidgetId::Done, None),
        ];
        ids.extend(Section::ALL.iter().map(|s| (WidgetId::Nav(*s), None)));
        ids.extend(TOGGLES.iter().map(|t| (WidgetId::Toggle(*t), None)));
        ids.extend(SliderId::ALL.iter().map(|s| (WidgetId::Slider(*s), None)));
        ids.extend((0..3).map(|i| (WidgetId::Theme, Some(i))));
        ids.extend((0..4).map(|i| (WidgetId::ColorTarget, Some(i))));
        ids.extend((0..16).map(|i| (WidgetId::Presets, Some(i))));
        ids.extend((0..2).map(|i| (WidgetId::ResizeMode, Some(i))));
        let mut seen = std::collections::HashSet::new();
        for (id, part) in ids {
            let k = key_of(id, part);
            assert!(seen.insert(k), "duplicate key {k} for {id:?}");
            assert_eq!(widget_of(k), Some((id, part)), "key {k}");
        }
    }

    #[test]
    fn grid_values_parse() {
        assert_eq!(parse_grid("5 × 4"), GridSize::new(5, 4).ok());
        assert_eq!(parse_grid("5x4"), GridSize::new(5, 4).ok());
        assert_eq!(parse_grid(" 8 8 "), GridSize::new(8, 8).ok());
        assert_eq!(parse_grid("9x4"), None);
        assert_eq!(parse_grid("5"), None);
        assert_eq!(parse_grid("5x4x3"), None);
        assert_eq!(parse_grid("abc"), None);
    }
}
