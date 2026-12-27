//! What the recorded pieces cannot show, as there every look takes no time and the names on the screen are always known: the rest of `Ears`, `Hints`
//! and `Noise` in the Python test test_local_ear.py, and `Beginning` in test_far_ear.py.
#![cfg(windows)]

use serde_json::Value;
use std::{
    io,
    path::{Path, PathBuf},
    sync::{
        Arc, Mutex,
        atomic::{AtomicU64, AtomicUsize, Ordering},
    },
    thread,
    time::{Duration, Instant},
};
use xenode_ear::{
    ear::{Detector, Ear, Heard, Job, Names, Ways},
    here::Tools,
    pc,
    phrase::{FRAME, PAUSE},
    serve::Told,
};
use xenode_mind::{called::Called, launcher::Apps};
use xenode_sound::{
    indic::{Indic, own_words},
    silero::Silero,
};

struct Voice;

impl Detector for Voice {
    fn speech(&mut self, frame: &[u8], _: bool) -> io::Result<bool> {
        Ok(frame.iter().any(|one| *one != 0))
    }
    fn reset(&mut self) {}
}

struct Stage {
    ear: Arc<Ear>,
    events: Arc<Mutex<Vec<Value>>>,
    clock: Arc<AtomicU64>,
}

fn passes(clock: &AtomicU64, ms: u64) {
    clock.fetch_add(ms, Ordering::SeqCst);
}

impl Stage {
    fn new(detector: Box<dyn Detector>, names: Option<Names>) -> Stage {
        let (events, clock) = (
            Arc::<Mutex<Vec<Value>>>::default(),
            Arc::new(AtomicU64::new(1_000_000)),
        );
        let (tells, now) = (events.clone(), clock.clone());
        let ear = Ear::new(Ways {
            detector,
            notify: Arc::new(move |event| tells.lock().expect("events").push(event)),
            names,
            pause: PAUSE,
            far: None,
            owned: Arc::new(|| false),
            secret: Arc::new(|| false),
            called: Called::new(""),
            apps: Arc::new(|| Arc::new(Apps::new(Vec::<(String, String)>::new()))),
            clock: Arc::new(move || now.load(Ordering::SeqCst) as f64 / 1000.0),
        });
        Stage { ear, events, clock }
    }

    fn feed(&self, voice: bool, many: usize) {
        for _ in 0..many {
            passes(&self.clock, 100);
            let frame = vec![u8::from(voice) * 16; FRAME];
            self.ear.feed(&frame).expect("sound");
        }
    }

    fn rest(&self) {
        while !self.ear.rests_now() {
            thread::sleep(Duration::from_micros(200));
        }
    }

    fn work(
        &self,
        mut write: impl FnMut(&Job) -> io::Result<Heard> + Send + 'static,
    ) -> thread::JoinHandle<()> {
        let ear = self.ear.clone();
        thread::spawn(move || ear.work(&mut write).expect("it works"))
    }

    fn finals(&self) -> Vec<String> {
        let events = self.events.lock().expect("events");
        let finals = events.iter().filter(|one| one["event"] == "final");
        finals
            .map(|one| one["text"].as_str().expect("words").to_owned())
            .collect()
    }
}

fn words(text: &str) -> Heard {
    Heard {
        text: text.to_owned(),
        sure: 0.9,
        ..Heard::default()
    }
}

#[test]
fn two_commands_in_a_row_keep_their_order_when_writing_is_slow() {
    let stage = Stage::new(Box::new(Voice), None);
    for _ in 0..2 {
        stage.feed(true, 6);
        stage.feed(false, PAUSE);
    }
    // All the sound is there before anybody writes
    let mut answers = ["one", "two"].iter();
    let worker = stage.work(move |_| {
        thread::sleep(Duration::from_millis(50));
        Ok(words(answers.next().unwrap_or(&"more")))
    });
    stage.rest();
    stage.ear.close();
    worker.join().expect("it ends");
    assert_eq!(stage.finals(), ["one", "two"]);
}

#[test]
fn a_page_that_tells_its_names_only_when_asked_twice() {
    let asked = Arc::new(AtomicUsize::new(0));
    let count = asked.clone();
    let names: Names = Arc::new(move || {
        let all = ["Guest profile", "Asha Rao", "Noor"].map(str::to_owned);
        let many = if count.fetch_add(1, Ordering::SeqCst) == 0 {
            1
        } else {
            3
        };
        all[..many].to_vec()
    });
    let stage = Stage::new(Box::new(Voice), Some(names));
    let seen = Arc::new(Mutex::new(vec![]));
    let notes = seen.clone();
    let worker = stage.work(move |job| {
        *notes.lock().expect("names") = job.names.to_vec();
        Ok(words("Open Paint."))
    });
    stage.feed(true, 6);
    let end = Instant::now() + Duration::from_secs(5);
    while asked.load(Ordering::SeqCst) < 2 && Instant::now() < end {
        thread::sleep(Duration::from_millis(5));
    }
    thread::sleep(Duration::from_millis(30));
    stage.feed(false, PAUSE);
    stage.rest();
    stage.ear.close();
    worker.join().expect("it ends");
    let seen = seen.lock().expect("names");
    assert!(seen.contains(&"Noor".to_owned()), "{seen:?}");
}

/// What is read while somebody talks on must not keep the end of the phrase waiting.
#[test]
fn a_slow_ear_looks_less_often() {
    for (took, wanted) in [(0, 5), (190, 6), (990, 30)] {
        let stage = Stage::new(Box::new(Voice), None);
        let (looks, clock) = (Arc::new(Mutex::new(vec![])), stage.clock.clone());
        let notes = looks.clone();
        let worker = stage.work(move |job| {
            notes.lock().expect("looks").push(job.sound.len() / FRAME);
            passes(&clock, took);
            Ok(words("Please tell her"))
        });
        for _ in 0..90 {
            stage.feed(true, 1);
            stage.rest();
        }
        stage.ear.close();
        worker.join().expect("it ends");
        let looks = looks.lock().expect("looks");
        assert_eq!(looks[2] - looks[1], wanted, "{took} ms: {looks:?}");
    }
}

#[test]
fn own_words_count_from_the_next_phrase_on() {
    let file = Path::new(env!("CARGO_TARGET_TMPDIR")).join("some-own-words.txt");
    _ = std::fs::remove_file(&file);
    assert!(own_words(&file).is_empty());
    assert!(own_words(Path::new("")).is_empty());
    std::fs::write(&file, "Kaveen\n\nAsha Rao\n").expect("written");
    assert_eq!(own_words(&file), ["Kaveen", "Asha Rao"]);
    let many: Vec<String> = (0..90).map(|n| format!("word{n}")).collect();
    std::fs::write(&file, many.join("\n")).expect("written");
    let found = own_words(&file);
    assert_eq!(found.last().map(String::as_str), Some("word89"));
    assert!(found.len() <= 60);
    std::fs::write(&file, b"\xff\xfe\x00").expect("written");
    assert!(own_words(&file).is_empty());
}

/// The recogniser of Windows is told both names when it starts: later it would be too late.
#[test]
fn its_other_name_is_known_when_the_recogniser_starts() {
    let rules =
        xenode_sound::windows::rules(&Called::new("Leo"), xenode_sound::windows::Kind::Call);
    let all = format!("{rules:?}").to_lowercase();
    assert!(all.contains("\"leo\"") && all.contains("wake up"), "{all}");
}

/// A room without a voice: a fan, hiss, mains hum, typing, a door, a squeaking chair, a phone that rings.
fn room(seconds: usize) -> Vec<u8> {
    let (mut x, mut low, mut out) = (7_u64, 0.0_f64, vec![]);
    let mut chance = || {
        // Four dice together are nearly the bell curve
        let mut sum = 0.0;
        for _ in 0..4 {
            x = x
                .wrapping_mul(6_364_136_223_846_793_005)
                .wrapping_add(1_442_695_040_888_963_407);
            sum += (x >> 33) as f64 / f64::from(1_u32 << 31) - 0.5;
        }
        sum * 1.732
    };
    let tone = |rate: f64, t: f64| (std::f64::consts::TAU * rate * t).sin();
    for n in 0..seconds * 16000 {
        let (t, white) = (n as f64 / 16000.0, chance());
        low = 0.985 * low + white;
        let mut value = 60.0 * low + 90.0 * white + 150.0 * tone(50.0, t);
        value += match (t / 10.0) as usize % 6 {
            1 if n % 2300 < 90 => 9000.0 * (-((n % 2300) as f64) / 18.0).exp() * white,
            2 => 350.0 * low,
            3 if n % 48000 < 3000 => {
                14000.0 * (-((n % 48000) as f64) / 700.0).exp() * tone(85.0, t)
            }
            4 if n % 32000 < 5000 => 5000.0 * tone(900.0 + 400.0 * (9.0 * t).sin(), t),
            5 if n % 32000 < 16000 => {
                4000.0
                    * tone(
                        if (t * 20.0) as usize % 2 == 1 {
                            440.0
                        } else {
                            480.0
                        },
                        t,
                    )
            }
            _ => 0.0,
        };
        out.extend((value.clamp(-32768.0, 32767.0) as i16).to_le_bytes());
    }
    out
}

/// With the real Silero and the real speech model, which lie in the folder `XENODE_PARTS`: 1.4 GB. So it runs only when it is asked for.
#[test]
#[ignore = "it loads the speech model"]
fn two_minutes_of_noise_are_no_command() {
    let told = Told {
        language: "en".into(),
        called: Called::new(""),
        words: PathBuf::new(),
        asked: Arc::new(|| false),
        apps: Arc::new(Vec::new),
    };
    // As in the process: the model is loaded first
    let names = ["Asha Rao", "Settings", "Library"].map(str::to_owned);
    let mut model = Indic::new(false, "en").expect("the speech model");
    let sound = room(60);
    for at in 0..12 {
        let pcm = &sound[at * 5 * 32000..][..2 * 32000];
        let found = model.read(pcm, &names).expect("an answer");
        assert_eq!(
            (found.text.as_str(), found.sure),
            ("", 0.0),
            "second {}",
            5 * at
        );
    }
    drop(model);
    let tools: Arc<dyn Tools> = pc::tools(told);
    let mut model = tools.model(false).expect("the speech model");
    let shown = names.clone();
    let stage = Stage::new(
        Box::new(Silero::new().expect("Silero")),
        Some(Arc::new(move || shown.to_vec())),
    );
    let looks = Arc::new(AtomicUsize::new(0));
    let count = looks.clone();
    let worker = stage.work(move |job| {
        count.fetch_add(1, Ordering::SeqCst);
        Ok(model.read(job.sound, job.names)?.into())
    });
    for frame in room(120).chunks(FRAME) {
        passes(&stage.clock, 100);
        stage.ear.feed(frame).expect("sound");
        stage.rest();
    }
    stage.ear.close();
    worker.join().expect("it ends");
    println!("the model was asked {} times", looks.load(Ordering::SeqCst));
    assert!(stage.finals().is_empty(), "{:?}", stage.finals());
}
