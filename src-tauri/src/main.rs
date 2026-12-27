//! One program with several tasks. Started just like that it watches the app and starts it again after a crash; `--watched` is the app itself, and
//! `--task` a process that does one task for it.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use std::process::ExitCode;

#[cfg(windows)]
fn main() -> ExitCode {
    use xenode_desk::{app, watch};
    let code = match std::env::args().nth(1).as_deref() {
        Some(watch::WATCHED | "--plain") => {
            watch::note_problems();
            app::run().unwrap_or(1)
        }
        Some(xenode_task::worker::TASK) => xenode_task::serve::run(),
        _ => watch::watch().unwrap_or(1),
    };
    ExitCode::from(code.clamp(0, 255) as u8)
}

#[cfg(not(windows))]
fn main() -> ExitCode {
    eprintln!("There is only a version for Windows so far.");
    ExitCode::FAILURE
}
