//! Every painted shape, held against the same one of the Python app. See migration/scenes.py.
#![cfg(windows)]

use serde_json::Value;
use std::path::PathBuf;
use xenode_fixtures::pictures::Pictures;
use xenode_glass::{
    Colour, Point, Rect, at, colours, hex,
    look::{self, Bloom, Mood},
    paint::{Canvas, Painter, Picture, round},
    rect, rgb, text,
};

fn number(one: &Value, name: &str, otherwise: f64) -> f64 {
    one[name].as_f64().unwrap_or(otherwise)
}

fn place(one: &Value) -> Point {
    at(
        one[0].as_f64().unwrap_or(0.0),
        one[1].as_f64().unwrap_or(0.0),
    )
}

fn boxed(one: &Value) -> Rect {
    let n = |n: usize| one[n].as_f64().unwrap_or(0.0);
    rect(n(0), n(1), n(2), n(3))
}

fn behind() -> Picture {
    let mut dots = Vec::new();
    for y in 0..4u32 {
        for x in 0..14u32 {
            dots.push(0xff00_0000 | (20 + 16 * x) << 16 | (90 + 30 * y) << 8 | (200 - 9 * x));
        }
    }
    Picture {
        wide: 14,
        high: 4,
        dots,
    }
}

fn paint(p: &mut Painter, one: &Value) {
    let spot = place(&one["at"]);
    let r = boxed(&one["rect"]);
    let ink: Colour = hex(one["ink"].as_str().unwrap_or("#000000"));
    let words = one["text"].as_str().unwrap_or("");
    let flag = |name: &str| one[name].as_bool().unwrap_or(false);
    let size = number(one, "size", 0.0);
    let font = || text::face(size, number(one, "weight", 400.0) as i32).styled(flag("italic"), "");
    let points: Vec<Point> = one["points"]
        .as_array()
        .into_iter()
        .flatten()
        .map(place)
        .collect();
    match one["do"].as_str().unwrap_or("") {
        "blossom" => {
            let mood = |name: &str| one[name].as_str().and_then(Mood::named);
            look::blossom(
                p,
                spot,
                size,
                number(one, "now", 0.0),
                Bloom {
                    before: mood("before"),
                    share: number(one, "share", 1.0),
                    level: number(one, "level", 0.0),
                    still: flag("still"),
                    away: flag("away"),
                    ..Bloom::new(
                        mood("look").expect("a look"),
                        one["name"].as_str().unwrap_or(colours::DEFAULT),
                    )
                },
            );
        }
        "frosted" => look::frosted(p, r, flag("behind").then(behind).as_ref()),
        "stop" => look::stop_sign(p, spot, size, flag("hot"), colours::DEFAULT),
        "capsule" => look::capsule(p, r, number(one, "radius", 0.0), number(one, "alpha", 1.0)),
        "drip" => look::drip(p, r, spot, number(one, "radius", 0.0)),
        "pen" => look::pen(
            p,
            spot,
            number(one, "radius", 0.0),
            ink,
            number(one, "share", 1.0),
        ),
        "ring" => look::ring(
            p,
            spot,
            size,
            number(one, "share", 0.0),
            number(one, "width", 0.0),
        ),
        "marquee" => look::marquee(p, r, number(one, "now", 0.0)),
        "pointer" => look::pointer(p, spot, size, number(one, "turn", 0.0)),
        "yours" => look::yours(p, spot),
        "line" => {
            let (line, _) = look::part(&look::smooth(&points), number(one, "share", 1.0));
            p.stroke(&line, &round(ink, number(one, "width", 1.0)));
        }
        "head" => {
            let path = look::smooth(&points);
            let back = path.point((1.0 - 14.0 / path.length().max(15.0)).max(0.0));
            let wide = number(one, "width", 1.0);
            p.stroke(
                &look::head(points[points.len() - 1], back, wide * 3.6 + 5.0),
                &round(ink, wide),
            );
        }
        "text" => p.text(spot, words, &font(), ink),
        "signs" => p.text(spot, words, &text::glyphs(size), ink),
        "faded" => look::faded(
            p,
            r,
            words,
            &font(),
            ink,
            number(one, "shown", 1.0),
            number(one, "soft", 1.0),
            flag("cut"),
        ),
        "ending" => look::ending(p, r, words, &font(), ink, number(one, "soft", 1.0)),
        other => panic!("{other} is not known here"),
    }
}

/// How far a scene may be off: on average for each part of a pixel, of 255. Drawn lines are cut a little differently, nobody sees that.
fn allowed(name: &str) -> f64 {
    match name {
        "star" => 2.0,
        "line" | "pointer turned" => 1.2,
        _ => 0.8,
    }
}

#[test]
fn every_shape_looks_the_same() {
    text::typeface(std::env::var_os("XENODE_TYPEFACE").map(PathBuf::from));
    let mut pictures = Pictures::open("scenes");
    for one in pictures.scenes.clone() {
        let (wide, high) = Pictures::size(&one);
        let mut canvas = Canvas::new(wide, high).expect("a canvas");
        let all = canvas.whole();
        canvas.paint(all, number(&one, "scale", 1.0), |p| {
            if let Some(ground) = one["ground"].as_str().filter(|one| !one.is_empty()) {
                p.fill_rect(rect(0.0, 0.0, 9999.0, 9999.0), hex(ground));
            }
            for draw in one["draws"].as_array().into_iter().flatten() {
                p.save();
                paint(p, draw);
                p.restore();
            }
        });
        pictures.check(
            &one,
            canvas.dots(),
            allowed(one["name"].as_str().unwrap_or("")),
        );
    }
    pictures.over();
}

#[test]
fn a_part_is_painted_like_the_whole() {
    let draw = |p: &mut Painter| {
        look::capsule(p, rect(10.0, 10.0, 80.0, 30.0), 0.0, 1.0);
        p.text(
            at(24.0, 30.0),
            "Saved",
            &text::face(14.0, 430),
            rgb(255, 255, 255),
        );
    };
    let mut one = Canvas::new(120, 60).expect("a canvas");
    let all = one.whole();
    one.paint(all, 1.0, draw);
    let before = one.picture();
    one.paint(xenode_glass::area(20, 12, 40, 21), 1.0, draw);
    assert!(
        one.picture() == before,
        "painting a part again changes nothing"
    );
}
