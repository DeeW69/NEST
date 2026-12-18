//! Native Windows controls kept by NEST (context menus, tray menu,
//! tooltips of the container buttons) follow the interface theme.
//!
//! * Menus: Win32 popup menus have no documented dark mode. NEST uses the
//!   uxtheme entry points every dark-mode Win32 application relies on
//!   (`SetPreferredAppMode`, ordinal 135, and `FlushMenuThemes`, ordinal
//!   136, Windows 10 1903 / build 18362 and later). They only change how
//!   *this process* draws its menus: no system setting is touched. On an
//!   older build, or if the entry points are missing, menus simply keep
//!   the system look.
//! * Tooltips: `SetWindowTheme(tooltip, "DarkMode_Explorer")` in dark
//!   mode, the default theme otherwise (documented API; an unknown theme
//!   name falls back to the default look).
//! * High contrast: the system look is kept for both.

use windows::core::{s, w, PCSTR, PCWSTR};
use windows::Win32::Foundation::HWND;
use windows::Win32::System::LibraryLoader::{GetModuleHandleW, GetProcAddress, LoadLibraryW};
use windows::Win32::UI::Controls::SetWindowTheme;

use crate::render::theme::ThemeKind;

#[repr(C)]
struct OsVersionInfo {
    size: u32,
    major: u32,
    minor: u32,
    build: u32,
    platform: u32,
    csd: [u16; 128],
}

/// Windows build number (RtlGetVersion: not subject to manifest lies).
fn build_number() -> u32 {
    unsafe {
        let Ok(ntdll) = GetModuleHandleW(w!("ntdll.dll")) else {
            return 0;
        };
        let Some(f) = GetProcAddress(ntdll, s!("RtlGetVersion")) else {
            return 0;
        };
        let rtl_get_version: unsafe extern "system" fn(*mut OsVersionInfo) -> i32 =
            std::mem::transmute(f);
        let mut info = OsVersionInfo {
            size: std::mem::size_of::<OsVersionInfo>() as u32,
            major: 0,
            minor: 0,
            build: 0,
            platform: 0,
            csd: [0; 128],
        };
        if rtl_get_version(&mut info) == 0 {
            info.build
        } else {
            0
        }
    }
}

/// Theme the popup menus of this process. Returns whether it was applied.
pub fn apply_menus(kind: ThemeKind) -> bool {
    if build_number() < 18362 {
        return false;
    }
    unsafe {
        let Ok(uxtheme) = LoadLibraryW(w!("uxtheme.dll")) else {
            return false;
        };
        let (Some(set_mode), Some(flush)) = (
            GetProcAddress(uxtheme, PCSTR(135 as *const u8)),
            GetProcAddress(uxtheme, PCSTR(136 as *const u8)),
        ) else {
            return false;
        };
        // PreferredAppMode: 0 default, 2 force dark, 3 force light.
        let mode = match kind {
            ThemeKind::Dark => 2,
            ThemeKind::Light => 3,
            ThemeKind::HighContrast => 0,
        };
        let set_mode: unsafe extern "system" fn(i32) -> i32 = std::mem::transmute(set_mode);
        let flush: unsafe extern "system" fn() = std::mem::transmute(flush);
        set_mode(mode);
        flush();
    }
    true
}

/// Theme one tooltip control.
pub fn apply_tooltip(tooltip: HWND, kind: ThemeKind) -> bool {
    if tooltip.is_invalid() {
        return false;
    }
    let name = match kind {
        ThemeKind::Dark => w!("DarkMode_Explorer"),
        _ => PCWSTR::null(),
    };
    unsafe { SetWindowTheme(tooltip, name, PCWSTR::null()) }.is_ok()
}

/// Menus and every container tooltip, for the current theme.
pub fn apply_all() {
    let kind = crate::render::theme::current().kind;
    let menus = apply_menus(kind);
    let tips = crate::app::tooltips();
    let themed = tips.iter().filter(|t| apply_tooltip(**t, kind)).count();
    tracing::info!(
        "native controls themed: menus={menus} tooltips={themed}/{}",
        tips.len()
    );
}

// --- automation -----------------------------------------------------------------

unsafe extern "system" fn menu_timer(_: HWND, _: u32, id: usize, _: u32) {
    use windows::Win32::UI::WindowsAndMessaging::{
        AppendMenuW, CreatePopupMenu, DestroyMenu, KillTimer, TrackPopupMenu, MF_CHECKED,
        MF_GRAYED, MF_POPUP, MF_SEPARATOR, MF_STRING, TPM_RETURNCMD,
    };
    let _ = KillTimer(None, id);
    let (x, y) = MENU_AT.with(|m| m.get());
    let Ok(menu) = CreatePopupMenu() else { return };
    let Ok(sub) = CreatePopupMenu() else { return };
    let _ = AppendMenuW(sub, MF_STRING | MF_CHECKED, 1, w!("Système"));
    let _ = AppendMenuW(sub, MF_STRING, 2, w!("Clair"));
    let _ = AppendMenuW(sub, MF_STRING, 3, w!("Sombre"));
    let _ = AppendMenuW(menu, MF_STRING, 10, w!("Paramètres…"));
    let _ = AppendMenuW(menu, MF_STRING, 11, w!("Grille (4 × 3)…"));
    let _ = AppendMenuW(menu, MF_SEPARATOR, 0, PCWSTR::null());
    let _ = AppendMenuW(menu, MF_POPUP, sub.0 as usize, w!("Thème de l'interface"));
    let _ = AppendMenuW(menu, MF_STRING | MF_GRAYED, 12, w!("Élément désactivé"));
    // No SetForegroundWindow: tests never take the foreground.
    let _ = TrackPopupMenu(menu, TPM_RETURNCMD, x, y, 0, crate::app::main_hwnd(), None);
    let _ = DestroyMenu(menu);
}

thread_local! {
    static MENU_AT: std::cell::Cell<(i32, i32)> = const { std::cell::Cell::new((0, 0)) };
}

/// `menu-open <x> <y>` (sample menu, opened from the message loop),
/// `menu-shot <bmp>`, `menu-close`, `native-theme`.
pub fn automation(cmd: &str, args: &[&str], rest: &str) -> std::result::Result<String, String> {
    use windows::Win32::UI::WindowsAndMessaging::{EndMenu, FindWindowW, SetTimer};
    match cmd {
        "menu-open" => {
            let x: i32 = args.first().and_then(|v| v.parse().ok()).ok_or("x")?;
            let y: i32 = args.get(1).and_then(|v| v.parse().ok()).ok_or("y")?;
            MENU_AT.with(|m| m.set((x, y)));
            unsafe {
                SetTimer(None, 0, 0, Some(menu_timer));
            }
            Ok("scheduled".into())
        }
        "menu-shot" => {
            let menu =
                unsafe { FindWindowW(w!("#32768"), PCWSTR::null()) }.map_err(|_| "no menu open")?;
            crate::ui::settings::shot(menu, rest.trim())
        }
        "menu-close" => {
            unsafe {
                let _ = EndMenu();
            }
            Ok("ok".into())
        }
        "native-theme" => {
            apply_all();
            Ok(format!(
                "build={} kind={:?} tooltips={}",
                build_number(),
                crate::render::theme::current().kind,
                crate::app::tooltips().len()
            ))
        }
        _ => Err(format!("unknown command {cmd:?}")),
    }
}
