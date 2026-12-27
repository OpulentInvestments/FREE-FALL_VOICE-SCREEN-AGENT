//! A crash in the code, at every moment of a move: no key and no button stays down, nothing that is dragged is dropped, the program goes on,
//! and the log gets the place in the code but no word of the user.
#![cfg(windows)]

use serde_json::{Map, Value, json};
use std::sync::{
    Arc, Mutex,
    atomic::{AtomicUsize, Ordering::SeqCst},
};
use xenode_hands::{
    Body, Done, Halt, Line, Outcome, fault,
    input::{CTRL, How, Pace, SHIFT, key},
    pointer::{Place, Pointer},
    runner::Runner,
};
use xenode_mind::window_actions::plan;
use xenode_theatre::{Piece, Theatre};

/// What an assertion says is kept back as well, so the place of it is printed: the last one counts.
fn quiet() {
    fault::quiet(|place| println!("{place}"));
}

/// What the crash would like to say. It may stand nowhere.
const PRIVATE: &str = "the dentist is on Friday";

fn stage() -> Arc<Theatre> {
    let list =
        json!({"title": "Line", "kind": 50008, "rect": [40, 200, 400, 400], "enabled": true});
    let piece: Piece = serde_json::from_value(json!({
        "windows": [{
            "hwnd": 5, "title": "Papers", "exe": "mail.exe", "cls": "Mail", "pid": 50, "rect": [0, 0, 1000, 700],
            "page": "all",
        }],
        "front": 5, "cursor": [900, 60], "screen": [0, 0, 1280, 800],
        "pages": {"all": {"rows": [list], "far": 0.0}},
    }))
    .expect("a piece");
    Arc::new(Theatre::new(piece))
}

/// Everybody asks it before everything. After so many questions it crashes.
struct Breaks {
    left: AtomicUsize,
    told: Mutex<Vec<(String, Map<String, Value>)>>,
}

impl Line for Breaks {
    fn emit(&self, event: &str, more: Map<String, Value>) {
        self.told.lock().expect("lines").push((event.into(), more));
    }

    fn stopped(&self) -> bool {
        match self.left.load(SeqCst) {
            0 => {}
            1 => {
                self.left.store(0, SeqCst);
                panic!("cannot read “{PRIVATE}”");
            }
            left => self.left.store(left - 1, SeqCst),
        }
        false
    }
}

/// Do it with a crash at each moment, until it is through without one. Gives how many moments there were.
fn at_each_moment(name: &str, drops: bool, act: impl Fn(&Body) -> Done<Outcome>) -> usize {
    for moment in 1.. {
        let (stage, line) = (
            stage(),
            Arc::new(Breaks {
                left: AtomicUsize::new(moment),
                told: Mutex::default(),
            }),
        );
        let body = Body {
            world: stage.clone(),
            line: line.clone(),
            own: 0,
        };
        let out = body.run(|| act(&body));
        let through = line.left.swap(0, SeqCst) > 0;
        {
            let stage = stage.stage();
            assert!(stage.held.is_empty(), "{name}, {moment}: {:?}", stage.held);
            assert!(stage.down.is_none(), "{name}, {moment}: a button is down");
        }
        if through {
            assert!(out.is("done"), "{name}: {out:?}");
            return moment - 1;
        }
        assert_eq!(out.status, "error", "{name}, {moment}: {out:?}");
        let (log, told) = (stage.log(), line.told.lock().expect("lines").clone());
        assert!(!format!("{log:?}{told:?}{out:?}").contains(PRIVATE));
        let place = told
            .iter()
            .find(|one| one.0 == "failure")
            .expect("a line in the log");
        assert!(
            place.1["failure"]
                .as_str()
                .is_some_and(|text| text.starts_with("fault.rs:"))
        );
        // Escape comes before the button is let go, or the thing would land somewhere
        let at = |what: &str| log.iter().rposition(|line| line.to_string().contains(what));
        if let (true, Some(up)) = (drops, at("left up")) {
            assert!(
                at("escape").is_some_and(|escape| escape < up),
                "{name}, {moment}: {log:?}"
            );
        }
        // And it goes on afterwards
        assert!(
            body.run(|| act(&body)).is("done"),
            "{name}, {moment}: it does not go on"
        );
    }
    unreachable!()
}

#[test]
fn a_crash_leaves_nothing_down() {
    quiet();
    let place = |x, y| Place {
        x,
        y,
        hwnd: 5,
        ..Place::default()
    };
    let done = |good: bool| Ok(Outcome::new(if good { "done" } else { "failed" }, ""));
    let moments = [
        at_each_moment("drag", false, |body| {
            done(body.drag((100, 100), (600, 500))?)
        }),
        at_each_moment("draw a line", false, |body| {
            done(body.trace(&[(100, 100), (400, 120), (420, 400), (100, 380)])?)
        }),
        at_each_moment("press a button", false, |body| {
            body.go((300, 300), Pace::QUICK)?;
            body.tap(How::Double)?;
            body.tap(How::Right)?;
            done(true)
        }),
        at_each_moment("click with keys held", false, |body| {
            let held = body.hold(&[key(CTRL, false), key(SHIFT, false)])?;
            body.tap(How::Click)?;
            held.up();
            done(true)
        }),
        at_each_moment("drag a thing", true, |body| {
            Pointer { body }.drag(&place(100, 100), &place(600, 500))
        }),
        at_each_moment("click", false, |body| {
            Pointer { body }.point(&place(300, 300), How::Click, &["ctrl".into()])
        }),
    ];
    println!("moments: {moments:?}");
    assert!(moments.iter().all(|moments| *moments > 3), "{moments:?}");
}

/// The chains of commands have an end of their own.
#[test]
fn a_crash_in_a_chain_of_commands_is_told() {
    quiet();
    let line = Arc::new(Breaks {
        left: AtomicUsize::new(4),
        told: Mutex::default(),
    });
    let body = Body {
        world: stage(),
        line: line.clone(),
        own: 0,
    };
    let chain = plan("scroll down", None).expect("a command");
    let out = Runner::new(&body, 0).run(&chain, "", &|_| unreachable!());
    assert_eq!(out.status, "error", "{out:?}");
    let place = body.safely(|| -> Done<()> { panic!("{PRIVATE}") });
    assert!(matches!(place, Err(Halt::Fault(why)) if why.starts_with("fault.rs:")));
}
