//! NEST — Native Desktop Container Manager.
//! Your desktop. Your territory.

// No console window in release builds.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod app;
mod container;
mod desktop;
mod render;
mod shell;
mod storage;
mod system;
mod ui;

use std::fs::{self, OpenOptions};
use std::path::PathBuf;
use std::sync::Mutex;

use windows::core::w;
use windows::Win32::Foundation::{CloseHandle, GetLastError, ERROR_ALREADY_EXISTS};
use windows::Win32::System::Threading::CreateMutexW;
use windows::Win32::UI::HiDpi::{
    SetProcessDpiAwarenessContext, DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2,
};

/// `%LOCALAPPDATA%\NEST`, or `NEST_DATA_DIR` when set (isolated test runs).
fn data_dir() -> PathBuf {
    if let Some(dir) = std::env::var_os("NEST_DATA_DIR") {
        return PathBuf::from(dir);
    }
    let base = std::env::var_os("LOCALAPPDATA")
        .map(PathBuf::from)
        .unwrap_or_else(std::env::temp_dir);
    base.join("NEST")
}

fn init_logging() {
    let dir = data_dir().join("logs");
    if fs::create_dir_all(&dir).is_err() {
        return;
    }
    let path = dir.join("nest.log");
    // Simple size cap: keep one previous file.
    if fs::metadata(&path)
        .map(|m| m.len() > 1024 * 1024)
        .unwrap_or(false)
    {
        let _ = fs::rename(&path, dir.join("nest.old.log"));
    }
    let Ok(file) = OpenOptions::new().create(true).append(true).open(&path) else {
        return;
    };
    let _ = tracing_subscriber::fmt()
        .with_writer(Mutex::new(file))
        .with_ansi(false)
        .with_target(false)
        .try_init();
    std::panic::set_hook(Box::new(|info| tracing::error!("panic: {info}")));
}

fn main() {
    init_logging();
    tracing::info!("NEST {} starting", env!("CARGO_PKG_VERSION"));

    // One instance per session.
    // Automation (test) instances use their own mutex so they can run next
    // to the user's instance without touching it.
    let name = if std::env::var("NEST_AUTOMATION").as_deref() == Ok("1") {
        w!("Local\\NEST.SingleInstance.Automation")
    } else {
        w!("Local\\NEST.SingleInstance")
    };
    let mutex = unsafe { CreateMutexW(None, true, name) };
    if unsafe { GetLastError() } == ERROR_ALREADY_EXISTS {
        tracing::info!("another instance is running, exiting");
        return;
    }

    // Per-monitor v2: physical pixels everywhere, WM_DPICHANGED per window.
    unsafe {
        if SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2).is_err() {
            // Normal when the embedded manifest already set it.
            tracing::info!("DPI awareness set by the manifest");
        }
    }

    if let Err(e) = app::run() {
        tracing::error!("fatal: {e}");
    }

    if let Ok(handle) = mutex {
        unsafe {
            let _ = CloseHandle(handle);
        }
    }
}
