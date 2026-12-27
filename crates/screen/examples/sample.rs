//! The sample window on a desktop that nobody sees, for comparisons: sample DESKTOP SECONDS [PROGRAM ARGS...]. The program is started there too.

#[path = "../tests/common/mod.rs"]
mod common;

use windows::{
    Win32::System::Threading::{
        CREATE_NO_WINDOW, CreateProcessW, PROCESS_INFORMATION, STARTUPINFOW, TerminateProcess,
    },
    core::PWSTR,
};

fn main() {
    xenode_screen::windows::count_in_pixels();
    let mut args = std::env::args().skip(1);
    let desktop = args.next().expect("the name of the desktop");
    let seconds: f64 = args
        .next()
        .and_then(|one| one.parse().ok())
        .expect("seconds");
    let program: Vec<String> = args.map(|one| format!("\"{one}\"")).collect();
    let name = desktop.clone();
    common::unseen(&desktop, move || {
        let (window, _) = common::window();
        let mut made = PROCESS_INFORMATION::default();
        if !program.is_empty() {
            let mut line: Vec<u16> = program.join(" ").encode_utf16().chain([0]).collect();
            let mut desktop: Vec<u16> = name.encode_utf16().chain([0]).collect();
            let about = STARTUPINFOW {
                cb: size_of::<STARTUPINFOW>() as u32,
                lpDesktop: PWSTR(desktop.as_mut_ptr()),
                ..Default::default()
            };
            // SAFETY: all of it lives until the call is over.
            unsafe {
                CreateProcessW(
                    None,
                    Some(PWSTR(line.as_mut_ptr())),
                    None,
                    None,
                    false,
                    CREATE_NO_WINDOW,
                    None,
                    None,
                    &about,
                    &mut made,
                )
                .expect("it starts");
            }
        }
        println!("ready {} {}", window.0 as isize, made.dwProcessId);
        // Until the time is over, or somebody has written the word “over” next to it
        let sign = std::env::temp_dir().join(format!("{name}.over"));
        let end = std::time::Instant::now() + std::time::Duration::from_secs_f64(seconds);
        while std::time::Instant::now() < end && !sign.exists() {
            common::live(0.2);
        }
        _ = std::fs::remove_file(sign);
        if made.dwProcessId != 0 {
            // SAFETY: we have started it.
            unsafe { _ = TerminateProcess(made.hProcess, 0) };
        }
    });
}
