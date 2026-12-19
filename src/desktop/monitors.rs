//! Monitor enumeration and recovery of containers left on a disconnected screen.

use crate::container::model::Rect;
use windows::Win32::Foundation::{BOOL, LPARAM, RECT, TRUE};
use windows::Win32::Graphics::Gdi::{
    EnumDisplayMonitors, GetMonitorInfoW, HDC, HMONITOR, MONITORINFO,
};
use windows::Win32::UI::WindowsAndMessaging::MONITORINFOF_PRIMARY;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MonitorArea {
    pub work: Rect,
    pub primary: bool,
}

fn to_rect(r: &RECT) -> Rect {
    Rect::new(r.left, r.top, r.right - r.left, r.bottom - r.top)
}

/// Work areas (screen minus taskbars) of every connected monitor.
pub fn work_areas() -> Vec<MonitorArea> {
    unsafe extern "system" fn callback(
        monitor: HMONITOR,
        _hdc: HDC,
        _rect: *mut RECT,
        data: LPARAM,
    ) -> BOOL {
        let out = &mut *(data.0 as *mut Vec<MonitorArea>);
        let mut info = MONITORINFO {
            cbSize: std::mem::size_of::<MONITORINFO>() as u32,
            ..Default::default()
        };
        if GetMonitorInfoW(monitor, &mut info).as_bool() {
            out.push(MonitorArea {
                work: to_rect(&info.rcWork),
                primary: info.dwFlags & MONITORINFOF_PRIMARY != 0,
            });
        }
        TRUE
    }

    let mut areas: Vec<MonitorArea> = Vec::new();
    unsafe {
        let _ = EnumDisplayMonitors(
            HDC::default(),
            None,
            Some(callback),
            LPARAM(&mut areas as *mut _ as isize),
        );
    }
    areas
}

/// A connected display: device name, whole area, work area, primary flag,
/// effective DPI.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Display {
    /// GDI device name (`\\.\DISPLAY1`): the key of saved icon positions.
    pub device: String,
    pub rect: Rect,
    pub work: Rect,
    pub primary: bool,
    pub dpi: u32,
}

/// Every connected display (physical pixels, per-monitor DPI aware).
pub fn displays() -> Vec<Display> {
    unsafe extern "system" fn callback(
        monitor: HMONITOR,
        _hdc: HDC,
        _rect: *mut RECT,
        data: LPARAM,
    ) -> BOOL {
        use windows::Win32::Graphics::Gdi::MONITORINFOEXW;
        let out = &mut *(data.0 as *mut Vec<Display>);
        let mut ex = MONITORINFOEXW::default();
        ex.monitorInfo.cbSize = std::mem::size_of::<MONITORINFOEXW>() as u32;
        if GetMonitorInfoW(monitor, &mut ex.monitorInfo).as_bool() {
            let info = ex.monitorInfo;
            let len = ex
                .szDevice
                .iter()
                .position(|&c| c == 0)
                .unwrap_or(ex.szDevice.len());
            let (mut dx, mut dy) = (96u32, 96u32);
            let _ = windows::Win32::UI::HiDpi::GetDpiForMonitor(
                monitor,
                windows::Win32::UI::HiDpi::MDT_EFFECTIVE_DPI,
                &mut dx,
                &mut dy,
            );
            out.push(Display {
                device: String::from_utf16_lossy(&ex.szDevice[..len]),
                rect: to_rect(&info.rcMonitor),
                work: to_rect(&info.rcWork),
                primary: info.dwFlags & MONITORINFOF_PRIMARY != 0,
                dpi: dx.max(48),
            });
        }
        TRUE
    }

    let mut out: Vec<Display> = Vec::new();
    unsafe {
        let _ = EnumDisplayMonitors(
            HDC::default(),
            None,
            Some(callback),
            LPARAM(&mut out as *mut _ as isize),
        );
    }
    out
}

/// If the title bar of `rect` is not reachable on any monitor (less than
/// `min_visible` pixels wide / tall visible), return a new position inside the
/// primary work area (size kept, clamped to fit). Otherwise `None`.
pub fn rescue_position(
    rect: Rect,
    title_bar_height: i32,
    min_visible: i32,
    monitors: &[MonitorArea],
) -> Option<Rect> {
    let title = Rect::new(rect.x, rect.y, rect.width, title_bar_height);
    let reachable = monitors.iter().any(|m| {
        let w = title.right().min(m.work.right()) - title.x.max(m.work.x);
        let h = title.bottom().min(m.work.bottom()) - title.y.max(m.work.y);
        w >= min_visible && h >= min_visible.min(title_bar_height)
    });
    if reachable || monitors.is_empty() {
        return None;
    }
    let target = monitors
        .iter()
        .find(|m| m.primary)
        .unwrap_or(&monitors[0])
        .work;
    let width = rect.width.min(target.width);
    let height = rect.height.min(target.height);
    let x = rect.x.clamp(target.x, target.right() - width);
    let y = rect.y.clamp(target.y, target.bottom() - height);
    Some(Rect::new(x, y, width, height))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn primary() -> MonitorArea {
        MonitorArea {
            work: Rect::new(0, 0, 1920, 1040),
            primary: true,
        }
    }

    #[test]
    fn visible_container_is_left_alone() {
        let r = Rect::new(100, 100, 300, 200);
        assert_eq!(rescue_position(r, 28, 32, &[primary()]), None);
    }

    #[test]
    fn container_on_disconnected_right_screen_moves_to_primary() {
        let r = Rect::new(2500, 300, 300, 200);
        let moved = rescue_position(r, 28, 32, &[primary()]).unwrap();
        assert_eq!(moved, Rect::new(1620, 300, 300, 200));
    }

    #[test]
    fn container_on_disconnected_left_screen_moves_to_primary() {
        let r = Rect::new(-1500, -50, 300, 200);
        let moved = rescue_position(r, 28, 32, &[primary()]).unwrap();
        assert_eq!(moved, Rect::new(0, 0, 300, 200));
    }

    #[test]
    fn barely_visible_title_bar_is_rescued() {
        // Only 10 px of the title bar remain on screen.
        let r = Rect::new(1910, 100, 300, 200);
        assert!(rescue_position(r, 28, 32, &[primary()]).is_some());
    }

    #[test]
    fn oversized_container_is_clamped_to_work_area() {
        let r = Rect::new(5000, 0, 4000, 3000);
        let moved = rescue_position(r, 28, 32, &[primary()]).unwrap();
        assert_eq!(moved, Rect::new(0, 0, 1920, 1040));
    }

    #[test]
    fn secondary_screen_keeps_container() {
        let second = MonitorArea {
            work: Rect::new(1920, 0, 1280, 1024),
            primary: false,
        };
        let r = Rect::new(2500, 300, 300, 200);
        assert_eq!(rescue_position(r, 28, 32, &[primary(), second]), None);
    }
}
