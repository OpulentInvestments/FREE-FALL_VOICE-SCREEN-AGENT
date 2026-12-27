//! The cursor in real fields of Windows, on a desktop that nobody sees: what stands around it, and words that are selected by their text. It is
//! what the Python app has read from the same fields. See migration/carets.py.
#![cfg(windows)]

mod common;
mod fields;

use serde_json::Value;
use std::thread;
use windows::{
    Win32::{Foundation::GENERIC_ALL, System::StationsAndDesktops::*},
    core::HSTRING,
};

#[test]
fn the_cursor_stands_where_python_sees_it() {
    xenode_screen::windows::count_in_pixels();
    let name = format!("xenode-caret-{}", std::process::id());
    common::unseen(&name.clone(), move || {
        let window = fields::window().0 as isize;
        let other = thread::spawn(move || {
            // SAFETY: this thread has no window. The desktop stays open until the test is over.
            unsafe {
                let there = OpenDesktopW(
                    &HSTRING::from(name),
                    DESKTOP_CONTROL_FLAGS(0),
                    false,
                    GENERIC_ALL.0,
                );
                SetThreadDesktop(there.expect("the desktop")).expect("we are there");
            }
            let steps = include_str!("../../../migration/fixtures/carets.json");
            let steps: Vec<Value> = serde_json::from_str(steps).expect("JSON");
            assert!(steps.len() > 100);
            fields::differences(window, &steps)
        });
        while !other.is_finished() {
            common::live(0.02);
        }
        let wrong = other.join().expect("it was looked at");
        assert!(
            wrong.is_empty(),
            "{} are different:\n{}",
            wrong.len(),
            wrong.join("\n")
        );
    });
}
