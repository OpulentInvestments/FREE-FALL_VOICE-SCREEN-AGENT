//! What goes to a speech service and what does not, and what is made of its answers: the scenes of migration/listening.py, played by the live Python
//! classes (migration/listen.py) and here, against the same invented service. After each step both have sent the same, told the same and asked this
//! PC for the same. By the meaning of tests/benchmark/test_sarvam_ear.py and test_far_ear.py.
#![cfg(windows)]

mod common;
#[path = "../../sound/tests/common/invented.rs"]
mod invented;

use common::{Service, many, own};
use serde_json::{Map, Value, json};
use std::{
    collections::HashMap,
    io,
    path::Path,
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, AtomicU64, AtomicUsize, Ordering},
    },
    thread,
    time::Duration,
};
use xenode_ear::{
    away::{self, BACK, Far, Sender},
    ear::{Detector, Ear, Heard, Job, Stream, Ways},
    here::{Model, Near, Recogniser, Tools},
    line::Line,
    phrase::PAUSE,
    sarvam::{self, Sarvam, Whose},
    server::{self, Server},
};
use xenode_mind::{called::Called, launcher::Apps};
use xenode_sound::{indic::Read, windows::Kind};

type Log = Arc<Mutex<Vec<Value>>>;
type Sign = Arc<AtomicBool>;

/// This PC: what it can do by itself is invented.
struct Pc {
    log: Log,
    near: Value,
    answers: Arc<Mutex<Map<String, Value>>>,
    language: String,
    asked: Sign,
}

struct Pretend(Log, Value, Sign);

impl Model for Pretend {
    fn read(&mut self, pcm: &[u8], names: &[String]) -> io::Result<Read> {
        let asked = self.2.load(Ordering::SeqCst);
        own(&self.0).push(json!(["whole", pcm.len(), names, "own words", asked]));
        let text = |name: &str| self.1[name].as_str().unwrap_or("").to_owned();
        Ok(Read {
            text: text("whole"),
            sure: 0.9,
            latin: text("latin"),
        })
    }
}

struct Few(Log, Arc<Mutex<Map<String, Value>>>);

impl Recogniser for Few {
    fn heard(&mut self, kind: Kind, pcm: &[u8]) -> (String, f64) {
        let name = if kind == Kind::Call { "call" } else { "spell" };
        own(&self.0).push(json!([name, pcm.len()]));
        let all = own(&self.1);
        let Some(one) = all.get(name) else {
            return Default::default();
        };
        let words = one[0].as_str().expect("words").to_owned();
        (words, one[1].as_f64().expect("how sure"))
    }
}

struct Voice;

impl Detector for Voice {
    fn speech(&mut self, frame: &[u8], _: bool) -> io::Result<bool> {
        Ok(frame.iter().any(|one| *one != 0))
    }
    fn reset(&mut self) {}
}

impl Tools for Pc {
    fn detector(&self) -> io::Result<Box<dyn Detector>> {
        Ok(Box::new(Voice))
    }
    fn there(&self) -> bool {
        self.near["model"].is_string()
    }
    fn model(&self, slow: bool) -> io::Result<Box<dyn Model>> {
        own(&self.log).push(json!(["model", slow, self.language]));
        let kind = &self.near["model"];
        if kind == "broken" || kind == "slow" && !slow {
            return Err(io::Error::other("The speech model could not be loaded"));
        }
        Ok(Box::new(Pretend(
            self.log.clone(),
            self.near.clone(),
            self.asked.clone(),
        )))
    }
    fn recogniser(&self) -> Box<dyn Recogniser> {
        own(&self.log).push(json!(["recogniser"]));
        Box::new(Few(self.log.clone(), self.answers.clone()))
    }
}

struct Stage {
    scene: Value,
    service: Service,
    line: Arc<dyn Line>,
    both: Option<(Far, Sender)>,
    here: Sign,
    asked: Sign,
    pc: Log,
    told: Log,
    answers: Arc<Mutex<Map<String, Value>>>,
    kept: Log,
    sounds: HashMap<String, Vec<Vec<u8>>>,
    last: String,
}

fn seconds(value: &Value, usual: f64) -> f64 {
    value.as_f64().unwrap_or(usual)
}

impl Stage {
    fn new(scene: &Value) -> Stage {
        let (who, times, near) = (
            scene["who"].as_str().expect("who"),
            &scene["times"],
            &scene["near"],
        );
        let service = Service::new(who, &scene["says"]);
        let code = scene["code"].as_str().unwrap_or("ta").to_owned();
        let words: Vec<String> = serde_json::from_value(scene["words"].clone()).unwrap_or_default();
        let tries = |n: usize, usual| seconds(&times["tries"][n], usual);
        let kept = Log::default();
        let line: Arc<dyn Line> = if who == "server" {
            let keeps = kept.clone();
            Arc::new(Server::new(server::Setup {
                server: format!("http://127.0.0.1:{}", service.port),
                key: "good".into(),
                address: scene["address"].as_str().unwrap_or("").into(),
                keep: Box::new(move |address| own(&keeps).push(address.into())),
                times: server::Times {
                    slow: seconds(&times["slow"], server::SLOW),
                    tries: (tries(0, 0.3), tries(1, 8.0)),
                },
            }))
        } else {
            let hints = words.clone();
            Arc::new(Sarvam::new(sarvam::Setup {
                whose: if who == "plan" {
                    Whose::Plan
                } else {
                    Whose::Own
                },
                key: "good".into(),
                code: code.clone(),
                hints: Box::new(move || hints.clone()),
                way: format!("ws://127.0.0.1:{}/speech?", service.port),
                times: sarvam::Times {
                    slow: seconds(&times["slow"], sarvam::SLOW),
                    tries: (tries(0, 0.3), tries(1, 8.0), tries(2, 60.0)),
                    ..sarvam::Times::default()
                },
            }))
        };
        static COUNT: AtomicUsize = AtomicUsize::new(0);
        let number = COUNT.fetch_add(1, Ordering::SeqCst);
        let file = Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("own-words-{number}.txt"));
        std::fs::write(&file, words.join("\n")).expect("written");
        let mut answers = Map::new();
        for name in ["call", "spell"] {
            if near[name].is_array() {
                answers.insert(name.into(), near[name].clone());
            }
        }
        let answers = Arc::new(Mutex::new(answers));
        let (here, asked, pc, told) = (
            Sign::default(),
            Sign::default(),
            Log::default(),
            Log::default(),
        );
        let tools = Pc {
            log: pc.clone(),
            near: near.clone(),
            answers: answers.clone(),
            language: code.clone(),
            asked: asked.clone(),
        };
        let (up, secret, tells) = (here.clone(), asked.clone(), told.clone());
        let both = Far::new(away::Setup {
            line: line.clone(),
            near: Near::new(Arc::new(tools)),
            language: code,
            words: file,
            apps: Box::new(Vec::new),
            here: Arc::new(move || up.load(Ordering::SeqCst)),
            asked: Arc::new(move || secret.load(Ordering::SeqCst)),
            tell: Box::new(move |text| own(&tells).push(text.into())),
            back: seconds(&times["back"], BACK),
        });
        Stage {
            scene: scene.clone(),
            service,
            line,
            both: Some(both),
            here,
            asked,
            pc,
            told,
            answers,
            kept,
            sounds: HashMap::new(),
            last: String::new(),
        }
    }

    fn frames(&mut self, name: &Value) -> Vec<Vec<u8>> {
        let name = name.as_str().expect("a sound");
        if let Some(there) = self.sounds.get(name) {
            return there.clone();
        }
        let all = self.scene["sounds"].as_object().expect("sounds");
        let number = all.keys().position(|one| one == name).expect("a sound") + 1;
        let size = (all[name][0].as_f64().expect("seconds") * 32000.0) as usize;
        let pcm = invented::noise(&json!([size, all[name][1], number]));
        let frames: Vec<Vec<u8>> = pcm.chunks(3200).map(<[u8]>::to_vec).collect();
        self.sounds.insert(name.to_owned(), frames.clone());
        frames
    }

    /// The whole ear. See `hear` in migration/listen.py.
    fn hear(&mut self, script: &Value, about: &Value, theirs: &Value) -> Value {
        let (mut far, sender) = self.both.take().expect("an ear");
        let (events, clock) = (Log::default(), Arc::new(AtomicU64::new(1000f64.to_bits())));
        let (tells, now) = (events.clone(), clock.clone());
        let ear = Ear::new(Ways {
            detector: Box::new(Voice),
            notify: Arc::new(move |event: Value| {
                let mut more = event.as_object().expect("an event").clone();
                let name = more.shift_remove("event");
                own(&tells).push(json!([name, more]));
            }),
            names: None,
            pause: about["pause"].as_u64().map_or(PAUSE, |many| many as usize),
            far: Some(Box::new(sender)),
            owned: Arc::new(|| false),
            secret: Arc::new(|| false),
            called: Called::new("Ada"),
            apps: Arc::new(|| Arc::new(Apps::new(Vec::<(String, String)>::new()))),
            clock: Arc::new(move || f64::from_bits(now.load(Ordering::SeqCst))),
        });
        let works = ear.clone();
        let worker = thread::spawn(move || {
            works
                .work(&mut |job: &Job| far.read(job))
                .expect("it works")
        });
        let (mut out, mut fed) = (Map::new(), 0);
        for count in script.as_array().expect("a script") {
            let count = count.as_i64().expect("a number");
            for _ in 0..count.abs() {
                let next = f64::from_bits(clock.load(Ordering::SeqCst)) + 0.1;
                clock.store(next.to_bits(), Ordering::SeqCst);
                let frame = match count > 0 {
                    true => invented::noise(&json!([3200, 6000, 1000 + fed])),
                    false => vec![0; 3200],
                };
                ear.feed(&frame).expect("sound");
                let name = fed.to_string();
                loop {
                    self.service.still(many(&theirs[&name][1]));
                    if ear.rests_now() {
                        break;
                    }
                }
                let (events, sent) = (std::mem::take(&mut *own(&events)), self.service.took());
                if !events.is_empty() || !sent.is_empty() {
                    out.insert(name, json!([events, sent]));
                }
                fed += 1;
            }
        }
        ear.close();
        worker.join().expect("it ends");
        out.into()
    }

    fn act(&mut self, step: &Value, theirs: &Value) -> Value {
        let (one, two, three) = (&step[1], &step[2], &step[3]);
        let at = |value: &Value| value.as_u64().expect("a place") as usize;
        let name = step[0].as_str().expect("a name");
        match name {
            "back" => {
                self.line.back(one.as_f64().expect("seconds"));
                self.service.still(0);
                if self.scene["loose"] == true {
                    return Value::Null;
                }
                return self.line.back(0.0).into();
            }
            "stream" | "begin" | "more" => {
                let all = self.frames(one);
                let sender = &mut self.both.as_mut().expect("an ear").1;
                let rest = match name {
                    "stream" => {
                        sender.begin(&all[0]);
                        &all[1..]
                    }
                    "begin" => {
                        sender.begin(&all[..at(two)].concat());
                        &[]
                    }
                    _ => &all[at(two)..at(three)],
                };
                rest.iter().for_each(|frame| sender.more(frame));
            }
            "so far" => return self.both.as_ref().expect("an ear").1.so_far().into(),
            "settle" => return self.both.as_mut().expect("an ear").1.settle().into(),
            "read" => {
                let all = self.frames(one);
                let many = two["frames"]
                    .as_u64()
                    .map_or(all.len(), |many| many as usize);
                let names: Vec<String> =
                    serde_json::from_value(two["names"].clone()).unwrap_or_default();
                let hurry = two["hurry"] == true;
                let job = Job {
                    sound: &all[..many.min(all.len())].concat(),
                    names: &names,
                    rank: two["rank"].as_u64().unwrap_or(0) as u8,
                    apart: two["apart"] == true,
                    secret: false,
                    hurry: &|| hurry,
                };
                let far = &mut self.both.as_mut().expect("an ear").0;
                let Heard {
                    text,
                    sure,
                    latin,
                    excuse,
                } = far.read(&job).expect("an answer");
                return json!([text, sure, latin, excuse]);
            }
            "spent" => return json!((self.line.spent() * 1e6).round() / 1e6),
            "here" => self.here.store(*one == true, Ordering::SeqCst),
            "asked" => self.asked.store(*one == true, Ordering::SeqCst),
            "windows" => own(&self.answers).extend(one.as_object().expect("answers").clone()),
            "says" => self.service.now_says(one),
            "hang up" => self.service.hang_up(at(one) as u16),
            "server" if one == "goes" => self.service.goes(),
            "server" => self.service.comes(),
            "hear" => return self.hear(one, two, theirs),
            other => panic!("nobody knows {other}"),
        }
        Value::Null
    }

    /// What is different, if anything is.
    fn play(mut self) -> Option<String> {
        let loose = self.scene["loose"] == true;
        let (steps, was) = (self.scene["steps"].clone(), self.scene["was"].clone());
        for (n, step) in steps.as_array().expect("steps").iter().enumerate() {
            own(&self.pc).clear();
            own(&self.told).clear();
            let theirs = &was["steps"][n];
            let gave = self.act(step, &theirs[0]);
            self.service.still(many(&theirs[1]));
            let sent = self.service.took();
            let mine = json!([
                gave,
                if loose { Value::Null } else { sent.into() },
                *own(&self.told),
                *own(&self.pc)
            ]);
            if mine != *theirs {
                let cut = |value: &Value| value.to_string().chars().take(3000).collect::<String>();
                self.last = format!(
                    "step {n} {step}\n  Python {}\n  Rust   {}",
                    cut(theirs),
                    cut(&mine)
                );
                break;
            }
        }
        if self.last.is_empty() {
            let count = if loose || !self.scene["says"]["status"].is_null() {
                Value::Null
            } else {
                self.service.many().into()
            };
            let mine = json!([self.service.heads(), count, *own(&self.kept)]);
            let theirs = json!([was["heads"], was["many"], was["kept"]]);
            if mine != theirs {
                self.last = format!("at the end\n  Python {theirs}\n  Rust   {mine}");
            }
        }
        self.line.close();
        self.service.goes();
        (!self.last.is_empty()).then(|| {
            let title = self.scene["title"].as_str().expect("a title");
            format!("{} {title}, {}", self.scene["who"], self.last)
        })
    }
}

fn scenes() -> Vec<Value> {
    let file = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../migration/fixtures/ear-lines.json"
    );
    let text = std::fs::read_to_string(file).expect("the scenes");
    serde_json::from_str(&text).expect("the scenes")
}

#[test]
fn every_scene_goes_as_in_python() {
    let only = std::env::var("XENODE_ONLY").unwrap_or_default();
    let mut all = scenes();
    all.retain(|one| {
        one["title"]
            .as_str()
            .is_some_and(|title| title.contains(&only))
    });
    let (next, wrong) = (AtomicUsize::new(0), Mutex::new(vec![]));
    thread::scope(|scope| {
        for _ in 0..4 {
            scope.spawn(|| {
                while let Some(scene) = all.get(next.fetch_add(1, Ordering::SeqCst)) {
                    let began = std::time::Instant::now();
                    let told = Stage::new(scene).play();
                    if std::env::var_os("XENODE_TIMES").is_some() {
                        println!(
                            "{:.1?} {} {}",
                            began.elapsed(),
                            scene["who"],
                            scene["title"]
                        );
                    }
                    if let Some(told) = told {
                        own(&wrong).push(told);
                    }
                }
            });
        }
    });
    thread::sleep(Duration::from_millis(10));
    let wrong = own(&wrong);
    println!("{} scenes", all.len());
    assert!(
        wrong.is_empty(),
        "{} of {} are different\n\n{}",
        wrong.len(),
        all.len(),
        wrong.join("\n\n")
    );
}
