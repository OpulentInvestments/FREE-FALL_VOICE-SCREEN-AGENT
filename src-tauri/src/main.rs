//! One program with several tasks. Started just like that it watches the app and starts it again after a crash; `--watched` is the app itself, and
//! `--task` a process that does one task for it, and `--ear` one that listens for it. The installer starts it with `--quit` before it brings a new version, and with `--leave` when the
//! app is removed.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use std::process::ExitCode;

#[cfg(windows)]
fn main() -> ExitCode {
    use xenode_desk::{app, leaving, watch};
    use xenode_ear::serve;
    let code = match std::env::args().nth(1).as_deref() {
        Some(leaving::QUIT) => i32::from(!leaving::quit()),
        Some(leaving::LEAVE) => {
            let forget = std::env::args().any(|one| one == leaving::FORGET);
            i32::from(!leaving::leave(forget))
        }
        Some(watch::WATCHED | "--plain") => {
            watch::note_problems();
            app::run().unwrap_or(1)
        }
        Some(xenode_task::worker::TASK) => xenode_task::serve::run(),
        Some(serve::EAR) => {
            let args: Vec<String> = std::env::args().skip(2).collect();
            let output = Box::new(std::io::stdout());
            serve::serve(&args, &serve::Outside::new(), std::io::stdin(), output)
        }
        _ => watch::watch().unwrap_or(1),
    };
    ExitCode::from(code.clamp(0, 255) as u8)
}

#[cfg(not(windows))]
fn main() -> ExitCode {
    eprintln!("There is only a version for Windows so far.");
    ExitCode::FAILURE
}
