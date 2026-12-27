//! Free placement of the desktop layer's icons on every display (D17).
//!
//! * A position is saved per icon (key: lower-case path or shell parsing
//!   name) as the display's device name plus an offset from the top-left
//!   corner of its work area in DIPs, so it survives DPI and resolution
//!   changes. Saved in `desktop-layout.json`, never in the desktop folders.
//! * With grid snapping (default) positions fall on cells and two icons
//!   never share one; without it they are kept where they were dropped,
//!   clamped into the work area.
//! * Icons without a position are placed in the first free cell, primary
//!   display first, column by column, like an arranged Windows desktop.
//! * An icon whose display is missing is placed like a new one, on the
//!   displays present, *without* losing its saved position: it returns when
//!   the display does. Every icon always gets a spot inside a work area, so
//!   none becomes unreachable when a screen is unplugged.
//!
//! Everything here is pure (no window, no file) and unit tested with
//! synthetic displays: negative coordinates, mixed DPI, missing displays.

use std::collections::{BTreeMap, HashSet};
use std::path::Path;

use serde::{Deserialize, Serialize};

use super::layout::{self, Grid};
use crate::container::model::Rect;

pub const FILE_NAME: &str = "desktop-layout.json";

/// A display as seen by the placement: device name, work area (screen
/// pixels), scale (effective DPI / 96), primary flag.
#[derive(Debug, Clone, PartialEq)]
pub struct Screen {
    pub device: String,
    pub work: Rect,
    pub scale: f32,
    pub primary: bool,
}

/// Saved position: device name and DIP offset from the work area origin.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Pos {
    pub device: String,
    pub x: f32,
    pub y: f32,
}

fn yes() -> bool {
    true
}

/// The saved arrangement of the desktop layer.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Arrangement {
    /// Align icons on the grid.
    #[serde(default = "yes")]
    pub snap: bool,
    #[serde(default)]
    pub positions: BTreeMap<String, Pos>,
}

impl Default for Arrangement {
    fn default() -> Self {
        Self {
            snap: true,
            positions: BTreeMap::new(),
        }
    }
}

impl Arrangement {
    pub fn to_json(&self) -> String {
        serde_json::to_string_pretty(self).unwrap_or_default()
    }

    /// Unreadable text gives the default arrangement (icons arranged).
    pub fn from_json(text: &str) -> Self {
        serde_json::from_str(text).unwrap_or_default()
    }

    pub fn load(dir: &Path) -> Self {
        std::fs::read_to_string(dir.join(FILE_NAME))
            .map(|t| Self::from_json(&t))
            .unwrap_or_default()
    }

    /// Atomic write (temporary file + rename), only when changed.
    pub fn save(&self, dir: &Path) -> std::io::Result<bool> {
        crate::shell::desktop_filter::publish(&dir.join(FILE_NAME), &self.to_json())
    }
}

/// Where an icon is drawn: display index and cell rectangle (screen pixels).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Spot {
    pub screen: usize,
    pub rect: Rect,
}

type Cell = (i32, i32);

pub fn grid_of(s: &Screen) -> Grid {
    layout::grid(s.work, s.scale)
}

fn cell_rect(g: &Grid, c: Cell) -> Rect {
    Rect::new(
        g.x + c.0 * g.cell_w,
        g.y + c.1 * g.cell_h,
        g.cell_w,
        g.cell_h,
    )
}

/// Cell nearest to a cell-sized rectangle whose top-left is (x, y).
fn nearest_cell(g: &Grid, x: i32, y: i32) -> Cell {
    let col = ((x - g.x) as f32 / g.cell_w.max(1) as f32).round() as i32;
    let row = ((y - g.y) as f32 / g.cell_h.max(1) as f32).round() as i32;
    (col.clamp(0, g.columns - 1), row.clamp(0, g.rows - 1))
}

/// Free cell nearest to `c` (`c` itself when free).
fn nearest_free(g: &Grid, used: &HashSet<Cell>, c: Cell) -> Option<Cell> {
    nearest_free_where(g, used, c, |_| true)
}

/// Free cell nearest to `c` among those `ok` accepts.
fn nearest_free_where(
    g: &Grid,
    used: &HashSet<Cell>,
    c: Cell,
    ok: impl Fn(Cell) -> bool,
) -> Option<Cell> {
    let inside = |n: Cell| n.0 >= 0 && n.1 >= 0 && n.0 < g.columns && n.1 < g.rows;
    if inside(c) && !used.contains(&c) && ok(c) {
        return Some(c);
    }
    let mut best: Option<(i32, Cell)> = None;
    for col in 0..g.columns {
        for row in 0..g.rows {
            let n = (col, row);
            if used.contains(&n) || !ok(n) {
                continue;
            }
            let d = (col - c.0).pow(2) + (row - c.1).pow(2);
            if best.is_none_or(|(bd, _)| d < bd) {
                best = Some((d, n));
            }
        }
    }
    best.map(|b| b.1)
}

/// First free cell, column by column, among those `ok` accepts.
fn first_free(g: &Grid, used: &HashSet<Cell>, ok: impl Fn(Cell) -> bool) -> Option<Cell> {
    (0..g.columns)
        .flat_map(|col| (0..g.rows).map(move |row| (col, row)))
        .find(|c| !used.contains(c) && ok(*c))
}

fn overlaps(a: Rect, b: Rect) -> bool {
    a.x < b.right() && b.x < a.right() && a.y < b.bottom() && b.y < a.bottom()
}

/// Does a cell overlap a container (`obstacles`, screen pixels)? Icons
/// placed by NEST never go there (LOT 5).
fn blocked(r: Rect, obstacles: &[Rect]) -> bool {
    obstacles.iter().any(|o| overlaps(r, *o))
}

/// Is an icon cell entirely hidden by containers? Five points of the cell
/// (centre and inner corners) are tested: when none is visible the icon
/// cannot be clicked, and it is shown elsewhere until the container moves.
pub fn covered(r: Rect, obstacles: &[Rect]) -> bool {
    if obstacles.is_empty() {
        return false;
    }
    let (ix, iy) = ((r.width / 6).max(1), (r.height / 6).max(1));
    let points = [
        (r.x + r.width / 2, r.y + r.height / 2),
        (r.x + ix, r.y + iy),
        (r.right() - 1 - ix, r.y + iy),
        (r.x + ix, r.bottom() - 1 - iy),
        (r.right() - 1 - ix, r.bottom() - 1 - iy),
    ];
    points.iter().all(|&(x, y)| {
        obstacles
            .iter()
            .any(|o| x >= o.x && x < o.right() && y >= o.y && y < o.bottom())
    })
}

/// Keep a `w`×`h` box whose top-left is (x, y) inside `work`.
fn clamp_into(work: Rect, w: i32, h: i32, x: i32, y: i32) -> (i32, i32) {
    (
        x.clamp(work.x, (work.right() - w).max(work.x)),
        y.clamp(work.y, (work.bottom() - h).max(work.y)),
    )
}

/// Intersection of two rectangles (`a` when they do not overlap).
pub fn clip(a: Rect, b: Rect) -> Rect {
    let x0 = a.x.max(b.x);
    let y0 = a.y.max(b.y);
    let x1 = a.right().min(b.right());
    let y1 = a.bottom().min(b.bottom());
    if x1 > x0 && y1 > y0 {
        Rect::new(x0, y0, x1 - x0, y1 - y0)
    } else {
        a
    }
}

/// Display whose work area contains the point, else the nearest one.
pub fn screen_at(screens: &[Screen], x: i32, y: i32) -> usize {
    let dist = |r: &Rect| {
        let dx = (r.x - x).max(0).max(x - (r.right() - 1));
        let dy = (r.y - y).max(0).max(y - (r.bottom() - 1));
        (dx as i64).pow(2) + (dy as i64).pow(2)
    };
    (0..screens.len())
        .min_by_key(|&i| dist(&screens[i].work))
        .unwrap_or(0)
}

pub fn to_pos(s: &Screen, x: i32, y: i32) -> Pos {
    let r = |v: f32| (v * 10.0).round() / 10.0;
    Pos {
        device: s.device.clone(),
        x: r((x - s.work.x) as f32 / s.scale),
        y: r((y - s.work.y) as f32 / s.scale),
    }
}

fn from_pos(s: &Screen, p: &Pos) -> (i32, i32) {
    (
        s.work.x + (p.x * s.scale).round() as i32,
        s.work.y + (p.y * s.scale).round() as i32,
    )
}

/// Order in which displays receive icons without a position.
fn auto_order(screens: &[Screen]) -> Vec<usize> {
    let mut order: Vec<usize> = (0..screens.len()).collect();
    order.sort_by_key(|&i| (!screens[i].primary, screens[i].work.x, screens[i].work.y));
    order
}

/// Spot of every icon of `keys` (same order). Empty without displays.
///
/// `obstacles` (containers, screen pixels): icons placed automatically
/// never overlap them; an icon whose saved position is entirely hidden by
/// one is placed like a new icon, its saved position kept (it returns when
/// the container moves away). Partly hidden icons stay where they were put.
pub fn place(
    keys: &[String],
    screens: &[Screen],
    arr: &Arrangement,
    obstacles: &[Rect],
) -> Vec<Spot> {
    if screens.is_empty() {
        return Vec::new();
    }
    let grids: Vec<Grid> = screens.iter().map(grid_of).collect();
    let mut used: Vec<HashSet<Cell>> = vec![HashSet::new(); screens.len()];
    let mut out: Vec<Option<Spot>> = vec![None; keys.len()];
    // Saved positions on a display that is present.
    for (i, key) in keys.iter().enumerate() {
        let Some(p) = arr.positions.get(key) else {
            continue;
        };
        let Some(si) = screens
            .iter()
            .position(|s| s.device.eq_ignore_ascii_case(&p.device))
        else {
            continue;
        };
        let g = &grids[si];
        let (x, y) = from_pos(&screens[si], p);
        let rect = if arr.snap {
            let Some(c) = nearest_free(g, &used[si], nearest_cell(g, x, y)) else {
                continue;
            };
            if covered(cell_rect(g, c), obstacles) {
                continue;
            }
            used[si].insert(c);
            cell_rect(g, c)
        } else {
            let (x, y) = clamp_into(screens[si].work, g.cell_w, g.cell_h, x, y);
            let r = Rect::new(x, y, g.cell_w, g.cell_h);
            if covered(r, obstacles) {
                continue;
            }
            used[si].insert(nearest_cell(g, x, y));
            r
        };
        out[i] = Some(Spot { screen: si, rect });
    }
    // The others: first free cell, primary display first.
    let order = auto_order(screens);
    for slot in out.iter_mut().filter(|s| s.is_none()) {
        let grids = &grids;
        let free = order
            .iter()
            .find_map(|&si| {
                let g = &grids[si];
                first_free(g, &used[si], |c| !blocked(cell_rect(g, c), obstacles)).map(|c| (si, c))
            })
            // Every cell outside the containers taken: any free cell.
            .or_else(|| {
                order
                    .iter()
                    .find_map(|&si| first_free(&grids[si], &used[si], |_| true).map(|c| (si, c)))
            });
        *slot = Some(match free {
            Some((si, c)) => {
                used[si].insert(c);
                Spot {
                    screen: si,
                    rect: cell_rect(&grids[si], c),
                }
            }
            // Every cell taken: the last cell of the primary display
            // (overlapping, but on screen and reachable).
            None => {
                let si = order[0];
                let g = &grids[si];
                Spot {
                    screen: si,
                    rect: cell_rect(g, (g.columns - 1, g.rows - 1)),
                }
            }
        });
    }
    out.into_iter().flatten().collect()
}

/// New saved positions for icons put down at the wanted top-left screen
/// points (`want`), around the icons that stay (`fixed`): the display is
/// the one under the icon's centre; with snapping the nearest free cell is
/// taken, else the point is clamped into the work area. With snapping, a
/// cell overlapping a container (`obstacles`) is avoided when another is
/// free; without, a point entirely hidden by a container goes to the
/// nearest free cell outside them.
pub fn settle(
    want: &[(String, i32, i32)],
    fixed: &[Spot],
    screens: &[Screen],
    snap: bool,
    obstacles: &[Rect],
) -> Vec<(String, Pos)> {
    if screens.is_empty() {
        return Vec::new();
    }
    let grids: Vec<Grid> = screens.iter().map(grid_of).collect();
    let mut used: Vec<HashSet<Cell>> = vec![HashSet::new(); screens.len()];
    for s in fixed.iter().filter(|s| s.screen < screens.len()) {
        used[s.screen].insert(nearest_cell(&grids[s.screen], s.rect.x, s.rect.y));
    }
    let mut out = Vec::new();
    for (key, x, y) in want {
        let probe = &grids[screen_at(screens, *x, *y)];
        let si = screen_at(screens, x + probe.cell_w / 2, y + probe.cell_h / 2);
        let g = &grids[si];
        let clear = |c: Cell| !blocked(cell_rect(g, c), obstacles);
        let near = nearest_cell(g, *x, *y);
        let (x, y) = if snap {
            match nearest_free_where(g, &used[si], near, clear)
                .or_else(|| nearest_free(g, &used[si], near))
            {
                Some(c) => {
                    used[si].insert(c);
                    let r = cell_rect(g, c);
                    (r.x, r.y)
                }
                None => clamp_into(screens[si].work, g.cell_w, g.cell_h, *x, *y),
            }
        } else {
            let mut p = clamp_into(screens[si].work, g.cell_w, g.cell_h, *x, *y);
            if covered(Rect::new(p.0, p.1, g.cell_w, g.cell_h), obstacles) {
                if let Some(c) = nearest_free_where(g, &used[si], near, clear) {
                    let r = cell_rect(g, c);
                    p = (r.x, r.y);
                }
            }
            used[si].insert(nearest_cell(g, p.0, p.1));
            p
        };
        out.push((key.clone(), to_pos(&screens[si], x, y)));
    }
    out
}

/// Icons a rubber band covers (any overlap with the icon's cell).
pub fn in_band(spots: &[Spot], band: Rect) -> Vec<usize> {
    spots
        .iter()
        .enumerate()
        .filter(|(_, s)| {
            s.rect.x < band.right()
                && band.x < s.rect.right()
                && s.rect.y < band.bottom()
                && band.y < s.rect.bottom()
        })
        .map(|(i, _)| i)
        .collect()
}

/// Rectangle spanned by two points (inclusive corners).
pub fn band_rect(a: (i32, i32), b: (i32, i32)) -> Rect {
    let (x0, x1) = (a.0.min(b.0), a.0.max(b.0));
    let (y0, y1) = (a.1.min(b.1), a.1.max(b.1));
    Rect::new(x0, y0, x1 - x0 + 1, y1 - y0 + 1)
}

/// Arrow-key navigation: the icon nearest to `from` in direction
/// (`dx`, `dy`) (one of them 0, the other ±1), by cell centres. Distance
/// across the direction counts double, like Explorer's geometric moves.
pub fn neighbour(spots: &[Spot], from: usize, dx: i32, dy: i32) -> Option<usize> {
    let c = |r: &Rect| (r.x + r.width / 2, r.y + r.height / 2);
    let (fx, fy) = c(&spots.get(from)?.rect);
    spots
        .iter()
        .enumerate()
        .filter(|(i, _)| *i != from)
        .filter_map(|(i, s)| {
            let (x, y) = c(&s.rect);
            let along = (x - fx) * dx + (y - fy) * dy;
            let across = ((x - fx) * dy).abs() + ((y - fy) * dx).abs();
            (along > 0).then_some((i, along as i64 + 2 * across as i64))
        })
        .min_by_key(|(_, d)| *d)
        .map(|(i, _)| i)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn screen(device: &str, work: Rect, scale: f32, primary: bool) -> Screen {
        Screen {
            device: device.into(),
            work,
            scale,
            primary,
        }
    }

    fn primary() -> Screen {
        screen("\\\\.\\DISPLAY1", Rect::new(0, 0, 1000, 500), 1.0, true)
    }

    fn keys(n: usize) -> Vec<String> {
        (0..n).map(|i| format!("c:\\d\\{i}")).collect()
    }

    fn pos(device: &str, x: f32, y: f32) -> Pos {
        Pos {
            device: device.into(),
            x,
            y,
        }
    }

    #[test]
    fn icons_without_position_fill_columns_on_the_primary_display() {
        let s = [primary()];
        let spots = place(&keys(7), &s, &Arrangement::default(), &[]);
        let g = grid_of(&s[0]);
        for (i, sp) in spots.iter().enumerate() {
            assert_eq!(sp.screen, 0);
            assert_eq!(sp.rect, g.cell(i));
        }
    }

    #[test]
    fn saved_dip_position_is_restored_with_the_display_scale() {
        let s = [screen("D1", Rect::new(0, 0, 1920, 1152), 1.25, true)];
        let mut arr = Arrangement {
            snap: false,
            ..Default::default()
        };
        arr.positions.insert("a".into(), pos("D1", 400.0, 200.0));
        let spots = place(&["a".into()], &s, &arr, &[]);
        assert_eq!((spots[0].rect.x, spots[0].rect.y), (500, 250));
    }

    #[test]
    fn snapping_takes_the_nearest_cell_and_never_shares_one() {
        let s = [primary()];
        let mut arr = Arrangement::default();
        // Both near cell (1, 1) = (82, 100).
        arr.positions
            .insert("a".into(), pos("\\\\.\\DISPLAY1", 85.0, 110.0));
        arr.positions
            .insert("b".into(), pos("\\\\.\\display1", 90.0, 95.0));
        let spots = place(&["a".into(), "b".into(), "c".into()], &s, &arr, &[]);
        assert_eq!(spots[0].rect, Rect::new(82, 100, 78, 96));
        assert_ne!(spots[1].rect, spots[0].rect);
        // The neighbour cell, not far away.
        let d = (spots[1].rect.x - 82).abs() / 78 + (spots[1].rect.y - 100).abs() / 96;
        assert_eq!(d, 1);
        // The icon without position takes the first free cell.
        assert_eq!(spots[2].rect, Rect::new(4, 4, 78, 96));
    }

    #[test]
    fn free_position_is_kept_but_clamped_into_the_work_area() {
        let s = [primary()];
        let mut arr = Arrangement {
            snap: false,
            ..Default::default()
        };
        arr.positions
            .insert("a".into(), pos("\\\\.\\DISPLAY1", 333.0, 17.0));
        // Saved for a larger resolution: off the right edge now.
        arr.positions
            .insert("b".into(), pos("\\\\.\\DISPLAY1", 1500.0, 900.0));
        let spots = place(&["a".into(), "b".into()], &s, &arr, &[]);
        assert_eq!((spots[0].rect.x, spots[0].rect.y), (333, 17));
        assert_eq!((spots[1].rect.x, spots[1].rect.y), (1000 - 78, 500 - 96));
    }

    #[test]
    fn negative_coordinates_and_mixed_dpi() {
        let left = screen("L", Rect::new(-1536, -200, 1536, 824), 1.5, false);
        let s = [primary(), left];
        let mut arr = Arrangement {
            snap: false,
            ..Default::default()
        };
        arr.positions.insert("a".into(), pos("L", 100.0, 40.0));
        let spots = place(&["a".into()], &s, &arr, &[]);
        assert_eq!(spots[0].screen, 1);
        assert_eq!((spots[0].rect.x, spots[0].rect.y), (-1536 + 150, -200 + 60));
        // Cell size follows the display's DPI.
        assert_eq!((spots[0].rect.width, spots[0].rect.height), (117, 144));
        // And back: the position is stored in DIPs of that display.
        let p = to_pos(&s[1], spots[0].rect.x, spots[0].rect.y);
        assert_eq!(p, pos("L", 100.0, 40.0));
        assert_eq!(screen_at(&s, -10, 10), 1);
        assert_eq!(screen_at(&s, 10, 10), 0);
    }

    #[test]
    fn missing_display_falls_back_without_losing_the_saved_position() {
        let right = screen("R", Rect::new(1000, 0, 800, 600), 1.0, false);
        let mut arr = Arrangement::default();
        arr.positions.insert("a".into(), pos("R", 82.0, 100.0));
        let k = vec!["a".to_string()];
        // Display unplugged: the icon is on the primary display, reachable.
        let spots = place(&k, &[primary()], &arr, &[]);
        assert_eq!(spots[0].screen, 0);
        assert!(primary().work.contains_rect(spots[0].rect));
        assert_eq!(arr.positions["a"], pos("R", 82.0, 100.0));
        // Plugged back: it returns.
        let spots = place(&k, &[primary(), right], &arr, &[]);
        assert_eq!(spots[0].screen, 1);
        assert_eq!((spots[0].rect.x, spots[0].rect.y), (1082, 100));
    }

    #[test]
    fn primary_display_change_moves_auto_placed_icons_only() {
        let a = screen("A", Rect::new(0, 0, 1000, 500), 1.0, false);
        let b = screen("B", Rect::new(1000, 0, 1000, 500), 1.0, true);
        let mut arr = Arrangement::default();
        arr.positions.insert("saved".into(), pos("A", 4.0, 4.0));
        let spots = place(&["saved".into(), "auto".into()], &[a, b], &arr, &[]);
        assert_eq!(spots[0].screen, 0);
        assert_eq!(spots[1].screen, 1);
        assert_eq!((spots[1].rect.x, spots[1].rect.y), (1004, 4));
    }

    #[test]
    fn overflow_stays_on_screen() {
        let small = screen("S", Rect::new(0, 0, 200, 220), 1.0, true);
        let spots = place(
            &keys(10),
            std::slice::from_ref(&small),
            &Arrangement::default(),
            &[],
        );
        assert_eq!(spots.len(), 10);
        for s in &spots {
            assert!(small.work.contains_rect(s.rect), "{:?}", s.rect);
        }
    }

    #[test]
    fn settle_moves_to_the_display_under_the_icon_and_avoids_others() {
        let right = screen("R", Rect::new(1000, 0, 800, 600), 1.0, false);
        let s = [primary(), right];
        let fixed = place(&keys(2), &s, &Arrangement::default(), &[]);
        // Dropped onto cell 0 (column 0 taken): the nearest free cell.
        let out = settle(&[("x".into(), 6, 8)], &fixed, &s, true, &[]);
        assert_eq!(out[0].1, pos("\\\\.\\DISPLAY1", 82.0, 4.0));
        // Dropped across the edge, mostly on the right display.
        let out = settle(&[("y".into(), 980, 30)], &fixed, &s, true, &[]);
        assert_eq!(out[0].1.device, "R");
        // Without snapping: kept, clamped.
        let out = settle(&[("z".into(), 1790, -40)], &fixed, &s, false, &[]);
        assert_eq!(out[0].1, pos("R", 800.0 - 78.0, 0.0));
    }

    #[test]
    fn band_and_keyboard_neighbours() {
        let s = [primary()];
        let spots = place(&keys(10), &s, &Arrangement::default(), &[]);
        // Cells 0, 1 (column 0) and 5, 6 (column 1).
        let mut hit = in_band(&spots, band_rect((150, 150), (10, 10)));
        hit.sort();
        assert_eq!(hit, vec![0, 1, 5, 6]);
        assert_eq!(neighbour(&spots, 0, 0, 1), Some(1));
        assert_eq!(neighbour(&spots, 0, 1, 0), Some(5));
        assert_eq!(neighbour(&spots, 0, -1, 0), None);
        assert_eq!(neighbour(&spots, 4, 0, 1), None);
        assert_eq!(neighbour(&spots, 6, 0, -1), Some(5));
    }

    #[test]
    fn automatic_placement_avoids_containers() {
        let s = [primary()];
        let g = grid_of(&s[0]);
        // A container over the first column, from the second cell down.
        let c = Rect::new(0, g.cell(1).y + 10, 120, 300);
        let spots = place(&keys(6), &s, &Arrangement::default(), &[c]);
        assert_eq!(spots[0].rect, g.cell(0));
        for sp in &spots {
            assert!(!blocked(sp.rect, &[c]), "{:?} under the container", sp.rect);
        }
        // No two icons share a cell.
        let mut cells: Vec<(i32, i32)> = spots.iter().map(|s| (s.rect.x, s.rect.y)).collect();
        cells.sort();
        cells.dedup();
        assert_eq!(cells.len(), 6);
    }

    #[test]
    fn icon_hidden_by_a_container_is_shown_elsewhere_and_keeps_its_position() {
        let s = [primary()];
        let mut arr = Arrangement::default();
        arr.positions
            .insert("a".into(), pos("\\\\.\\DISPLAY1", 400.0, 200.0));
        let k = vec!["a".to_string()];
        let free = place(&k, &s, &arr, &[]);
        let cell = free[0].rect;
        // Entirely covered: placed automatically, outside the container.
        let c = Rect::new(cell.x - 20, cell.y - 20, cell.width + 40, cell.height + 40);
        let spots = place(&k, &s, &arr, &[c]);
        assert!(!blocked(spots[0].rect, &[c]));
        assert_eq!(arr.positions["a"], pos("\\\\.\\DISPLAY1", 400.0, 200.0));
        // Partly covered (free positioning kept): it stays.
        let half = Rect::new(cell.x + cell.width / 2, cell.y, 300, 300);
        assert!(!covered(cell, &[half]));
        assert_eq!(place(&k, &s, &arr, &[half])[0].rect, cell);
    }

    #[test]
    fn settle_avoids_containers() {
        let s = [primary()];
        let g = grid_of(&s[0]);
        let target = g.cell(5); // column 1, row 0
        let c = Rect::new(target.x, target.y, g.cell_w * 2, g.cell_h * 2);
        // Snapping: the nearest cell outside the container.
        let out = settle(&[("x".into(), target.x, target.y)], &[], &s, true, &[c]);
        let (x, y) = from_pos(&s[0], &out[0].1);
        assert!(!blocked(Rect::new(x, y, g.cell_w, g.cell_h), &[c]));
        // Free positioning: a point entirely under the container moves...
        let inside = (target.x + 20, target.y + 20);
        let out = settle(&[("y".into(), inside.0, inside.1)], &[], &s, false, &[c]);
        let (x, y) = from_pos(&s[0], &out[0].1);
        assert!(!covered(Rect::new(x, y, g.cell_w, g.cell_h), &[c]));
        // ...a point partly visible is kept where it was dropped.
        let edge = (target.x - g.cell_w / 2, target.y);
        let out = settle(&[("z".into(), edge.0, edge.1)], &[], &s, false, &[c]);
        assert_eq!(from_pos(&s[0], &out[0].1), edge);
    }

    #[test]
    fn arrangement_json_round_trip_and_defaults() {
        let mut arr = Arrangement::default();
        arr.positions.insert("c:\\x".into(), pos("D", 1.5, 2.0));
        assert_eq!(Arrangement::from_json(&arr.to_json()), arr);
        let old = Arrangement::from_json("{}");
        assert!(old.snap && old.positions.is_empty());
        assert_eq!(Arrangement::from_json("not json"), Arrangement::default());
    }
}
