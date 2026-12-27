//! What is computed with pictures, held against the live Python app with its OpenCV. See migration/sight.py.
#![cfg(windows)]

use serde_json::{Value, json};
use std::path::Path;
use xenode_reflex::{
    colour::{Color, Wanted, only},
    dots::{Dots, View, apart, between, ground, hsv, smaller, variety},
    parts::{blobs, in_order, ink, line_of, whole},
};
use xenode_screen::picture::Box4;

fn load() -> Value {
    let file =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../migration/fixtures/reflex-sight.json");
    let text = std::fs::read_to_string(file).expect("the pictures of Python");
    serde_json::from_str(&text).expect("the pictures of Python")
}

/// The usual sum over bytes, as in zlib.
fn crc(bytes: impl IntoIterator<Item = u8>) -> u32 {
    !bytes.into_iter().fold(u32::MAX, |sum, byte| {
        (0..8).fold(sum ^ byte as u32, |sum, _| {
            if sum & 1 == 1 {
                sum >> 1 ^ 0xedb8_8320
            } else {
                sum >> 1
            }
        })
    })
}

fn noise(x: usize, y: usize, c: usize, seed: u32) -> u32 {
    let part = |n: usize, by: u32| (n as u32).wrapping_mul(by);
    let mut h =
        part(x, 73856093) ^ part(y, 19349663) ^ part(c, 83492791) ^ seed.wrapping_mul(2654435761);
    h ^= h >> 13;
    h = h.wrapping_mul(0x5bd1_e995);
    h ^ h >> 15
}

fn number(value: &Value) -> i64 {
    value.as_i64().expect("a number")
}

fn colour(value: &Value) -> [u8; 4] {
    let part = |n: usize| number(&value[n]) as u8;
    [part(0), part(1), part(2), 7]
}

fn paint(wide: usize, high: usize, steps: &Value) -> Dots {
    let mut px = Dots::new(wide, high, [0, 0, 0, 7]);
    for step in steps.as_array().expect("steps") {
        let n = |k: usize| number(&step[k]);
        let kind = step[0].as_str().expect("a step");
        for y in 0..high {
            for x in 0..wide {
                let dot = &mut px.dots[y * wide + x];
                match kind {
                    "fill" => {
                        let inside =
                            |at: usize, k: usize| n(k) <= at as i64 && (at as i64) < n(k + 2);
                        if inside(x, 1) && inside(y, 2) {
                            *dot = colour(&step[5]);
                        }
                    }
                    "noise" => {
                        for (c, channel) in dot[..3].iter_mut().enumerate() {
                            let by = (noise(x, y, c, n(1) as u32) % (2 * n(2) as u32 + 1)) as i64;
                            *channel = (i64::from(*channel) + by - n(2)).clamp(0, 255) as u8;
                        }
                    }
                    "dust" => {
                        if noise(x, y, 0, n(1) as u32).is_multiple_of(n(2) as u32) {
                            *dot = colour(&step[3]);
                        }
                    }
                    _ => {
                        for c in 0..3 {
                            let across = (x as i64 * number(&step[1][c])).div_euclid(16);
                            let down = (y as i64 * number(&step[2][c])).div_euclid(16);
                            dot[c] = (dot[c] as i64 + across + down).rem_euclid(256) as u8;
                        }
                    }
                }
            }
        }
    }
    px
}

fn bgr(px: View) -> impl Iterator<Item = u8> {
    px.lines()
        .flatten()
        .flat_map(|dot| [dot[0], dot[1], dot[2]])
}

fn box_of(value: &Value) -> Box4 {
    std::array::from_fn(|n| number(&value[n]) as i32)
}

fn boxes(value: &Value) -> Vec<Box4> {
    value
        .as_array()
        .expect("boxes")
        .iter()
        .map(box_of)
        .collect()
}

#[test]
fn every_colour_is_the_same() {
    let all = load();
    for b in 0..=255u8 {
        let dots = (0..=255u8).flat_map(|g| (0..=255u8).map(move |r| [b, g, r, 0]));
        assert_eq!(
            crc(dots.flat_map(hsv)),
            number(&all["hsv"][b as usize]) as u32,
            "blue {b}"
        );
    }
}

#[test]
fn a_colour_has_the_same_names() {
    let all = load();
    for r in 0..=255u8 {
        let names: Vec<String> = (0..256)
            .step_by(3)
            .flat_map(|g| {
                (0..256)
                    .step_by(5)
                    .map(move |b| Color([r, g as u8, b as u8]).names().join(","))
            })
            .collect();
        let sum = crc(names.join("|").bytes());
        assert_eq!(sum, number(&all["names"][r as usize]) as u32, "red {r}");
    }
    for one in all["called"].as_array().expect("names") {
        let rgb = Color(std::array::from_fn(|n| number(&one[0][n]) as u8));
        let text = one[1].as_str().expect("a name");
        assert_eq!(rgb.is(text), one[2] == true, "{rgb:?} {text}");
        assert_eq!(rgb.to_string(), one[3].as_str().expect("a colour"));
    }
}

#[test]
fn things_stand_out_in_the_same_way() {
    for (n, one) in load()["pictures"]
        .as_array()
        .expect("pictures")
        .iter()
        .enumerate()
    {
        let size = |name: &str| number(&one[name]) as usize;
        let picture = paint(size("wide"), size("high"), &one["steps"]);
        let part = picture.view().cut(box_of(&one["part"]));
        let base = ground(part);
        assert_eq!(json!(base), one["ground"], "the ground of {n}");
        let much = one["variety"].as_f64().expect("a number");
        assert!(
            (variety(part) - much).abs() < 1e-12,
            "how many colours {n} has"
        );
        let mask = apart(part, base, 14);
        assert_eq!(
            crc(mask.bytes()),
            number(&one["apart"]) as u32,
            "what stands out in {n}"
        );
        let least = one["blobs"][0].as_f64().expect("a number");
        let found = blobs(&mask, least, number(&one["blobs"][1]) as usize);
        assert_eq!(found, boxes(&one["blobs"][2]), "things in {n}");
        let things = whole(&found, &mask);
        assert_eq!(things, boxes(&one["whole"]), "whole things in {n}");
        assert_eq!(in_order(&things), boxes(&one["order"]), "the order in {n}");
        assert_eq!(json!(ink(part)), one["ink"], "what is written in {n}");
        let line = line_of(part).map(|line| json!([line.wide, line.high, crc(bgr(line.view()))]));
        assert_eq!(line.unwrap_or_default(), one["line"], "the line of {n}");
        let name = one["only"][0].as_str().expect("a colour");
        let mask = only(part, &Wanted::of(name)).expect("a colour");
        assert_eq!(
            crc(mask.bytes()),
            number(&one["only"][1]) as u32,
            "only {name} in {n}"
        );
        let mut steps = one["steps"].clone();
        steps
            .as_array_mut()
            .expect("steps")
            .push(json!(["noise", one["between"][0], 16]));
        let other = paint(size("wide"), size("high"), &steps);
        let most = number(&one["between"][1]) as u8;
        let mask = between(picture.view(), other.view(), most);
        assert_eq!(
            crc(mask.bytes()),
            number(&one["between"][2]) as u32,
            "what is new in {n}"
        );
    }
}

#[test]
fn a_smaller_copy_has_the_same_dots() {
    let mut wrong = vec![];
    let all = load();
    let all = all["smaller"].as_array().expect("pictures");
    for one in all {
        let size = |name: &str| number(&one[name]) as usize;
        let picture = paint(size("wide"), size("high"), &one["steps"]);
        let to = [0, 1].map(|n| number(&one["to"][n]) as usize);
        let small = smaller(picture.view(), to[0], to[1]);
        if crc(bgr(small.view())) != number(&one["dots"]) as u32 {
            wrong.push(format!("{}x{} to {to:?}", size("wide"), size("high")));
        }
    }
    assert!(
        wrong.is_empty(),
        "{} of {}: {wrong:?}",
        wrong.len(),
        all.len()
    );
}

#[test]
fn many_small_things() {
    for (n, one) in load()["many"]
        .as_array()
        .expect("pictures")
        .iter()
        .enumerate()
    {
        let picture = paint(640, 400, &one["steps"]);
        let mask = apart(picture.view(), [40; 3], 14);
        let found = blobs(&mask, 1.0, number(&one["join"]) as usize);
        assert_eq!(
            found.len(),
            number(&one["count"]) as usize,
            "how many in {n}"
        );
        if found.len() < 400 {
            // Of more than that only the largest are looked at. Which ones of the same size, that depends on the PC in Python
            let text: Vec<String> = found
                .iter()
                .map(|one| format!("[{}]", one.map(|n| n.to_string()).join(", ")))
                .collect();
            let text = format!("[{}]", text.join(", ")); // as Python writes it
            assert_eq!(
                crc(text.bytes()),
                number(&one["boxes"]) as u32,
                "the things in {n}"
            );
        }
    }
}
