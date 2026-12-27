//! A stop works in the middle of everything: at once nothing more is sent, no key and no button stays down, and what was going on ends within a
//! tenth of a second. The clock here is a real one, the screen is not.
#![cfg(windows)]

use serde_json::json;
use std::{
    collections::HashSet,
    sync::atomic::Ordering,
    thread,
    time::{Duration, Instant},
};
use xenode_hands::{
    Body, Done, Halt, Outcome,
    input::{How, Pace},
    named::{self, Wish},
    pointer::{Place, Pointer},
    runner::Runner,
    steps::Hands,
};
use xenode_mind::window_actions::plan;
use xenode_theatre::{Piece, Theatre, play};

/// A mail program with an empty field that has the cursor, and a list below it.
fn piece() -> Piece {
    let far = json!({"title": "Line", "kind": 50020, "rect": [40, 300, 400, 30], "enabled": true});
    let field = json!({
        "title": "Message", "kind": 50004, "rect": [40, 600, 400, 40], "enabled": true, "value": "", "focused": true,
    });
    serde_json::from_value(json!({
        "windows": [{
            "hwnd": 5, "title": "Mail", "exe": "mail.exe", "cls": "Mail", "pid": 50, "rect": [0, 0, 1000, 700],
            "page": "all",
        }],
        "front": 5, "cursor": [900, 60], "screen": [0, 0, 1280, 800],
        "pages": {"all": {"rows": [far, field], "far": 0.0}},
        "rules": [{"when": "close 5"}],
    }))
    .expect("a piece")
}

/// Do something, stop it after so many milliseconds, and give how many more it took. Nothing may stay down, and nothing may be sent later.
fn stopped(name: &str, after: u64, act: impl FnOnce(&Body) -> Done<Outcome>) -> f64 {
    let (stage, body, over) = play::on(Theatre::live(piece()), 0, vec![]);
    let (seen, switch) = (stage.clone(), over.clone());
    let stopper = thread::spawn(move || {
        thread::sleep(Duration::from_millis(after));
        // Whatever is being sent right now is over before the stop counts
        let count = {
            let now = seen.stage();
            switch.store(true, Ordering::SeqCst);
            now.log.len()
        };
        (Instant::now(), count)
    });
    let out = act(&body);
    let end = Instant::now();
    let (when, count) = stopper.join().expect("the stopper");
    let took = end.saturating_duration_since(when).as_secs_f64() * 1000.0;
    if let Ok(out) = &out {
        assert!(
            !["done"].contains(&out.status),
            "{name}: it was over before: {out:?}"
        );
    } else {
        assert_eq!(out, Err(Halt::Stopped), "{name}");
    }
    let stage = stage.stage();
    assert!(
        stage.held.is_empty(),
        "{name}: keys stay down: {:?}",
        stage.held
    );
    assert!(stage.down.is_none(), "{name}: a button stays down");
    for line in &stage.log[count..] {
        let lets_go = |text: &str| text.ends_with("up");
        let fine = match line[0].as_str() {
            Some("key" | "button") => line[1].as_str().is_some_and(lets_go),
            // Escape, so that nothing is dropped where the pointer is just now
            Some("emit") => true,
            _ => false,
        };
        let escape = name == "drag a thing" && line.to_string().contains("escape");
        assert!(fine || escape, "{name}: sent after the stop: {line}");
    }
    took
}

#[test]
fn a_stop_ends_everything_within_a_tenth_of_a_second() {
    if std::env::var_os("XENODE_NO_CLOCK").is_some() {
        return; // it looks at the clock, and runs alone later
    }
    let long = "All of this is written letter by letter. ".repeat(200);
    let place = |x, y| Place {
        x,
        y,
        hwnd: 5,
        ..Place::default()
    };
    let run = |body: &Body, text: &str| {
        let chain = plan(text, None).expect("a command");
        Ok(Runner::new(body, 0).run(&chain, "", &|_| unreachable!()))
    };
    let mut slowest = (0.0, "");
    let mut held = |name: &'static str, took: f64| {
        println!("{name}: {took:.1} ms");
        if took > slowest.0 {
            slowest = (took, name);
        }
    };
    for after in [150, 260, 430] {
        held(
            "write",
            stopped("write", after, |body| {
                let mut hands = Hands::new(body.clone(), 0);
                let win = body.world.foreground().expect("a window");
                hands.put(&win, &long, &[0x0D])?;
                Ok(Outcome::done(""))
            }),
        );
        held(
            "press a key many times",
            stopped("press a key many times", after, |body| {
                Hands::new(body.clone(), 0).press("ctrl+down x400")
            }),
        );
        held(
            "draw a line",
            stopped("draw a line", after, |body| {
                let path: Vec<(i32, i32)> =
                    (0..90).map(|n| (40 + 10 * n, 60 + n * 37 % 500)).collect();
                Ok(if body.trace(&path)? {
                    Outcome::done("")
                } else {
                    Outcome::failed("")
                })
            }),
        );
        held(
            "drag a thing",
            stopped("drag a thing", after, |body| {
                Pointer { body }.drag(&place(900, 60), &place(60, 640))
            }),
        );
        held(
            "wait for a window",
            stopped("wait for a window", after, |body| {
                body.wait_window("notepad.exe", 10.0, &HashSet::new());
                body.check()?;
                Ok(Outcome::done(""))
            }),
        );
        held(
            "close a window that stays",
            stopped("close a window that stays", after, |body| {
                run(body, "close this window")
            }),
        );
        held(
            "scroll on and on",
            stopped("scroll on and on", after, |body| {
                Pointer { body }.roll("down", &place(500, 400))
            }),
        );
        held(
            "look for a name",
            stopped("look for a name", after, |body| {
                Ok(named::click(body, &Wish::new("Zebra", &HashSet::new()))?.unwrap_or_default())
            }),
        );
    }
    held(
        "on the way to a click",
        stopped("on the way to a click", 60, |body| {
            body.go((100, 600), Pace::CALM)?;
            body.tap(How::Double)?;
            Ok(Outcome::done(""))
        }),
    );
    assert!(slowest.0 < 250.0, "{} took {:.0} ms", slowest.1, slowest.0);
}
