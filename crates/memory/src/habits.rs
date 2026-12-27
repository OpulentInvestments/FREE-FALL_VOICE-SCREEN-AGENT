//! Muscle memory. A program that the model has written and that worked is kept. When the same page or app looks the same again and the user wants
//! the same, this PC runs it at once: nobody has to think about it a second time. When something is different, the model is asked as always, and
//! is told what it has already.
//!
//! They lie in a file of this Windows user, beside what the app remembers, and can be emptied in the settings. What the user has typed is not in
//! it.

use serde_json::Value;
use std::{fs, path::PathBuf};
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

pub fn load() -> Vec<Value> {
    let kept: Option<Value> = fs::read_to_string(file())
        .ok()
        .and_then(|text| serde_json::from_str(&text).ok());
    let Some(Value::Array(all)) = kept else {
        return Vec::new();
    };
    all.into_iter()
        .filter(|one| one["code"].is_string() && one["place"].is_string())
        .collect()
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
