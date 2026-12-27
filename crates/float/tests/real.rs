//! Real windows of Windows, on a desktop of their own that nobody sees. The user's screen, mouse and keyboard are left alone.
#![cfg(windows)]

use serde_json::{Map, Value, json};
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
    win::{Clock, Desktop, Event, Handles, Happened, messages},
};
use xenode_glass::{Point, at, look::Mood};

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
    handles: Handles,
}

impl App {
    fn new() -> App {
        let mut desktop = Desktop::new().expect("the stage");
        desktop.harmless = true; // the pointer of Windows is the same on every desktop
        let (happened, handles) = (desktop.happened(), desktop.handles());
        let clock = Clock::new().expect("a clock");
        let mut float = Float::new(Box::new(desktop));
        float.begin(clock.now());
        App {
            float,
            clock,
            happened,
            handles,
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
    if std::env::var_os("XENODE_NO_CLOCK").is_some() {
        return; // it looks at the clock, and runs alone later
    }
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
    if std::env::var_os("XENODE_NO_CLOCK").is_some() {
        return; // it looks at the clock, and runs alone later
    }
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
    if std::env::var_os("XENODE_NO_CLOCK").is_some() {
        return; // it looks at the clock, and runs alone later
    }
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

/// A window of somebody else, in which the user works.
fn somebody_else() -> HWND {
    // SAFETY: a plain window of a class that Windows has itself. It ends together with its desktop.
    unsafe {
        let window = CreateWindowExW(
            WINDOW_EX_STYLE::default(),
            windows::core::w!("STATIC"),
            windows::core::w!("Somebody else"),
            WS_OVERLAPPEDWINDOW | WS_VISIBLE,
            0,
            0,
            GetSystemMetrics(SM_CXSCREEN),
            GetSystemMetrics(SM_CYSCREEN),
            None,
            None,
            None,
            None,
        )
        .expect("a window");
        _ = SetActiveWindow(window);
        window
    }
}

fn name(piece: Piece) -> &'static str {
    match piece {
        Piece::Pill => "pill",
        Piece::Stop => "stop",
        Piece::Catch => "catch",
        Piece::Field => "field",
        Piece::Caption => "caption",
        Piece::Glass(_) => "glass",
        Piece::Sheet => "sheet",
        _ => "?",
    }
}

/// What kind of window it is, as migration/windows.py asks it of the Python app.
fn about(window: HWND, other: HWND) -> Value {
    // SAFETY: plain questions about a window of ours.
    unsafe {
        let style = WINDOW_EX_STYLE(GetWindowLongW(window, GWL_EXSTYLE) as u32);
        let mut kept = 0;
        GetWindowDisplayAffinity(window, &mut kept).expect("an answer");
        let owned = GetWindow(window, GW_OWNER).is_ok_and(|one| !one.is_invalid());
        let press = (WM_LBUTTONDOWN << 16 | HTCLIENT) as isize;
        let press = SendMessageW(
            window,
            WM_MOUSEACTIVATE,
            Some(WPARAM(other.0 as usize)),
            Some(LPARAM(press)),
        );
        json!({
            "topmost": style.contains(WS_EX_TOPMOST),
            "through": style.contains(WS_EX_TRANSPARENT),
            "tool": style.contains(WS_EX_TOOLWINDOW),
            "layered": style.contains(WS_EX_LAYERED),
            "never_active": style.contains(WS_EX_NOACTIVATE),
            "taskbar": style.contains(WS_EX_APPWINDOW)
                || !style.contains(WS_EX_TOOLWINDOW) && !owned,
            "photographed": kept != WDA_EXCLUDEFROMCAPTURE.0,
            "press": press.0 & 15,
        })
    }
}

#[test]
fn they_are_the_same_kind_of_windows_and_clicks_go_the_same_way() {
    if std::env::var_os("XENODE_NO_CLOCK").is_some() {
        return; // it looks at the clock, and runs alone later
    }
    unseen("kinds", || {
        let recorded: Vec<Value> =
            serde_json::from_str(include_str!("../../../migration/fixtures/windows.json"))
                .expect("JSON");
        let other = somebody_else();
        let mut app = App::new();
        let mut wrong = Vec::new();
        let mut look = |app: &mut App, name_of_it: &str, points: &[(&str, Point)]| {
            app.run(0.35);
            let screen = app.float.stage.monitors()[0];
            let handles = app.handles.borrow();
            let shown: Vec<_> = handles
                .iter()
                // SAFETY: a plain question about a window of ours.
                .filter(|one| unsafe { IsWindowVisible(*one.1) }.as_bool())
                .collect();
            let windows: Map<String, Value> = shown
                .iter()
                .map(|(piece, window)| (name(**piece).to_owned(), about(**window, other)))
                .collect();
            let clicks: Map<String, Value> = points
                .iter()
                .map(|(place, point)| {
                    let (x, y) = screen.physical(*point);
                    let there = below(x, y);
                    let who = shown.iter().find(|one| *one.1 == there);
                    let who = who.map_or("somebody else", |one| name(*one.0));
                    ((*place).to_owned(), who.into())
                })
                .collect();
            // SAFETY: a plain question about this thread.
            let still = unsafe { GetActiveWindow() } == other;
            let mut mine = json!({"name": name_of_it, "windows": windows, "clicks": clicks});
            if name_of_it != "the settings" {
                mine["active"] = if still { "somebody else" } else { "ours" }.into();
            }
            let theirs = recorded.iter().find(|one| one["name"] == name_of_it);
            let mut theirs = theirs.expect("this moment was recorded").clone();
            // The one difference, and it is meant: a click on the microphone, the gear, Yes or No leaves the keyboard with the window in which
            // the user works. In the Python app it goes to the field
            if let Some(field) = theirs["windows"].get_mut("field") {
                field["press"] = MA_NOACTIVATE.into();
            }
            for part in ["windows", "clicks", "active"] {
                if mine[part] != theirs[part] {
                    wrong.push(format!(
                        "{name_of_it}: {}\n   Python {}",
                        mine[part], theirs[part]
                    ));
                }
            }
        };
        let places = |app: &App| {
            let (pill, k) = (&app.float.pill, app.float.pill.k);
            let (corner, r) = (at(pill.area.x as f64, pill.area.y as f64), pill.pill());
            let stop = pill.button();
            vec![
                ("blossom", pill.centre()),
                ("words", corner + at(r.x + 16.0 * k, r.centre().y)),
                (
                    "button",
                    at(
                        stop.x as f64 + stop.w as f64 / 2.0,
                        stop.y as f64 + stop.h as f64 / 2.0,
                    ),
                ),
                ("beside the blossom", pill.centre() + at(60.0 * k, 0.0)),
                (
                    "below the pill",
                    corner + at(r.centre().x, r.bottom() + 16.0 * k),
                ),
            ]
        };
        let middle = |r: xenode_glass::Area| {
            at(r.x as f64 + r.w as f64 / 2.0, r.y as f64 + r.h as f64 / 2.0)
        };
        (app.float.facts.active, app.float.facts.wanted) = (true, true);
        app.float.arrange(app.clock.now());
        let all = places(&app);
        look(&mut app, "it listens", &all);
        app.float.facts.busy = true;
        app.float.arrange(app.clock.now());
        let all = places(&app);
        look(&mut app, "it works", &all);
        let answer = "Saved for Thursday, 21 January at 1:30 AM.";
        app.float.present(answer, true, app.clock.now());
        let place = middle(app.float.caption.area);
        look(&mut app, "it answers", &[("answer", place)]);
        app.float.caption.away();
        app.float.arrange(app.clock.now());
        app.run(0.1);
        let screen = app.float.stage.monitors()[0];
        let place = middle(screen.area);
        let half = |many: i32| (many as f64 * screen.ratio) as i32 / 2;
        app.float.facts.buddy = false; // its pointer would stay for a while
        let circle = json!({"kind": "circle", "name": "a", "x": half(screen.area.w), "y": half(screen.area.h), "radius": 200, "color": "red", "filled": true});
        app.float.ink(&circle, app.clock.now());
        look(&mut app, "it draws", &[("drawing", place)]);
        app.float.wipe(app.clock.now());
        (
            app.float.facts.active,
            app.float.facts.wanted,
            app.float.facts.busy,
        ) = (false, false, false);
        app.float.arrange(app.clock.now());
        app.run(0.35);
        let mut all = places(&app);
        all.push(("field", middle(app.float.field.area)));
        look(&mut app, "it rests", &all);
        app.float.facts.asks = true;
        app.float.arrange(app.clock.now());
        app.run(0.35);
        let place = middle(app.float.field.area);
        let blossom = app.float.pill.centre();
        let all = [
            ("no", place - at(40.0, 0.0)),
            ("yes", place + at(40.0, 0.0)),
            ("blossom", blossom),
        ];
        look(&mut app, "it asks", &all);
        assert!(wrong.is_empty(), "\n{}", wrong.join("\n"));
    });
}
