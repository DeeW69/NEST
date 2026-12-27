//! Wallpaper of the NEST desktop layer: the picture Windows is set to show,
//! composed per display like Windows does (centre, tile, stretch, fit,
//! fill, span) over the background colour.
//!
//! Sources, first that works: `IDesktopWallpaper` (per monitor), then
//! `SPI_GETDESKWALLPAPER` with the `WallpaperStyle` registry value, then the
//! transcoded copy Windows keeps (`Themes\TranscodedWallpaper`), then the
//! background colour alone. Read-only: nothing is changed.

use windows::core::{HSTRING, PCWSTR};
use windows::Win32::Foundation::GENERIC_READ;
use windows::Win32::Graphics::Imaging::{
    CLSID_WICImagingFactory, GUID_WICPixelFormat32bppPBGRA, IWICBitmapSource, IWICImagingFactory,
    WICBitmapDitherTypeNone, WICBitmapInterpolationModeFant, WICBitmapPaletteTypeCustom,
    WICDecodeMetadataCacheOnDemand,
};
use windows::Win32::System::Com::{CoCreateInstance, CoTaskMemFree, CLSCTX_ALL};
use windows::Win32::UI::Shell::{
    DesktopWallpaper, IDesktopWallpaper, DESKTOP_WALLPAPER_POSITION, DWPOS_CENTER, DWPOS_FILL,
    DWPOS_FIT, DWPOS_SPAN, DWPOS_STRETCH, DWPOS_TILE,
};
use windows::Win32::UI::WindowsAndMessaging::{
    SystemParametersInfoW, SPI_GETDESKWALLPAPER, SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS,
};

use crate::container::model::Rect;

/// How the picture is placed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Position {
    Center,
    Tile,
    Stretch,
    Fit,
    Fill,
    Span,
}

/// What Windows shows on one display.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Setting {
    pub path: Option<String>,
    pub fit: Position,
    /// 0x00BBGGRR.
    pub background: u32,
}

/// Destination rectangles of a picture of `img` size placed in `target`
/// (several for `Tile`). Coordinates are those of `target`.
pub fn placement(fit: Position, img: (i32, i32), target: Rect) -> Vec<Rect> {
    let (iw, ih) = (img.0.max(1), img.1.max(1));
    let centered = |w: i32, h: i32| {
        Rect::new(
            target.x + (target.width - w) / 2,
            target.y + (target.height - h) / 2,
            w,
            h,
        )
    };
    match fit {
        Position::Center => vec![centered(iw, ih)],
        Position::Stretch => vec![target],
        Position::Fit | Position::Fill | Position::Span => {
            let sx = target.width as f64 / iw as f64;
            let sy = target.height as f64 / ih as f64;
            let s = if fit == Position::Fit {
                sx.min(sy)
            } else {
                sx.max(sy)
            };
            let w = (iw as f64 * s).round().max(1.0) as i32;
            let h = (ih as f64 * s).round().max(1.0) as i32;
            vec![centered(w, h)]
        }
        Position::Tile => {
            let mut out = Vec::new();
            let mut y = target.y;
            while y < target.y + target.height {
                let mut x = target.x;
                while x < target.x + target.width {
                    out.push(Rect::new(x, y, iw, ih));
                    x += iw;
                }
                y += ih;
            }
            out
        }
    }
}

fn fit_of(p: DESKTOP_WALLPAPER_POSITION) -> Position {
    match p {
        DWPOS_CENTER => Position::Center,
        DWPOS_TILE => Position::Tile,
        DWPOS_STRETCH => Position::Stretch,
        DWPOS_FIT => Position::Fit,
        DWPOS_SPAN => Position::Span,
        DWPOS_FILL => Position::Fill,
        _ => Position::Fill,
    }
}

/// `WallpaperStyle` / `TileWallpaper` registry values (Control Panel\Desktop).
pub fn fit_from_registry(style: u32, tile: bool) -> Position {
    match (style, tile) {
        (0, true) => Position::Tile,
        (0, false) => Position::Center,
        (2, _) => Position::Stretch,
        (6, _) => Position::Fit,
        (22, _) => Position::Span,
        _ => Position::Fill,
    }
}

fn background_from_registry() -> u32 {
    // "R G B" under Control Panel\Colors\Background.
    let rgb = crate::desktop::reg::string(r"Control Panel\Colors", "Background")
        .map(|s| {
            s.split_whitespace()
                .filter_map(|v| v.parse::<u32>().ok())
                .collect::<Vec<_>>()
        })
        .filter(|v| v.len() == 3);
    match rgb {
        Some(v) => v[0] | (v[1] << 8) | (v[2] << 16),
        None => unsafe {
            windows::Win32::Graphics::Gdi::GetSysColor(
                windows::Win32::Graphics::Gdi::COLOR_BACKGROUND,
            )
        },
    }
}

/// The setting for the display covering `monitor`.
pub fn setting_for(monitor: Rect) -> Setting {
    if let Some(s) = from_desktop_wallpaper(monitor) {
        return s;
    }
    let mut buf = [0u16; 520];
    let path = unsafe {
        SystemParametersInfoW(
            SPI_GETDESKWALLPAPER,
            buf.len() as u32,
            Some(buf.as_mut_ptr().cast()),
            SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS(0),
        )
    }
    .ok()
    .map(|_| {
        let len = buf.iter().position(|&c| c == 0).unwrap_or(buf.len());
        String::from_utf16_lossy(&buf[..len])
    })
    .filter(|p| !p.is_empty());
    let style = crate::desktop::reg::string(r"Control Panel\Desktop", "WallpaperStyle")
        .and_then(|s| s.trim().parse().ok())
        .unwrap_or(10);
    let tile = crate::desktop::reg::string(r"Control Panel\Desktop", "TileWallpaper")
        .is_some_and(|s| s.trim() == "1");
    Setting {
        path,
        fit: fit_from_registry(style, tile),
        background: background_from_registry(),
    }
}

fn from_desktop_wallpaper(monitor: Rect) -> Option<Setting> {
    unsafe {
        let dw: IDesktopWallpaper = CoCreateInstance(&DesktopWallpaper, None, CLSCTX_ALL).ok()?;
        let count = dw.GetMonitorDevicePathCount().ok()?;
        let fit = dw.GetPosition().map(fit_of).unwrap_or(Position::Fill);
        let background = dw.GetBackgroundColor().map(|c| c.0).unwrap_or(0);
        for i in 0..count {
            let Ok(id) = dw.GetMonitorDevicePathAt(i) else {
                continue;
            };
            let rect = dw.GetMonitorRECT(PCWSTR(id.0));
            let matches = rect.is_ok_and(|r| {
                r.left == monitor.x
                    && r.top == monitor.y
                    && r.right - r.left == monitor.width
                    && r.bottom - r.top == monitor.height
            });
            let path = if matches {
                dw.GetWallpaper(PCWSTR(id.0)).ok().map(|p| {
                    let s = p.to_string().unwrap_or_default();
                    CoTaskMemFree(Some(p.0 as *const _));
                    s
                })
            } else {
                None
            };
            CoTaskMemFree(Some(id.0 as *const _));
            if matches {
                return Some(Setting {
                    path: path.filter(|p| !p.is_empty()),
                    fit,
                    background,
                });
            }
        }
        None
    }
}

/// Cheap fingerprint of the wallpaper settings: registry values and the
/// dates of the transcoded copies Windows writes on every change (slide
/// shows included). No COM call, no decoding: compared on foreground
/// changes to notice a change Windows did not broadcast.
pub fn signature() -> String {
    let reg = |k: &str, v: &str| crate::desktop::reg::string(k, v).unwrap_or_default();
    let mut s = format!(
        "{}|{}|{}|{}",
        reg(r"Control Panel\Desktop", "WallPaper"),
        reg(r"Control Panel\Desktop", "WallpaperStyle"),
        reg(r"Control Panel\Desktop", "TileWallpaper"),
        reg(r"Control Panel\Colors", "Background"),
    );
    if let Some(appdata) = std::env::var_os("APPDATA") {
        let dir = std::path::Path::new(&appdata).join(r"Microsoft\Windows\Themes");
        let mut files: Vec<String> = std::fs::read_dir(dir)
            .into_iter()
            .flatten()
            .flatten()
            .filter(|e| e.file_name().to_string_lossy().starts_with("Transcoded"))
            .map(|e| {
                let t = e
                    .metadata()
                    .and_then(|m| m.modified())
                    .ok()
                    .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
                    .map_or(0, |d| d.as_nanos());
                format!("{}={t}", e.file_name().to_string_lossy())
            })
            .collect();
        files.sort();
        s.push('|');
        s.push_str(&files.join(","));
    }
    s
}

/// Windows' own decoded copy of the current wallpaper.
fn transcoded() -> Option<String> {
    let p = std::path::Path::new(&std::env::var_os("APPDATA")?)
        .join(r"Microsoft\Windows\Themes\TranscodedWallpaper");
    p.is_file().then(|| p.to_string_lossy().into_owned())
}

/// Decoded picture scaled to `w`×`h`, premultiplied BGRA.
fn decode_scaled(path: &str, w: i32, h: i32) -> Option<Vec<u8>> {
    if w <= 0 || h <= 0 {
        return None;
    }
    unsafe {
        let wic: IWICImagingFactory =
            CoCreateInstance(&CLSID_WICImagingFactory, None, CLSCTX_ALL).ok()?;
        let decoder = wic
            .CreateDecoderFromFilename(
                &HSTRING::from(path),
                None,
                GENERIC_READ,
                WICDecodeMetadataCacheOnDemand,
            )
            .ok()?;
        let frame = decoder.GetFrame(0).ok()?;
        let conv = wic.CreateFormatConverter().ok()?;
        conv.Initialize(
            &frame,
            &GUID_WICPixelFormat32bppPBGRA,
            WICBitmapDitherTypeNone,
            None,
            0.0,
            WICBitmapPaletteTypeCustom,
        )
        .ok()?;
        let scaler = wic.CreateBitmapScaler().ok()?;
        scaler
            .Initialize(&conv, w as u32, h as u32, WICBitmapInterpolationModeFant)
            .ok()?;
        let src: IWICBitmapSource = windows::core::Interface::cast(&scaler).ok()?;
        let mut buf = vec![0u8; (w * h * 4) as usize];
        src.CopyPixels(std::ptr::null(), (w * 4) as u32, &mut buf)
            .ok()?;
        Some(buf)
    }
}

fn image_size(path: &str) -> Option<(i32, i32)> {
    unsafe {
        let wic: IWICImagingFactory =
            CoCreateInstance(&CLSID_WICImagingFactory, None, CLSCTX_ALL).ok()?;
        let decoder = wic
            .CreateDecoderFromFilename(
                &HSTRING::from(path),
                None,
                GENERIC_READ,
                WICDecodeMetadataCacheOnDemand,
            )
            .ok()?;
        let frame = decoder.GetFrame(0).ok()?;
        let (mut w, mut h) = (0u32, 0u32);
        frame.GetSize(&mut w, &mut h).ok()?;
        Some((w as i32, h as i32))
    }
}

/// Opaque premultiplied BGRA picture of `monitor` (its own size), as
/// Windows would show it. `virtual_screen` is used by `Span`.
pub fn compose(monitor: Rect, virtual_screen: Rect, setting: &Setting) -> Vec<u8> {
    let (w, h) = (monitor.width.max(1), monitor.height.max(1));
    let bg = setting.background;
    let pixel = 0xFF00_0000 | ((bg & 0xFF) << 16) | (bg & 0xFF00) | ((bg >> 16) & 0xFF);
    let mut out: Vec<u8> = std::iter::repeat_n(pixel.to_le_bytes(), (w * h) as usize)
        .flatten()
        .collect();
    // Windows' transcoded copy stands in only for a configured picture that
    // cannot be read (Spotlight, removed file); no picture = colour only.
    let path = match &setting.path {
        Some(p) if std::path::Path::new(p).is_file() => Some(p.clone()),
        Some(_) => transcoded(),
        None => None,
    };
    let Some(path) = path else { return out };
    let Some(size) = image_size(&path) else {
        return out;
    };
    let target = if setting.fit == Position::Span {
        virtual_screen
    } else {
        monitor
    };
    let dests = placement(setting.fit, size, target);
    let Some(first) = dests.first().copied() else {
        return out;
    };
    let Some(img) = decode_scaled(&path, first.width, first.height) else {
        return out;
    };
    for d in dests {
        blit(&mut out, monitor, &img, d);
    }
    out
}

/// The part `to` (screen pixels, inside `from`) of a BGRA picture that
/// covers `from`. The layer is the work area of a display, its wallpaper
/// is composed for the whole display (as Windows shows it) then cut.
pub fn crop(px: &[u8], from: Rect, to: Rect) -> Vec<u8> {
    if to == from {
        return px.to_vec();
    }
    let (w, h) = (to.width.max(0), to.height.max(0));
    let mut out = vec![0u8; (w * h * 4) as usize];
    for y in 0..h {
        let sy = to.y + y - from.y;
        if sy < 0 || sy >= from.height {
            continue;
        }
        for x in 0..w {
            let sx = to.x + x - from.x;
            if sx < 0 || sx >= from.width {
                continue;
            }
            let s = ((sy * from.width + sx) * 4) as usize;
            let d = ((y * w + x) * 4) as usize;
            if let Some(p) = px.get(s..s + 4) {
                out[d..d + 4].copy_from_slice(p);
            }
        }
    }
    out
}

/// Copy `img` (size of `d`) placed at `d` into `out` (covers `monitor`),
/// clipped; pixels are made opaque.
fn blit(out: &mut [u8], monitor: Rect, img: &[u8], d: Rect) {
    let x0 = d.x.max(monitor.x);
    let y0 = d.y.max(monitor.y);
    let x1 = (d.x + d.width).min(monitor.x + monitor.width);
    let y1 = (d.y + d.height).min(monitor.y + monitor.height);
    if x0 >= x1 || y0 >= y1 {
        return;
    }
    let row = ((x1 - x0) * 4) as usize;
    for y in y0..y1 {
        let src = (((y - d.y) * d.width + (x0 - d.x)) * 4) as usize;
        let dst = (((y - monitor.y) * monitor.width + (x0 - monitor.x)) * 4) as usize;
        out[dst..dst + row].copy_from_slice(&img[src..src + row]);
        for a in out[dst + 3..dst + row].iter_mut().step_by(4) {
            *a = 255;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn placements() {
        let m = Rect::new(0, 0, 1920, 1200);
        assert_eq!(placement(Position::Stretch, (800, 600), m), vec![m]);
        assert_eq!(
            placement(Position::Center, (800, 600), m),
            vec![Rect::new(560, 300, 800, 600)]
        );
        // 16:9 picture on a 16:10 screen.
        assert_eq!(
            placement(Position::Fill, (1920, 1080), m),
            vec![Rect::new(-106, 0, 2133, 1200)]
        );
        assert_eq!(
            placement(Position::Fit, (1920, 1080), m),
            vec![Rect::new(0, 60, 1920, 1080)]
        );
        assert_eq!(placement(Position::Tile, (1000, 700), m).len(), 4);
    }

    #[test]
    fn registry_styles() {
        assert_eq!(fit_from_registry(10, false), Position::Fill);
        assert_eq!(fit_from_registry(0, true), Position::Tile);
        assert_eq!(fit_from_registry(0, false), Position::Center);
        assert_eq!(fit_from_registry(22, false), Position::Span);
    }

    #[test]
    fn compose_clips_and_is_opaque() {
        let mut out = vec![0u8; 4 * 4 * 4];
        let img = vec![10u8; 6 * 6 * 4];
        blit(
            &mut out,
            Rect::new(0, 0, 4, 4),
            &img,
            Rect::new(-1, -1, 6, 6),
        );
        assert!(out.chunks(4).all(|p| p == [10, 10, 10, 255]));
        let s = Setting {
            path: None,
            fit: Position::Fill,
            background: 0x0000_00FF, // red
        };
        let px = compose(Rect::new(0, 0, 2, 2), Rect::new(0, 0, 2, 2), &s);
        // No picture: the background colour alone (BGRA).
        assert!(px.chunks(4).all(|p| p == [0, 0, 255, 255]));
    }

    #[test]
    fn crop_keeps_the_screen_position_of_each_pixel() {
        // 3x3 display at (-3, 10): pixel value = its index.
        let from = Rect::new(-3, 10, 3, 3);
        let px: Vec<u8> = (0..9u8).flat_map(|i| [i, i, i, 255]).collect();
        assert_eq!(crop(&px, from, from), px);
        // Work area: the top two rows (taskbar at the bottom).
        let top = crop(&px, from, Rect::new(-3, 10, 3, 2));
        assert_eq!(
            top.chunks(4).map(|p| p[0]).collect::<Vec<_>>(),
            vec![0, 1, 2, 3, 4, 5]
        );
        // Taskbar on the left: the last two columns.
        let right = crop(&px, from, Rect::new(-2, 10, 2, 3));
        assert_eq!(
            right.chunks(4).map(|p| p[0]).collect::<Vec<_>>(),
            vec![1, 2, 4, 5, 7, 8]
        );
    }
}
