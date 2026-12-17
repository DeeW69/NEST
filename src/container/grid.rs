//! GRID — internal layout of a container (V0.2.0).
//!
//! Pure logic, no Win32: configuration with validated dimensions and the
//! DPI-aware layout computation for both modes (Auto Resize / Fixed Size).
//! GRID only concerns the *inside* of a container: it never touches its
//! position on the desktop, Z-order, lock or minimized state.
//!
//! Notation is always **columns × rows**.
// TODO(V0.2 UI): remove once the Direct2D GRID picker and renderer use this module.
#![allow(dead_code)]

use std::fmt;

use serde::{Deserialize, Serialize};

pub const GRID_MIN: u8 = 1;
pub const GRID_MAX: u8 = 8;

/// Smallest usable icon edge, in logical pixels (96 DPI). Fixed Size mode
/// never shrinks icons below this; it scrolls instead.
pub const MIN_ICON_SIZE: u16 = 24;
/// Largest configurable icon edge, in logical pixels.
pub const MAX_ICON_SIZE: u16 = 96;
/// Label area under an icon when names are shown (logical pixels).
const LABEL_GAP: u16 = 4;
const LABEL_HEIGHT: u16 = 32; // two lines of ~9 pt text

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
/// A value outside its allowed range (the offending value is carried).
pub enum GridError {
    Columns(u8),
    Rows(u8),
    IconSize(u16),
}

impl fmt::Display for GridError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Columns(v) => {
                write!(f, "columns must be {GRID_MIN}..={GRID_MAX}, got {v}")
            }
            Self::Rows(v) => write!(f, "rows must be {GRID_MIN}..={GRID_MAX}, got {v}"),
            Self::IconSize(v) => write!(
                f,
                "icon size must be {MIN_ICON_SIZE}..={MAX_ICON_SIZE}, got {v}"
            ),
        }
    }
}

impl std::error::Error for GridError {}

/// Validated grid dimensions (columns × rows), both in `1..=8`.
/// The only way to build one is [`GridSize::new`], so an invalid size cannot exist.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct GridSize {
    columns: u8,
    rows: u8,
}

impl GridSize {
    pub fn new(columns: u8, rows: u8) -> Result<Self, GridError> {
        if !(GRID_MIN..=GRID_MAX).contains(&columns) {
            return Err(GridError::Columns(columns));
        }
        if !(GRID_MIN..=GRID_MAX).contains(&rows) {
            return Err(GridError::Rows(rows));
        }
        Ok(Self { columns, rows })
    }

    pub const fn columns(&self) -> u8 {
        self.columns
    }

    pub const fn rows(&self) -> u8 {
        self.rows
    }

    /// Number of visible slots (1..=64).
    pub const fn capacity(&self) -> usize {
        self.columns as usize * self.rows as usize
    }

    /// Every valid size, row-major: 64 values.
    pub fn all() -> impl Iterator<Item = GridSize> {
        (GRID_MIN..=GRID_MAX).flat_map(|r| {
            (GRID_MIN..=GRID_MAX).map(move |c| GridSize {
                columns: c,
                rows: r,
            })
        })
    }
}

impl Default for GridSize {
    fn default() -> Self {
        Self {
            columns: 4,
            rows: 3,
        }
    }
}

impl fmt::Display for GridSize {
    /// `4 × 3`
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{} × {}", self.columns, self.rows)
    }
}

/// Per-container GRID configuration.
///
/// Persisted in V0.4 as
/// `"grid": { "columns": 4, "rows": 3, "auto_resize": true, ... }`.
/// Spacing values are logical pixels (96 DPI) and scaled at layout time.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(try_from = "RawGridConfig", into = "RawGridConfig")]
pub struct GridConfig {
    size: GridSize,
    /// `true`: Auto Resize (container fits the grid). `false`: Fixed Size.
    pub auto_resize: bool,
    icon_size: u16,
    pub spacing_x: u16,
    pub spacing_y: u16,
    pub padding: u16,
    pub show_labels: bool,
}

impl Default for GridConfig {
    fn default() -> Self {
        Self {
            size: GridSize::default(),
            auto_resize: true,
            icon_size: 48,
            spacing_x: 8,
            spacing_y: 8,
            padding: 12,
            show_labels: true,
        }
    }
}

impl GridConfig {
    /// Validated constructor (columns × rows).
    pub fn new(columns: u8, rows: u8, auto_resize: bool) -> Result<Self, GridError> {
        Ok(Self {
            size: GridSize::new(columns, rows)?,
            auto_resize,
            ..Self::default()
        })
    }

    pub const fn size(&self) -> GridSize {
        self.size
    }

    pub const fn columns(&self) -> u8 {
        self.size.columns
    }

    pub const fn rows(&self) -> u8 {
        self.size.rows
    }

    pub fn set_size(&mut self, size: GridSize) {
        self.size = size;
    }

    pub const fn icon_size(&self) -> u16 {
        self.icon_size
    }

    pub fn set_icon_size(&mut self, px: u16) -> Result<(), GridError> {
        if !(MIN_ICON_SIZE..=MAX_ICON_SIZE).contains(&px) {
            return Err(GridError::IconSize(px));
        }
        self.icon_size = px;
        Ok(())
    }

    /// Cell footprint (width, height) in logical pixels for a given icon edge.
    fn cell_logical(&self, icon: u16) -> (u32, u32) {
        let icon = u32::from(icon);
        if self.show_labels {
            // Labels get 1.5× the icon width (72 px for a 48 px icon).
            (icon + icon / 2, icon + u32::from(LABEL_GAP + LABEL_HEIGHT))
        } else {
            (icon, icon)
        }
    }

    /// Size (logical px) of the grid content for `columns × rows` cells.
    fn content_logical(&self, icon: u16, columns: u32, rows: u32) -> (u32, u32) {
        let (cw, ch) = self.cell_logical(icon);
        let p = 2 * u32::from(self.padding);
        (
            p + columns * cw + columns.saturating_sub(1) * u32::from(self.spacing_x),
            p + rows * ch + rows.saturating_sub(1) * u32::from(self.spacing_y),
        )
    }

    /// Auto Resize: client size (physical px, below the title bar) needed to
    /// show exactly `columns × rows` cells at the configured icon size.
    pub fn auto_content_size(&self, dpi: u32) -> (i32, i32) {
        let (w, h) = self.content_logical(
            self.icon_size,
            u32::from(self.size.columns),
            u32::from(self.size.rows),
        );
        (scale(w, dpi), scale(h, dpi))
    }

    /// Compute the layout for a viewport (physical px, area below the title
    /// bar) holding `occupied_slots` slots (index of last used slot + 1).
    ///
    /// * Auto Resize: icons at their configured size.
    /// * Fixed Size: icons shrink to fit the viewport, never below
    ///   [`MIN_ICON_SIZE`] and never above the configured size.
    ///
    /// In both modes, slots beyond the grid capacity go on extra rows; when the
    /// content exceeds the viewport, it scrolls (see `GridLayout::scroll_*`).
    pub fn layout(&self, viewport: (i32, i32), dpi: u32, occupied_slots: usize) -> GridLayout {
        let columns = u32::from(self.size.columns);
        let icon = if self.auto_resize {
            self.icon_size
        } else {
            self.fitting_icon(viewport, dpi)
        };
        let extra_rows = occupied_slots.div_ceil(columns as usize) as u32;
        let total_rows = u32::from(self.size.rows).max(extra_rows);
        let (cw, ch) = self.cell_logical(icon);
        let (content_w, content_h) = self.content_logical(icon, columns, total_rows);
        GridLayout {
            columns: self.size.columns,
            total_rows,
            icon_px: scale(u32::from(icon), dpi),
            cell_w: scale(cw, dpi),
            cell_h: scale(ch, dpi),
            spacing_x: scale(u32::from(self.spacing_x), dpi),
            spacing_y: scale(u32::from(self.spacing_y), dpi),
            padding: scale(u32::from(self.padding), dpi),
            content_w: scale(content_w, dpi),
            content_h: scale(content_h, dpi),
            viewport_w: viewport.0.max(0),
            viewport_h: viewport.1.max(0),
        }
    }

    /// Largest icon edge in `MIN_ICON_SIZE..=icon_size` whose
    /// `columns × rows` content fits the viewport.
    fn fitting_icon(&self, viewport: (i32, i32), dpi: u32) -> u16 {
        let (c, r) = (u32::from(self.size.columns), u32::from(self.size.rows));
        let fits = |icon: u16| {
            let (w, h) = self.content_logical(icon, c, r);
            scale(w, dpi) <= viewport.0 && scale(h, dpi) <= viewport.1
        };
        (MIN_ICON_SIZE..=self.icon_size)
            .rev()
            .find(|&i| fits(i))
            .unwrap_or(MIN_ICON_SIZE)
    }
}

/// JSON shape of [`GridConfig`]; converting back validates every range.
#[derive(Serialize, Deserialize)]
#[serde(default)]
struct RawGridConfig {
    columns: u8,
    rows: u8,
    auto_resize: bool,
    icon_size: u16,
    spacing_x: u16,
    spacing_y: u16,
    padding: u16,
    show_labels: bool,
}

impl Default for RawGridConfig {
    fn default() -> Self {
        GridConfig::default().into()
    }
}

impl From<GridConfig> for RawGridConfig {
    fn from(g: GridConfig) -> Self {
        Self {
            columns: g.columns(),
            rows: g.rows(),
            auto_resize: g.auto_resize,
            icon_size: g.icon_size,
            spacing_x: g.spacing_x,
            spacing_y: g.spacing_y,
            padding: g.padding,
            show_labels: g.show_labels,
        }
    }
}

impl TryFrom<RawGridConfig> for GridConfig {
    type Error = GridError;
    fn try_from(r: RawGridConfig) -> Result<Self, GridError> {
        let mut g = GridConfig::new(r.columns, r.rows, r.auto_resize)?;
        g.set_icon_size(r.icon_size)?;
        g.spacing_x = r.spacing_x.min(MAX_SPACING);
        g.spacing_y = r.spacing_y.min(MAX_SPACING);
        g.padding = r.padding.min(MAX_SPACING);
        g.show_labels = r.show_labels;
        Ok(g)
    }
}

/// Upper bound for spacing and padding (logical pixels).
pub const MAX_SPACING: u16 = 48;

/// Logical (96 DPI) → physical pixels, rounded.
pub fn scale(logical: u32, dpi: u32) -> i32 {
    ((u64::from(logical) * u64::from(dpi) + 48) / 96) as i32
}

/// Result of [`GridConfig::layout`], all values in physical pixels relative
/// to the top-left corner of the content area.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct GridLayout {
    pub columns: u8,
    /// Visible rows plus overflow rows.
    pub total_rows: u32,
    pub icon_px: i32,
    pub cell_w: i32,
    pub cell_h: i32,
    pub spacing_x: i32,
    pub spacing_y: i32,
    pub padding: i32,
    pub content_w: i32,
    pub content_h: i32,
    pub viewport_w: i32,
    pub viewport_h: i32,
}

impl GridLayout {
    /// Top-left of slot `index` (row-major), before scrolling.
    pub fn cell_origin(&self, index: usize) -> (i32, i32) {
        let col = (index % self.columns as usize) as i32;
        let row = (index / self.columns as usize) as i32;
        (
            self.padding + col * (self.cell_w + self.spacing_x),
            self.padding + row * (self.cell_h + self.spacing_y),
        )
    }

    /// Slot under a content-relative point (already scroll-adjusted).
    /// `None` on padding/spacing or outside the content.
    pub fn slot_at(&self, x: i32, y: i32) -> Option<usize> {
        let (x, y) = (x - self.padding, y - self.padding);
        if x < 0 || y < 0 {
            return None;
        }
        let (sx, sy) = (self.cell_w + self.spacing_x, self.cell_h + self.spacing_y);
        let (col, row) = (x / sx, y / sy);
        if x % sx >= self.cell_w || y % sy >= self.cell_h {
            return None;
        }
        if col >= i32::from(self.columns) || row as u32 >= self.total_rows {
            return None;
        }
        Some(row as usize * self.columns as usize + col as usize)
    }

    /// Maximum horizontal / vertical scroll offsets (0 = no scrolling).
    pub fn scroll_max(&self) -> (i32, i32) {
        (
            (self.content_w - self.viewport_w).max(0),
            (self.content_h - self.viewport_h).max(0),
        )
    }

    pub fn needs_scroll(&self) -> bool {
        self.scroll_max() != (0, 0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn all_64_sizes_are_valid_and_unique() {
        let all: Vec<GridSize> = GridSize::all().collect();
        assert_eq!(all.len(), 64);
        let unique: std::collections::HashSet<_> = all.iter().collect();
        assert_eq!(unique.len(), 64);
        for s in &all {
            assert_eq!(GridSize::new(s.columns(), s.rows()), Ok(*s));
            assert_eq!(s.capacity(), s.columns() as usize * s.rows() as usize);
        }
        assert_eq!(all.iter().map(|s| s.capacity()).max(), Some(64));
    }

    #[test]
    fn json_roundtrip_and_validation() {
        let g = GridConfig::new(4, 3, true).unwrap();
        let json = serde_json::to_string(&g).unwrap();
        assert!(json.contains("\"columns\":4") && json.contains("\"rows\":3"));
        assert_eq!(serde_json::from_str::<GridConfig>(&json).unwrap(), g);
        // The example from the specification, other fields defaulted.
        let spec: GridConfig =
            serde_json::from_str(r#"{"columns":4,"rows":3,"auto_resize":true}"#).unwrap();
        assert_eq!(spec, g);
        assert!(serde_json::from_str::<GridConfig>(r#"{"columns":9,"rows":3}"#).is_err());
        assert!(serde_json::from_str::<GridConfig>(r#"{"columns":2,"rows":0}"#).is_err());
        assert!(serde_json::from_str::<GridConfig>(r#"{"icon_size":500}"#).is_err());
    }

    #[test]
    fn min_and_max_sizes() {
        let min = GridSize::new(1, 1).unwrap();
        assert_eq!(min.capacity(), 1);
        assert_eq!(min.to_string(), "1 × 1");
        let max = GridSize::new(8, 8).unwrap();
        assert_eq!(max.capacity(), 64);
        assert_eq!(max.to_string(), "8 × 8");
    }

    #[test]
    fn invalid_sizes_are_rejected() {
        assert_eq!(GridSize::new(0, 3), Err(GridError::Columns(0)));
        assert_eq!(GridSize::new(9, 3), Err(GridError::Columns(9)));
        assert_eq!(GridSize::new(3, 0), Err(GridError::Rows(0)));
        assert_eq!(GridSize::new(3, 9), Err(GridError::Rows(9)));
        assert_eq!(GridSize::new(255, 255), Err(GridError::Columns(255)));
        assert!(GridConfig::new(0, 1, true).is_err());
        let mut g = GridConfig::default();
        assert!(g.set_icon_size(MIN_ICON_SIZE - 1).is_err());
        assert!(g.set_icon_size(MAX_ICON_SIZE + 1).is_err());
        assert_eq!(g.icon_size(), 48, "rejected value leaves config unchanged");
    }

    #[test]
    fn notation_is_columns_by_rows() {
        let s = GridSize::new(4, 3).unwrap();
        assert_eq!((s.columns(), s.rows()), (4, 3));
        assert_eq!(s.to_string(), "4 × 3");
    }

    #[test]
    fn auto_size_formula_at_96_dpi() {
        // 4 × 3, icon 48, labels (cell 72 × 84), spacing 8, padding 12.
        let g = GridConfig::new(4, 3, true).unwrap();
        // w = 24 + 4*72 + 3*8 = 336 ; h = 24 + 3*84 + 2*8 = 292
        assert_eq!(g.auto_content_size(96), (336, 292));
        let mut no_labels = g;
        no_labels.show_labels = false;
        // w = 24 + 4*48 + 24 = 240 ; h = 24 + 3*48 + 16 = 184
        assert_eq!(no_labels.auto_content_size(96), (240, 184));
    }

    #[test]
    fn auto_size_scales_with_dpi() {
        let g = GridConfig::new(4, 3, true).unwrap();
        assert_eq!(g.auto_content_size(144), (504, 438));
        assert_eq!(g.auto_content_size(192), (672, 584));
    }

    #[test]
    fn auto_size_grows_monotonically_over_all_64_sizes() {
        for s in GridSize::all() {
            let mut g = GridConfig::default();
            g.set_size(s);
            let (w, h) = g.auto_content_size(96);
            if s.columns() < GRID_MAX {
                let mut wider = g;
                wider.set_size(GridSize::new(s.columns() + 1, s.rows()).unwrap());
                assert!(wider.auto_content_size(96).0 > w);
            }
            if s.rows() < GRID_MAX {
                let mut taller = g;
                taller.set_size(GridSize::new(s.columns(), s.rows() + 1).unwrap());
                assert!(taller.auto_content_size(96).1 > h);
            }
        }
    }

    #[test]
    fn auto_layout_fits_its_own_size_without_scroll() {
        for s in GridSize::all() {
            let mut g = GridConfig::default();
            g.set_size(s);
            for dpi in [96, 120, 144, 192] {
                let vp = g.auto_content_size(dpi);
                let l = g.layout(vp, dpi, s.capacity());
                assert!(!l.needs_scroll(), "{s} at {dpi} dpi");
            }
        }
    }

    #[test]
    fn fixed_size_shrinks_icons_to_fit() {
        let g = GridConfig::new(4, 3, false).unwrap();
        let (w, h) = g.auto_content_size(96);
        let l = g.layout((w * 9 / 10, h * 9 / 10), 96, 0);
        assert!(l.icon_px < 48 && l.icon_px >= MIN_ICON_SIZE as i32);
        assert!(!l.needs_scroll());
    }

    #[test]
    fn fixed_size_never_enlarges_icons() {
        let g = GridConfig::new(2, 2, false).unwrap();
        let l = g.layout((2000, 2000), 96, 0);
        assert_eq!(l.icon_px, 48);
    }

    #[test]
    fn fixed_size_scrolls_instead_of_going_below_min_icon() {
        let g = GridConfig::new(8, 8, false).unwrap();
        let l = g.layout((200, 150), 96, 0);
        assert_eq!(l.icon_px, MIN_ICON_SIZE as i32);
        let (sx, sy) = l.scroll_max();
        assert!(sx > 0 && sy > 0);
    }

    #[test]
    fn overflow_items_add_scrollable_rows() {
        // 2 × 2 grid but 7 occupied slots → 4 rows, scroll vertically.
        let g = GridConfig::new(2, 2, true).unwrap();
        let vp = g.auto_content_size(96);
        let l = g.layout(vp, 96, 7);
        assert_eq!(l.total_rows, 4);
        assert_eq!(l.scroll_max().0, 0);
        assert!(l.scroll_max().1 > 0);
        // The 7th slot is reachable.
        let (x, y) = l.cell_origin(6);
        assert_eq!(l.slot_at(x + 1, y + 1), Some(6));
    }

    #[test]
    fn slot_hit_testing_roundtrips() {
        let g = GridConfig::new(4, 3, true).unwrap();
        let l = g.layout(g.auto_content_size(144), 144, 0);
        for i in 0..12 {
            let (x, y) = l.cell_origin(i);
            assert_eq!(l.slot_at(x, y), Some(i));
            assert_eq!(l.slot_at(x + l.cell_w - 1, y + l.cell_h - 1), Some(i));
        }
        assert_eq!(l.slot_at(0, 0), None, "padding");
        let (x, y) = l.cell_origin(0);
        assert_eq!(l.slot_at(x + l.cell_w, y), None, "spacing");
    }
}
