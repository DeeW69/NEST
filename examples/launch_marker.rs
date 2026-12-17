//! Test target for launch tests: no window, writes its arguments and working
//! directory to `%NEST_DATA_DIR%\launched.txt`, then exits.
#![windows_subsystem = "windows"]

use std::io::Write;

fn main() {
    let dir = std::env::var("NEST_DATA_DIR")
        .unwrap_or_else(|_| std::env::temp_dir().display().to_string());
    let path = std::path::Path::new(&dir).join("launched.txt");
    if let Ok(mut f) = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(path)
    {
        let args: Vec<String> = std::env::args().skip(1).collect();
        let cwd = std::env::current_dir()
            .map(|p| p.display().to_string())
            .unwrap_or_default();
        let _ = writeln!(f, "launched args={args:?} cwd={cwd}");
    }
}
