//! The same dots as Pillow makes. See migration/dots.py.

use serde_json::Value;
use xenode_screen::picture::{Filter, Grey, Picture};

fn bytes(of: &Value) -> (usize, usize, Vec<u8>) {
    let size = |n: usize| of["size"][n].as_u64().expect("a size") as usize;
    let text = of["dots"].as_str().expect("dots").as_bytes();
    let value = |one: u8| match one {
        b'A'..=b'Z' => one - b'A',
        b'a'..=b'z' => one - b'a' + 26,
        b'0'..=b'9' => one - b'0' + 52,
        b'+' => 62,
        _ => 63,
    } as u32;
    let mut out = Vec::new();
    for four in text.chunks(4) {
        let some = four.iter().take_while(|one| **one != b'=').count();
        let all = four.iter().fold(0u32, |all, one| {
            all << 6 | if *one == b'=' { 0 } else { value(*one) }
        });
        out.extend(&all.to_be_bytes()[1..some]);
    }
    (size(0), size(1), out)
}

fn colour(of: &Value) -> Picture {
    let (wide, high, all) = bytes(of);
    let dots = all.as_chunks::<3>().0.to_vec();
    Picture { wide, high, dots }
}

fn grey(of: &Value) -> Grey {
    let (wide, high, dots) = bytes(of);
    Grey { wide, high, dots }
}

fn four(of: &Value) -> [i32; 4] {
    std::array::from_fn(|n| of[n].as_i64().expect("a number") as i32)
}

#[test]
fn the_dots_are_those_of_pillow() {
    let all: Vec<Value> =
        serde_json::from_str(include_str!("../../../migration/fixtures/dots.json")).expect("JSON");
    for one in &all {
        let image = colour(&one["image"]);
        assert_eq!(image.grey(), grey(&one["grey"]), "in grey");
        for way in one["resized"].as_array().expect("a list") {
            let filter = match way[0].as_str() {
                Some("nearest") => Filter::Nearest,
                Some("box") => Filter::Box,
                Some("bilinear") => Filter::Bilinear,
                Some("lanczos") => Filter::Lanczos,
                _ => Filter::Bicubic,
            };
            let theirs = colour(&way[1]);
            let ours = image.resize(theirs.wide, theirs.high, filter);
            assert!(ours == theirs, "{filter:?} in colour");
            let ours = image.grey().resize(theirs.wide, theirs.high, filter);
            assert!(ours == grey(&way[2]), "{filter:?} in grey");
        }
        for part in one["crops"].as_array().expect("a list") {
            assert!(
                image.crop(four(&part[0])) == colour(&part[1]),
                "{}",
                part[0]
            );
        }
        let gap = image.grey().difference(&grey(&one["other"]));
        assert!(gap == grey(&one["gap"]), "the difference");
        assert_eq!(gap.mean(), one["mean"]);
        let limit = one["limit"].as_u64().expect("a limit") as u8;
        assert_eq!(gap.above(limit) as u64, one["above"]);
        let (least, most) = gap.extremes();
        assert_eq!(serde_json::json!([least, most]), one["extremes"]);
        let mut filled = image.clone();
        filled.fill(four(&one["box"]), [0; 3]);
        assert!(filled == colour(&one["filled"]), "a box in black");
    }
}
