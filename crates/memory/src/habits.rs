//! Muscle memory. A program that the model has written and that worked is kept. When the same page or app looks the same again and the user wants
//! the same, this PC runs it at once: nobody has to think about it a second time. When something is different, the model is asked as always, and
//! is told what it has already.
//!
//! They lie in a file of this Windows user, beside what the app remembers, and can be emptied in the settings. What the user has typed is not in
//! it.

use serde_json::Value;
use std::{
    fs, io,
    path::{Path, PathBuf},
};
use xenode_mind::withheld::withheld;
use xenode_py::{re, text::Str};

/// So many are kept, and the ones that were not used for longest go.
const MOST: usize = 80;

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
