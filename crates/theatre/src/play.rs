//! Pieces that the Python app has played, and what it did. Rust plays them on the same stage and has to do the same.

use crate::{Piece, Theatre};
use serde::Deserialize;
use serde_json::{Map, Value, json};
use std::{
    path::Path,
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
};
use xenode_hands::{Body, Line, Outcome};

/// One piece, and what the Python app did in it.
#[derive(Debug, Deserialize)]
pub struct Play {
    pub title: String,
    pub piece: Piece,
    pub act: String,
    pub args: Value,
    pub log: Vec<Value>,
    pub result: Value,
    pub problem: Option<String>,
}

/// migration/fixtures/plays-NAME.json, or the one in the folder `XENODE_FIXTURES` when it is there.
pub fn load(name: &str) -> Vec<Play> {
    let file = format!("plays-{name}.json");
    let own = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../migration/fixtures");
    let given = std::env::var("XENODE_FIXTURES").ok();
    let path = given
        .map(|folder| Path::new(&folder).join(&file))
        .filter(|path| path.is_file())
        .unwrap_or_else(|| own.join(&file));
    let text = std::fs::read_to_string(&path).expect("there are no pieces of this name");
    serde_json::from_str(&text).expect("the pieces cannot be read")
}

/// As it is written down: numbers of a clock are none of it.
pub fn written(value: Value) -> Value {
    match value {
        Value::Object(all) => Value::Object(
            all.into_iter()
                .filter(|(name, _)| !["ms", "mono", "t"].contains(&&**name))
                .map(|(name, one)| (name, written(one)))
                .collect(),
        ),
        Value::Array(all) => Value::Array(all.into_iter().map(written).collect()),
        Value::Number(number) => match number.as_f64().filter(|_| number.is_f64()) {
            Some(broken) => json!((broken * 10000.0).round_ties_even() / 10000.0),
            None => Value::Number(number),
        },
        other => other,
    }
}

/// The line to the desk: everything goes into the log of the stage. The user may say stop.
pub struct Told {
    pub stage: Arc<Theatre>,
    pub over: Arc<AtomicBool>,
    /// What the user says to a step while it runs.
    pub words: std::sync::Mutex<Vec<String>>,
    /// The words of a phrase that is still being said: only the newest.
    pub message: Arc<std::sync::Mutex<Option<Value>>>,
}

impl Line for Told {
    fn emit(&self, event: &str, more: Map<String, Value>) {
        let more = written(Value::Object(more));
        self.stage.write(json!(["emit", event, more]));
    }

    fn stopped(&self) -> bool {
        self.over.load(Ordering::SeqCst)
    }

    fn message(&self, _name: &str) -> Option<Value> {
        self.message.lock().expect("one thread only").take()
    }

    fn word(&self, _name: &str) -> String {
        let mut words = self.words.lock().expect("one thread only");
        if words.is_empty() {
            String::new()
        } else {
            words.remove(0)
        }
    }
}

/// The stage of a piece, with everything that a task needs.
pub fn open(piece: &Piece, words: Vec<String>) -> (Arc<Theatre>, Body) {
    let (stage, body, _) = on(Theatre::new(piece.clone()), piece.own, words);
    (stage, body)
}

/// The same on this stage, and the switch that the user has for a stop.
pub fn on(stage: Theatre, own: u32, words: Vec<String>) -> (Arc<Theatre>, Body, Arc<AtomicBool>) {
    let (stage, line, over) = line(stage, words);
    let body = Body {
        world: stage.clone(),
        line: Arc::new(line),
        own,
    };
    (stage, body, over)
}

/// The line to the desk on this stage. `words`: what the user says to a step while it runs.
pub fn line(stage: Theatre, words: Vec<String>) -> (Arc<Theatre>, Told, Arc<AtomicBool>) {
    let stage = Arc::new(stage);
    let over = Arc::new(AtomicBool::new(false));
    let stops = over.clone();
    let message: Arc<std::sync::Mutex<Option<Value>>> = Arc::default();
    let newest = message.clone();
    stage.listen(Box::new(move |said| {
        if said == "stop" {
            stops.store(true, Ordering::SeqCst);
        } else if let Some(words) = said.strip_prefix("words ") {
            *newest.lock().expect("one thread only") = serde_json::from_str(words).ok();
        }
    }));
    let line = Told {
        stage: stage.clone(),
        over: over.clone(),
        words: words.into(),
        message,
    };
    (stage, line, over)
}

/// What a step gives, as it is written down.
pub fn told(out: Outcome) -> Value {
    written(Value::Object(out.told()))
}

/// Moves that follow each other count as one line, or a wrong step in the way of the pointer would fill the whole page.
fn short(line: &Value) -> String {
    let text = line.to_string();
    if text.chars().count() > 400 {
        text.chars().take(400).collect::<String>() + " …"
    } else {
        text
    }
}

/// The same two lines from a little before the place where they part: two questions to the AI begin with the same thousand letters.
fn parted(a: &str, b: &str) -> (String, String) {
    let (a, b): (Vec<char>, Vec<char>) = (a.chars().collect(), b.chars().collect());
    let same = a.iter().zip(&b).take_while(|(a, b)| a == b).count();
    let from = if same > 300 { same - 80 } else { 0 };
    let part = |all: &[char]| -> String {
        let shown = all.iter().skip(from).take(400).collect::<String>();
        if from > 0 {
            format!("… {shown}")
        } else {
            shown
        }
    };
    (part(&a), part(&b))
}

/// Where the two did something different: "" when they did the same.
pub fn differs(play: &Play, log: &[Value], result: &Value) -> String {
    let mut out = String::new();
    let at = play.log.iter().zip(log).position(|(a, b)| a != b);
    let at = at.or((play.log.len() != log.len()).then_some(play.log.len().min(log.len())));
    if let Some(at) = at {
        let line = |log: &[Value], n: usize| log.get(n).map_or("nothing more".into(), short);
        let all =
            |log: &[Value], n: usize| log.get(n).map_or("nothing more".into(), Value::to_string);
        let (theirs, ours) = parted(&all(&play.log, at), &all(log, at));
        let before = at
            .checked_sub(1)
            .map_or("the beginning".into(), |n| line(&play.log, n));
        out += &format!("  after {before}\n    Python: {theirs}\n    Rust:   {ours}\n");
    }
    if *result != play.result {
        out += &format!(
            "  Python gives {}\n  Rust gives   {}\n",
            play.result, result
        );
    }
    out
}

/// Play all pieces of a name, and hold them against the Python app.
pub fn all(name: &str, mut act: impl FnMut(&Play) -> (Vec<Value>, Value)) {
    let only = std::env::var("XENODE_ONLY").unwrap_or_default();
    let mut wrong = vec![];
    let plays = load(name);
    let count = plays.len();
    for play in plays.iter().filter(|play| play.title.contains(&only)) {
        let (log, result) = act(play);
        let gap = differs(play, &log, &result);
        if !gap.is_empty() {
            wrong.push(format!("{}\n{gap}", play.title));
        }
    }
    assert!(
        wrong.is_empty(),
        "{} of {count} pieces are not the same:\n\n{}",
        wrong.len(),
        wrong[..wrong.len().min(25)].join("\n")
    );
}
