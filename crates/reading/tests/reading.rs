//! The sizes and parts of OpenCV, and what the Python app has read in the same pictures. See migration/reading.py.
//!
//! The networks and the library that runs them are no part of the repository. So the last test only works where they are: in the folder
//! `XENODE_READING`, with `XENODE_ONNXRUNTIME` for the library when that lies somewhere else.
#![cfg(windows)]

use base64::{Engine, prelude::BASE64_STANDARD};
use serde_json::{Value, json};
use std::fs;
use xenode_fixtures::{pictures, sha256};
use xenode_reading::{Box4, Picture, able, boxes, in_order, parts::parts, size, texts};

/// How far apart the two may be about how sure a line is. A few dots of small lines are computed by a library of Intel there: they can be off by 1.
const NEARLY: f64 = 0.006;

fn file(name: &str) -> String {
    format!(
        "{}/../../migration/fixtures/{name}",
        env!("CARGO_MANIFEST_DIR")
    )
}

fn fixtures() -> Value {
    let text = fs::read_to_string(file("reading.json")).expect("the fixtures");
    serde_json::from_str(&text).expect("JSON")
}

fn all(value: &Value) -> &Vec<Value> {
    value.as_array().expect("a list")
}

fn number(value: &Value) -> usize {
    value.as_u64().expect("a number") as usize
}

/// The same numbers as in Python.
fn noise(seed: usize, count: usize) -> Vec<u8> {
    let mut x = seed as u64;
    let next = |_| {
        x = (x * 1_103_515_245 + 12345) & 0x7FFF_FFFF;
        (x >> 16) as u8
    };
    (0..count).map(next).collect()
}

#[test]
fn a_picture_gets_another_size_like_in_opencv() {
    let (mut wrong, mut dots, mut other) = (vec![], 0, 0);
    let all_ = fixtures();
    for one in all(&all_["sizes"]) {
        let [w, h, wide, high, seed] = std::array::from_fn(|n| number(&one[n + 1]));
        let bytes = noise(seed, w * h * 3);
        let picture = Picture::new(bytes.as_chunks::<3>().0, w, h, w);
        let (how, told) = (
            one[0].as_str().expect("how"),
            one[6].as_str().expect("what"),
        );
        let which = match how {
            "area" => size::How::Area,
            "linear" => size::How::Linear,
            _ => size::How::Cubic,
        };
        let mine = size::sized(picture, wide, high, which);
        let mine = mine.as_flattened();
        assert_eq!(mine.len(), wide * high * 3);
        let place = format!("{how} {w} x {h} to {wide} x {high}");
        if how != "cubic" {
            if sha256(mine) != told {
                wrong.push(place);
            }
            continue;
        }
        let theirs = BASE64_STANDARD.decode(told).expect("bytes");
        let far = mine.iter().zip(&theirs).map(|(a, b)| a.abs_diff(*b));
        let off = far.clone().filter(|one| *one > 0).count();
        // At a third of the size half of a dot is exactly in the middle, again and again
        let few = if h == 16 {
            mine.len() / 100
        } else {
            mine.len() / 5000
        };
        if far.max() > Some(1) || off > few {
            wrong.push(format!("{place}: {off} of {} are other ones", mine.len()));
        }
        (dots, other) = (dots + mine.len(), other + off);
    }
    println!("cubic: {other} of {dots} parts of dots are off by 1");
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

#[test]
fn dots_that_lie_together() {
    let all_ = fixtures();
    for one in all(&all_["parts"]) {
        let [wide, high, limit, seed] = std::array::from_fn(|n| number(&one[n]));
        let on: Vec<bool> = noise(seed, wide * high)
            .iter()
            .map(|one| usize::from(*one) < limit)
            .collect();
        let mine: Vec<Value> = parts(&on, wide)
            .iter()
            .map(|one| {
                let [l, t, r, b] = one.place;
                json!([l, t, r, b, one.dots])
            })
            .collect();
        assert_eq!(json!(mine), one[4], "{wide} x {high}, seed {seed}");
    }
}

#[test]
fn boxes_are_read_line_by_line() {
    let all_ = fixtures();
    for one in all(&all_["orders"]) {
        let given: Vec<Box4> = serde_json::from_value(one[0].clone()).expect("boxes");
        assert_eq!(json!(in_order(given)), one[1]);
    }
}

#[test]
fn it_reads_what_python_reads() {
    if !able() {
        println!("left out: the networks are not on this PC, or nobody has said where");
        return;
    }
    let (wide, dots) = pictures::read(&file("reading.png"));
    let dots: Vec<[u8; 3]> = dots.iter().map(|[r, g, b, _]| [*b, *g, *r]).collect();
    let sheet = Picture::new(&dots, wide, dots.len() / wide, wide);
    let (mut wrong, mut lines, mut apart) = (vec![], 0, 0.0f64);
    let all_ = fixtures();
    for one in all(&all_["pictures"]) {
        let place: Box4 = serde_json::from_value(one["place"].clone()).expect("a place");
        let picture = sheet.part(place);
        let found = json!(boxes(picture).expect("found"));
        if found != one["boxes"] {
            wrong.push(format!("{}: {found} and not {}", one["name"], one["boxes"]));
        }
        for (digits, theirs) in [(false, &one["texts"]), (true, &one["numbers"])] {
            let mine = texts(picture, digits).expect("read");
            let said = |one: &Value| json!([one[0], one[1]]);
            let plain: Vec<Value> = mine
                .iter()
                .map(|one| json!([one.text, one.place]))
                .collect();
            let theirs = all(theirs);
            if plain != theirs.iter().map(said).collect::<Vec<_>>() {
                wrong.push(format!("{}: {mine:?} and not {theirs:?}", one["name"]));
                continue;
            }
            for (mine, theirs) in mine.iter().zip(theirs) {
                lines += 1;
                apart = apart.max((f64::from(mine.sure) - theirs[2].as_f64().expect("sure")).abs());
            }
        }
    }
    println!("{lines} lines the same, how sure: {apart:.6} apart at most");
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
    assert!(apart < NEARLY, "{apart}");
}
