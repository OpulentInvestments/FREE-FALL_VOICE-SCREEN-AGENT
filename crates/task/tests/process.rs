//! Real task processes with a real line, on a screen that does not exist: they wait, do their task, stop at once, end with the desk, and can be
//! killed in the middle of everything without a button that stays down.
//!
//! This program is both: with `--task` it is the task process, else it is the desk that starts them.
#![cfg(windows)]

use base64::{Engine, engine::general_purpose::STANDARD};
use serde_json::{Value, json};
use std::{
    env, fs,
    io::Write,
    path::PathBuf,
    sync::{
        Arc,
        mpsc::{Receiver, channel},
    },
    thread,
    time::{Duration, Instant},
};
use xenode_agent::Desk as _;
use xenode_hands::{
    input::{Which, button, key},
    world::World,
};
use xenode_mind::veil::Veil;
use xenode_task::{
    Control, Order, Worker,
    serve::{let_go, serve},
    worker::{TASK, Told},
};
use xenode_theatre::{Effect, Piece, Theatre};

/// These words may be in no log and in nothing that a task process tells.
const PRIVATE: &str = "marigold-77";

fn piece() -> Piece {
    let row = |title: &str, kind: i32, y: i32| json!({"title": title, "kind": kind, "rect": [40, y, 400, 40], "enabled": true});
    let field = json!({"title": "Message", "kind": 50004, "rect": [40, 500, 400, 40], "enabled": true, "value": "", "focused": true});
    serde_json::from_value(json!({
        "windows": [{"hwnd": 5, "title": "Papers", "exe": "papers.exe", "cls": "Papers", "pid": 50, "rect": [0, 0, 1000, 700], "page": "all"}],
        "front": 5, "cursor": [900, 60], "screen": [0, 0, 1280, 800],
        "pages": {
            "all": {"rows": [row("Report", 50007, 140), row("Archive", 50007, 600), row("Open it", 50000, 260), field], "far": 0.0},
            "open": {"rows": [row("It is open", 50020, 140)]},
        },
        "rules": [{"when": "click Open it", "do": [{"page": [5, "open"]}]}],
    }))
    .expect("a piece")
}

fn folder() -> PathBuf {
    env::temp_dir().join("xenode-task-process")
}

/// The task process: the usual one, but for the screen. All that it does there is written down at once.
fn child() -> i32 {
    let stage = Arc::new(Theatre::live(piece()));
    let mut file = fs::File::create(env::var("XENODE_STAGE_LOG").expect("a file")).expect("a file");
    let seen = stage.clone();
    thread::spawn(move || {
        let mut told = 0;
        loop {
            let log = seen.log();
            for line in &log[told..] {
                _ = writeln!(file, "{line}");
            }
            told = log.len();
            thread::sleep(Duration::from_millis(1));
        }
    });
    let code = serve(stage, std::io::stdin(), Box::new(std::io::stdout()), |_| {
        Arc::new(|| Box::new(()))
    });
    thread::sleep(Duration::from_millis(20)); // the last lines have to be written as well
    code
}

/// The desk's end of one task process.
struct Desk {
    worker: Worker,
    told: Receiver<Told>,
    log: PathBuf,
    all: String,
}

impl Desk {
    fn new(name: &str) -> Desk {
        let log = folder().join(format!("{name}.txt"));
        _ = fs::remove_file(&log);
        // SAFETY: only this thread starts processes and reads the environment.
        unsafe { env::set_var("XENODE_STAGE_LOG", &log) };
        let (tell, told) = channel();
        let program = env::current_exe().expect("this program");
        let worker =
            Worker::start(&program, TASK, move |one| _ = tell.send(one)).expect("a process");
        Desk {
            worker,
            told,
            log,
            all: String::new(),
        }
    }

    fn next(&mut self) -> Told {
        let one = self
            .told
            .recv_timeout(Duration::from_secs(20))
            .expect("nothing comes any more");
        self.all += &format!("{one:?}\n");
        one
    }

    /// Wait for an event of this kind.
    fn event(&mut self, kind: &str) -> Value {
        loop {
            match self.next() {
                Told::Event(event) if event["ev"] == kind => return event,
                Told::Ended { .. } => panic!("it ended before “{kind}”:\n{}", self.all),
                Told::Event(_) => {}
            }
        }
    }

    fn ended(&mut self) -> (i32, bool) {
        loop {
            if let Told::Ended { code, reported } = self.next() {
                assert!(!self.worker.is_alive());
                return (code, reported);
            }
        }
    }

    fn task(&self, more: Value) {
        let mut order = json!({"text": "Open it", "own": 0, "sees": true, "memo": {}, "log": true});
        for (name, value) in more.as_object().expect("an order") {
            order[name] = value.clone();
        }
        self.worker.send(json!({"task": order}));
    }

    fn answer(&self, ask: &Value, text: &str) {
        self.worker
            .send(json!({"cmd": "reply", "id": ask["id"], "text": text}));
    }

    fn stage(&self) -> Vec<Value> {
        let text = fs::read_to_string(&self.log).unwrap_or_default();
        let lines = text.lines().map(serde_json::from_str::<Value>);
        lines.map_while(Result::ok).collect()
    }

    /// Wait until this stands in the log of the stage.
    fn until(&self, what: &str) {
        let end = Instant::now() + Duration::from_secs(10);
        while !self
            .stage()
            .iter()
            .any(|line| line.to_string().contains(what))
        {
            assert!(
                Instant::now() < end,
                "never came: {what}: {:?}",
                self.stage()
            );
            thread::sleep(Duration::from_millis(1));
        }
    }

    /// Everything that went down has come up again.
    fn nothing_is_down(&self) -> bool {
        let count = |end: &str| {
            let ends = |line: &Value| line[1].as_str().is_some_and(|text| text.ends_with(end));
            let of = |line: &&Value| ["key", "button"].iter().any(|kind| line[0] == *kind);
            self.stage()
                .iter()
                .filter(of)
                .filter(|line| ends(line))
                .count()
        };
        count(" down") == count(" up")
    }
}

fn millis(since: Instant) -> f64 {
    since.elapsed().as_secs_f64() * 1000.0
}

fn a_task_from_start_to_end() {
    let mut desk = Desk::new("whole");
    desk.worker.send(json!({"prepare": 0, "again": false}));
    thread::sleep(Duration::from_millis(300)); // the user is speaking
    let began = Instant::now();
    desk.task(json!({}));
    let ask = desk.event("ask");
    println!("  the first question comes after {:.0} ms", millis(began));
    assert_eq!(ask["use"], "see");
    assert!(
        ask["text"]
            .as_str()
            .is_some_and(|text| text.contains("Open it"))
    );
    desk.answer(&ask, "click Open it");
    let ask = desk.event("ask");
    assert!(
        ask["text"]
            .as_str()
            .is_some_and(|text| text.contains("It is open"))
    );
    desk.answer(&ask, "done: It is open.");
    let result = desk.event("result");
    assert_eq!(
        (&result["status"], &result["summary"]),
        (&json!("done"), &json!("It is open."))
    );
    assert_eq!(
        (&result["calls"], &result["actions"]),
        (&json!(2), &json!(1))
    );
    assert_eq!(desk.ended(), (0, true));
    assert!(desk.nothing_is_down());
}

/// Stop, and give how many milliseconds it took until the result was there.
fn stop(desk: &mut Desk) -> f64 {
    let began = Instant::now();
    desk.worker.send(json!({"cmd": "stop"}));
    let result = desk.event("result");
    let took = millis(began);
    assert_eq!(result["status"], "stopped", "{result}");
    assert!(desk.ended().1);
    assert!(desk.nothing_is_down(), "{:?}", desk.stage());
    took
}

fn a_stop_works_at_any_moment() {
    let mut slowest: f64 = 0.0;
    let mut held = |name: &str, took: f64| {
        println!("  stop {name}: {took:.0} ms");
        slowest = slowest.max(took);
    };
    let mut desk = Desk::new("stop-thinking");
    desk.task(json!({}));
    desk.event("ask");
    thread::sleep(Duration::from_millis(400));
    held("while the AI answers", stop(&mut desk));

    let long = "Every letter of this is typed one after the other. ".repeat(60);
    let mut desk = Desk::new("stop-typing");
    desk.task(json!({"text": format!("Write it: {long}")}));
    let ask = desk.event("ask");
    desk.answer(&ask, &format!("type Message: {long}"));
    desk.until("letter");
    held("while it types", stop(&mut desk));

    let place = |y: i32| json!({"x": 100, "y": y, "hwnd": 5});
    let mut desk = Desk::new("stop-dragging");
    desk.task(
        json!({"sees": false, "step": {"kind": "drag", "start": place(160), "end": place(620)}}),
    );
    desk.until("Left down");
    held("while it drags", stop(&mut desk));

    let mut desk = Desk::new("stop-scrolling");
    desk.task(json!({"sees": false, "step": {"kind": "roll", "way": "down", "x": 500, "y": 400, "hwnd": 5}}));
    desk.until("wheel");
    held("while it scrolls", stop(&mut desk));

    let mut desk = Desk::new("stop-asking");
    desk.task(json!({"text": "Delete the report", "asks_first": true}));
    let ask = desk.event("ask");
    desk.answer(&ask, "press delete");
    while !matches!(desk.next(), Told::Event(event) if event["ev"] == "confirm" || event["ev"] == "ask")
    {
    }
    held("while it waits for a yes", stop(&mut desk));
    assert!(slowest < 400.0, "a stop took {slowest:.0} ms");
}

fn it_ends_with_the_desk() {
    let desk = Desk::new("closed");
    desk.task(json!({"sees": false, "step": {"kind": "roll", "way": "down", "x": 500, "y": 400, "hwnd": 5}}));
    desk.until("wheel");
    let Desk { worker, told, .. } = desk;
    drop(worker); // the desk is gone, and with it the line
    let end = Instant::now() + Duration::from_secs(5);
    loop {
        match told.recv_timeout(Duration::from_secs(5)) {
            Ok(Told::Ended { .. }) => break,
            Ok(Told::Event(_)) => assert!(Instant::now() < end),
            Err(_) => panic!("it goes on without the desk"),
        }
    }
    // Also one that has nothing to do yet
    let first = Desk::new("alone");
    let Desk { worker, told, .. } = first;
    thread::sleep(Duration::from_millis(100));
    drop(worker);
    assert!(matches!(
        told.recv_timeout(Duration::from_secs(5)),
        Ok(Told::Ended {
            code: 0,
            reported: false
        })
    ));
}

fn killed_in_the_middle_of_a_drag() {
    let mut desk = Desk::new("killed");
    let place = |y: i32| json!({"x": 100, "y": y, "hwnd": 5});
    desk.task(
        json!({"sees": false, "step": {"kind": "drag", "start": place(160), "end": place(620)}}),
    );
    desk.until("Left down");
    desk.worker.kill();
    assert!(!desk.ended().1, "it has told a result");
    assert!(!desk.nothing_is_down(), "it was over already");
    // Windows keeps the button down now, for nobody has let it go. The same screen, as the desk finds it
    let stage = Arc::new(Theatre::new(piece()));
    let world: Arc<dyn World> = stage.clone();
    world.send(&[
        button(Which::Left, false),
        key(0x11, false),
        key(0x10, false),
    ]);
    assert!(world.held(0x01) && world.held(0x11) && world.held(0x10));
    let_go(&world);
    assert!(!world.held(0x01) && !world.held(0x11) && !world.held(0x10));
    assert!(stage.stage().down.is_none());
    let before = stage.log().len();
    let_go(&world);
    assert_eq!(
        stage.log().len(),
        before,
        "nothing is down, so nothing is sent"
    );
}

fn words_and_secrets_come_in_between() {
    let mut desk = Desk::new("words");
    desk.task(json!({}));
    let first = desk.event("ask");
    desk.worker.send(json!({"cmd": "hold", "words": true}));
    desk.worker
        .send(json!({"cmd": "said", "text": "and quickly"}));
    let second = desk.event("ask");
    assert_ne!(first["id"], second["id"]);
    assert!(
        second["text"]
            .as_str()
            .is_some_and(|text| text.contains("and quickly"))
    );
    desk.answer(&first, "press f5"); // too late
    // Something that was read out for a field goes into the field with the cursor, and is told to nobody
    let secret = json!({"cmd": "secret", "what": "password", "text": PRIVATE, "blind": true});
    desk.worker.send(secret);
    let third = desk.event("ask");
    let covered = third["text"].as_str().unwrap_or("").contains("= \"••••\"");
    assert!(covered, "{third}");
    desk.answer(&third, "look"); // now with a picture
    let fourth = desk.event("ask");
    let photo = STANDARD.decode(fourth["image"].as_str().unwrap_or(""));
    fs::write(folder().join("photo.jpg"), photo.expect("a picture")).expect("a file");
    desk.answer(&fourth, "done: It is there.");
    let result = desk.event("result");
    assert_eq!(result["heard"], 1, "{result}");
    desk.ended();
    let stage: String = desk
        .stage()
        .iter()
        .map(|line| format!("{line}\n"))
        .collect();
    assert!(!stage.contains("f5"), "{stage}");
    assert!(!desk.all.contains(PRIVATE), "it is told: {}", desk.all);
}

/// What the task process hides is black in its pictures as well, wherever it stands.
fn a_password_is_black_in_every_picture() {
    let stage = Arc::new(Theatre::new(piece()));
    let part = [0, 0, 1000, 700];
    let shot = |stage: &Theatre| stage.shot(part, 0, false).expect("a picture").covered;
    let control = Control::new(stage.clone(), Box::new(std::io::sink()));
    let shows = |stage: &Theatre| {
        let what = Effect::Value(5, "Message".into(), PRIVATE.into());
        stage.stage().happens(what);
    };
    shows(&stage);
    assert!(shot(&stage).is_empty());
    control.hide(PRIVATE);
    assert_eq!(shot(&stage), [[40, 500, 400, 40]]);
    // The next task process gets the mark from the desk, without the words
    let mut veil = Veil::default();
    veil.hide(PRIVATE);
    let stage = Arc::new(Theatre::new(piece()));
    shows(&stage);
    Control::new(stage.clone(), Box::new(std::io::sink())).begin(&Order {
        veil,
        ..Order::default()
    });
    assert_eq!(shot(&stage), [[40, 500, 400, 40]]);
}

/// All the tasks above have left their notes, and none of them has a word of the user or of the AI in it.
fn the_notes_have_no_private_words() {
    let mut all = String::new();
    for one in fs::read_dir(xenode_task::runs::folder()).expect("a folder") {
        all += &fs::read_to_string(one.expect("a file").path()).expect("a file");
    }
    assert!(all.lines().count() > 60, "{all}");
    for line in all.lines() {
        serde_json::from_str::<Value>(line).expect("one JSON object for each line");
    }
    for word in [
        PRIVATE,
        "Open it",
        "It is open",
        "Papers",
        "quickly",
        "Every letter",
        "Report",
    ] {
        assert!(!all.contains(word), "“{word}” is in the notes:\n{all}");
    }
}

fn main() {
    if env::args().nth(1).as_deref() == Some(TASK) {
        std::process::exit(child());
    }
    if env::var_os("XENODE_NO_CLOCK").is_some() {
        return println!("left out: it looks at the clock, and runs alone later");
    }
    _ = fs::remove_dir_all(folder());
    fs::create_dir_all(folder()).expect("a folder");
    // SAFETY: nothing else runs yet.
    unsafe { env::set_var("XENODE_HOME", folder()) };
    let all: [(&str, fn()); 7] = [
        ("a task from start to end", a_task_from_start_to_end),
        ("a stop works at any moment", a_stop_works_at_any_moment),
        ("it ends with the desk", it_ends_with_the_desk),
        (
            "killed in the middle of a drag",
            killed_in_the_middle_of_a_drag,
        ),
        (
            "words and secrets come in between",
            words_and_secrets_come_in_between,
        ),
        (
            "a password is black in every picture",
            a_password_is_black_in_every_picture,
        ),
        (
            "the notes have no private words",
            the_notes_have_no_private_words,
        ),
    ];
    let only = env::args().nth(1).unwrap_or_default();
    for (name, test) in all {
        if name.contains(&only) || only.starts_with('-') {
            println!("test {name}");
            test();
        }
    }
    println!("test result: ok. {} passed; 0 failed; 0 ignored", all.len());
}
