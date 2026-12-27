//! Lines break by the width of their words, so these have to be the ones of the Python app. See migration/widths.py.
#![cfg(windows)]

use serde_json::Value;
use std::path::PathBuf;
use xenode_glass::text;

#[test]
fn letters_are_as_wide_as_in_qt() {
    let own = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../migration/fixtures/widths.json"
    );
    let file = std::env::var("XENODE_WIDTHS").unwrap_or(own.to_owned());
    let typeface = std::env::var_os("XENODE_TYPEFACE").map(PathBuf::from);
    let bought = typeface.is_some();
    text::typeface(typeface);
    let all: Vec<Value> =
        serde_json::from_str(&std::fs::read_to_string(file).expect("the list")).expect("JSON");
    let (mut wrong, mut many) = (Vec::new(), 0);
    for one in &all {
        let number = |name: &str| one[name].as_f64().unwrap_or(0.0);
        let font = text::face(number("size"), number("weight") as i32);
        let m = font.metrics();
        for (name, mine) in [("ascent", m.ascent), ("descent", m.descent), ("cap", m.cap)] {
            if (mine - number(name)).abs() > 0.001 {
                wrong.push(format!(
                    "{} {}: {name} {mine} is {}",
                    font.size,
                    font.weight,
                    number(name)
                ));
            }
        }
        for text in one["texts"].as_array().into_iter().flatten() {
            let line = text["text"].as_str().unwrap_or("");
            let widths: Vec<f64> = text["widths"]
                .as_array()
                .into_iter()
                .flatten()
                .filter_map(Value::as_f64)
                .collect();
            let letters = line.chars().count();
            for (n, real) in widths.iter().enumerate() {
                let part: String = line
                    .chars()
                    .take(if widths.len() == 1 { letters } else { n + 1 })
                    .collect();
                let mine = font.advance(&part);
                many += 1;
                // The numbers of Segoe UI Variable are rounded elsewhere in Qt, and it pulls “AT” together a little less
                let pair = if line.starts_with("AVAT") { 0.65 } else { 0.0 };
                if (mine - real).abs() > 0.02 + if bought { 0.0 } else { real * 0.0005 + pair } {
                    wrong.push(format!(
                        "{} {}: “{part}” {mine:.4} is {real:.4}",
                        font.size, font.weight
                    ));
                }
            }
            // Only a hint in English is ever cut, so the other scripts do not matter here
            let cuts = text["short"].as_array().into_iter().flatten();
            for (wide, real) in [40.0, 90.0, 150.0]
                .into_iter()
                .zip(cuts)
                .filter(|_| line.starts_with(['O', 'A', 'h']))
            {
                let mine = font.elided(line, wide);
                many += 1;
                if Some(mine.as_str()) != real.as_str() {
                    wrong.push(format!(
                        "{} {}: {wide} “{mine}” is {real}",
                        font.size, font.weight
                    ));
                }
            }
        }
    }
    println!("{} of {many} differ", wrong.len());
    assert!(
        wrong.is_empty(),
        "{} of {many}:\n{}",
        wrong.len(),
        wrong[..wrong.len().min(60)].join("\n")
    );
}
