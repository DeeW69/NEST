//! Local automation channel for non-intrusive tests (no mouse/keyboard
//! simulation). Disabled unless NEST starts with `NEST_AUTOMATION=1`.
//!
//! A client sends `WM_COPYDATA` (dwData = `NEST_COPYDATA_TAG`, UTF-8 command)
//! to the `NEST.Main` window; the reply is written to
//! `%LOCALAPPDATA%\NEST\automation-reply.txt` before SendMessage returns.
//! See `examples/nestctl.rs`.

use std::fmt::Write as _;

use super::{with_app, App};
use crate::container::grid::{GridConfig, GridSize};
use crate::container::model::ContainerId;
use crate::container::style::Rgb;
use crate::container::window as cwin;
use crate::shell::dragdrop::DroppedItem;

pub const NEST_COPYDATA_TAG: usize = 0x4E45_5354; // "NEST"

pub fn enabled() -> bool {
    std::env::var("NEST_AUTOMATION").as_deref() == Ok("1")
}

pub fn reply_path() -> std::path::PathBuf {
    crate::data_dir().join("automation-reply.txt")
}

/// Execute one command line; returns the reply text.
pub fn execute(line: &str) -> String {
    let mut parts = line.splitn(2, ' ');
    let cmd = parts.next().unwrap_or("");
    let rest = parts.next().unwrap_or("").trim();
    let args: Vec<&str> = rest.split_whitespace().collect();
    let id = |i: usize| args.get(i).and_then(|s| s.parse::<ContainerId>().ok());
    let result: Result<String, String> = match cmd {
        "ping" => Ok("pong".into()),
        "list" => Ok(with_app(list).unwrap_or_default()),
        "snapshot" => match (id(0), args.get(1)) {
            (Some(c), Some(_)) => {
                let path = rest
                    .split_once(' ')
                    .map(|x| x.1)
                    .unwrap_or_default()
                    .to_string();
                super::render(c);
                with_app(|app| snapshot(app, c, &path)).unwrap_or(Err("busy".into()))
            }
            _ => Err("usage: snapshot <id> <path.bmp>".into()),
        },
        "title" => match id(0) {
            Some(c) => {
                let text = rest
                    .split_once(' ')
                    .map(|x| x.1)
                    .unwrap_or_default()
                    .to_string();
                super::update_container(c, |k| k.title = text);
                Ok("ok".into())
            }
            None => Err("usage: title <id> <text>".into()),
        },
        "bg" => match (id(0), args.get(1).and_then(|s| Rgb::parse(s))) {
            (Some(c), Some(rgb)) => {
                super::update_container(c, |k| k.style.background = rgb);
                Ok("ok".into())
            }
            _ => Err("usage: bg <id> <#RRGGBB>".into()),
        },
        "opacity" => match (id(0), args.get(1).and_then(|s| s.parse::<u8>().ok())) {
            (Some(c), Some(o)) => {
                super::update_container(c, |k| k.style.background_opacity = o.min(100));
                Ok("ok".into())
            }
            _ => Err("usage: opacity <id> <0-100>".into()),
        },
        "grid" => {
            let c = id(0);
            let cols = args.get(1).and_then(|s| s.parse::<u8>().ok());
            let rows = args.get(2).and_then(|s| s.parse::<u8>().ok());
            let auto = args.get(3).map(|s| *s != "fixed").unwrap_or(true);
            match (c, cols, rows) {
                (Some(c), Some(cols), Some(rows)) => match GridSize::new(cols, rows) {
                    Ok(size) => {
                        super::update_container(c, |k| {
                            k.grid.set_size(size);
                            k.grid.auto_resize = auto;
                        });
                        Ok("ok".into())
                    }
                    Err(e) => Err(e.to_string()),
                },
                _ => Err("usage: grid <id> <cols> <rows> [auto|fixed]".into()),
            }
        }
        "minimize" | "restore" => match id(0) {
            Some(c) => {
                with_app(|app| app.set_minimized(c, Some(cmd == "minimize")));
                Ok("ok".into())
            }
            None => Err("usage: minimize|restore <id>".into()),
        },
        "add" => {
            // add <id> <slot|-> <path…>
            let slot = args.get(1).and_then(|s| s.parse::<usize>().ok());
            let path = rest.splitn(3, ' ').nth(2).unwrap_or_default().to_string();
            match id(0) {
                Some(c) if !path.is_empty() => {
                    let is_dir = std::path::Path::new(&path).is_dir();
                    let n = super::add_paths(
                        c,
                        slot,
                        vec![DroppedItem {
                            target: path,
                            is_dir,
                            name: None,
                        }],
                    );
                    Ok(format!("added {n}"))
                }
                _ => Err("usage: add <id> <slot|-> <path>".into()),
            }
        }
        "move" => {
            // move <item> <dst-container> <slot>
            let item = args.first().and_then(|s| s.parse::<u64>().ok());
            match (
                item,
                id(1),
                args.get(2).and_then(|s| s.parse::<usize>().ok()),
            ) {
                (Some(item), Some(dst), Some(slot)) => {
                    let n = with_app(|app| {
                        let src = app.manager.owner_of(item);
                        let n = app.manager.move_items(&[item], dst, slot);
                        if let Some(src) = src {
                            app.update(src, |_| {});
                        }
                        app.update(dst, |_| {});
                        n
                    })
                    .unwrap_or(0);
                    Ok(format!("moved {n}"))
                }
                _ => Err("usage: move <item> <container> <slot>".into()),
            }
        }
        "save" => Ok(with_app(|app| app.save_now()).map_or("busy".into(), |r| r)),
        c if c.starts_with("picker") => crate::ui::picker::automation(c, &args, rest),
        c if c.starts_with("panel") => crate::ui::settings::automation(c, &args, rest),
        "default-grid" => Ok(format!("{:?}", GridConfig::default())),
        "quit" => {
            unsafe {
                let _ = windows::Win32::UI::WindowsAndMessaging::PostMessageW(
                    super::main_hwnd(),
                    windows::Win32::UI::WindowsAndMessaging::WM_CLOSE,
                    windows::Win32::Foundation::WPARAM(0),
                    windows::Win32::Foundation::LPARAM(0),
                );
            }
            Ok("bye".into())
        }
        _ => Err(format!("unknown command {cmd:?}")),
    };
    match result {
        Ok(s) => s,
        Err(e) => format!("error: {e}"),
    }
}

fn list(app: &mut App) -> String {
    let mut out = String::new();
    for c in app.manager.in_z_order() {
        let hwnd = app.views.get(&c.id).map(|v| v.hwnd.0 as isize).unwrap_or(0);
        let _ = writeln!(
            out,
            "container {} hwnd={hwnd} title={:?} rect={},{},{},{} minimized={} locked={} grid={} auto={} bg={} opacity={} items={}",
            c.id,
            c.title,
            c.rect.x,
            c.rect.y,
            c.rect.width,
            c.rect.height,
            c.minimized,
            c.locked,
            c.grid.size(),
            c.grid.auto_resize,
            c.style.background,
            c.style.background_opacity,
            c.items.len(),
        );
        for idx in 0..c.slots.used_len() {
            if let Some(item) = c.slots.get(idx).and_then(|i| c.item(i)) {
                let _ = writeln!(
                    out,
                    "  slot {idx} item {} kind={:?} name={:?} target={:?} organized={}",
                    item.id,
                    item.kind,
                    item.display_name(),
                    item.target,
                    item.organized.is_some()
                );
            }
        }
    }
    out
}

/// Write the last rendered frame, composited over mid-grey, as a 24-bit BMP.
fn snapshot(app: &mut App, id: ContainerId, path: &str) -> Result<String, String> {
    let view = app.views.get(&id).ok_or("no such container")?;
    let (w, h) = cwin::window_size(view.hwnd);
    let px = view.surface.pixels();
    let (sw, sh) = view.surface.size();
    if px.is_empty() || (sw, sh) != (w, h) {
        return Err(format!("surface {sw}x{sh} vs window {w}x{h}"));
    }
    write_bmp(path, w, h, px)?;
    Ok(format!("snapshot {w}x{h} -> {path}"))
}

/// Write top-down premultiplied BGRA pixels, composited over mid-grey, as a
/// 24-bit BMP (opaque pixels are written unchanged).
pub(crate) fn write_bmp(path: &str, w: i32, h: i32, px: &[u8]) -> Result<(), String> {
    let row = (w as usize * 3).div_ceil(4) * 4;
    let mut data = Vec::with_capacity(54 + row * h as usize);
    let size = 54 + row * h as usize;
    data.extend_from_slice(b"BM");
    data.extend_from_slice(&(size as u32).to_le_bytes());
    data.extend_from_slice(&[0; 4]);
    data.extend_from_slice(&54u32.to_le_bytes());
    data.extend_from_slice(&40u32.to_le_bytes());
    data.extend_from_slice(&w.to_le_bytes());
    data.extend_from_slice(&h.to_le_bytes());
    data.extend_from_slice(&1u16.to_le_bytes());
    data.extend_from_slice(&24u16.to_le_bytes());
    data.extend_from_slice(&[0; 24]);
    let bg = 0x80u32;
    for y in (0..h as usize).rev() {
        let mut written = 0;
        for x in 0..w as usize {
            let i = (y * w as usize + x) * 4;
            let a = u32::from(px[i + 3]);
            for ch in 0..3 {
                // Premultiplied: out = src + bg * (1 - a)
                let v = u32::from(px[i + ch]) + bg * (255 - a) / 255;
                data.push(v.min(255) as u8);
            }
            written += 3;
        }
        data.extend(std::iter::repeat_n(0, row - written));
    }
    std::fs::write(path, data).map_err(|e| e.to_string())
}
