//! Real windows of Windows, on a desktop of their own that nobody sees. The user's screen, mouse and keyboard are left alone.
#![cfg(windows)]

use std::{ffi::c_void, thread};
use windows::{
    Win32::{
        Foundation::*,
        System::{StationsAndDesktops::*, Threading::*},
        UI::{Input::KeyboardAndMouse::*, WindowsAndMessaging::*},
    },
    core::HSTRING,
};
use xenode_float::{
    Act, Float, PRODUCT,
    field::Shape,
    stage::Piece,
    win::{Clock, Desktop, Event, Happened, messages},
};
use xenode_glass::look::Mood;

/// Do something on a desktop that only exists for it.
fn unseen(name: &str, then: impl FnOnce() + Send + 'static) {
    let name = HSTRING::from(format!("xenode-{name}-{}", std::process::id()));
    let done = thread::spawn(move || {
        // SAFETY: this thread has no window yet, so it can move to the new desktop. That is closed when it has ended.
        let desktop = unsafe {
            let made = CreateDesktopW(
                &name,
                None,
                None,
                DESKTOP_CONTROL_FLAGS(0),
                GENERIC_ALL.0,
                None,
            )
            .expect("a desktop of its own");
            SetThreadDesktop(made).expect("this thread lives there now");
            made.0 as usize
        };
        then();
        desktop
    })
    .join();
    let desktop = done.expect("it went well");
    // SAFETY: nobody uses it any more.
    unsafe { _ = CloseDesktop(HDESK(desktop as *mut c_void)) };
}

/// The pieces with the loop that the app has as well.
struct App {
    float: Float,
    clock: Clock,
    happened: Happened,
}

impl App {
    fn new() -> App {
        let mut desktop = Desktop::new().expect("the stage");
        desktop.harmless = true; // the pointer of Windows is the same on every desktop
        let happened = desktop.happened();
        let clock = Clock::new().expect("a clock");
        let mut float = Float::new(Box::new(desktop));
        float.begin(clock.now());
        App {
            float,
            clock,
            happened,
        }
    }

    /// Run for so long.
    fn run(&mut self, seconds: f64) {
        let end = self.clock.now() + seconds;
        while self.clock.now() < end {
            messages(|_| {});
            let now = self.clock.now();
            for event in self.happened.take() {
                match event {
                    Event::Input(piece, what) => self.float.input(piece, what, now),
                    Event::Screens => self.float.screens(),
                    Event::Settings | Event::Moved(_) | Event::Close(_) => {}
                }
            }
            let next = self.float.tick(now);
            self.float.flush(now);
            self.clock.wait(next.min(end));
        }
    }

    fn window(&self, name: &str) -> HWND {
        // SAFETY: a plain question about the windows of this desktop.
        unsafe {
            FindWindowW(windows::core::w!("XenodeFloat"), &HSTRING::from(name))
                .expect("the window is there")
        }
    }

    fn send(&self, window: HWND, message: u32, wide: usize, long: isize) {
        // SAFETY: the window is ours.
        unsafe { PostMessageW(Some(window), message, WPARAM(wide), LPARAM(long)).expect("sent") };
    }

    fn click(&mut self, window: HWND, x: i32, y: i32) {
        let place = (y << 16 | x & 0xffff) as isize;
        self.send(window, WM_MOUSEMOVE, 0, place);
        self.send(window, WM_LBUTTONDOWN, 1, place);
        self.send(window, WM_LBUTTONUP, 0, place);
        self.run(0.4);
    }
}

/// Which window a click at this place of the screen lands on.
fn below(x: i32, y: i32) -> HWND {
    // SAFETY: a plain question.
    unsafe { WindowFromPoint(POINT { x, y }) }
}

#[test]
fn the_windows_are_there_and_nobody_can_photograph_them() {
    unseen("windows", || {
        let mut app = App::new();
        app.float.arrange(app.clock.now());
        app.run(0.6);
        for (piece, name) in [(Piece::Catch, "Type something"), (Piece::Field, PRODUCT)] {
            assert!(app.float.stage.shown(piece));
            let window = app.window(name);
            // SAFETY: plain questions about windows of ours.
            unsafe {
                assert!(IsWindowVisible(window).as_bool(), "{name}");
                let style = WINDOW_EX_STYLE(GetWindowLongW(window, GWL_EXSTYLE) as u32);
                assert!(
                    style.contains(WS_EX_LAYERED | WS_EX_TOPMOST | WS_EX_TOOLWINDOW),
                    "{name}: {style:?}"
                );
                let mut kept = 0;
                GetWindowDisplayAffinity(window, &mut kept).expect("an answer");
                assert_eq!(
                    kept, WDA_EXCLUDEFROMCAPTURE.0,
                    "{name} is in no picture of the screen"
                );
            }
        }
        // A click lands on the blossom, and beside it on whatever is there
        let screen = app.float.stage.monitors()[0];
        let centre = app.float.pill.centre();
        let (x, y) = screen.physical(centre);
        assert_eq!(below(x, y), app.window("Type something"));
        let away = (40.0 * app.float.pill.k * screen.ratio) as i32;
        assert_ne!(below(x + away, y), app.window("Type something"));
    });
}

#[test]
fn it_is_typed_with_real_messages() {
    unseen("typing", || {
        let mut app = App::new();
        app.float.arrange(app.clock.now());
        app.run(0.5);
        let catch = app.window("Type something");
        let screen = app.float.stage.monitors()[0];
        let (x, y) = (
            app.float.pill.area.w as f64 / 2.0 * screen.ratio,
            30.0 * app.float.pill.k * screen.ratio,
        );
        app.click(catch, x as i32, y as i32);
        assert_eq!(
            app.float.field.shape,
            Shape::Open,
            "a click on the blossom opens the field"
        );
        // The desktop is not the one in front, so Windows does not give it the keyboard by itself
        let field = app.window(PRODUCT);
        app.send(field, WM_SETFOCUS, 0, 0);
        for unit in "Hi வா 😀".encode_utf16() {
            app.send(field, WM_CHAR, unit as usize, 0);
        }
        app.run(0.1);
        assert_eq!(app.float.field.entry.text(), "Hi வா 😀");
        app.send(field, WM_KEYDOWN, VK_BACK.0 as usize, 0);
        app.send(field, WM_CHAR, 8, 0);
        app.send(field, WM_KEYDOWN, VK_RETURN.0 as usize, 0);
        app.send(field, WM_CHAR, 13, 0);
        app.run(0.1);
        assert_eq!(app.float.acts, [Act::Run("Hi வா".into())]);
        app.send(field, WM_KEYDOWN, VK_ESCAPE.0 as usize, 0);
        app.run(0.4);
        assert_eq!(app.float.field.shape, Shape::Rest);
    });
}

#[test]
fn it_costs_little() {
    unseen("cost", || {
        let used = || {
            let mut times = [FILETIME::default(); 4];
            let [a, b, kernel, user] = &mut times;
            // SAFETY: Windows writes to the four places.
            unsafe { GetThreadTimes(GetCurrentThread(), a, b, kernel, user).expect("an answer") };
            let number =
                |one: &FILETIME| (one.dwHighDateTime as u64) << 32 | one.dwLowDateTime as u64;
            (number(kernel) + number(user)) as f64 / 1e7
        };
        let mut app = App::new();
        app.float.facts.active = true;
        app.float.facts.wanted = true;
        app.float.arrange(app.clock.now());
        app.run(1.0);
        let mut share = |mood: Mood| {
            app.float.say(mood.name(), Some(mood), app.clock.now());
            app.run(0.7);
            let (before, began) = (used(), app.clock.now());
            app.run(2.0);
            100.0 * (used() - before) / (app.clock.now() - began)
        };
        let (listens, works) = (share(Mood::Listening), share(Mood::Working));
        println!("of one processor: {listens:.1} % while it listens, {works:.1} % while it works");
        assert!(
            listens < 15.0 && works < 25.0,
            "{listens:.1} % and {works:.1} %"
        );
    });
}
