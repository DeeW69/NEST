//! Drawing of a container frame with Direct2D / DirectWrite.

use std::collections::HashSet;

use windows::Win32::Graphics::Direct2D::Common::{D2D1_COLOR_F, D2D_POINT_2F, D2D_RECT_F};
use windows::Win32::Graphics::Direct2D::{
    ID2D1Bitmap, ID2D1RenderTarget, D2D1_ANTIALIAS_MODE_PER_PRIMITIVE,
    D2D1_BITMAP_INTERPOLATION_MODE_LINEAR, D2D1_DRAW_TEXT_OPTIONS_CLIP,
    D2D1_DRAW_TEXT_OPTIONS_ENABLE_COLOR_FONT, D2D1_ELLIPSE, D2D1_ROUNDED_RECT,
};
use windows::Win32::Graphics::DirectWrite::{
    IDWriteTextFormat, DWRITE_FONT_WEIGHT_NORMAL, DWRITE_FONT_WEIGHT_SEMI_BOLD,
    DWRITE_PARAGRAPH_ALIGNMENT_CENTER, DWRITE_PARAGRAPH_ALIGNMENT_NEAR,
    DWRITE_TEXT_ALIGNMENT_CENTER, DWRITE_TEXT_ALIGNMENT_LEADING, DWRITE_TRIMMING,
    DWRITE_TRIMMING_GRANULARITY_CHARACTER, DWRITE_WORD_WRAPPING_NO_WRAP, DWRITE_WORD_WRAPPING_WRAP,
};

use super::surface::{BitmapCache, IconImage};
use super::{color, wide, Graphics};
use crate::container::geometry::{geometry, Bounds, Geometry, Metrics};
use crate::container::grid::GridLayout;
use crate::container::grid_picker::{GridPicker, PickerGeometry};
use crate::container::item::{Item, ItemId, ItemKind};
use crate::container::model::Container;
use crate::container::style::Rgb;

pub const ACCENT: Rgb = Rgb(0x2F, 0x8F, 0xFF);
const DENY: Rgb = Rgb(0xE8, 0x4A, 0x4A);

/// Interactive part of a container (hover / pressed feedback).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Part {
    Settings,
    Minimize,
    Cell(usize),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DropFeedback {
    pub slot: Option<usize>,
    pub allowed: bool,
}

/// Everything needed to draw one frame.
pub struct Scene<'a> {
    pub container: &'a Container,
    pub metrics: Metrics,
    pub size: (i32, i32),
    pub layout: GridLayout,
    pub scroll_y: i32,
    pub hover: Option<Part>,
    pub pressed: Option<Part>,
    pub selection: &'a HashSet<ItemId>,
    /// Items currently dragged out of this container (drawn faded).
    pub dragging: &'a [ItemId],
    pub drop: Option<DropFeedback>,
    pub icon: &'a dyn Fn(&Item, u32) -> Option<IconImage>,
}

fn rf(b: Bounds) -> D2D_RECT_F {
    D2D_RECT_F {
        left: b.left as f32,
        top: b.top as f32,
        right: b.right as f32,
        bottom: b.bottom as f32,
    }
}

fn rounded(r: D2D_RECT_F, radius: f32) -> D2D1_ROUNDED_RECT {
    D2D1_ROUNDED_RECT {
        rect: r,
        radiusX: radius,
        radiusY: radius,
    }
}

fn inflate(r: D2D_RECT_F, d: f32) -> D2D_RECT_F {
    D2D_RECT_F {
        left: r.left - d,
        top: r.top - d,
        right: r.right + d,
        bottom: r.bottom + d,
    }
}

struct Painter<'a> {
    rt: &'a ID2D1RenderTarget,
    g: &'a Graphics,
}

impl Painter<'_> {
    fn fill_rounded(&self, r: D2D_RECT_F, radius: f32, c: D2D1_COLOR_F) {
        unsafe {
            if let Ok(brush) = self.rt.CreateSolidColorBrush(&c, None) {
                if radius > 0.0 {
                    self.rt.FillRoundedRectangle(&rounded(r, radius), &brush);
                } else {
                    self.rt.FillRectangle(&r, &brush);
                }
            }
        }
    }

    fn stroke_rounded(&self, r: D2D_RECT_F, radius: f32, width: f32, c: D2D1_COLOR_F) {
        unsafe {
            if let Ok(brush) = self.rt.CreateSolidColorBrush(&c, None) {
                self.rt
                    .DrawRoundedRectangle(&rounded(r, radius), &brush, width, None);
            }
        }
    }

    fn line(&self, a: (f32, f32), b: (f32, f32), width: f32, c: D2D1_COLOR_F) {
        unsafe {
            if let Ok(brush) = self.rt.CreateSolidColorBrush(&c, None) {
                self.rt.DrawLine(
                    D2D_POINT_2F { x: a.0, y: a.1 },
                    D2D_POINT_2F { x: b.0, y: b.1 },
                    &brush,
                    width,
                    None,
                );
            }
        }
    }

    fn circle(&self, center: (f32, f32), radius: f32, width: f32, c: D2D1_COLOR_F) {
        unsafe {
            if let Ok(brush) = self.rt.CreateSolidColorBrush(&c, None) {
                let e = D2D1_ELLIPSE {
                    point: D2D_POINT_2F {
                        x: center.0,
                        y: center.1,
                    },
                    radiusX: radius,
                    radiusY: radius,
                };
                self.rt.DrawEllipse(&e, &brush, width, None);
            }
        }
    }

    /// Draw text in a box. `wrap`: up to the box height, else single line.
    /// Always trimmed with an ellipsis; colour fonts (emoji) enabled.
    #[allow(clippy::too_many_arguments)]
    fn text(
        &self,
        s: &str,
        format: &IDWriteTextFormat,
        b: D2D_RECT_F,
        c: D2D1_COLOR_F,
        centered: bool,
        wrap: bool,
    ) {
        if s.is_empty() || b.right <= b.left || b.bottom <= b.top {
            return;
        }
        unsafe {
            let _ = format.SetTextAlignment(if centered {
                DWRITE_TEXT_ALIGNMENT_CENTER
            } else {
                DWRITE_TEXT_ALIGNMENT_LEADING
            });
            let _ = format.SetParagraphAlignment(if wrap {
                DWRITE_PARAGRAPH_ALIGNMENT_NEAR
            } else {
                DWRITE_PARAGRAPH_ALIGNMENT_CENTER
            });
            let _ = format.SetWordWrapping(if wrap {
                DWRITE_WORD_WRAPPING_WRAP
            } else {
                DWRITE_WORD_WRAPPING_NO_WRAP
            });
            if let Ok(sign) = self.g.dwrite.CreateEllipsisTrimmingSign(format) {
                let trimming = DWRITE_TRIMMING {
                    granularity: DWRITE_TRIMMING_GRANULARITY_CHARACTER,
                    delimiter: 0,
                    delimiterCount: 0,
                };
                let _ = format.SetTrimming(&trimming, &sign);
            }
            let text = wide(s);
            let Ok(layout) =
                self.g
                    .dwrite
                    .CreateTextLayout(&text, format, b.right - b.left, b.bottom - b.top)
            else {
                return;
            };
            if let Ok(brush) = self.rt.CreateSolidColorBrush(&c, None) {
                self.rt.DrawTextLayout(
                    D2D_POINT_2F {
                        x: b.left,
                        y: b.top,
                    },
                    &layout,
                    &brush,
                    D2D1_DRAW_TEXT_OPTIONS_ENABLE_COLOR_FONT | D2D1_DRAW_TEXT_OPTIONS_CLIP,
                );
            }
        }
    }

    fn bitmap(&self, bmp: &ID2D1Bitmap, r: D2D_RECT_F, opacity: f32) {
        unsafe {
            self.rt.DrawBitmap(
                bmp,
                Some(&r),
                opacity,
                D2D1_BITMAP_INTERPOLATION_MODE_LINEAR,
                None,
            );
        }
    }

    fn clip<R>(&self, r: D2D_RECT_F, f: impl FnOnce() -> R) -> R {
        unsafe {
            self.rt
                .PushAxisAlignedClip(&r, D2D1_ANTIALIAS_MODE_PER_PRIMITIVE)
        };
        let out = f();
        unsafe { self.rt.PopAxisAlignedClip() };
        out
    }
}

/// Draw a full container frame.
pub fn draw_container(
    rt: &ID2D1RenderTarget,
    g: &Graphics,
    cache: &mut BitmapCache,
    scene: &Scene,
) {
    let p = Painter { rt, g };
    let c = scene.container;
    let style = &c.style;
    let m = &scene.metrics;
    let (w, h) = scene.size;
    let geo = geometry(w, h, m, style);
    let frame = rf(geo.frame);
    let radius = m.scale_f(f32::from(style.corner_radius));

    // Shadow: concentric rings with decreasing alpha in the transparent margin.
    let inset = m.inset(style) as f32;
    if inset > 0.0 {
        let rings = inset as i32;
        let shift = m.scale_f(2.0);
        for i in 1..=rings {
            let t = i as f32 / inset;
            let a = 0.10 * (1.0 - t) * (1.0 - t);
            let r = inflate(frame, i as f32 - 0.5);
            let r = D2D_RECT_F {
                top: r.top + shift,
                bottom: r.bottom + shift,
                ..r
            };
            p.stroke_rounded(r, radius + i as f32, 1.0, color(Rgb(0, 0, 0), a));
        }
    }

    // Background. Never fully transparent: alpha >= 1/255 keeps the
    // container clickable (layered windows let alpha-0 pixels through).
    let bg_alpha = (f32::from(style.background_opacity) / 100.0).max(1.0 / 255.0);
    p.fill_rounded(frame, radius, color(style.background, bg_alpha));

    // Title bar: same opacity, slightly darker, rounded at the top only.
    let title = rf(geo.title);
    p.clip(title, || {
        p.fill_rounded(
            frame,
            radius,
            color(style.background.shade(-0.30), bg_alpha),
        );
    });
    if !c.minimized {
        p.line(
            (title.left, title.bottom - 0.5),
            (title.right, title.bottom - 0.5),
            1.0,
            color(style.border_color, 0.7),
        );
    }

    let on_dark = style.background.luminance() < 0.55 || style.background_opacity < 40;
    let overlay = if on_dark {
        Rgb(255, 255, 255)
    } else {
        Rgb(0, 0, 0)
    };

    // Title text (opaque whatever the background opacity; colour emoji).
    if style.show_title {
        if let Ok(fmt) = g.text_format("Segoe UI", m.scale_f(13.0), DWRITE_FONT_WEIGHT_SEMI_BOLD) {
            let right = if c.locked {
                geo.lock.left
            } else {
                geo.settings.left
            };
            let b = D2D_RECT_F {
                left: title.left + m.scale_f(10.0),
                right: right as f32 - m.scale_f(4.0),
                ..title
            };
            p.text(
                &c.title,
                &fmt,
                b,
                color(style.title_color, 1.0),
                false,
                false,
            );
        }
    }

    // Buttons with normal / hover / pressed states.
    draw_button(&p, scene, &geo, Part::Settings, overlay);
    draw_button(&p, scene, &geo, Part::Minimize, overlay);
    if c.locked {
        draw_glyph(
            &p,
            m,
            geo.lock,
            '\u{E72E}',
            style.title_color,
            0.8,
            |p, b, col| {
                // Fallback padlock.
                let cx = (b.left + b.right) as f32 / 2.0;
                let cy = (b.top + b.bottom) as f32 / 2.0;
                let s = m.scale_f(4.0);
                p.fill_rounded(
                    D2D_RECT_F {
                        left: cx - s,
                        top: cy - s * 0.3,
                        right: cx + s,
                        bottom: cy + s * 1.4,
                    },
                    1.0,
                    col,
                );
                p.circle((cx, cy - s * 0.4), s * 0.65, m.scale_f(1.5), col);
            },
        );
    }

    // Body.
    if !c.minimized && geo.viewport.height() > 0 {
        let vp = rf(geo.viewport);
        p.clip(vp, || draw_body(&p, cache, scene, &geo));
    }

    // Border, then drop highlight on top.
    let bw = m.border(style) as f32;
    if bw > 0.0 {
        p.stroke_rounded(
            inflate(frame, -bw / 2.0),
            (radius - bw / 2.0).max(0.0),
            bw,
            color(style.border_color, 1.0),
        );
    }
    if let Some(drop) = scene.drop {
        let col = if drop.allowed { ACCENT } else { DENY };
        let w2 = m.scale_f(2.0);
        p.stroke_rounded(
            inflate(frame, -w2 / 2.0),
            (radius - w2 / 2.0).max(0.0),
            w2,
            color(col, 1.0),
        );
    }
}

fn draw_button(p: &Painter, scene: &Scene, geo: &Geometry, part: Part, overlay: Rgb) {
    let m = &scene.metrics;
    let b = match part {
        Part::Settings => geo.settings,
        Part::Minimize => geo.minimize,
        Part::Cell(_) => return,
    };
    let pad = m.scale_f(4.0);
    let r = D2D_RECT_F {
        left: b.left as f32 + pad / 2.0,
        top: b.top as f32 + pad,
        right: b.right as f32 - pad / 2.0,
        bottom: b.bottom as f32 - pad,
    };
    if scene.pressed == Some(part) {
        p.fill_rounded(r, m.scale_f(4.0), color(overlay, 0.26));
    } else if scene.hover == Some(part) {
        p.fill_rounded(r, m.scale_f(4.0), color(overlay, 0.13));
    }
    let fg = scene.container.style.title_color;
    match part {
        Part::Settings => draw_glyph(p, m, b, '\u{E713}', fg, 1.0, |p, b, col| {
            // Fallback gear: ring + 8 teeth.
            let cx = (b.left + b.right) as f32 / 2.0;
            let cy = (b.top + b.bottom) as f32 / 2.0;
            let s = m.scale_f(5.0);
            p.circle((cx, cy), s * 0.55, m.scale_f(1.6), col);
            for k in 0..8 {
                let a = k as f32 * std::f32::consts::FRAC_PI_4;
                let (dx, dy) = (a.cos(), a.sin());
                p.line(
                    (cx + dx * s * 0.8, cy + dy * s * 0.8),
                    (cx + dx * s * 1.25, cy + dy * s * 1.25),
                    m.scale_f(2.0),
                    col,
                );
            }
        }),
        Part::Minimize => {
            let glyph = if scene.container.minimized {
                '\u{E70D}'
            } else {
                '\u{E921}'
            };
            let minimized = scene.container.minimized;
            draw_glyph(p, m, b, glyph, fg, 1.0, |p, b, col| {
                let cx = (b.left + b.right) as f32 / 2.0;
                let cy = (b.top + b.bottom) as f32 / 2.0;
                let k = m.scale_f(5.0);
                if minimized {
                    p.line(
                        (cx - k, cy - k / 2.0),
                        (cx, cy + k / 2.0),
                        m.scale_f(1.5),
                        col,
                    );
                    p.line(
                        (cx, cy + k / 2.0),
                        (cx + k, cy - k / 2.0),
                        m.scale_f(1.5),
                        col,
                    );
                } else {
                    p.line((cx - k, cy), (cx + k, cy), m.scale_f(1.5), col);
                }
            })
        }
        Part::Cell(_) => {}
    }
}

/// Draw an icon-font glyph centred in `b`, or the geometric fallback.
fn draw_glyph(
    p: &Painter,
    m: &Metrics,
    b: Bounds,
    glyph: char,
    fg: Rgb,
    alpha: f32,
    fallback: impl FnOnce(&Painter, Bounds, D2D1_COLOR_F),
) {
    let col = color(fg, alpha);
    let font = p.g.icon_font;
    match font.and_then(|f| {
        p.g.text_format(f, m.scale_f(11.0), DWRITE_FONT_WEIGHT_NORMAL)
            .ok()
    }) {
        Some(fmt) => p.text(&glyph.to_string(), &fmt, rf(b), col, true, false),
        None => fallback(p, b, col),
    }
}

fn draw_body(p: &Painter, cache: &mut BitmapCache, scene: &Scene, geo: &Geometry) {
    let c = scene.container;
    let m = &scene.metrics;
    let l = &scene.layout;
    let vp = geo.viewport;
    let text = c.style.text_color;
    let slots = &c.slots;
    let rows = l.total_rows as usize;
    let cells = rows * l.columns as usize;

    if c.items.is_empty() && scene.drop.is_none() {
        if let Ok(fmt) =
            p.g.text_format("Segoe UI", m.scale_f(12.0), DWRITE_FONT_WEIGHT_NORMAL)
        {
            let pad = m.scale_f(12.0);
            let b = D2D_RECT_F {
                left: vp.left as f32 + pad,
                top: vp.top as f32 + pad,
                right: vp.right as f32 - pad,
                bottom: vp.bottom as f32 - pad,
            };
            p.text(
                "Glissez ici des applications, fichiers ou dossiers\n(ou clic droit › Ajouter)",
                &fmt,
                b,
                color(text, 0.55),
                true,
                true,
            );
        }
    }

    let label_fmt =
        p.g.text_format("Segoe UI", m.scale_f(11.5), DWRITE_FONT_WEIGHT_NORMAL)
            .ok();
    let label_h = m.scale_f(32.0);
    let cell_radius = m.scale_f(6.0);
    for idx in 0..cells {
        let (cx, cy) = l.cell_origin(idx);
        let x = (vp.left + cx) as f32;
        let y = (vp.top + cy - scene.scroll_y) as f32;
        let cell = D2D_RECT_F {
            left: x,
            top: y,
            right: x + l.cell_w as f32,
            bottom: y + l.cell_h as f32,
        };
        if cell.bottom < vp.top as f32 || cell.top > vp.bottom as f32 {
            continue;
        }
        let item = slots.get(idx).and_then(|id| c.item(id));
        let selected = item.is_some_and(|i| scene.selection.contains(&i.id));
        let is_drop = scene.drop.is_some_and(|d| d.slot == Some(idx));

        if is_drop {
            let allowed = scene.drop.is_some_and(|d| d.allowed);
            let col = if allowed { ACCENT } else { DENY };
            p.fill_rounded(cell, cell_radius, color(col, 0.28));
            p.stroke_rounded(inflate(cell, -0.5), cell_radius, 1.0, color(col, 0.9));
        } else if selected {
            p.fill_rounded(cell, cell_radius, color(ACCENT, 0.30));
        } else if scene.pressed == Some(Part::Cell(idx)) && item.is_some() {
            p.fill_rounded(cell, cell_radius, color(text, 0.16));
        } else if scene.hover == Some(Part::Cell(idx)) && item.is_some() {
            p.fill_rounded(cell, cell_radius, color(text, 0.09));
        } else if item.is_none() && (scene.drop.is_some() || !c.items.is_empty()) {
            // Faint outline of empty cells, so the GRID is visible.
            p.stroke_rounded(inflate(cell, -0.5), cell_radius, 1.0, color(text, 0.08));
        }

        let Some(item) = item else { continue };
        let faded = scene.dragging.contains(&item.id);
        let icon_px = l.icon_px as f32;
        let ix = x + (l.cell_w as f32 - icon_px) / 2.0;
        // Cell = 2 + icon + 2 + label (two lines), see GridConfig::cell_size.
        let iy = if c.grid.show_labels {
            y + m.scale_f(2.0)
        } else {
            y + (l.cell_h as f32 - icon_px) / 2.0
        };
        let icon_rect = D2D_RECT_F {
            left: ix.round(),
            top: iy.round(),
            right: (ix + icon_px).round(),
            bottom: (iy + icon_px).round(),
        };
        let size = l.icon_px.max(1) as u32;
        let bmp = cache.get(item.effective_path(), size, || (scene.icon)(item, size));
        let opacity = if faded { 0.35 } else { 1.0 };
        match bmp {
            Some(b) => p.bitmap(&b, icon_rect, opacity),
            None => draw_fallback_icon(p, icon_rect, item.kind, text, opacity),
        }
        if c.grid.show_labels {
            if let Some(fmt) = &label_fmt {
                let lb = D2D_RECT_F {
                    left: x + m.scale_f(2.0),
                    top: icon_rect.bottom + m.scale_f(2.0),
                    right: cell.right - m.scale_f(2.0),
                    bottom: (icon_rect.bottom + m.scale_f(2.0) + label_h).min(cell.bottom + 1.0),
                };
                p.text(
                    item.display_name(),
                    fmt,
                    lb,
                    color(text, opacity),
                    true,
                    true,
                );
            }
        }
    }

    // Scroll indicator.
    let viewport_h = vp.height();
    if l.content_h > viewport_h && viewport_h > 0 {
        let track = viewport_h as f32 - m.scale_f(8.0);
        let thumb = (track * viewport_h as f32 / l.content_h as f32).max(m.scale_f(16.0));
        let max = (l.content_h - viewport_h).max(1) as f32;
        let top = vp.top as f32 + m.scale_f(4.0) + (track - thumb) * (scene.scroll_y as f32 / max);
        let x = vp.right as f32 - m.scale_f(5.0);
        p.fill_rounded(
            D2D_RECT_F {
                left: x,
                top,
                right: x + m.scale_f(3.0),
                bottom: top + thumb,
            },
            m.scale_f(1.5),
            color(text, 0.35),
        );
    }
}

/// Generic icon when extraction failed or is pending.
fn draw_fallback_icon(p: &Painter, r: D2D_RECT_F, kind: ItemKind, fg: Rgb, opacity: f32) {
    let w = r.right - r.left;
    let pad = w * 0.12;
    let body = D2D_RECT_F {
        left: r.left + pad,
        top: r.top + pad,
        right: r.right - pad,
        bottom: r.bottom - pad,
    };
    let col = if kind == ItemKind::Folder {
        Rgb(0xE8, 0xB5, 0x4A)
    } else {
        fg
    };
    p.fill_rounded(body, w * 0.08, color(col, 0.22 * opacity));
    p.stroke_rounded(
        body,
        w * 0.08,
        (w / 24.0).max(1.0),
        color(col, 0.8 * opacity),
    );
}

/// Draw the GRID picker popup: status line, 8 × 8 matrix, hint.
pub fn draw_picker(
    rt: &ID2D1RenderTarget,
    g: &Graphics,
    picker: &GridPicker,
    geo: &PickerGeometry,
    dpi: u32,
) {
    let p = Painter { rt, g };
    let sf = |v: f32| v * dpi as f32 / 96.0;
    let panel = rf(geo.panel());
    let radius = geo.radius as f32;
    let inset = geo.inset as f32;
    for i in 1..=geo.inset {
        let t = i as f32 / inset;
        let a = 0.16 * (1.0 - t) * (1.0 - t);
        let r = inflate(panel, i as f32 - 0.5);
        let r = D2D_RECT_F {
            top: r.top + sf(2.0),
            bottom: r.bottom + sf(2.0),
            ..r
        };
        p.stroke_rounded(r, radius + i as f32, 1.0, color(Rgb(0, 0, 0), a));
    }
    p.fill_rounded(panel, radius, color(Rgb(0x2B, 0x2D, 0x31), 0.98));
    p.stroke_rounded(
        inflate(panel, -0.5),
        radius,
        1.0,
        color(Rgb(0x45, 0x48, 0x50), 1.0),
    );

    if let Ok(fmt) = g.text_format("Segoe UI", sf(13.0), DWRITE_FONT_WEIGHT_SEMI_BOLD) {
        let mut b = rf(geo.header_rect());
        b.bottom -= sf(6.0);
        p.text(
            &picker.label(),
            &fmt,
            b,
            color(Rgb(0xF2, 0xF2, 0xF2), 1.0),
            false,
            false,
        );
    }

    let original = picker.original();
    let cell_radius = sf(3.0);
    for r in 1..=8u8 {
        for c in 1..=8u8 {
            let b = rf(geo.cell_rect(c, r));
            if picker.is_highlighted(c, r) {
                p.fill_rounded(b, cell_radius, color(ACCENT, 0.90));
            } else {
                p.fill_rounded(b, cell_radius, color(Rgb(0x3A, 0x3D, 0x44), 1.0));
                if c <= original.columns() && r <= original.rows() {
                    // Current size, shown when not covered by the selection.
                    p.stroke_rounded(inflate(b, -0.5), cell_radius, 1.0, color(ACCENT, 0.75));
                }
            }
        }
    }

    if let Ok(fmt) = g.text_format("Segoe UI", sf(11.0), DWRITE_FONT_WEIGHT_NORMAL) {
        p.text(
            "Entrée : valider · Échap : annuler",
            &fmt,
            rf(geo.footer_rect()),
            color(Rgb(0xB8, 0xBB, 0xC2), 1.0),
            true,
            false,
        );
    }
}
