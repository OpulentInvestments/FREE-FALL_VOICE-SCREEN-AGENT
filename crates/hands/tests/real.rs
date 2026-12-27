//! What Windows itself does with my own window, on a desktop that nobody sees. No key is pressed and no pointer moves: those would go to the
//! screen of the user.
#![cfg(windows)]

#[path = "../../screen/tests/common/mod.rs"]
mod common;

use std::{
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
    thread,
};
use windows::{
    Win32::{Foundation::GENERIC_ALL, System::StationsAndDesktops::*},
    core::HSTRING,
};
use xenode_hands::{
    real::Real,
    watch::{Place, Watch},
    world::{Show, World},
};

fn on(name: &str) {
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
}

struct Nowhere;

impl Place for Nowhere {
    fn mouse_allowed(&self) -> bool {
        false
    }
    fn keys_allowed(&self) -> bool {
        false
    }
}

fn used(hwnd: isize) {
    let world: &dyn World = &Real::new();
    let win = world.info(hwnd).expect("my window");
    assert_eq!(win.title, "Sample - Notes of Asha");
    assert!(world.top_windows().iter().any(|w| w.hwnd == hwnd));
    assert!(world.answers(hwnd) && !world.hangs(hwnd));
    assert!(!world.is_float(&win) && !world.bare_frame(hwnd) && !world.elevated(win.pid));

    // A whole text goes to the cursor at once, with Tamil and its line ends
    let old = xenode_screen::windows::window_text_deep(hwnd, 20000);
    assert!(world.insert(&win, "வணக்கம் 😀 "), "the field takes it");
    let new = xenode_screen::windows::window_text_deep(hwnd, 20000);
    assert!(new.contains("வணக்கம் 😀 "), "{old:?} became {new:?}");

    let becomes = |what: &str, is_so: &dyn Fn() -> bool| {
        assert!(
            world.wait(2.0, 0.02, is_so),
            "{what}: {:?}",
            world.state(hwnd)
        );
    };
    world.show(hwnd, Show::Minimized);
    becomes("minimised", &|| world.state(hwnd).minimised);
    world.show(hwnd, Show::Restored);
    becomes("restored", &|| !world.state(hwnd).minimised);
    world.show(hwnd, Show::Maximized);
    becomes("maximised", &|| world.state(hwnd).maximised);
    world.show(hwnd, Show::Restored);
    becomes("normal", &|| !world.state(hwnd).maximised);

    let size = |w: &[i32; 4]| (w[2] - w[0], w[3] - w[1]);
    let before = world.info(hwnd).expect("my window").rect;
    assert!(world.place(hwnd, 200, 150, None));
    let now = world.info(hwnd).expect("my window").rect;
    assert_eq!(size(&now), size(&before));
    assert_eq!(now[1], 150);
    assert!(world.place(hwnd, 100, 90, Some((700, 500))));
    let now = world.info(hwnd).expect("my window").rect;
    assert!(size(&now).0 < size(&before).0 && size(&now).1 < size(&before).1);

    // The watch starts and ends, and nobody has touched anything here
    let touched = Arc::new(AtomicBool::new(false));
    let seen = touched.clone();
    let tell = Arc::new(move |_| seen.store(true, Ordering::SeqCst));
    let watch = Watch::start(Box::new(Nowhere), tell).expect("the watch");
    thread::sleep(std::time::Duration::from_millis(50));
    drop(watch);
    assert!(!touched.load(Ordering::SeqCst));

    world.close(hwnd);
    becomes("closed", &|| !world.state(hwnd).exists);
}

#[test]
fn windows_does_it_with_my_own_window() {
    let name = format!("xenode-hands-{}", std::process::id());
    common::unseen(&name.clone(), move || {
        let (window, _) = common::window();
        let window = window.0 as isize;
        let other = thread::spawn(move || {
            on(&name);
            used(window);
        });
        while !other.is_finished() {
            common::live(0.02);
        }
        assert!(other.join().is_ok(), "it was used");
    });
}
