//! Text fields on a desktop that nobody sees, for a comparison with the Python app: fields DESKTOP SECONDS makes the window of the tests, and
//! fields DESKTOP TITLE STEPS.json does the steps of migration/carets.py in a window that is there.

#[path = "../tests/common/mod.rs"]
mod common;
#[path = "../tests/fields/mod.rs"]
mod fields;

use windows::{
    Win32::{Foundation::GENERIC_ALL, System::StationsAndDesktops::*},
    core::HSTRING,
};

fn main() {
    xenode_screen::windows::count_in_pixels();
    let args: Vec<String> = std::env::args().skip(1).collect();
    match &args[..] {
        [desktop, seconds] => {
            let seconds: f64 = seconds.parse().expect("seconds");
            common::unseen(desktop, move || {
                println!("ready {}", fields::window().0 as isize);
                common::live(seconds);
            });
        }
        [desktop, title, steps] => {
            // SAFETY: this thread has no window yet.
            unsafe {
                let there = OpenDesktopW(
                    &HSTRING::from(desktop),
                    DESKTOP_CONTROL_FLAGS(0),
                    false,
                    GENERIC_ALL.0,
                );
                SetThreadDesktop(there.expect("the desktop")).expect("we are there");
            }
            let all = xenode_screen::windows::top_windows();
            let win = all.iter().find(|win| win.title.contains(title));
            let steps = std::fs::read_to_string(steps).expect("the steps");
            let steps: Vec<serde_json::Value> = serde_json::from_str(&steps).expect("JSON");
            let wrong = fields::differences(win.expect("the window").hwnd, &steps);
            println!("{} steps, {} different", steps.len(), wrong.len());
            wrong.iter().for_each(|one| println!("{one}"));
        }
        _ => println!("fields DESKTOP SECONDS, or fields DESKTOP TITLE STEPS.json"),
    }
}
