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
        "drop" => {
            // drop <id> <slot|-> <path>[|<path>…] — real drop-target code on a
            // shell data object (no mouse simulation).
            let slot = args.get(1).and_then(|s| s.parse::<usize>().ok());
            let paths: Vec<String> = rest
                .splitn(3, ' ')
                .nth(2)
                .unwrap_or_default()
                .split('|')
                .map(|s| s.trim().to_string())
                .filter(|s| !s.is_empty())
                .collect();
            match id(0) {
                Some(c) if !paths.is_empty() => match screen_point(c, slot) {
                    Some(pt) => crate::shell::dragdrop::simulate_drop(c, &paths, pt),
                    None => Err("no such container".into()),
                },
                _ => Err("usage: drop <id> <slot|-> <path>[|<path>…]".into()),
            }
        }
        "ole-over" | "ole-leave" => match id(0) {
            // External drag hovering / leaving a container (feedback, expand timer).
            Some(c) => {
                if cmd == "ole-over" {
                    let slot = args.get(1).and_then(|s| s.parse::<usize>().ok());
                    if let Some((x, y)) = screen_point(c, slot) {
                        super::drag::drop_over(c, x, y, true);
                    }
                } else {
                    super::drag::drop_leave(c);
                }
                Ok(with_app(|app| feedback(app, c)).unwrap_or_default())
            }
            None => Err("usage: ole-over <id> [slot] | ole-leave <id>".into()),
        },
        "drag" => {
            // drag <src> <slot> <dst> <slot|-> [select <slot>…]: internal drag
            // through the same code as the mouse path (start, over, drop).
            let src = id(0);
            let from = args.get(1).and_then(|s| s.parse::<usize>().ok());
            let dst = id(2);
            let to = args.get(3).and_then(|s| s.parse::<usize>().ok());
            let extra: Vec<usize> = args.iter().skip(5).filter_map(|s| s.parse().ok()).collect();
            match (src, from, dst) {
                (Some(src), Some(from), Some(dst)) => with_app(|app| {
                    let item = app
                        .manager
                        .get(src)
                        .and_then(|c| c.slots.get(from))
                        .ok_or("empty slot")?;
                    if let Some(v) = app.views.get_mut(&src) {
                        v.selection.clear();
                        v.selection.insert(item);
                        for s in &extra {
                            if let Some(i) = app.manager.get(src).and_then(|c| c.slots.get(*s)) {
                                v.selection.insert(i);
                            }
                        }
                    }
                    app.drag_start(src, item);
                    let (x, y) = app.slot_center(dst, to).ok_or("no target")?;
                    app.drag_over(Some((dst, x, y)));
                    let slot = app
                        .views
                        .get(&dst)
                        .and_then(|v| v.drop)
                        .and_then(|f| f.slot);
                    let n = app.drag_drop(Some(dst), slot);
                    Ok(format!("moved {n} to slot {slot:?}"))
                })
                .unwrap_or(Err("busy".into())),
                _ => Err("usage: drag <src> <slot> <dst> <slot|-> [select <slot>…]".into()),
            }
        }
        "launch" => match args.first().and_then(|s| s.parse::<u64>().ok()) {
            // launch <item>: same path as a double-click.
            Some(item) => {
                super::perform(super::Action::Launch(item));
                Ok("ok".into())
            }
            None => Err("usage: launch <item>".into()),
        },
        "layer" => match args.first().copied() {
            // layer on|off|state: the NEST desktop layer (D17).
            Some("on") => {
                super::set_desktop_layer(true);
                Ok(format!("layer {}", crate::desktop::engine::enabled()))
            }
            Some("off") => {
                super::set_desktop_layer(false);
                Ok(format!("layer {}", crate::desktop::engine::enabled()))
            }
            Some("state") => Ok(format!(
                "layer {} windows={}",
                crate::desktop::engine::enabled(),
                crate::desktop::engine::hwnds()
                    .iter()
                    .map(|h| format!("{}", h.0 as isize))
                    .collect::<Vec<_>>()
                    .join(",")
            )),
            _ => Err("usage: layer on|off|state".into()),
        },
        "layer-items" => Ok(crate::desktop::engine::visible_items().join("\n")),
        "container-uia" => match id(0) {
            // container-uia <id>: what a screen reader sees (LOT 6).
            Some(c) => super::access::describe(c),
            None => Err("usage: container-uia <container>".into()),
        },
        "container-key" => match (id(0), args.get(1).and_then(|s| s.parse::<u16>().ok())) {
            // container-key <id> <vk> [ctrl] [shift]: keyboard on a container.
            (Some(c), Some(vk)) => {
                super::access::on_key(c, vk, args.contains(&"ctrl"), args.contains(&"shift"));
                Ok("ok".into())
            }
            _ => Err("usage: container-key <container> <vk> [ctrl] [shift]".into()),
        },
        "layer-ctl" => crate::desktop::engine::automation(rest),
        "to-desktop" => match (
            id(0),
            args.get(1).and_then(|s| s.parse::<u64>().ok()),
            args.get(2).and_then(|s| s.parse::<i32>().ok()),
            args.get(3).and_then(|s| s.parse::<i32>().ok()),
        ) {
            // to-desktop <container> <item> <x> <y>: drag ended over the layer.
            (Some(c), Some(item), Some(x), Some(y)) => {
                Ok(format!("{}", super::items_to_desktop(c, &[item], x, y)))
            }
            _ => Err("usage: to-desktop <container> <item> <x> <y>".into()),
        },
        "layer-refresh" => {
            crate::desktop::engine::refresh();
            Ok("ok".into())
        }
        "layer-shot" => {
            if rest.is_empty() {
                Err("usage: layer-shot <path.bmp>".into())
            } else {
                crate::desktop::engine::snapshot(rest)
            }
        }
        "desktop-filter" => {
            // desktop-filter: the published list (paths only).
            let file = crate::shell::desktop_filter::path();
            Ok(std::fs::read_to_string(&file)
                .map(|t| crate::shell::desktop_filter::parse(&t).join("\n"))
                .unwrap_or_else(|e| format!("absent: {e}")))
        }
        "check-paths" => {
            super::check_paths();
            Ok(with_app(list).unwrap_or_default())
        }
        "relink" => match args.first().and_then(|s| s.parse::<u64>().ok()) {
            // relink <item> <path>: like "Indiquer le nouvel emplacement",
            // then the siblings found in the new folder (no confirmation).
            Some(item) => match super::item(item) {
                Some(it) => {
                    let path = rest.split_once(' ').map(|x| x.1.trim()).unwrap_or_default();
                    let n = super::relink_items(&[(item, path.to_string())]);
                    let more =
                        crate::shell::item_menu::relink_siblings(item, &it.target, path, false);
                    Ok(format!("relinked {n} + {more} sibling(s)"))
                }
                None => Err("no such item".into()),
            },
            None => Err("usage: relink <item> <path>".into()),
        },
        "copy-path" => {
            // copy-path <item>…: clipboard content read back.
            let items: Vec<u64> = args.iter().filter_map(|s| s.parse().ok()).collect();
            let text = crate::shell::item_menu::paths_text(&items);
            if crate::shell::fsref::copy_text(&text) {
                Ok(format!(
                    "clipboard={:?}",
                    crate::shell::fsref::clipboard_text().unwrap_or_default()
                ))
            } else {
                Err("clipboard busy".into())
            }
        }
        "rename-disk" => match args.first().and_then(|s| s.parse::<u64>().ok()) {
            Some(item) => {
                let name = rest.split_once(' ').map(|x| x.1).unwrap_or_default();
                crate::shell::item_menu::rename_item_on_disk(item, name)
                    .map(|p| format!("renamed -> {p}"))
            }
            None => Err("usage: rename-disk <item> <name>".into()),
        },
        "new-folder" => match id(0) {
            // new-folder <container> <parent>|<name>
            Some(c) => {
                let spec = rest.split_once(' ').map(|x| x.1).unwrap_or_default();
                let (parent, name) = spec.split_once('|').unwrap_or((spec, ""));
                match super::create_folder_in(c, None, parent.trim(), name) {
                    Ok(p) => Ok(format!("created {}", p.display())),
                    Err(crate::shell::fsref::CreateError::Exists(p)) => {
                        Err(format!("exists (nothing changed): {}", p.display()))
                    }
                    Err(crate::shell::fsref::CreateError::Other(e)) => Err(e),
                }
            }
            None => Err("usage: new-folder <id> <parent>|<name>".into()),
        },
        "rename" => match args.first().and_then(|s| s.parse::<u64>().ok()) {
            Some(item) => {
                let name = rest.split_once(' ').map(|x| x.1).unwrap_or_default();
                super::rename_item(item, name);
                Ok("ok".into())
            }
            None => Err("usage: rename <item> <name>".into()),
        },
        "remove" => match (id(0), args.get(1).and_then(|s| s.parse::<u64>().ok())) {
            (Some(c), Some(item)) => {
                super::remove_items(c, &[item]);
                Ok("ok".into())
            }
            _ => Err("usage: remove <container> <item>".into()),
        },
        "move-to" => match (args.first().and_then(|s| s.parse::<u64>().ok()), id(1)) {
            (Some(item), Some(dst)) => {
                super::move_items_to(&[item], dst);
                Ok("ok".into())
            }
            _ => Err("usage: move-to <item> <container>".into()),
        },
        "icon" => {
            // icon <size> <path>: extract on this thread, report size and alpha.
            let size = args
                .first()
                .and_then(|s| s.parse::<u32>().ok())
                .unwrap_or(48);
            let path = rest.split_once(' ').map(|x| x.1).unwrap_or_default();
            match crate::shell::icons::extract(path, size) {
                Some(img) => {
                    let opaque = img
                        .bgra
                        .as_chunks::<4>()
                        .0
                        .iter()
                        .filter(|p| p[3] > 0)
                        .count();
                    Ok(format!(
                        "{}x{} visible pixels={opaque}",
                        img.width, img.height
                    ))
                }
                None => Ok("none (fallback)".into()),
            }
        }
        "organize" => match args.first().and_then(|s| s.parse::<u64>().ok()) {
            // The command itself is the explicit authorisation (tests only,
            // with NEST_DESKTOP_DIR pointing to a test folder).
            Some(item) => super::organize_item(item).map(|_| "organized".to_string()),
            None => Err("usage: organize <item>".into()),
        },
        "restore-item" => match args.first().and_then(|s| s.parse::<u64>().ok()) {
            Some(item) => super::restore_item(item).map(|p| format!("restored to {}", p.display())),
            None => Err("usage: restore-item <item>".into()),
        },
        "restore-all" => Ok(format!("restored {}", super::restore_all_organized())),
        "can-organize" => match args.first().and_then(|s| s.parse::<u64>().ok()) {
            Some(item) => Ok(format!("{}", super::can_organize(item))),
            None => Err("usage: can-organize <item>".into()),
        },
        "delete" => match id(0) {
            Some(c) => {
                with_app(|app| app.delete(c));
                Ok("deleted".into())
            }
            None => Err("usage: delete <id>".into()),
        },
        "desktop" => Ok(format!("{:?}", crate::shell::organize::desktop_dir())),
        "save" => Ok(with_app(|app| app.save_now()).unwrap_or("busy".into())),
        "theme" => Ok(crate::render::theme::describe()),
        "theme-set" => {
            use crate::render::theme::ThemeMode;
            let mode = match args.first().copied() {
                Some("system") => ThemeMode::System,
                Some("light") => ThemeMode::Light,
                Some("dark") => ThemeMode::Dark,
                _ => return "error: theme-set system|light|dark".into(),
            };
            super::set_theme_mode(mode);
            Ok(crate::render::theme::describe())
        }
        "theme-simulate" => {
            // Simulates the AppsUseLightTheme value (the real registry is
            // never written), then sends the real WM_SETTINGCHANGE message.
            let value = match args.first().copied() {
                Some("light") => Some(Some(true)),
                Some("dark") => Some(Some(false)),
                Some("absent") => Some(None),
                Some("off") => None,
                Some("contrast") => Some(Some(false)),
                _ => return "error: theme-simulate light|dark|absent|contrast|off".into(),
            };
            crate::render::theme::system::set_override(value);
            crate::render::theme::system::set_contrast_override(args.first() == Some(&"contrast"));
            // SendMessage: a pointer parameter below WM_USER cannot be posted.
            unsafe {
                windows::Win32::UI::WindowsAndMessaging::SendMessageW(
                    super::main_hwnd(),
                    windows::Win32::UI::WindowsAndMessaging::WM_SETTINGCHANGE,
                    windows::Win32::Foundation::WPARAM(0),
                    windows::Win32::Foundation::LPARAM(
                        windows::core::w!("ImmersiveColorSet").as_ptr() as isize,
                    ),
                );
            }
            Ok(crate::render::theme::describe())
        }
        c if c.starts_with("picker") => crate::ui::picker::automation(c, &args, rest),
        c if c.starts_with("panel") => crate::ui::settings::automation(c, &args, rest),
        c if c.starts_with("dialog") => crate::ui::dialog::automation(c, &args, rest),
        "menu-open" | "menu-shot" | "menu-close" | "native-theme" => {
            crate::ui::native_theme::automation(cmd, &args, rest)
        }
        "default-grid" => Ok(format!("{:?}", GridConfig::default())),
        "quit" => {
            // SendMessage: a pointer parameter below WM_USER cannot be posted.
            unsafe {
                windows::Win32::UI::WindowsAndMessaging::SendMessageW(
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
                    "  slot {idx} item {} kind={:?} name={:?} target={:?} organized={} missing={} file_ref={}",
                    item.id,
                    item.kind,
                    item.display_name(),
                    item.target,
                    item.organized.is_some(),
                    item.missing,
                    item.file_ref.is_some()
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

/// Screen point at the centre of a slot (or body / title) of a container.
fn screen_point(id: ContainerId, slot: Option<usize>) -> Option<(i32, i32)> {
    with_app(|app| {
        let (x, y) = app.slot_center(id, slot)?;
        let hwnd = app.views.get(&id)?.hwnd;
        let mut r = windows::Win32::Foundation::RECT::default();
        unsafe {
            let _ = windows::Win32::UI::WindowsAndMessaging::GetWindowRect(hwnd, &mut r);
        }
        Some((r.left + x, r.top + y))
    })
    .flatten()
}

fn feedback(app: &mut App, id: ContainerId) -> String {
    let v = app.views.get(&id);
    let c = app.manager.get(id);
    format!(
        "drop={:?} temp_expanded={} minimized={}",
        v.and_then(|v| v.drop),
        v.is_some_and(|v| v.temp_expanded),
        c.is_some_and(|c| c.minimized)
    )
}
