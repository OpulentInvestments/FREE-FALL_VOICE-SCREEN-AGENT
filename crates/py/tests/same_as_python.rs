//! Every pattern of the Python app, on texts from its tests, has to find the same places here.
//! The results come from migration/patterns.py. A part of them is kept in migration/fixtures; the whole set is read
//! from the folder in XENODE_PATTERNS.

use std::{fs, path::PathBuf};

use serde_json::Value;
use xenode_py::Re;

type Spans = Vec<Option<(usize, usize)>>;

fn files() -> Vec<PathBuf> {
    if let Ok(folder) = std::env::var("XENODE_PATTERNS") {
        return fs::read_dir(folder)
            .unwrap()
            .map(|f| f.unwrap().path())
            .filter(|p| {
                p.to_string_lossy().contains("patterns")
                    && p.extension().is_some_and(|e| e == "jsonl")
            })
            .collect();
    }
    vec![PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../migration/fixtures/patterns.jsonl")]
}

fn spans(value: &Value) -> Option<Spans> {
    Some(
        value
            .as_array()?
            .iter()
            .map(|one| {
                let a = one[0].as_i64().unwrap();
                (a >= 0).then(|| (a as usize, one[1].as_u64().unwrap() as usize))
            })
            .collect(),
    )
}

/// Python counts characters, Rust bytes.
fn counted(text: &str, m: Option<xenode_py::Caps>) -> Option<Spans> {
    let at = |n: usize| text[..n].chars().count();
    m.map(|m| {
        (0..m.len())
            .map(|n| m.span(n).map(|(a, b)| (at(a), at(b))))
            .collect()
    })
}

#[test]
fn patterns_find_the_same() {
    let (mut patterns, mut texts, mut wrong) = (0, 0, vec![]);
    for file in files() {
        for line in fs::read_to_string(&file).unwrap().lines() {
            let all: Value = serde_json::from_str(line).unwrap();
            let source = all[0].as_str().unwrap();
            let bits = all[1].as_u64().unwrap();
            let flags: String = [(2, 'i'), (8, 'm'), (16, 's'), (64, 'x')]
                .iter()
                .filter(|(bit, _)| bits & bit != 0)
                .map(|(_, c)| c)
                .collect();
            patterns += 1;
            let re = match Re::read(source, &flags) {
                Ok(re) => re,
                Err(why) => {
                    wrong.push(format!("cannot be read: {why}"));
                    continue;
                }
            };
            for case in all[2].as_array().unwrap() {
                let text = case[0].as_str().unwrap();
                texts += 1;
                let mut check = |what: &str, same: bool| {
                    if !same {
                        wrong.push(format!("{what}: {source:?} [{flags}] on {text:?}"));
                    }
                };
                check("search", counted(text, re.search(text)) == spans(&case[1]));
                check("match", counted(text, re.matches(text)) == spans(&case[2]));
                check("fullmatch", counted(text, re.full(text)) == spans(&case[3]));
                let all: Vec<_> = re
                    .iter(text)
                    .take(30)
                    .map(|m| counted(text, Some(m)).unwrap())
                    .collect();
                let want: Vec<_> = case[4]
                    .as_array()
                    .unwrap()
                    .iter()
                    .map(|s| spans(s).unwrap())
                    .collect();
                check("finditer", all == want);
                check("sub", re.sub("<>", text) == case[5].as_str().unwrap());
                let parts: Vec<_> = case[6]
                    .as_array()
                    .unwrap()
                    .iter()
                    .map(|p| p.as_str().unwrap_or(""))
                    .collect();
                check("split", re.split(text) == parts);
            }
        }
    }
    for line in wrong.iter().take(40) {
        println!("{line}");
    }
    println!(
        "{patterns} patterns, {texts} texts, {} different",
        wrong.len()
    );
    assert!(patterns > 100, "no fixtures");
    assert!(wrong.is_empty(), "{} of {texts} are different", wrong.len());
}
