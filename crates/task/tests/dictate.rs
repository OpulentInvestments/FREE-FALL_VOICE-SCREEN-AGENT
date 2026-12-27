//! Dictation through the task process: the order of the desk, the words that come while they are being said, and the result.
#![cfg(windows)]

use serde_json::{Map, Value, json};
use std::{
    io::{BufRead, BufReader, PipeWriter, Write, pipe},
    sync::{Arc, Mutex},
    thread,
    time::{Duration, Instant},
};
use xenode_agent::{Ahead, Desk, Question, Secret, Silence, desk::Early};
use xenode_hands::{Line, world::World};
use xenode_task::{Host, Order, serve::serve};
use xenode_theatre::{
    Piece, Theatre,
    play::{self, Play, Told, written},
};

/// The line of a piece. Nobody asks an AI here.
struct Alone(Told);

impl Line for Alone {
    fn emit(&self, event: &str, more: Map<String, Value>) {
        // What went wrong is told in other words
        let more = if event == "failure" { Map::new() } else { more };
        self.0.emit(event, more);
    }
    fn stopped(&self) -> bool {
        self.0.stopped()
    }
    fn message(&self, name: &str) -> Option<Value> {
        self.0.message(name)
    }
}

impl Desk for Alone {
    fn talking(&self) -> bool {
        false
    }
    fn speaking(&self) -> bool {
        false
    }
    fn hush(&self) {}
    fn has_words(&self) -> bool {
        false
    }
    fn has_secrets(&self) -> bool {
        false
    }
    fn wait(&self, _: f64) {}
    fn taken(&self) -> Vec<String> {
        vec![]
    }
    fn handed(&self) -> Vec<Secret> {
        vec![]
    }
    fn heard(&self) -> usize {
        0
    }
    fn ask(&self, _: &Question, _: Option<Early>) -> Result<String, Silence> {
        panic!("a step asks nobody")
    }
    fn later(&self, _: &str) -> String {
        String::new()
    }
}

fn host(play: &Play) -> (Vec<Value>, Value) {
    let (stage, line, _) = play::line(Theatre::new(play.piece.clone()), vec![]);
    let world: Arc<dyn World> = stage.clone();
    for step in play.args["before"].as_array().into_iter().flatten() {
        assert_eq!(step[0], "wait");
        let end = world.now() + step[1].as_f64().expect("seconds");
        while world.now() < end {
            world.sleep(0.05);
        }
    }
    let line = Arc::new(Alone(line));
    let host = Host {
        world,
        line: line.clone(),
        desk: line,
        beside: Arc::new(|act| act()),
        guard: Arc::new(|| Box::new(())),
        ahead: Ahead::default(),
    };
    let order = Order {
        own: play.piece.own,
        focus: play.args["focus"].as_i64().unwrap_or(0) as isize,
        step: serde_json::from_value(play.args["step"].clone()).expect("a step"),
        ..Order::default()
    };
    let mut out = host.run(&order);
    out.shift_remove("total_ms");
    (stage.log(), written(Value::Object(out)))
}

#[test]
fn a_step_goes_the_same_way_as_in_python() {
    let folder = std::env::temp_dir().join(format!("xenode-dictate-{}", std::process::id()));
    std::fs::create_dir_all(&folder).expect("a folder");
    // SAFETY: it is set before anything reads it in this test.
    unsafe { std::env::set_var("XENODE_HOME", &folder) };
    std::fs::write(xenode_memory::words_file(), "Meier\n").expect("the words of the user");
    play::all("dictate_host", host);
    _ = std::fs::remove_dir_all(folder);
}

// ---- over a real line

fn piece() -> Piece {
    serde_json::from_value(json!({
        "windows": [{"hwnd": 5, "title": "Letter", "exe": "winword.exe", "cls": "Letter", "pid": 50, "rect": [0, 0, 1000, 700], "page": "all"}],
        "front": 5, "cursor": [900, 60], "screen": [0, 0, 1280, 800],
        "pages": {"all": {
            "rows": [{"title": "Page", "kind": 50030, "rect": [40, 60, 800, 500], "enabled": true, "focused": true, "value": "Dear Asha,\n"}],
            "editors": {"Page": {}},
        }},
    }))
    .expect("a piece")
}

/// The desk's end of a task process that runs in this one.
struct Talk {
    stage: Arc<Theatre>,
    to: PipeWriter,
    told: Arc<Mutex<Vec<String>>>,
    works: thread::JoinHandle<i32>,
}

impl Talk {
    fn new() -> Talk {
        let stage = Arc::new(Theatre::live(piece()));
        let ((orders, to), (events, out)) = (pipe().expect("a line"), pipe().expect("a line"));
        let world = stage.clone();
        let works = thread::spawn(move || {
            serve(world, orders, Box::new(out), |_| Arc::new(|| Box::new(())))
        });
        let told = Arc::new(Mutex::new(vec![]));
        let all = told.clone();
        thread::spawn(move || {
            for line in BufReader::new(events).lines().map_while(Result::ok) {
                all.lock().expect("the lines").push(line);
            }
        });
        Talk {
            stage,
            to,
            told,
            works,
        }
    }

    fn send(&mut self, line: Value) {
        writeln!(self.to, "{line}").expect("it listens");
    }

    fn words(&mut self, text: &str, more: Value) {
        let mut line = json!({"cmd": "reply", "id": "words", "text": text});
        for (name, value) in more.as_object().expect("more") {
            line[name] = value.clone();
        }
        self.send(line);
    }

    fn text(&self) -> String {
        let stage = self.stage.stage();
        stage.wins[0].page.rows[0].value().to_owned()
    }

    fn until(&self, want: &str) {
        let end = Instant::now() + Duration::from_secs(20);
        while self.text() != want {
            assert!(Instant::now() < end, "{:?} is not {want:?}", self.text());
            thread::sleep(Duration::from_millis(5));
        }
    }

    fn over(self) -> (i32, String) {
        let code = self.works.join().expect("it ends well");
        let end = Instant::now() + Duration::from_secs(5);
        loop {
            let all = self.told.lock().expect("the lines").join("\n");
            if all.contains("\"result\"") {
                return (code, all);
            }
            assert!(Instant::now() < end, "no result: {all}");
            thread::sleep(Duration::from_millis(5));
        }
    }
}

const LIVE: &str =
    r#"{"task": {"step": {"kind": "dictate", "arg": "", "text": [], "live": true}}}"#;

#[test]
fn words_are_written_while_they_come_over_the_line() {
    let mut talk = Talk::new();
    talk.send(serde_json::from_str(LIVE).expect("JSON"));
    talk.words("I will come to", json!({}));
    talk.until("Dear Asha,\nI will come");
    talk.words("I will come tomorrow marigold", json!({"paused": true}));
    talk.until("Dear Asha,\nI will come tomorrow marigold");
    talk.words("I will come tomorrow at nine.", json!({"final": true}));
    talk.until("Dear Asha,\nI will come tomorrow at nine.");
    let (code, told) = talk.over();
    assert_eq!(code, 0, "{told}");
    assert!(told.contains("Written."), "{told}");
    for word in ["marigold", "tomorrow", "nine", "Asha"] {
        assert!(!told.contains(word), "it tells what was written: {told}");
    }
}

#[test]
fn a_stop_ends_it_in_the_middle_of_a_phrase() {
    let mut talk = Talk::new();
    talk.send(serde_json::from_str(LIVE).expect("JSON"));
    talk.words("I will come to", json!({}));
    talk.until("Dear Asha,\nI will come");
    let began = Instant::now();
    talk.send(json!({"cmd": "stop"}));
    let (code, told) = talk.over();
    println!("it has stopped after {:?}", began.elapsed());
    assert_eq!(code, 1);
    assert!(told.contains("\"stopped\""), "{told}");
    assert!(began.elapsed() < Duration::from_secs(2));
}
