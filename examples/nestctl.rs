//! Client of NEST's automation channel (tests only).
//!
//! NEST must run with `NEST_AUTOMATION=1`. Usage:
//! `nestctl <command…>` — e.g. `nestctl list`, `nestctl snapshot 1 C:\t\a.bmp`.
//! Prints the reply; exit code 1 if NEST is not found or replied an error.

use windows::Win32::Foundation::{BOOL, HWND, LPARAM, TRUE, WPARAM};
use windows::Win32::System::DataExchange::COPYDATASTRUCT;
use windows::Win32::UI::WindowsAndMessaging::{
    EnumWindows, GetClassNameW, SendMessageW, WM_COPYDATA,
};

const TAG: usize = 0x4E45_5354;

/// Every `NEST.Main` window: several NEST processes may run (the user's
/// instance and an automation instance); only the latter answers.
fn find_mains() -> Vec<HWND> {
    unsafe extern "system" fn cb(hwnd: HWND, data: LPARAM) -> BOOL {
        let mut b = [0u16; 64];
        let n = GetClassNameW(hwnd, &mut b);
        if String::from_utf16_lossy(&b[..n.max(0) as usize]) == "NEST.Main" {
            (*(data.0 as *mut Vec<HWND>)).push(hwnd);
        }
        TRUE
    }
    let mut found = Vec::new();
    unsafe {
        let _ = EnumWindows(Some(cb), LPARAM(&mut found as *mut _ as isize));
    }
    found
}

fn main() {
    let command = std::env::args().skip(1).collect::<Vec<_>>().join(" ");
    let mains = find_mains();
    if mains.is_empty() {
        eprintln!("NEST is not running");
        std::process::exit(1);
    }
    let dir = std::env::var_os("NEST_DATA_DIR")
        .map(std::path::PathBuf::from)
        .unwrap_or_else(|| {
            std::path::PathBuf::from(std::env::var("LOCALAPPDATA").unwrap_or_default()).join("NEST")
        });
    let reply = dir.join("automation-reply.txt");
    let _ = std::fs::remove_file(&reply);
    let bytes = command.as_bytes();
    let cds = COPYDATASTRUCT {
        dwData: TAG,
        cbData: bytes.len() as u32,
        lpData: bytes.as_ptr() as *mut _,
    };
    let handled = mains
        .iter()
        .any(|&main| unsafe { SendMessageW(main, WM_COPYDATA, WPARAM(0), LPARAM(&cds as *const _ as isize)) }.0 != 0);
    if !handled {
        eprintln!("automation disabled (start NEST with NEST_AUTOMATION=1)");
        std::process::exit(1);
    }
    let text = std::fs::read_to_string(&reply).unwrap_or_default();
    print!("{text}");
    if text.starts_with("error") {
        std::process::exit(1);
    }
}
