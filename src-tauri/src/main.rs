#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

mod desktop;
mod microphone;
mod services;

fn main() -> Result<(), tauri::Error> {
    desktop::run()
}
