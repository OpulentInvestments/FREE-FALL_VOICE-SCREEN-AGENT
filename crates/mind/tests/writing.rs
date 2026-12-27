//! What is written for what was heard, and where words stand in a text: the same as in Python.

use serde_json::{Value, json};
use std::time::Instant;
use xenode_fixtures::Fixtures;
use xenode_mind::writing;

fn names(value: &Value) -> Vec<String> {
    let all = value.as_array().into_iter().flatten();
    all.filter_map(|one| Some(one.as_str()?.to_owned()))
        .collect()
}

/// A place in bytes, as Python counts it.
fn chars(text: &str, at: usize) -> usize {
    text[..at].chars().count()
}

fn bytes(text: &str, at: &Value) -> usize {
    let at = at.as_u64().unwrap_or(0) as usize;
    text.char_indices()
        .nth(at)
        .map_or(text.len(), |(byte, _)| byte)
}

#[test]
fn the_same_as_python() {
    let all = Fixtures::read("dictate").only(&[
        "dictate.written",
        "dictate.quoted",
        "dictate.begins",
        "dictate.gap",
        "dictate.steady",
        "dictate.key",
        "dictate.find",
        "dictate._ends",
        "dictate.tested",
    ]);
    all.check("dictate.tested", |c| {
        // The examples of the Python tests
        let names = ["Meier".to_owned()];
        json!(writing::written(
            c.text(1),
            c.text(0),
            &names,
            c.args()[2] == true
        ))
    });
    all.check("dictate.written", |c| {
        let before = c.arg(1, "before").as_str().unwrap_or("");
        let (names, typed) = (names(c.arg(2, "names")), c.arg(3, "typed") == true);
        json!(writing::written(c.text(0), before, &names, typed))
    });
    all.check("dictate.quoted", |c| json!(writing::quoted(c.text(0))));
    all.check("dictate.begins", |c| json!(writing::begins(c.text(0))));
    all.check("dictate.gap", |c| json!(writing::gap(c.text(0), c.text(1))));
    all.check("dictate.steady", |c| {
        json!(writing::steady(c.text(0), c.arg(1, "paused") == true))
    });
    all.check("dictate.key", |c| json!(writing::key(c.text(0))));
    all.check("dictate.find", |c| {
        let text = c.text(0);
        let found = writing::find(text, c.text(1));
        let found = found
            .iter()
            .map(|(a, b)| json!([chars(text, *a), chars(text, *b)]));
        found.collect()
    });
    all.check("dictate._ends", |c| {
        let text = c.text(0);
        let (a, b) = (bytes(text, &c.args()[1]), bytes(text, &c.args()[2]));
        json!(writing::ends(text, a, b))
    });
    all.over();
}

#[test]
fn a_long_text_does_not_take_long() {
    let text = "The quick brown fox jumps over the lazy dog number 17. ".repeat(3500) + "Meier";
    let began = Instant::now();
    let found = writing::find(&text, "Meyer");
    assert_eq!(found.len(), 1);
    assert_eq!(&text[found[0].0..found[0].1], "Meier");
    assert!(began.elapsed().as_secs_f64() < 3.0);
}
