//! Which phrases are found in the sound, when they are read, and what is told: the same as in the Python app after each step of each piece.
//! See migration/hear.py.
#![cfg(windows)]

use serde_json::{Value, json};
use std::{
    io,
    path::Path,
    sync::{
        Arc, Condvar, Mutex,
        atomic::{AtomicBool, AtomicU64, Ordering},
    },
    thread,
    time::Duration,
};
use xenode_ear::{
    ear::{Detector, Ear, Heard, Job, Stream, Ways},
    phrase::{FRAME, PAUSE},
};
use xenode_mind::{called::Called, launcher::Apps};

type Log = Arc<Mutex<Vec<Value>>>;

struct Voice;

impl Detector for Voice {
    fn speech(&mut self, frame: &[u8], _: bool) -> io::Result<bool> {
        Ok(frame.iter().any(|one| *one != 0))
    }
    fn reset(&mut self) {}
}

/// What the server says on the way, and whether it lets the finished words come.
#[derive(Default)]
struct Says {
    words: Mutex<String>,
    stuck: AtomicBool,
}

struct Far {
    log: Log,
    settles: bool,
    says: Arc<Says>,
}

impl Stream for Far {
    fn settles(&self) -> bool {
        self.settles
    }
    fn begin(&mut self, sound: &[u8]) {
        put(&self.log, json!(["begin", sound.len() / FRAME]));
    }
    fn more(&mut self, frame: &[u8]) {
        assert_eq!(frame.len(), FRAME);
        put(&self.log, json!(["more"]));
    }
    fn so_far(&self) -> String {
        self.says.words.lock().expect("words").clone()
    }
    fn settle(&mut self) -> bool {
        let lets = !self.says.stuck.load(Ordering::SeqCst);
        put(&self.log, json!(["settle", lets]));
        lets
    }
}

fn put(log: &Log, line: Value) {
    log.lock().expect("the log").push(line);
}

/// Who writes down words: it waits for an answer, or has them all already.
#[derive(Default)]
struct Writer {
    waits: bool,
    answer: Option<Value>,
    all: Vec<Value>,
    over: bool,
}

struct Stage {
    ear: Arc<Ear>,
    log: Log,
    says: Arc<Says>,
    mine: Arc<AtomicBool>,
    clock: Arc<AtomicU64>,
    /// So often the names on the screen were asked for. That happens in a thread of its own.
    looked: Arc<AtomicU64>,
    writer: Arc<(Mutex<Writer>, Condvar)>,
    worker: thread::JoinHandle<()>,
}

fn tone(level: i64) -> Vec<u8> {
    let sound = (0..1600).map(|n| (if n / 40 % 2 == 1 { level } else { -level }) as i16);
    sound.flat_map(i16::to_le_bytes).collect()
}

impl Stage {
    fn new(about: &Value) -> Stage {
        let (log, says) = (Log::default(), Arc::new(Says::default()));
        let clock = Arc::new(AtomicU64::new(1000f64.to_bits()));
        let mine = Arc::new(AtomicBool::new(false));
        let names: Vec<String> = serde_json::from_value(about["names"].clone()).unwrap_or_default();
        let start = [
            ("paint", "paint-id"),
            ("spotify", "spotify-id"),
            ("youtube music", "ytm-id"),
        ];
        let apps = Apps::new(start.map(|(name, id)| (name.to_owned(), id.to_owned())));
        let apps = Arc::new(apps);
        let looked = Arc::new(AtomicU64::new(0));
        let looks = looked.clone();
        let (tells, own, now) = (log.clone(), mine.clone(), clock.clone());
        let ear = Ear::new(Ways {
            detector: Box::new(Voice),
            notify: Arc::new(move |event: Value| {
                let mut more = event.as_object().expect("an event").clone();
                let name = more.shift_remove("event");
                put(&tells, json!([name, more]));
            }),
            names: Some(Arc::new(move || {
                looks.fetch_add(1, Ordering::SeqCst);
                names.clone()
            })),
            pause: about["pause"].as_u64().map_or(PAUSE, |many| many as usize),
            far: about["far"].is_string().then(|| {
                Box::new(Far {
                    log: log.clone(),
                    settles: about["far"] == "settles",
                    says: says.clone(),
                }) as _
            }),
            owned: Arc::new(move || own.swap(false, Ordering::SeqCst)),
            secret: Arc::new(|| false),
            called: Called::new(about["called"].as_str().unwrap_or("Ada")),
            apps: Arc::new(move || apps.clone()),
            clock: Arc::new(move || f64::from_bits(now.load(Ordering::SeqCst))),
        });
        let writer = Arc::new((Mutex::new(Writer::default()), Condvar::new()));
        let (works, writes, reads) = (ear.clone(), writer.clone(), log.clone());
        let far = about["far"].is_string();
        let worker = thread::spawn(move || {
            let mut write = |job: &Job| {
                let line = json!([
                    "reads",
                    job.sound.len() / FRAME,
                    job.names,
                    job.rank,
                    far && job.apart
                ]);
                put(&reads, line);
                let mut writer = writes.0.lock().expect("a writer");
                let answer = if writer.all.is_empty() {
                    writer.waits = true;
                    while writer.answer.is_none() && !writer.over {
                        writer = writes.1.wait(writer).expect("a writer");
                    }
                    writer
                        .answer
                        .take()
                        .unwrap_or(json!({"text": "", "sure": 0.0}))
                } else {
                    let one = match writer.all.len() {
                        1 => writer.all[0].clone(),
                        _ => writer.all.remove(0),
                    };
                    json!({"text": one[0], "sure": one[1]})
                };
                let text = |name: &str| answer[name].as_str().unwrap_or("").to_owned();
                Ok(Heard {
                    text: text("text"),
                    sure: answer["sure"].as_f64().expect("how sure"),
                    latin: text("latin"),
                    excuse: text("excuse"),
                })
            };
            works.work(&mut write).expect("it works");
        });
        Stage {
            ear,
            log,
            says,
            mine,
            clock,
            looked,
            writer,
            worker,
        }
    }

    fn passes(&self, seconds: f64) {
        let now = f64::from_bits(self.clock.load(Ordering::SeqCst)) + seconds;
        self.clock.store(now.to_bits(), Ordering::SeqCst);
    }

    /// Wait until the ear does nothing any more, or waits for words.
    fn quiet(&self) {
        while !(self.writer.0.lock().expect("a writer").waits || self.ear.rests_now()) {
            thread::sleep(Duration::from_micros(50));
        }
    }

    fn act(&self, step: &Value) -> Vec<Value> {
        self.log.lock().expect("the log").clear();
        if let Some(level) = step.as_i64() {
            self.passes(0.1);
            let before = self.looked.load(Ordering::SeqCst);
            self.ear.feed(&tone(level)).expect("sound");
            if self
                .log
                .lock()
                .expect("the log")
                .contains(&json!(["hearing", {}]))
            {
                // In Python they are there at once
                while self.looked.load(Ordering::SeqCst) == before {
                    thread::sleep(Duration::from_micros(50));
                }
                thread::sleep(Duration::from_millis(2));
            }
        } else {
            let one = &step[1];
            match step[0].as_str().expect("a name") {
                "answer" => {
                    let mut writer = self.writer.0.lock().expect("a writer");
                    if writer.waits {
                        (writer.waits, writer.answer) = (false, Some(one.clone()));
                        self.writer.1.notify_all();
                    }
                }
                "answers" => {
                    let all = one.as_array().expect("answers").clone();
                    self.writer.0.lock().expect("a writer").all = all;
                }
                "so far" => {
                    let text = one.as_str().expect("words").to_owned();
                    *self.says.words.lock().expect("words") = text;
                }
                "settles" => self.says.stuck.store(one == false, Ordering::SeqCst),
                "mine" => self.mine.store(true, Ordering::SeqCst),
                "passes" => self.passes(one.as_f64().expect("seconds")),
                "close" => self.ear.close(),
                other => panic!("nobody knows {other}"),
            }
        }
        self.quiet();
        self.log.lock().expect("the log").clone()
    }

    fn end(self) {
        self.ear.close();
        self.writer.0.lock().expect("a writer").over = true;
        self.writer.1.notify_all();
        self.worker.join().expect("it ends");
    }
}

fn pieces() -> Vec<Value> {
    let own = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../migration/fixtures");
    let folder = std::env::var("XENODE_FIXTURES").map_or(own, Into::into);
    let text = std::fs::read_to_string(folder.join("phrases.json")).expect("the pieces");
    serde_json::from_str(&text).expect("the pieces")
}

#[test]
fn every_phrase_is_found_like_in_python() {
    let (all, mut wrong, mut steps) = (pieces(), vec![], 0);
    for piece in &all {
        let stage = Stage::new(&piece["about"]);
        for (n, step) in piece["steps"].as_array().expect("steps").iter().enumerate() {
            steps += 1;
            let (mine, theirs) = (stage.act(step), &piece["log"][n.to_string()]);
            let theirs = theirs.as_array().cloned().unwrap_or_default();
            if mine != theirs {
                wrong.push(format!(
                    "{} {}, step {n} {step}\n  Python {}\n  Rust   {}",
                    piece["title"],
                    piece["about"],
                    json!(theirs),
                    json!(mine)
                ));
                break; // what comes after it follows from that
            }
        }
        stage.end();
    }
    println!("{} pieces, {steps} steps", all.len());
    let some: Vec<&str> = wrong.iter().take(12).map(String::as_str).collect();
    assert!(
        wrong.is_empty(),
        "{} of {} are not the same\n\n{}",
        wrong.len(),
        all.len(),
        some.join("\n\n")
    );
}
