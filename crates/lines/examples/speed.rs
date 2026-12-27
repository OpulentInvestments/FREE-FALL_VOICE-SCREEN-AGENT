//! How long the two functions take that run while the user still speaks: cargo run --release -p xenode-lines --example speed
//! The same sentences go through the Python app with migration/speed.py.

use serde_json::Value;
use std::{hint::black_box, time::Instant};
use xenode_lines::listed;
use xenode_mind::mind;

fn main() {
    let of = |name: &str| -> Value {
        let file = concat!(env!("CARGO_MANIFEST_DIR"), "/../../migration/fixtures/");
        let text = std::fs::read_to_string(format!("{file}{name}.json")).expect("the sentences");
        serde_json::from_str(&text).expect("JSON")
    };
    let first = |cases: &Value| -> Vec<(String, bool)> {
        let all = cases.as_array().expect("a list").iter();
        all.map(|one| {
            let args = &one["args"];
            (
                args[0].as_str().unwrap_or("").to_owned(),
                args[1] == Value::Bool(true),
            )
        })
        .collect()
    };
    let (words, lines) = (of("words"), of("lines"));
    let mut said = first(&words["mind.tidy"]);
    said.extend(first(&words["mind.quick"]));
    let answers = first(&lines["listed.parse"]);
    let measure = |name: &str, all: &[(String, bool)], act: &dyn Fn(&str, bool)| {
        let round = || all.iter().for_each(|one| act(&one.0, one.1));
        round(); // the patterns are made on the way, once
        let (began, mut rounds) = (Instant::now(), 0);
        while began.elapsed().as_secs_f64() < 2.0 {
            round();
            rounds += 1;
        }
        let each = began.elapsed().as_secs_f64() * 1e6 / (rounds * all.len()) as f64;
        println!(
            "{name}: {each:.1} µs for each of {} texts, {rounds} rounds",
            all.len()
        );
    };
    measure("mind.quick", &said, &|text, _| {
        black_box(mind::quick(black_box(text)));
    });
    measure("listed.parse", &answers, &|text, all| {
        black_box(listed::parse(black_box(text), all));
    });
}
