//! When a sentence can end, which names are on the screen, and the sound as it goes to a server: the same as in the Python app.
//! See migration/groups/ear.py.
#![cfg(windows)]

use serde_json::{Value, json};
use xenode_ear::{
    away::spelled,
    line::small,
    names::{names_of, names_on},
    phrase::*,
    sarvam::language,
};
use xenode_fixtures::{Call, Fixtures};
use xenode_mind::{launcher::Apps, rows::Row, window::Area};

fn apps() -> Apps {
    let all = [
        ("paint", "paint-id"),
        ("spotify", "spotify-id"),
        ("youtube music", "ytm-id"),
        ("photos", "photos-id"),
        ("obs studio", "obs-id"),
    ];
    Apps::new(all.map(|(name, id)| (name.to_owned(), id.to_owned())))
}

fn bytes(value: &Value) -> Vec<u8> {
    let text = value["$bytes"].as_str().expect("bytes");
    let two = |at: usize| u8::from_str_radix(&text[at..at + 2], 16).expect("two digits");
    (0..text.len()).step_by(2).map(two).collect()
}

fn hex(data: &[u8]) -> Value {
    json!({"$bytes": data.iter().map(|one| format!("{one:02x}")).collect::<String>()})
}

fn number(c: &Call, at: usize) -> f64 {
    c.args()[at].as_f64().expect("a number")
}

#[test]
fn the_rules_are_the_same() {
    let (all, apps) = (Fixtures::read("ear"), apps());
    all.check("local_ear.unfinished", |c| unfinished(c.text(0)).into());
    all.check("local_ear.brisk", |c| brisk(c.text(0), &apps).into());
    all.check("local_ear.meant", |c| meant(c.text(0), number(c, 1)).into());
    all.check("local_ear.frames_of", |c| frames_of(c.text(0)).into());
    all.check("local_ear.hurries", |c| {
        hurries(c.text(0), number(c, 1) as usize).into()
    });
    all.check("at_once", |c| at_once(c.text(0)).into());
    all.check("Phrase.hangs", |c| {
        let mut one = Phrase::new(1, vec![0; FRAME], 1.0);
        one.text = c.text(0).to_owned();
        let before = one.hangs();
        one.whole = true;
        json!([before, one.hangs()])
    });
    all.check("local_ear.names_of", |c| {
        let rows = c.args()[0].as_array().expect("rows");
        names_of(rows.iter().map(|row| {
            let kind = row["kind"].as_i64().expect("a kind") as i32;
            (row["title"].as_str().expect("a title"), kind)
        }))
        .into()
    });
    // A recording that is too long for the fixture says only how many bytes there were
    let short = |c: &Call| c.args()[0]["$bytes"].is_string();
    all.check("local_ear.loudness", |c| {
        if short(c) {
            loudness(&bytes(&c.args()[0])).into()
        } else {
            c.result().clone()
        }
    });
    all.check("far_ear.small", |c| {
        if short(c) {
            hex(&small(&bytes(&c.args()[0])))
        } else {
            c.result().clone()
        }
    });
    all.check("far_ear.spelled", |c| spelled(c.text(0)).into());
    all.check("sarvam_ear.language", |c| language(c.text(0)).into());
    all.over();
}

/// Songs on a page come first, under their own names. See migration/groups/names_on.py.
#[test]
fn the_names_in_a_window_are_the_same() {
    let all = Fixtures::read("names_on");
    all.check("local_ear.names_on", |c| {
        let rows: Vec<Row> = serde_json::from_value(c.args()[0].clone()).expect("rows");
        let area: Area = serde_json::from_value(c.args()[1].clone()).expect("an area");
        names_on(&rows, area).into()
    });
    all.over();
}
