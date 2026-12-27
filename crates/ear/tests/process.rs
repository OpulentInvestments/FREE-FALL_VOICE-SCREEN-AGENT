//! The whole process that listens, with invented sound, an invented PC and an invented service: what it says for which arguments, and that no sound of
//! a password ever leaves it. By the meaning of `Worker` and `Hints` in the Python tests test_local_ear.py and test_sarvam_ear.py.
#![cfg(windows)]

mod common;
#[path = "../../sound/tests/common/invented.rs"]
mod invented;

use common::{Got, Service, own};
use serde_json::{Value, json};
use std::{
    collections::{HashMap, HashSet},
    io::{self, Write},
    path::{Path, PathBuf},
    sync::{
        Arc, LazyLock, Mutex,
        atomic::{AtomicUsize, Ordering},
        mpsc::{Receiver, Sender, channel},
    },
    thread,
    time::{Duration, Instant},
};
use windows::{
    Win32::{
        Foundation::HANDLE,
        System::Threading::{CreateEventW, ResetEvent, SetEvent},
    },
    core::HSTRING,
};
use xenode_ear::{
    ear::Detector,
    here::{Model, Recogniser, Tools},
    line::small,
    pc, sarvam,
    serve::{Outside, Told, serve},
    server,
};
use xenode_sound::{indic::Read, windows::Kind};
use xenode_theatre::Theatre;

const FRAME: usize = 3200;

type Reads = dyn Fn(&[u8]) -> io::Result<(String, f64)> + Send + Sync;

/// What the PC of one test can do.
#[derive(Clone)]
struct Plan {
    /// None: it has no speech model.
    reads: Option<Arc<Reads>>,
    /// So long the model takes to load.
    late: Duration,
    /// What the recogniser of Windows hears while something is spelled, and while the app sleeps.
    spell: (&'static str, f64),
    call: (&'static str, f64),
    /// Every model that was loaded: with the processor, and the language.
    made: Arc<Mutex<Vec<(bool, String)>>>,
}

impl Default for Plan {
    fn default() -> Plan {
        Plan {
            reads: None,
            late: Duration::ZERO,
            spell: ("", 0.0),
            call: ("", 0.0),
            made: Arc::default(),
        }
    }
}

/// The plans, by the file with the user's own words: that is what a process is told.
static PLANS: LazyLock<Mutex<HashMap<PathBuf, Plan>>> = LazyLock::new(Mutex::default);

struct Pc(Plan, String);

/// It notices a voice a little late, as every detector does.
#[derive(Default)]
struct Voice(u32);

impl Detector for Voice {
    fn speech(&mut self, frame: &[u8], active: bool) -> io::Result<bool> {
        let voice = frame.iter().any(|one| *one != 0);
        self.0 = if voice { self.0 + 1 } else { 0 };
        Ok(self.0 > 1 || active && voice)
    }
    fn reset(&mut self) {
        self.0 = 0;
    }
}

impl Model for Pc {
    fn read(&mut self, pcm: &[u8], _: &[String]) -> io::Result<Read> {
        let (text, sure) = self.0.reads.as_ref().expect("a model")(pcm)?;
        Ok(Read {
            text,
            sure,
            latin: String::new(),
        })
    }
}

impl Recogniser for Pc {
    fn heard(&mut self, kind: Kind, _: &[u8]) -> (String, f64) {
        let (text, sure) = match kind {
            Kind::Call => self.0.call,
            Kind::Spell => self.0.spell,
        };
        (text.to_owned(), sure)
    }
}

impl Tools for Pc {
    fn detector(&self) -> io::Result<Box<dyn Detector>> {
        Ok(Box::new(Voice::default()))
    }
    fn there(&self) -> bool {
        self.0.reads.is_some()
    }
    fn model(&self, slow: bool) -> io::Result<Box<dyn Model>> {
        thread::sleep(self.0.late);
        own(&self.0.made).push((slow, self.1.clone()));
        Ok(Box::new(Pc(self.0.clone(), self.1.clone())))
    }
    fn recogniser(&self) -> Box<dyn Recogniser> {
        Box::new(Pc(self.0.clone(), self.1.clone()))
    }
}

fn invented_pc(told: Told) -> Arc<dyn Tools> {
    let plan = own(&PLANS)[&told.words].clone();
    Arc::new(Pc(plan, told.language))
}

/// The microphone: it gives what the test has fed, and ends when the test lets go of it.
struct Mic(Receiver<Vec<u8>>, Vec<u8>);

impl io::Read for Mic {
    fn read(&mut self, to: &mut [u8]) -> io::Result<usize> {
        if self.1.is_empty() {
            match self.0.recv() {
                Ok(more) => self.1 = more,
                Err(_) => return Ok(0),
            }
        }
        let many = to.len().min(self.1.len());
        to[..many].copy_from_slice(&self.1[..many]);
        self.1.drain(..many);
        Ok(many)
    }
}

#[derive(Clone, Default)]
struct Out(Arc<Mutex<Vec<u8>>>);

impl Write for Out {
    fn write(&mut self, data: &[u8]) -> io::Result<usize> {
        own(&self.0).extend(data);
        Ok(data.len())
    }
    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

impl Out {
    fn events(&self) -> Vec<Value> {
        let text = String::from_utf8(own(&self.0).clone()).expect("text");
        text.lines()
            .map(|line| serde_json::from_str(line).expect("JSON"))
            .collect()
    }

    fn many(&self, name: &str) -> usize {
        let events = self.events();
        events.iter().filter(|one| one["event"] == name).count()
    }

    fn wait(&self, name: &str, many: usize) {
        let end = Instant::now() + Duration::from_secs(10);
        while self.many(name) < many {
            assert!(Instant::now() < end, "no {name}: {:?}", self.events());
            thread::sleep(Duration::from_millis(5));
        }
    }
}

/// One process, as the desk starts it.
struct Life {
    sound: Option<Sender<Vec<u8>>>,
    out: Out,
    runs: Option<thread::JoinHandle<i32>>,
}

/// Nothing of the user is read or written: no folder, no key.
fn alone() -> &'static Path {
    static HOME: LazyLock<PathBuf> = LazyLock::new(|| {
        let home = Path::new(env!("CARGO_TARGET_TMPDIR")).join("ear-home");
        _ = std::fs::remove_dir_all(&home);
        std::fs::create_dir_all(&home).expect("a folder");
        xenode_home::live_in(&home);
        xenode_cloud::keys::invent(&[("ear", "good"), ("sarvam", "good")]);
        home
    });
    &HOME
}

fn words_file() -> PathBuf {
    static COUNT: AtomicUsize = AtomicUsize::new(0);
    let number = COUNT.fetch_add(1, Ordering::SeqCst);
    alone().join(format!("words-{number}.txt"))
}

impl Life {
    fn new(plan: &Plan, sarvam: &str, args: &[&str]) -> Life {
        Life::with(plan, sarvam, args, invented_pc, &words_file())
    }

    fn with(
        plan: &Plan,
        sarvam: &str,
        args: &[&str],
        tools: fn(Told) -> Arc<dyn Tools>,
        words: &Path,
    ) -> Life {
        alone();
        own(&PLANS).insert(words.to_owned(), plan.clone());
        let file = words.to_str().expect("a path");
        let args: Vec<String> = ["0", "--words", file]
            .iter()
            .chain(args)
            .map(|one| (*one).to_owned())
            .collect();
        let outside = Outside {
            world: Arc::new(Theatre::new(Default::default())),
            tools,
            sarvam: sarvam.to_owned(),
            sarvam_times: sarvam::Times::default(),
            server_times: server::Times::default(),
            back: 0.3,
            beat: 0.1,
        };
        let ((sound, comes), out) = (channel(), Out::default());
        let writes = Box::new(out.clone());
        let runs = thread::spawn(move || serve(&args, &outside, Mic(comes, vec![]), writes));
        Life {
            sound: Some(sound),
            out,
            runs: Some(runs),
        }
    }

    fn feed(&self, frame: Vec<u8>) {
        // Nobody may listen any more
        _ = self.sound.as_ref().expect("a microphone").send(frame);
    }

    /// So many tenths of a second of voice (above 0) and of silence (below 0), a little faster than somebody speaks.
    fn say(&self, script: &[i64]) {
        self.out.wait("ready", 1);
        for count in script {
            for n in 0..count.abs() {
                self.feed(match *count > 0 {
                    true => invented::noise(&json!([FRAME, 6000, 7 + n])),
                    false => vec![0; FRAME],
                });
                thread::sleep(Duration::from_millis(12));
            }
        }
    }

    /// The microphone is off. What the process has said, and how it ended.
    fn end(mut self) -> (Vec<Value>, i32) {
        self.sound = None;
        let code = self.runs.take().expect("it runs").join().expect("it ends");
        (self.out.events(), code)
    }
}

fn hears(text: &'static str) -> Plan {
    Plan {
        reads: Some(Arc::new(move |_| Ok((text.to_owned(), 0.9)))),
        ..Plan::default()
    }
}

fn all<'a>(events: &'a [Value], name: &str) -> Vec<&'a Value> {
    events.iter().filter(|one| one["event"] == name).collect()
}

#[test]
fn a_model_that_loads_for_long_says_that_it_is_still_at_it() {
    let plan = Plan {
        late: Duration::from_millis(350),
        ..hears("")
    };
    let life = Life::new(&plan, "", &[]);
    life.say(&[-1]);
    let (events, code) = life.end();
    assert!(all(&events, "loading").len() >= 2, "{events:?}");
    assert_eq!(
        events.last(),
        Some(&json!({"event": "ready"})),
        "{events:?}"
    );
    assert_eq!(code, 0);
}

#[test]
fn it_loads_what_it_was_told() {
    for (args, wanted) in [
        (&[][..], (false, "en")),
        (&["--processor"], (true, "en")),
        (&["--language", "ta"], (false, "ta")),
        (&["--language", "en", "--processor"], (true, "en")),
    ] {
        let plan = hears("Open Notepad");
        let life = Life::new(&plan, "", args);
        life.say(&[-1]);
        life.end();
        assert_eq!(*own(&plan.made), [(wanted.0, wanted.1.to_owned())]);
    }
}

#[test]
fn whatever_goes_wrong_is_told_without_the_words() {
    let broken: [(Arc<Reads>, &str); 2] = [
        (Arc::new(|_| panic!("private words")), "The ear stopped"),
        (
            Arc::new(|_| Err(io::Error::other("The speech model stopped working"))),
            "The speech model stopped working",
        ),
    ];
    for (reads, wanted) in broken {
        let plan = Plan {
            reads: Some(reads),
            ..Plan::default()
        };
        let life = Life::new(&plan, "", &[]);
        life.say(&[6, -9]);
        let (events, _) = life.end();
        let last = events.last().expect("an event");
        assert_eq!(
            (&last["event"], &last["why"]),
            (&json!("error"), &json!("local"))
        );
        let text = last["text"].as_str().expect("a text");
        assert!(
            text.starts_with(wanted) && !text.contains("private"),
            "{text}"
        );
    }
}

#[test]
fn a_missing_model_is_told_in_plain_words() {
    if std::env::var_os("XENODE_PARTS").is_some() {
        return; // somebody has named one
    }
    let life = Life::with(&Plan::default(), "", &[], pc::tools, &words_file());
    let (events, code) = life.end();
    let rest: Vec<_> = events
        .iter()
        .filter(|one| one["event"] != "loading")
        .collect();
    let told = json!({"event": "error", "why": "local", "text": "The speech model is missing on this PC."});
    assert_eq!((rest, code), (vec![&told], 0));
}

#[test]
fn a_code_read_out_arrives() {
    let life = Life::new(&hears("482 913."), "", &[]);
    life.say(&[6, -9]);
    let (events, _) = life.end();
    let finals = all(&events, "final");
    assert_eq!(finals.len(), 1);
    assert_eq!(finals[0]["text"], "482 913.");
    assert!(finals[0]["ms"].as_i64().is_some_and(|ms| ms >= 0));
}

#[test]
fn the_length_of_the_pause_comes_with_the_start() {
    for (args, many) in [(&[][..], 2), (&["--pause", "2"], 1)] {
        let life = Life::new(&hears("Open Paint tomorrow."), "", args);
        life.say(&[6, -9, 6, -25]);
        let (events, _) = life.end();
        assert_eq!(all(&events, "final").len(), many, "{args:?}");
    }
}

#[test]
fn seconds_that_are_paid_are_counted_and_own_words_are_the_only_hints() {
    let service = Service::new("sarvam", &json!({"words": "Tell her that I come."}));
    let way = format!("ws://127.0.0.1:{}/?", service.port);
    let words = words_file();
    std::fs::write(&words, "Meera\nThirumalai\n").expect("written");
    let args = ["--server", "sarvam", "--auto", "--called", "Nova"];
    let life = Life::with(&Plan::default(), &way, &args, invented_pc, &words);
    life.say(&[8, -14]);
    life.out.wait("final", 1);
    let (events, _) = life.end();
    assert_eq!(all(&events, "final")[0]["text"], "Tell her that I come.");
    let paid: f64 = all(&events, "usage")
        .iter()
        .map(|one| one["meters"]["speech"].as_f64().expect("seconds"))
        .sum();
    let sent: usize = service
        .raw()
        .iter()
        .map(|one| match one {
            Got::Sound(sound) => sound.len(),
            Got::Text(_) => 0,
        })
        .sum();
    assert!(
        (paid - sent as f64 / 16000.0).abs() < 0.011,
        "{paid} {sent}"
    );
    let [path, key] = service.heads().remove(0);
    assert_eq!(key, "good");
    assert!(path.contains("language_code=auto"), "{path}");
    let terms = "keyterms=%5B%22Thirumalai%22%2C+%22Meera%22%5D";
    assert!(path.contains(terms) && !path.contains("Nova"), "{path}");
    service.goes();
}

#[test]
fn a_shorter_way_is_remembered() {
    let service = Service::new("server", &json!({"hello": r#"{"address": "127.0.0.1"}"#}));
    let server = format!("http://127.0.0.1:{}", service.port);
    let life = Life::new(&Plan::default(), "", &["--server", &server]);
    life.say(&[8, -9]);
    life.out.wait("final", 1);
    life.end();
    let kept = std::fs::read_to_string(alone().join("ear.json")).expect("a file");
    let kept: Value = serde_json::from_str(&kept).expect("JSON");
    assert_eq!(kept, json!({server: "127.0.0.1"}));
    service.goes();
}

#[test]
fn without_a_key_it_says_so_or_listens_by_itself() {
    let args = ["--server", xenode_cloud::office::NAME];
    let life = Life::new(&Plan::default(), "", &args);
    let (events, _) = life.end();
    let text = events.last().expect("an event")["text"].clone();
    assert!(
        text.as_str().is_some_and(|text| text.contains("page Plan")),
        "{text}"
    );
    let life = Life::new(&hears("Open Paint."), "", &args);
    life.say(&[6, -9]);
    let (events, _) = life.end();
    assert_eq!(all(&events, "final").len(), 1);
}

/// A sign as the desk gives it.
struct Sign(HANDLE, String, bool);

impl Sign {
    fn new(name: &str) -> Sign {
        let name = format!("Local\\xenode-test-{}-{name}", std::process::id());
        // SAFETY: the name lives until the call is over. The handle lives as long as this process.
        let event = unsafe { CreateEventW(None, true, false, &HSTRING::from(name.as_str())) };
        Sign(event.expect("a sign"), name, false)
    }

    fn show(&mut self, up: bool) {
        self.2 = up;
        // SAFETY: the handle is open.
        let done = unsafe {
            if up {
                SetEvent(self.0)
            } else {
                ResetEvent(self.0)
            }
        };
        done.expect("a sign");
    }
}

struct Dice(u64);

impl Dice {
    fn roll(&mut self, many: u64) -> u64 {
        self.0 = self
            .0
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1_442_695_040_888_963_407);
        (self.0 >> 33) % many
    }
}

/// The user speaks and pauses, passwords and codes are asked for and are not any more, at any moment, also in the middle of a word. Whatever was
/// said while one was asked for must never be in what the service gets.
#[test]
fn no_sound_of_a_password_leaves_this_pc() {
    let (mut secrets, mut others) = (0, 0);
    for (n, who) in ["sarvam", "server", "sarvam", "server"]
        .into_iter()
        .enumerate()
    {
        // The one with a model reads everything by itself, the other one asks the recogniser of Windows
        let plan = Plan {
            spell: ("tango seven", 0.9),
            call: if n < 2 { ("hey ada", 0.9) } else { ("", 0.0) },
            ..if n == 2 {
                hears("tango seven")
            } else {
                Plan::default()
            }
        };
        let hello =
            json!({"live": "on the way", "hello": r#"{"event": "session.begin", "address": ""}"#});
        let service = Service::new(who, &hello);
        let way = format!("ws://127.0.0.1:{}/?", service.port);
        let server = match who {
            "sarvam" => who.to_owned(),
            _ => format!("http://127.0.0.1:{}", service.port),
        };
        let (mut here, mut asked) = (
            Sign::new(&format!("here{n}")),
            Sign::new(&format!("asked{n}")),
        );
        let (one, two) = (here.1.clone(), asked.1.clone());
        let args = ["--server", &server, "--here", &one, "--asked", &two];
        let life = Life::new(&plan, &way, &args);
        life.out.wait("ready", 1);
        let (mut dice, mut said) = (Dice(41 + n as u64), HashMap::<Vec<u8>, bool>::new());
        let (mut voice, mut left) = (false, 1);
        for k in 0..700 {
            left -= 1;
            if left == 0 {
                voice = !voice;
                left = if voice {
                    2 + dice.roll(14)
                } else {
                    1 + dice.roll(9)
                };
            }
            if dice.roll(9) == 0 {
                // Everything that was fed is heard with the signs that were up then
                thread::sleep(Duration::from_millis(30));
                match dice.roll(4) {
                    0 => here.show(!here.2),
                    1 => asked.show(!asked.2),
                    _ => {
                        let up = !(here.2 && asked.2);
                        here.show(up);
                        asked.show(up);
                    }
                }
            }
            let mut frame = vec![0; FRAME];
            if voice {
                frame = invented::noise(&json!([FRAME, 6000, 100_000 * (n + 1) + k]));
                said.insert(small(&frame), here.2 && asked.2);
            }
            life.feed(frame);
            thread::sleep(Duration::from_millis(4));
        }
        let (events, _) = life.end();
        assert!(all(&events, "error").is_empty(), "{events:?}");
        let mut there = HashSet::new();
        for one in service.raw() {
            match one {
                Got::Text(text) => assert!(!text.contains("tango"), "{text}"),
                Got::Sound(sound) => {
                    let sound = &sound[if who == "server" { 4 } else { 0 }..];
                    assert_eq!(sound.len() % (FRAME / 2), 0, "whole frames");
                    there.extend(sound.chunks(FRAME / 2).map(<[u8]>::to_vec));
                }
            }
        }
        for (sound, secret) in &said {
            if *secret {
                secrets += 1;
                assert!(!there.contains(sound), "{who} {n}: a password was sent");
            } else {
                others += usize::from(there.contains(sound));
            }
        }
        for [path, _] in service.heads() {
            assert!(!path.contains("tango"));
        }
        service.goes();
    }
    println!("{secrets} secret pieces of sound stayed here, {others} others were sent");
    assert!(secrets > 200 && others > 200, "{secrets} {others}");
}
