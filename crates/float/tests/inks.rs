//! What the AI draws: where each thing is, how large, in which colour, how its lines are broken, and what the AI is told about it, on screens of
//! 100, 125 and 150 %. Every number is that of the Python app. See migration/inks.py.
#![cfg(windows)]

use serde_json::{Value, json};
use std::path::PathBuf;
use xenode_float::{
    Float,
    field::Shape,
    memory::Memory,
    stage::Monitor,
    thing::{Kind, Thing},
};
use xenode_glass::{Rect, at, look};

/// Half a pixel of the screen cannot be seen. The widths of letters come from another library, and are a little different in the last digits.
const NEAR: f64 = 0.5;

fn screens(name: &str) -> Vec<Monitor> {
    let screen =
        |[l, t, r, b]: [i32; 4], ratio| Monitor::new([l, t, r, b], [l, t, r, b - 48], ratio);
    match name {
        "100" => vec![screen([0, 0, 1920, 1080], 1.0)],
        "125" => vec![screen([0, 0, 2400, 1350], 1.25)],
        "150" => vec![screen([0, 0, 2880, 1620], 1.5)],
        "100 and 150" => vec![
            screen([0, 0, 1920, 1080], 1.0),
            screen([1920, 0, 4800, 1620], 1.5),
        ],
        "150 and 125" => vec![
            screen([0, 0, 2880, 1620], 1.5),
            screen([-2400, 200, 0, 1550], 1.25),
        ],
        other => panic!("no screen is called {other}"),
    }
}

fn holds(all: Rect, one: Rect) -> bool {
    all.x <= one.x && all.y <= one.y && all.right() >= one.right() && all.bottom() >= one.bottom()
}

fn four(r: Rect) -> Value {
    json!([r.x, r.y, r.w, r.h])
}

/// How it looks. Everything of it lies in the part of the screen that is painted anew for it.
fn seen(one: &Thing) -> Value {
    let (path, line) = (one.path(), one.width / 2.0);
    let shape = if one.kind == Kind::Text {
        one.bounds(one.size)
    } else {
        path.bounds()
    };
    let mut tip = Value::Null;
    if one.kind == Kind::Arrow {
        let back = path.point((1.0 - 14.0 / path.length().max(15.0)).max(0.0));
        let head = look::head(
            *one.points.last().expect("an end"),
            back,
            one.width * 3.6 + 5.0,
        )
        .bounds();
        assert!(
            holds(one.area(), head.grown(line)),
            "the head of {one:?} is cut off"
        );
        tip = four(head);
    }
    assert!(holds(one.area(), shape.grown(line)), "{one:?} is cut off");
    let (first, rest) = (one.first(), one.rest());
    json!({
        "kind": one.kind.name(), "name": one.name, "at": [one.at.x, one.at.y], "points": one.points.iter().map(|q| json!([q.x, q.y])).collect::<Vec<_>>(),
        "lines": one.text, "size": one.size, "ink": one.ink.name(), "width": one.width, "filled": one.filled, "capsule": one.capsule,
        "radius": one.radius, "wide": one.wide, "high": one.high, "bold": one.bold, "italic": one.italic, "font": one.font,
        "box": four(shape), "tip": tip, "first": [first.x, first.y], "rest": [rest.x, rest.y],
    })
}

/// Where the two are different, or "".
fn apart(ours: &Value, theirs: &Value, near: f64) -> String {
    match (ours, theirs) {
        (Value::Number(a), Value::Number(b)) => {
            let (a, b) = (a.as_f64().unwrap_or(0.0), b.as_f64().unwrap_or(0.0));
            if (a - b).abs() <= near {
                String::new()
            } else {
                format!(" {a}, and Python {b}")
            }
        }
        (Value::Array(a), Value::Array(b)) if a.len() == b.len() => {
            let all = a.iter().zip(b).map(|(a, b)| apart(a, b, near));
            all.enumerate()
                .find(|one| !one.1.is_empty())
                .map_or(String::new(), |(n, why)| format!("[{n}]{why}"))
        }
        (Value::Object(a), Value::Object(b)) if a.len() == b.len() => a
            .iter()
            .map(|(name, one)| (name, apart(one, b.get(name).unwrap_or(&Value::Null), near)))
            .find(|one| !one.1.is_empty())
            .map_or(String::new(), |(name, why)| format!(".{name}{why}")),
        (a, b) if a == b => String::new(),
        (a, b) => format!(" {a}, and Python {b}"),
    }
}

fn wait(float: &mut Float, mut now: f64, end: f64) {
    while now < end {
        now = float.tick(now).max(now + 0.001).min(end);
    }
    float.tick(now);
}

/// The pill is there, and has come to rest.
fn on(name: &str) -> Float {
    let world = Memory::new(1920, 1080, 1.0);
    world.0.borrow_mut().monitors = screens(name);
    let mut float = Float::new(Box::new(world));
    float.begin(90.0);
    float.arrange(90.0);
    wait(&mut float, 90.0, 100.0);
    float
}

/// What the pill and the field below it cover.
fn cover(float: &Float) -> Rect {
    let corner = at(float.field.area.x as f64, float.field.area.y as f64);
    let field = (float.field.shape != Shape::None).then(|| float.field.capsule().moved(corner));
    float.pill.cover(field)
}

/// In the very corner of the screen Python loses a point, because the place 0,0 counts as none there. A line without its first point is nothing that
/// anybody wants, so Rust draws it.
fn in_the_corner(one: &Value) -> bool {
    let steps = one["steps"].as_array().into_iter().flatten();
    let points = steps.flat_map(|step| step[1]["points"].as_array().into_iter().flatten());
    points.into_iter().any(|at| *at == json!([0, 0]))
}

#[test]
fn drawings_are_where_they_are_in_python() {
    let own = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../migration/fixtures/inks.json");
    let file = std::env::var("XENODE_INKS").map_or(own, PathBuf::from);
    let all: Vec<Value> =
        serde_json::from_str(&std::fs::read_to_string(file).expect("drawings")).expect("drawings");
    let (mut wrong, mut things) = (vec![], 0);
    for (n, one) in all.iter().enumerate().filter(|one| !in_the_corner(one.1)) {
        let mut float = on(one["screens"].as_str().expect("screens"));
        float.facts.drawing = one["drawing"] == true;
        let mut now = 100.0;
        let cover = cover(&float);
        let gap = apart(&four(cover), &one["cover"], 0.01);
        assert!(
            gap.is_empty(),
            "the pill is somewhere else on {}: {}",
            one["screens"],
            four(cover)
        );
        let steps = one["steps"].as_array().expect("steps");
        for (step, out) in steps.iter().zip(one["out"].as_array().expect("results")) {
            let more = &step[1];
            let mut made = Value::Null;
            match step[0].as_str().expect("a step") {
                "ink" => {
                    if more["do"] != "erase" {
                        made = float.thing(more).as_ref().map_or(Value::Null, seen);
                    }
                    float.ink(more, now);
                }
                "draw" => float.draw(more, now),
                "wipe" => float.wipe(now),
                _ => {
                    let from = now;
                    now += more.as_f64().expect("seconds");
                    wait(&mut float, from, now);
                }
            }
            things += usize::from(!made.is_null());
            let told = json!(float.told());
            for (what, ours) in [("made", &made), ("told", &told)] {
                let gap = apart(ours, &out[what], NEAR);
                if !gap.is_empty() {
                    let gap: String = gap.chars().take(400).collect();
                    wrong.push(format!(
                        "{n} on {}, {what}{gap}\n   {}",
                        one["screens"],
                        step.to_string().chars().take(300).collect::<String>()
                    ));
                }
            }
        }
    }
    println!("{} plays, {things} drawings", all.len());
    assert!(
        wrong.is_empty(),
        "{} are different:\n{}",
        wrong.len(),
        wrong[..wrong.len().min(20)].join("\n")
    );
}
