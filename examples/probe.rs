//! Runtime probe for a running NEST instance (V0.1 validation).
//!
//! `cargo run --example probe` while NEST runs. Non-intrusive: it only reads
//! window state and posts messages to NEST's own container windows (no real
//! mouse/keyboard input, no other application is touched).
//!
//! Exit code 0 = all checks passed.

use std::thread::sleep;
use std::time::Duration;

use windows::core::w;
use windows::Win32::Foundation::{BOOL, HWND, LPARAM, RECT, TRUE, WPARAM};
use windows::Win32::Graphics::Dwm::{DwmGetWindowAttribute, DWMWA_CLOAKED};
use windows::Win32::UI::WindowsAndMessaging::{
    EnumWindows, FindWindowExW, GetClassNameW, GetForegroundWindow, GetTopWindow, GetWindow,
    GetWindowLongW, GetWindowRect, GetWindowTextW, GetWindowThreadProcessId, IsWindowVisible,
    PostMessageW, GWL_EXSTYLE, GW_HWNDNEXT, GW_OWNER, HTCAPTION, WM_LBUTTONDOWN, WM_LBUTTONUP,
    WM_NCLBUTTONDBLCLK, WS_EX_APPWINDOW, WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW, WS_EX_TOPMOST,
};

fn class(hwnd: HWND) -> String {
    let mut b = [0u16; 128];
    let n = unsafe { GetClassNameW(hwnd, &mut b) };
    String::from_utf16_lossy(&b[..n.max(0) as usize])
}

fn title(hwnd: HWND) -> String {
    let mut b = [0u16; 256];
    let n = unsafe { GetWindowTextW(hwnd, &mut b) };
    String::from_utf16_lossy(&b[..n.max(0) as usize])
}

fn ex_style(hwnd: HWND) -> u32 {
    unsafe { GetWindowLongW(hwnd, GWL_EXSTYLE) as u32 }
}

fn rect(hwnd: HWND) -> RECT {
    let mut r = RECT::default();
    unsafe {
        let _ = GetWindowRect(hwnd, &mut r);
    }
    r
}

fn cloaked(hwnd: HWND) -> bool {
    let mut v: u32 = 0;
    unsafe {
        DwmGetWindowAttribute(hwnd, DWMWA_CLOAKED, &mut v as *mut u32 as *mut _, 4).is_ok()
            && v != 0
    }
}

/// A visible, uncloaked, non-tool, non-topmost top-level window with a size:
/// what a user perceives as an application window.
fn is_app_window(hwnd: HWND) -> bool {
    let ex = ex_style(hwnd);
    let r = rect(hwnd);
    let visible = unsafe { IsWindowVisible(hwnd).as_bool() };
    visible
        && !cloaked(hwnd)
        && ex & WS_EX_TOOLWINDOW.0 == 0
        && ex & WS_EX_TOPMOST.0 == 0
        && r.right - r.left > 50
        && r.bottom - r.top > 50
        && unsafe { GetWindow(hwnd, GW_OWNER) }.map_or(true, |o| o.is_invalid())
        && class(hwnd) != "NEST.Container"
        && !matches!(class(hwnd).as_str(), "Progman" | "WorkerW")
}

/// Top-level windows, front to back.
fn z_list() -> Vec<HWND> {
    let mut out = Vec::new();
    let mut h = unsafe { GetTopWindow(HWND::default()) }.unwrap_or_default();
    while !h.is_invalid() {
        out.push(h);
        h = unsafe { GetWindow(h, GW_HWNDNEXT) }.unwrap_or_default();
    }
    out
}

fn desktop_anchor() -> Option<HWND> {
    unsafe extern "system" fn cb(hwnd: HWND, data: LPARAM) -> BOOL {
        if FindWindowExW(hwnd, HWND::default(), w!("SHELLDLL_DefView"), None)
            .is_ok_and(|v| !v.is_invalid())
        {
            *(data.0 as *mut HWND) = hwnd;
            return BOOL(0);
        }
        TRUE
    }
    let mut found = HWND::default();
    unsafe {
        let _ = EnumWindows(Some(cb), LPARAM(&mut found as *mut _ as isize));
    }
    (!found.is_invalid()).then_some(found)
}

/// Only the containers of the process under test (`probe <pid>`), so a
/// second NEST instance (e.g. the user's) is never touched.
fn target_pid() -> Option<u32> {
    std::env::args().nth(1).and_then(|s| s.parse().ok())
}

fn pid_of(hwnd: HWND) -> u32 {
    let mut pid = 0;
    unsafe { GetWindowThreadProcessId(hwnd, Some(&mut pid)) };
    pid
}

fn containers() -> Vec<HWND> {
    z_list()
        .into_iter()
        .filter(|&h| class(h) == "NEST.Container" && unsafe { IsWindowVisible(h).as_bool() })
        .filter(|&h| target_pid().is_none_or(|p| pid_of(h) == p))
        .collect()
}

struct Report {
    failures: u32,
}

impl Report {
    fn check(&mut self, ok: bool, what: &str) {
        println!("[{}] {what}", if ok { " OK " } else { "FAIL" });
        if !ok {
            self.failures += 1;
        }
    }
}

fn index_in(z: &[HWND], h: HWND) -> usize {
    z.iter().position(|&x| x == h).unwrap_or(usize::MAX)
}

fn check_stacking(rep: &mut Report, label: &str) {
    let z = z_list();
    let cs = containers();
    let anchor = desktop_anchor();
    let apps: Vec<HWND> = z.iter().copied().filter(|&h| is_app_window(h)).collect();
    let lowest_app = apps.iter().map(|&h| index_in(&z, h)).max();
    let highest_container = cs.iter().map(|&h| index_in(&z, h)).min();
    let lowest_container = cs.iter().map(|&h| index_in(&z, h)).max();
    if let (Some(app), Some(c)) = (lowest_app, highest_container) {
        rep.check(
            app < c,
            &format!(
                "{label}: every application window ({} visible) is above every container",
                apps.len()
            ),
        );
    } else {
        println!("[info] {label}: no visible application window to compare with");
    }
    if let (Some(a), Some(lc)) = (anchor, lowest_container) {
        let ai = index_in(&z, a);
        rep.check(
            lc < ai,
            &format!(
                "{label}: containers are above the desktop window ({})",
                class(a)
            ),
        );
    }
}

fn main() {
    let mut rep = Report { failures: 0 };
    if target_pid().is_none() {
        eprintln!("usage: probe <pid of the NEST instance under test>");
        std::process::exit(2);
    }

    let cs = containers();
    println!("NEST containers found: {}", cs.len());
    rep.check(cs.len() >= 2, "at least two containers are visible");
    if cs.len() < 2 {
        std::process::exit(1);
    }
    match desktop_anchor() {
        Some(a) => println!("desktop anchor: {} \"{}\"", class(a), title(a)),
        None => println!("desktop anchor: none (compatibility mode expected)"),
    }

    // 1. Window styles: no taskbar button, no Alt+Tab, never activated.
    for &h in &cs {
        let ex = ex_style(h);
        rep.check(
            ex & WS_EX_TOOLWINDOW.0 != 0 && ex & WS_EX_APPWINDOW.0 == 0,
            &format!(
                "{:?}: tool window, no WS_EX_APPWINDOW (hidden from taskbar / Alt+Tab)",
                h.0
            ),
        );
        rep.check(
            ex & WS_EX_NOACTIVATE.0 != 0,
            &format!("{:?}: WS_EX_NOACTIVATE", h.0),
        );
        rep.check(
            ex & WS_EX_TOPMOST.0 == 0,
            &format!("{:?}: not topmost", h.0),
        );
    }

    // 2. Stacking relative to applications and desktop.
    check_stacking(&mut rep, "initial");

    // 3. Clicking the back container brings it in front of the other one,
    //    without activation and without passing above applications.
    let fg_before = unsafe { GetForegroundWindow() };
    let (front, back) = (cs[0], cs[cs.len() - 1]);
    let br = rect(back);
    let body = ((br.right - br.left) / 2) | ((br.bottom - br.top - 20) << 16);
    unsafe {
        let _ = PostMessageW(back, WM_LBUTTONDOWN, WPARAM(1), LPARAM(body as isize));
        let _ = PostMessageW(back, WM_LBUTTONUP, WPARAM(0), LPARAM(body as isize));
    }
    sleep(Duration::from_millis(400));
    let z = z_list();
    rep.check(
        index_in(&z, back) < index_in(&z, front),
        "click on back container brings it in front of the other container",
    );
    rep.check(
        unsafe { GetForegroundWindow() } == fg_before,
        "click on a container does not steal the foreground",
    );
    check_stacking(&mut rep, "after click");

    // 4. Minimize by double-click on the title: title bar only, same x/y/width.
    let before = rect(back);
    let other_before = rect(front);
    let caption = (before.left + 40) as u32 as isize | (((before.top + 10) as u32 as isize) << 16);
    unsafe {
        let _ = PostMessageW(
            back,
            WM_NCLBUTTONDBLCLK,
            WPARAM(HTCAPTION as usize),
            LPARAM(caption),
        );
    }
    sleep(Duration::from_millis(400));
    let mini = rect(back);
    let h_before = before.bottom - before.top;
    let h_mini = mini.bottom - mini.top;
    println!("height expanded={h_before} minimized={h_mini}");
    rep.check(
        h_mini < h_before && h_mini <= 100,
        "double-click on title minimizes to the title bar",
    );
    rep.check(
        mini.left == before.left && mini.top == before.top && mini.right == before.right,
        "position and width are kept while minimized",
    );
    rep.check(
        rect(front) == other_before,
        "the other container did not move",
    );

    unsafe {
        let _ = PostMessageW(
            back,
            WM_NCLBUTTONDBLCLK,
            WPARAM(HTCAPTION as usize),
            LPARAM(caption),
        );
    }
    sleep(Duration::from_millis(400));
    rep.check(
        rect(back) == before,
        "second double-click restores the previous size",
    );
    check_stacking(&mut rep, "after minimize/restore");

    println!("\n{} failure(s)", rep.failures);
    std::process::exit(if rep.failures == 0 { 0 } else { 1 });
}
