//! The other end of the line in a piece: the user who speaks, and the AI with answers that were written beforehand. The same as
//! migration/plays/desk.py.
#![allow(dead_code)]

use serde_json::{Map, Value, json};
use std::{
    collections::{HashMap, VecDeque},
    path::PathBuf,
    sync::{Arc, Mutex, MutexGuard, PoisonError},
};
use xenode_agent::{
    Ahead, Desk, Drawing, Eyes, Memo, Question, Secret, Silence, Start, Ways, desk::Early,
};
use xenode_chess::{Game, Move, Thought, Way, stockfish::written as written_move};
use xenode_hands::{Body, Done, Halt, Line, Outcome, world::World};
use xenode_py::{Str, number::round_to};
use xenode_theatre::{
    Theatre,
    play::{Play, written},
};

/// A folder for the memory of these tests, and nothing of the user's.
pub fn own_folder() -> PathBuf {
    let folder = std::env::temp_dir().join(format!("xenode-agent-{}", std::process::id()));
    // SAFETY: it is set before anything else runs in this test.
    unsafe { std::env::set_var("XENODE_HOME", &folder) };
    folder
}

/// CRC-32, as in Python's zlib.
pub fn crc(data: &[u8]) -> u32 {
    let step = |mut n: u32| {
        for _ in 0..8 {
            n = if n & 1 == 1 {
                0xEDB8_8320 ^ (n >> 1)
            } else {
                n >> 1
            };
        }
        n
    };
    let table: Vec<u32> = (0..256).map(step).collect();
    !data.iter().fold(!0, |crc: u32, byte| {
        table[((crc ^ u32::from(*byte)) & 0xFF) as usize] ^ (crc >> 8)
    })
}

#[derive(Default)]
struct Said {
    stopped: bool,
    talking: bool,
    speaking: bool,
    words: Vec<String>,
    secrets: Vec<Secret>,
    heard: usize,
    asked: usize,
    answers: HashMap<String, Vec<String>>,
    yes: Vec<bool>,
    late: Option<(f64, String)>,
    /// The next moves of the stand-in that thinks about chess.
    moves: VecDeque<Value>,
}

pub struct Pretend {
    stage: Arc<Theatre>,
    said: Arc<Mutex<Said>>,
    thinks: f64,
    pace: f64,
    first: f64,
}

fn otherwise(kind: &str) -> &'static str {
    match kind {
        "see" => "stuck: nothing more",
        "check" => "no: nothing of it is there",
        "proof" => "ok",
        "page" => "nothing",
        "explain" => "It did not work.",
        _ => "no",
    }
}

fn hears(said: &mut Said, words: &str) {
    let (what, _, text) = words.partition(" ");
    match what {
        "stop" => said.stopped = true,
        "hold" | "speaks" => {
            said.speaking = what == "speaks" || said.speaking && said.talking;
            said.talking = true;
        }
        "go" => (said.talking, said.speaking) = (false, false),
        "said" => {
            said.words.push(text.into());
            (said.talking, said.speaking) = (false, false);
        }
        // “read password|the field|Tiger77|sure”: it is read out for a field
        "read" => {
            let mut parts = text.splitn(4, '|').map(str::to_owned);
            let mut part = || parts.next().unwrap_or_default();
            said.secrets.push(Secret {
                what: part(),
                place: part(),
                text: part(),
                sure: !part().is_empty(),
                blind: false,
            });
            (said.talking, said.speaking) = (false, false);
        }
        "secret" => {
            let (what, _, text) = text.partition(" ");
            said.secrets.push(Secret {
                what: what.into(),
                text: text.into(),
                blind: true,
                ..Secret::default()
            });
            (said.talking, said.speaking) = (false, false);
        }
        _ => {}
    }
}

/// What the AI answers, by what it is asked for.
fn lines(told: &Value) -> HashMap<String, Vec<String>> {
    let some =
        |all: &Value| -> Vec<String> { serde_json::from_value(all.clone()).expect("answers") };
    match told {
        Value::Null => HashMap::new(),
        Value::Object(all) => all.iter().map(|(k, v)| (k.clone(), some(v))).collect(),
        all => HashMap::from([("see".to_owned(), some(all))]),
    }
}

impl Pretend {
    pub fn new(stage: &Arc<Theatre>, args: &Value) -> Arc<Pretend> {
        let answers = lines(&args["answers"]);
        let yes = serde_json::from_value(args["yes"].clone()).unwrap_or_default();
        let moves = args["thinks"]
            .as_array()
            .cloned()
            .unwrap_or_default()
            .into();
        let said = Arc::new(Mutex::new(Said {
            answers,
            yes,
            moves,
            ..Said::default()
        }));
        let ear = said.clone();
        stage.listen(Box::new(move |words| {
            hears(
                &mut ear.lock().unwrap_or_else(PoisonError::into_inner),
                words,
            );
        }));
        let number = |name: &str, usual: f64| args[name].as_f64().unwrap_or(usual);
        Arc::new(Pretend {
            stage: stage.clone(),
            said,
            thinks: number("thinks", 0.8),
            pace: number("pace", 0.0),
            first: number("first", 0.3),
        })
    }

    /// Another task, and what the AI answers in it.
    #[allow(dead_code)]
    pub fn answers(&self, all: &Value) {
        let mut now = self.now();
        now.answers = lines(all);
        (now.asked, now.heard) = (0, 0);
    }

    fn now(&self) -> MutexGuard<'_, Said> {
        self.said.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

impl Line for Pretend {
    fn emit(&self, event: &str, more: Map<String, Value>) {
        let more = written(Value::Object(more));
        self.stage.write(json!(["emit", event, more]));
    }

    fn stopped(&self) -> bool {
        self.now().stopped
    }

    fn permit(&self, what: &str, why: &str) -> bool {
        self.stage.write(json!(["confirm", what, why]));
        self.stage.sleep(1.0);
        let mut now = self.now();
        let yes = !now.yes.is_empty() && now.yes.remove(0);
        yes && !now.stopped
    }
}

impl Desk for Pretend {
    fn talking(&self) -> bool {
        self.now().talking
    }

    fn speaking(&self) -> bool {
        self.now().speaking
    }

    fn hush(&self) {
        self.now().talking = false;
    }

    fn has_words(&self) -> bool {
        !self.now().words.is_empty()
    }

    fn has_secrets(&self) -> bool {
        !self.now().secrets.is_empty()
    }

    fn wait(&self, seconds: f64) {
        self.stage.sleep(seconds);
    }

    fn taken(&self) -> Vec<String> {
        let mut now = self.now();
        let words = std::mem::take(&mut now.words);
        now.heard += words.len();
        words
    }

    fn handed(&self) -> Vec<Secret> {
        std::mem::take(&mut self.now().secrets)
    }

    fn heard(&self) -> usize {
        self.now().heard
    }

    fn ask(&self, question: &Question, mut early: Option<Early>) -> Result<String, Silence> {
        let count = {
            let mut now = self.now();
            now.asked += 1;
            now.asked
        };
        let mut told =
            json!({"use": question.kind, "effort": question.effort, "text": question.text});
        if let Some(photo) = question.photo {
            assert!(photo.jpeg.starts_with(&[0xFF, 0xD8]), "no JPEG");
            told["picture"] = json!([photo.size.0, photo.size.1, crc(&photo.grey.dots)]);
        }
        if let Some(parts) = &question.parts {
            told["parts"] = json!(parts);
        }
        self.stage.write(json!(["ask", told]));
        self.stage.stage().told(&format!("ask {count}"), 0);
        let reply = {
            let mut now = self.now();
            match now.answers.get_mut(question.kind) {
                Some(left) if !left.is_empty() => left.remove(0),
                _ => otherwise(question.kind).to_owned(),
            }
        };
        let (began, mut shown) = (self.stage.now(), 0);
        loop {
            let gone = self.stage.now() - began;
            if gone >= self.thinks {
                break;
            }
            if self.stopped() {
                return Err(Halt::Stopped.into());
            }
            if question.kind == "see" && (self.has_words() || self.has_secrets()) {
                self.now().late = Some((began + self.thinks, reply));
                return Err(Silence::Spoken("token".into()));
            }
            let size = if self.pace > 0.0 {
                (((gone - self.first) * self.pace) as i64).clamp(0, reply.size() as i64) as usize
            } else {
                0
            };
            if size > shown
                && let Some(early) = &mut early
            {
                shown = size;
                early(reply.head(size as isize))?;
            }
            self.stage.sleep(0.05);
        }
        if self.stopped() {
            return Err(Halt::Stopped.into());
        }
        if let Some(why) = reply.strip_prefix("error:") {
            return Err(Halt::Unexpected {
                why: why.trim().into(),
                sign_in: false,
            }
            .into());
        }
        Ok(reply)
    }

    fn later(&self, _token: &str) -> String {
        let until = self.stage.now() + 6.0;
        let (there, reply) = self.now().late.take().expect("a question");
        while self.stage.now() < there.min(until) {
            if self.stopped() || self.has_words() {
                return String::new();
            }
            self.stage.sleep(0.05);
        }
        if self.stage.now() >= there {
            reply
        } else {
            String::new()
        }
    }

    /// Plays what the piece tells: the same as `do_board` in migration/plays/board.py.
    fn thinks(&self, game: &Game, way: &Way, own: f64) -> Thought {
        let mut avoid: Vec<String> = way.avoid.iter().copied().map(written_move).collect();
        avoid.sort();
        let asked = json!([
            "think",
            game.fen(),
            way.seconds,
            round_to(own, 3),
            way.book,
            avoid
        ]);
        self.stage.write(asked);
        for _ in 0..4 {
            if (way.stop)() {
                break;
            }
            self.stage.sleep(0.05);
        }
        let mut legal: Vec<(String, Move)> = game
            .legal()
            .into_iter()
            .map(|one| (written_move(one), one))
            .collect();
        legal.retain(|one| !way.avoid.contains(&one.1));
        legal.sort();
        let Some(first) = legal.first().cloned() else {
            return Thought::default();
        };
        let one = self.now().moves.pop_front().unwrap_or_default();
        let by = legal
            .into_iter()
            .find(|by| one["by"] == by.0)
            .unwrap_or(first);
        let (mut line, mut then) = (vec![], game.clone());
        let more = one["line"].as_array().into_iter().flatten();
        for word in [&json!(by.0)].into_iter().chain(more) {
            let next = then
                .legal()
                .into_iter()
                .find(|one| *word == written_move(*one));
            let Some(next) = next else { break };
            line.push(next);
            then.play(next);
        }
        Thought {
            by: by.1,
            worth: one["worth"].as_i64().unwrap_or(0) as i32,
            line,
            depth: 9,
        }
    }
}

fn ways(told: &Value) -> Ways {
    let yes = |name: &str| told[name] == true;
    Ways {
        asks_first: yes("asks_first"),
        always: yes("always"),
        sight: told["sight"].as_str().unwrap_or("").into(),
    }
}

fn memo(told: &Value) -> Memo {
    if told.is_null() {
        return Memo::default();
    }
    let ink: Vec<Drawing> = serde_json::from_value(told["ink"].clone()).unwrap_or_default();
    let memo: Memo = serde_json::from_value(told.clone()).expect("a memo");
    assert_eq!(memo.ink, ink);
    memo
}

/// Do the task of this piece, from the first look to the end.
pub fn work(stage: &Arc<Theatre>, desk: &Arc<Pretend>, play: &Play) -> Done<Outcome> {
    work_with_args(stage, desk, play.piece.own, &play.args)
}

pub fn work_with_args(
    stage: &Arc<Theatre>,
    desk: &Arc<Pretend>,
    own: u32,
    args: &Value,
) -> Done<Outcome> {
    let task = args["task"].as_str().expect("a task");
    let world: Arc<dyn World> = stage.clone();
    let mut ahead = Ahead::default();
    let before = args["before"].as_array().cloned().unwrap_or_default();
    for step in &before {
        match step[0].as_str() {
            Some("prepare") => ahead.prepare(&world, own, step[1] == true),
            Some("begin") => {
                let word = |n: usize| step[n].as_str().unwrap_or("");
                let hurried = step[3] == true;
                let there = ahead.begin(&world, own, word(1), word(2), Arc::new(move || hurried));
                stage.write(json!(["begun", there]));
            }
            _ => {
                let body = Body {
                    world: world.clone(),
                    line: desk.clone(),
                    own,
                };
                body.world.sleep(step[1].as_f64().unwrap_or(0.0));
            }
        }
    }
    if !before.is_empty()
        && let Some(out) = ahead.only_that(&**stage, task)
    {
        return Ok(out);
    }
    let mut eyes = Eyes::new(Start {
        world,
        line: desk.clone(),
        desk: desk.clone(),
        beside: Arc::new(|act| act()),
        own,
        focus: args["focus"].as_i64().unwrap_or(0) as isize,
        task,
        memo: memo(&args["memo"]),
        ways: ways(&args["ways"]),
        ahead,
    });
    eyes.work(args["seconds"].as_f64().unwrap_or(1800.0))
}
