//! Muscle memory. A program that the model has written and that worked is kept. When the same page or app looks the same again and the user wants
//! the same, this PC runs it at once: nobody has to think about it a second time. When something is different, the model is asked as always, and
//! is told what it has already.
//!
//! They lie in a file of this Windows user, beside what the app remembers, and can be emptied in the settings. What the user has typed is not in
//! it.

use base64::{Engine, engine::general_purpose::STANDARD};
use flate2::{Compression, read::ZlibDecoder, write::ZlibEncoder};
use serde_json::{Value, json};
use std::{
    fs,
    io::{self, Read, Write},
    path::{Path, PathBuf},
    time::{SystemTime, UNIX_EPOCH},
};
use xenode_mind::{mind::bare, withheld::withheld};
use xenode_py::{number::round_to, re, text::Str};

/// So many are kept, and the ones that were not used for longest go.
const MOST: usize = 80;
/// Ways to say it.
const WORDS: usize = 12;
/// So much of the small picture may differ: a clock, a number, a cursor.
const APART: f64 = 0.012;

/// Whether a program types something that belongs to the user alone. It is no sentence, so only its texts are looked at.
pub fn private(code: &str) -> bool {
    re!(
        r"\b(?:password|passwort|passcode|kennwort|pin|cvv)\b\s*[:=]",
        "i"
    )
    .has(code)
        || re!(r#"\btype\(\s*[fr]?(["'])(.+?)\1"#)
            .iter(code)
            .any(|found| found[2].bare().size() > 3 && !withheld(&found[2], "").is_empty())
}

pub fn file() -> PathBuf {
    xenode_home::file("habits.json")
}

fn rows(text: &str) -> Option<Vec<Value>> {
    let Ok(Value::Array(mut all)) = serde_json::from_str(text) else {
        return None;
    };
    all.retain(|one| one["code"].is_string() && one["place"].is_string());
    Some(all)
}

pub fn load() -> Vec<Value> {
    fs::read_to_string(file())
        .ok()
        .and_then(|text| rows(&text))
        .unwrap_or_default()
}

/// What the app from before can do by heart, in this folder.
pub fn of(folder: &Path) -> io::Result<Option<Vec<Value>>> {
    super::elsewhere(folder.join("habits.json"), rows)
}

/// Put them to those that are here. One that is here for the same place in the same size stays. How many are new.
pub fn join(old: Vec<Value>) -> usize {
    let mut kept = load();
    let program = |one: &Value| one["code"] != "";
    let same = |a: &Value, b: &Value| {
        a["place"] == b["place"]
            && program(a) == program(b)
            && (!program(a) || a["size"] == b["size"])
    };
    let fresh: Vec<Value> = old
        .into_iter()
        .filter(|one| !kept.iter().any(|here| same(here, one)))
        .collect();
    let many = fresh.len();
    if many > 0 {
        kept.extend(fresh);
        save(kept);
    }
    many
}

fn last(one: &Value) -> f64 {
    one["last"].as_f64().unwrap_or(0.0)
}

pub fn save(mut kept: Vec<Value>) {
    kept.sort_by(|a, b| last(b).total_cmp(&last(a)));
    kept.truncate(MOST);
    // When it cannot be written, it is learned again the next time
    _ = super::write(file(), &Value::Array(kept).to_string());
}

/// All of them are forgotten. How many there were.
pub fn clear() -> usize {
    let many = load().len();
    for one in [file(), file().with_extension("bak")] {
        _ = fs::remove_file(one);
    }
    many
}

/// This one is forgotten.
pub fn drop(place: &str, code: &str) {
    let mut kept = load();
    kept.retain(|one| one["place"] != place || one["code"] != code);
    save(kept);
}

// ---- what is known by heart

/// Words that only say “go”. Which game or what else is meant shows the page, so on one that looks the same as then they mean the same.
fn goes(said: &str) -> bool {
    re!(
        r"(?:(?:please|now|and|okay|ok|hey|freefall|can|could|would|will|you) )*(?:play|do|start|run|solve|finish|beat|win|try|repeat|go)(?: (?:this|it|that|again|one|once|more|for|me|us|now|please|the|a|game|test|round|level|another|same|thing|here|time|by|yourself|on|quickly|fast))*"
    )
    .is(said)
}

/// How a window looked, small and grey: one byte for each dot.
pub type Shot<'a> = Option<&'a [u8]>;

fn packed(shot: Shot) -> String {
    let Some(shot) = shot else {
        return String::new();
    };
    let mut pack = ZlibEncoder::new(vec![], Compression::best());
    // It is written into memory, where nothing goes wrong
    _ = pack.write_all(shot);
    STANDARD.encode(pack.finish().unwrap_or_default())
}

/// How much of the window looks different from how it did then: the share of the small picture. 1 when nothing can be said.
fn unlike(kept: &str, shot: Shot) -> f64 {
    let old = || {
        let mut dots = vec![];
        let bytes = STANDARD.decode(kept).ok()?;
        ZlibDecoder::new(&bytes[..]).read_to_end(&mut dots).ok()?;
        Some(dots)
    };
    let Some((shot, old)) = shot.filter(|_| !kept.is_empty()).zip(old()) else {
        return 1.0;
    };
    if old.len() != shot.len() || shot.is_empty() {
        return 1.0;
    }
    let other = old.iter().zip(shot).filter(|(a, b)| a.abs_diff(**b) > 15);
    other.count() as f64 / shot.len() as f64
}

fn now() -> i64 {
    let since = SystemTime::now().duration_since(UNIX_EPOCH);
    since.map_or(0, |since| since.as_secs_f64().round_ties_even() as i64)
}

/// The size of a window: how wide and how high.
pub type Size = (i32, i32);

fn sized(one: &Value, size: Size) -> bool {
    one["size"] == json!([size.0, size.1])
}

/// What was learned for this page or app, the last one first.
pub fn known(place: &str) -> Vec<Value> {
    let mut all = load();
    all.retain(|one| one["place"] == place && one["code"] != "");
    all.sort_by(|a, b| last(b).total_cmp(&last(a)));
    all
}

/// What it took the last time here, when it did not work at the first try: the programs, and how each of them ended. With that the AI writes one that
/// does all of it.
pub fn tale(place: &str) -> String {
    load()
        .iter()
        .filter(|one| one["place"] == place && one["code"] == "")
        .find_map(|one| one["tale"].as_str().filter(|tale| !tale.is_empty()))
        .unwrap_or_default()
        .to_owned()
}

/// `moves`: programs, and what came of each.
pub fn remember(place: &str, moves: &[(String, String)]) {
    let last = &moves[moves.len().saturating_sub(3)..];
    let told: Vec<String> = last
        .iter()
        .map(|(code, how)| format!("{}\n-> {}", code.bare().head(1500), how.head(500)))
        .collect();
    let told = told.join("\n");
    if private(&told) {
        return;
    }
    let mut kept = load();
    kept.retain(|one| one["place"] != place || one["code"] != "");
    kept.insert(
        0,
        json!({"place": place, "code": "", "tale": told.head(4000), "last": now()}),
    );
    save(kept);
}

/// The program that can run without a question to anybody, or why there is none: the same place in the same size, it looks the same, the user wants
/// the same, and it went well the last time.
pub fn at_once(place: &str, words: &str, size: Size, shot: Shot) -> Result<Value, String> {
    let (said, mut why) = (bare(words), "new".to_owned());
    for one in known(place) {
        let before = one["words"].as_array().into_iter().flatten();
        why = if one["bad"].as_i64().unwrap_or(0) != 0 {
            "failed".into()
        } else if !sized(&one, size) {
            "size".into()
        } else if !before.into_iter().any(|word| *word == said) && !goes(&said) {
            "words".into()
        } else {
            let much = unlike(one["shot"].as_str().unwrap_or(""), shot);
            if much <= APART {
                return Ok(one);
            }
            format!("looks {:.1}", 100.0 * much)
        };
    }
    Err(why)
}

/// A program that worked.
pub struct Move<'a> {
    pub place: &'a str,
    pub title: &'a str,
    /// What the user has said.
    pub words: &'a str,
    /// What it does.
    pub what: &'a str,
    pub code: &'a str,
    /// How long it may take. 0: nothing was said about that.
    pub seconds: f64,
    pub scale: (f64, f64),
    pub size: Size,
    pub shot: Shot<'a>,
    /// How long it took.
    pub took: f64,
}

/// One for each place and size: the newer one takes the place of the older one. None when it is not kept, because it is private.
pub fn keep(one: &Move) -> Option<Value> {
    if private(one.code) || !withheld(one.words, "").is_empty() {
        return None;
    }
    let mut kept = load();
    let old = kept
        .iter()
        .position(|old| old["place"] == one.place && sized(old, one.size))
        .map_or(Value::Null, |n| kept.remove(n));
    let before = old["words"].as_array().into_iter().flatten();
    let words = [Value::from(bare(one.words))]
        .into_iter()
        .chain(before.cloned());
    let mut words = xenode_py::difflib::unique(words);
    words.truncate(WORDS);
    let seconds = if one.seconds.fract() == 0.0 {
        json!(one.seconds as i64)
    } else {
        json!(one.seconds)
    };
    let new = json!({
        "place": one.place, "title": one.title.head(80), "what": one.what.head(120), "code": one.code,
        "seconds": seconds, "scale": [one.scale.0, one.scale.1], "size": [one.size.0, one.size.1],
        "shot": packed(one.shot), "words": words, "runs": old["runs"].as_i64().unwrap_or(0) + 1,
        "took": round_to(one.took, 2), "last": now(), "bad": 0,
    });
    kept.retain(|old| old["place"] != one.place || old["code"] != "");
    kept.insert(0, new.clone());
    save(kept);
    Some(new)
}

/// It ran again. When it did not work, it does not begin by itself any more, and the second time it is gone.
pub fn went(habit: &Value, good: bool) {
    let mut kept = load();
    let mine = |one: &Value| one["place"] == habit["place"] && one["code"] == habit["code"];
    let Some(n) = kept.iter().position(mine) else {
        return;
    };
    let count = |one: &Value, name: &str| one[name].as_i64().unwrap_or(0);
    let one = &mut kept[n];
    if good {
        one["runs"] = (count(one, "runs") + 1).into();
        (one["last"], one["bad"]) = (now().into(), 0.into());
    } else {
        let bad = count(one, "bad") + 1;
        one["bad"] = bad.into();
        if bad >= 2 {
            kept.remove(n);
        }
    }
    save(kept);
}
