//! A real window with the usual controls of Windows, on a desktop that nobody sees. What is read from it is what the Python app has read from
//! the same window. See migration/screens.py.
#![cfg(windows)]

mod common;

use serde_json::{Value, json};
use std::{
    sync::{Mutex, PoisonError, mpsc::channel},
    thread,
};
use xenode_mind::rows::{Rect, Row};
use xenode_screen::{
    access, capture,
    tree::{self, Walk},
    windows as wins,
};

/// The sample window lives in one thread, and somebody else looks at it from another one, as an app of its own would.
fn with_sample(name: &str, look: impl FnOnce(isize) + Send + 'static) {
    // One process on several desktops at once: Windows gets that wrong now and then
    static ONE: Mutex<()> = Mutex::new(());
    let _alone = ONE.lock().unwrap_or_else(PoisonError::into_inner);
    wins::count_in_pixels();
    let name = format!("xenode-{name}-{}", std::process::id());
    common::unseen(&name.clone(), move || {
        let (window, _) = common::window();
        let window = window.0 as isize;
        let (done, over) = channel();
        let other = thread::spawn(move || {
            on(&name);
            look(window);
            _ = done.send(());
        });
        while !other.is_finished() && over.try_recv().is_err() {
            common::live(0.02);
        }
        assert!(other.join().is_ok(), "it was looked at");
    });
}

/// This thread lives on that desktop as well.
fn on(name: &str) {
    use windows::{
        Win32::{Foundation::GENERIC_ALL, System::StationsAndDesktops::*},
        core::HSTRING,
    };
    // SAFETY: this thread has no window. The desktop stays open until the test is over.
    unsafe {
        let there = OpenDesktopW(
            &HSTRING::from(name),
            DESKTOP_CONTROL_FLAGS(0),
            false,
            GENERIC_ALL.0,
        )
        .expect("the desktop");
        SetThreadDesktop(there).expect("we are there");
    }
}

fn recorded() -> Value {
    serde_json::from_str(include_str!("../../../migration/fixtures/screens.json")).expect("JSON")
}

/// Names, kinds and states have to be the same. Places are those of controls that the window has put there itself: the others depend on the
/// typeface of the PC.
fn told(row: &Value, corner: [i64; 2]) -> Value {
    let mut row = row.clone();
    let own = row["id"]
        .as_str()
        .is_some_and(|id| !id.is_empty() && id.chars().all(|one| one.is_ascii_digit()));
    // A list box and a combo box are as high as their lines
    let fits = own && ![json!(50008), json!(50003), json!(50020)].contains(&row["kind"]);
    let place = |n: usize| row["rect"][n].as_i64().unwrap_or(0);
    row["rect"] = if fits {
        json!([
            place(0) - corner[0],
            place(1) - corner[1],
            place(2),
            place(3)
        ])
    } else {
        Value::Null
    };
    row
}

fn plain(row: &Row) -> Value {
    let mut all = serde_json::to_value(row).expect("JSON");
    let map = all.as_object_mut().expect("a row");
    map.retain(|_, value| *value != json!("") && *value != json!(false) && !value.is_null());
    all
}

fn corner(rows: &Value) -> [i64; 2] {
    let first = rows
        .as_array()
        .and_then(|all| all.iter().find(|one| one["id"] == "2"))
        .expect("the first field");
    [
        first["rect"][0].as_i64().unwrap_or(0),
        first["rect"][1].as_i64().unwrap_or(0),
    ]
}

#[test]
fn a_window_is_read_like_python_reads_it() {
    with_sample("read", |hwnd| {
        let theirs = recorded();
        let win = wins::info(hwnd).expect("the window");
        assert_eq!(
            (win.title.as_str(), win.cls.as_str()),
            ("Sample - Notes of Asha", "XenodeSample")
        );
        assert_eq!(wins::top_windows().len(), 1);
        for (part, states) in [("states", true), ("plain", false)] {
            let rows = tree::on_screen(&win, states).expect("it answers");
            let ours: Value = rows.iter().map(plain).collect();
            let (a, b) = (
                corner(&json!(
                    tree::on_screen(&win, true)
                        .expect("it answers")
                        .iter()
                        .map(plain)
                        .collect::<Vec<_>>()
                )),
                corner(&theirs["states"]),
            );
            let (ours, theirs) = (
                ours.as_array().expect("a list"),
                theirs[part].as_array().expect("a list"),
            );
            // Whether a list box has room for one more line depends on the typeface
            let few = |all: &[Value], from: [i64; 2]| -> Vec<Value> {
                all.iter()
                    .map(|row| told(row, from))
                    .filter(|row| !row["title"].as_str().unwrap_or("").starts_with("Line "))
                    .collect()
            };
            let (ours, theirs) = (few(ours, a), few(theirs, b));
            for (mine, there) in ours.iter().zip(&theirs) {
                assert_eq!(mine, there, "{part}");
            }
            assert_eq!(ours.len(), theirs.len(), "{part}");
        }
        assert_eq!(
            json!(tree::names(&win, 50019).expect("tabs")),
            theirs["tabs"]
        );
        assert_eq!(
            wins::window_text_deep(hwnd, 20000),
            theirs["fields"].as_str().unwrap_or("")
        );
        assert_eq!(tree::page_text(&win, 20000).expect("no page"), "");
        assert_eq!(tree::console(&win).expect("no terminal"), None);
        // The password: where it stands, and nothing of what is in it
        let masks = tree::masks(&win).expect("places");
        let sealed = tree::sealed(&win).expect("fields");
        assert_eq!((masks.len(), sealed.len()), (1, 1));
        assert_eq!(
            (
                sealed[0].title.as_str(),
                sealed[0].value(),
                sealed[0].sealed
            ),
            ("Password:", "", true)
        );
        assert_eq!(sealed[0].rect, masks[0]);
        let (all, found) = tree::inspect(
            &win,
            Walk {
                seconds: 8.0,
                ..Walk::default()
            },
            &mut |_, _| Ok(false),
        )
        .expect("a walk");
        let names: Vec<Value> = all
            .iter()
            .map(|one| json!([one.role, one.title, one.ancestor]))
            .collect();
        let there: Vec<Value> = theirs["documents"]
            .as_array()
            .expect("a list")
            .iter()
            .map(|one| {
                json!([
                    one["role"],
                    one["title"].as_str().unwrap_or(""),
                    one["ancestor"].as_str().unwrap_or("")
                ])
            })
            .collect();
        let few = |all: Vec<Value>| -> Vec<Value> {
            all.into_iter()
                .filter(|one| !one[1].as_str().unwrap_or("").starts_with("Line "))
                .collect()
        };
        assert_eq!((few(names), found), (few(there), false));
        assert!(!format!("{all:?}{sealed:?}").contains("invented"));
    });
}

#[test]
fn a_control_is_used_by_itself() {
    with_sample("use", |hwnd| {
        let win = wins::info(hwnd).expect("the window");
        let find = |title: &str, kind: i32| -> Option<Row> {
            let rows = tree::on_screen(&win, true).expect("it answers");
            rows.into_iter()
                .find(|row| row.title == title && row.kind == kind)
        };
        let old = find("Remember me", 50002).expect("the box");
        assert_eq!(old.toggle, Some(1));
        assert!(tree::press(&win, 50000, "Save", [0; 4]).expect("it answers"));
        assert!(
            !tree::press(&win, 50000, "Send", [0; 4]).expect("it answers"),
            "it is off"
        );
        assert!(!tree::press(&win, 50000, "Nothing", [0; 4]).expect("it answers"));
        // A line far down in a small list is brought into view
        assert!(find("Line 25", 50007).is_none());
        assert!(tree::into_view(&win, 50007, "Line 25", [0; 4]).expect("it answers"));
        assert!(find("Line 25", 50007).is_some());
        assert_eq!(tree::reveal(&win, "line 3").expect("it answers"), "Line 3");
        assert!(find("Line 3", 50007).is_some());
        // Chosen through the walk
        let mut chosen = |entry: &mut tree::Entry, el: &tree::Element| {
            Ok(entry.title == "Bills" && tree::choose(el)?)
        };
        let (_, found) = tree::inspect(&win, Walk::default(), &mut chosen).expect("a walk");
        assert!(found);
        assert!(find("Bills", 50019).expect("the tab").selected);
        // Only what is still the same is pressed
        let (all, _) = tree::inspect(&win, Walk::default(), &mut |_, _| Ok(false)).expect("a walk");
        let mut save = all
            .into_iter()
            .find(|one| one.title == "Save")
            .expect("the button");
        assert_eq!(
            tree::press_again(&win, &save, Walk::default(), &|| true).expect("it answers"),
            "ok"
        );
        assert_eq!(
            tree::press_again(&win, &save, Walk::default(), &|| false).expect("it answers"),
            "stale_target"
        );
        save.rect[0] += 9;
        assert_eq!(
            tree::press_again(&win, &save, Walk::default(), &|| true).expect("it answers"),
            "stale_target"
        );
    });
}

#[test]
fn on_a_desktop_where_nobody_works_nothing_has_the_keyboard() {
    with_sample("focus", |hwnd| {
        // In a browser it is the same field with the same text as in Python. That was tried with examples/look.rs
        assert_eq!(access::focused(hwnd), None);
        // There is nothing on its screen either. But it has one
        let some = capture::bare([0, 0, 90, 40]);
        assert!(some.is_err() || some.is_ok_and(|one| (one.wide, one.high) == (90, 40)));
        assert!(capture::bare([5, 5, 5, 9]).is_err());
    });
}

#[test]
fn boxes_are_cut_out_of_each_other() {
    let whole = [0, 0, 10, 10];
    assert_eq!(capture::visible_parts(whole, &[]), [[0, 0, 10, 10]]);
    assert_eq!(
        capture::visible_parts(whole, &[[-1, -1, 11, 11]]),
        [] as [Rect; 0]
    );
    assert_eq!(
        capture::visible_parts(whole, &[[20, 20, 30, 30]]),
        [[0, 0, 10, 10]]
    );
    assert_eq!(
        capture::visible_parts(whole, &[[3, 4, 6, 7]]),
        [[0, 0, 10, 4], [0, 7, 10, 3], [0, 4, 3, 3], [6, 4, 4, 3]]
    );
    let parts = capture::visible_parts(whole, &[[3, 4, 6, 7], [0, 0, 10, 4]]);
    assert_eq!(
        parts.iter().map(|one| one[2] * one[3]).sum::<i32>(),
        100 - 9 - 40
    );
}
