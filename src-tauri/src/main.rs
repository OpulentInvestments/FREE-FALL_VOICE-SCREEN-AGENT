#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

#[cfg(windows)]
mod desktop;

#[cfg(windows)]
fn main() -> Result<(), tauri::Error> {
    desktop::run()
}

#[cfg(not(windows))]
fn main() -> std::process::ExitCode {
    eprintln!("The Xenode Ease desktop installer targets Windows 10 and 11.");
    std::process::ExitCode::FAILURE
}
