//! The pieces in certain moments, held against the same moments of the Python app. See migration/pieces.py.
#![cfg(windows)]

use serde_json::Value;
use std::path::PathBuf;
use xenode_fixtures::pictures::Pictures;
use xenode_float::{
    Float,
    badges::{Board, Tag},
    caption::{Caption, Spot, There},
    field::{self, Field, LONG},
    memory::Memory,
    pill::{Around, Pill},
    stage::Monitor,
};
use xenode_glass::{
    Point, area, at, colours,
    look::Mood,
    paint::{Canvas, Painter, Picture},
    text,
};

const THEN: f64 = 100.0;

/// Paints with what it is given.
type Draw<'a> = &'a mut dyn FnMut(&mut dyn FnMut(&mut Painter));

fn number(one: &Value, name: &str, otherwise: f64) -> f64 {
    one[name].as_f64().unwrap_or(otherwise)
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

fn pill(one: &Value, screen: Monitor, draw: Draw) {
    let mut pill = Pill::default();
    pill.scale(screen);
    for step in one["says"].as_array().into_iter().flatten() {
        if let Some(keys) = one["keys"].as_str() {
            pill.sign(keys, THEN);
        }
        let mood = step[1].as_str().and_then(Mood::named);
        pill.say(step[0].as_str().unwrap_or(""), mood, THEN);
    }
    pill.wide = pill.aim;
    pill.behind = one["behind"].as_bool().is_some().then(behind);
    let how = Around {
        set: colours::DEFAULT,
        reduce: false,
        field: None,
        covered: false,
        button: false,
        resting: false,
        out: one["away"].as_bool().unwrap_or(false),
    };
    draw(&mut |p| pill.draw(p, THEN + number(one, "at", 0.0), &how));
}

fn shape(name: &str) -> field::Shape {
    match name {
        "rest" => field::Shape::Rest,
        "open" => field::Shape::Open,
        "ask" => field::Shape::Ask,
        _ => field::Shape::None,
    }
}

fn the_field(one: &Value, screen: Monitor, draw: Draw) {
    let mut pill = Pill::default();
    pill.scale(screen);
    let mut field = Field::new();
    field.fit(pill.k, pill.area, 0.0);
    let was = one["was"].as_str();
    if let Some("rest") = was {
        field.shape = field::Shape::Rest;
        field.go(field::Shape::None, pill.pill(), THEN);
        field.jump();
    }
    let before = std::mem::replace(&mut field.shape, shape(one["shape"].as_str().unwrap_or("")));
    field.go(before, pill.pill(), THEN);
    match one["way"].as_f64() {
        Some(way) => _ = field.step(THEN + way * LONG),
        None => field.jump(),
    }
    if let Some(hint) = one["hint"].as_str() {
        field.hint = hint.into();
    }
    field.entry.set(one["text"].as_str().unwrap_or(""));
    if let Some(chosen) = one["chosen"].as_array() {
        let byte = |n: usize| chosen[n].as_u64().unwrap_or(0) as usize;
        field.entry.click(byte(0), false);
        field.entry.click(byte(1), true);
    }
    field.follow();
    draw(&mut |p| field.draw(p, THEN, 0.0, colours::DEFAULT));
}

fn answer(one: &Value, screen: Monitor, draw: Draw) {
    let mut caption = Caption::new();
    caption.tune(number(one, "size", 15.0), Spot::Top);
    let lines: Vec<&str> = one["lines"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(Value::as_str)
        .collect();
    let many = !lines.is_empty();
    let text = [one["text"].as_str().unwrap_or("")];
    let there = There {
        screen,
        pointer: Point::default(),
        asks: false,
    };
    caption.present(if many { &lines } else { &text }, many, true, there, THEN);
    let now = THEN + number(one, "at", 0.0);
    if let Some(gone) = one["gone"].as_f64() {
        caption.gone = now - gone;
    }
    let name = &one["name"];
    let real = |n: usize| one["area"][n].as_i64().unwrap_or(-1) as i32;
    assert_eq!(
        caption.area,
        area(real(0), real(1), real(2), real(3)),
        "{name}: its place"
    );
    assert_eq!(
        serde_json::to_value(&caption.lines).expect("JSON"),
        one["broken"],
        "{name}: its lines"
    );
    draw(&mut |p| caption.draw(p, now, false));
}

fn thing(one: &Value, ratio: f64, draw: Draw) {
    let size = |value: f64| (value * ratio) as i32;
    let mut float = Float::new(Box::new(Memory::new(size(1920.0), size(1080.0), ratio)));
    float.pill.area.x = -5000;
    let mut thing = float.thing(&one["thing"]).expect("it has a place");
    if one.get("before").is_some() {
        thing.same(float.thing(&one["before"]).expect("it has a place"));
    }
    thing.begin(THEN, 1.0);
    let now = THEN + number(one, "at", 0.0);
    if let Some(gone) = one["gone"].as_f64() {
        thing.gone = now - gone;
    }
    let name = &one["name"];
    assert_eq!(
        Some(thing.text.as_str()),
        one["words"].as_str(),
        "{name}: its lines"
    );
    let near = |a: f64, b: &Value, far: f64| (a - b.as_f64().unwrap_or(f64::NAN)).abs() <= far;
    assert!(
        near(thing.long, &one["long"], 0.0005),
        "{name}: {} is {}",
        thing.long,
        one["long"]
    );
    let r = thing.area();
    let mine = [r.x, r.y, r.right(), r.bottom()];
    let real = |n: usize| one["area"][n].as_f64().unwrap_or(f64::NAN);
    let there = [real(0), real(1), real(0) + real(2), real(1) + real(3)];
    // It may be a little larger: it only says what has to be painted anew
    for n in 0..4 {
        let more = if n < 2 {
            there[n] - mine[n]
        } else {
            mine[n] - there[n]
        };
        assert!(
            (-0.8..12.0).contains(&more),
            "{name}: {mine:?} is {there:?}"
        );
    }
    let mut end = None;
    draw(&mut |p| end = thing.draw(p, now));
    match end {
        None => assert!(one["end"].is_null(), "{name}: the pen is still there"),
        Some(Point { x, y }) => {
            assert!(
                near(x, &one["end"][0], 0.05) && near(y, &one["end"][1], 0.05),
                "{name}: the pen is at {x} {y}, not at {}",
                one["end"]
            );
        }
    }
}

/// Numbers and the grid. See migration/badges.py.
#[test]
fn numbers_and_the_grid_look_the_same() {
    let mut pictures = Pictures::open("badges");
    for one in pictures.scenes.clone() {
        let whole =
            |value: &Value| -> Option<[i32; 4]> { serde_json::from_value(value.clone()).ok() };
        let name = one["name"].as_str().unwrap_or("");
        let (area, k) = (
            whole(&one["area"]).expect("a screen"),
            number(&one, "k", 1.0),
        );
        let mut board = Board::new(0, area, k);
        if let Some(field) = whole(&one["real"]) {
            board.grid(field);
        }
        let tags: Vec<Tag> = one["tags"]
            .as_array()
            .into_iter()
            .flatten()
            .map(|tag| Tag {
                text: tag[0].as_str().unwrap_or("").into(),
                rect: whole(&tag[1]).expect("a place"),
            })
            .collect();
        if board.field.is_some() {
            assert_eq!(board.tags, tags, "{name}");
        }
        assert_eq!(Some(board.small), one["small"].as_bool(), "{name}");
        board.tags = tags;
        board.mark = serde_json::from_value(one["at"].clone()).ok();
        let (wide, high) = Pictures::size(&one);
        let mut canvas = Canvas::new(wide, high).expect("a canvas");
        let all = canvas.whole();
        canvas.paint(all, k, |p| {
            board.draw(p, number(&one, "scaled", 1.0) != 1.0)
        });
        pictures.check(&one, canvas.dots(), 0.1);
    }
    pictures.over();
}

#[test]
fn every_piece_looks_the_same() {
    text::typeface(std::env::var_os("XENODE_TYPEFACE").map(PathBuf::from));
    let mut pictures = Pictures::open("pieces");
    for one in pictures.scenes.clone() {
        let (k, ratio) = (number(&one, "k", 1.0), number(&one, "ratio", 1.0));
        let size = |value: f64| (value * k).round() as i32;
        let screen = Monitor {
            area: area(0, 0, size(1920.0), size(1080.0)),
            work: area(0, 0, size(1920.0), size(1080.0) - 48),
            ratio,
        };
        let (wide, high) = Pictures::size(&one);
        let mut canvas = Canvas::new(wide, high).expect("a canvas");
        let all = canvas.whole();
        let mut draw = |then: &mut dyn FnMut(&mut Painter)| canvas.paint(all, ratio, then);
        match one["piece"].as_str() {
            Some("pill") => pill(&one, screen, &mut draw),
            Some("field") => the_field(&one, screen, &mut draw),
            Some("caption") => answer(&one, screen, &mut draw),
            _ => thing(&one, ratio, &mut draw),
        }
        // The Windows typeface has no slanted letters of its own. Qt sets the leaning ones half a pixel further apart
        let leans =
            one["name"] == "thing words leaning" && std::env::var_os("XENODE_TYPEFACE").is_none();
        pictures.check(&one, canvas.dots(), if leans { 35.0 } else { 0.8 });
    }
    pictures.over();
}

#[test]
fn the_middle_of_a_screen_is_found() {
    assert_eq!(at(3.0, 4.0).length(), 5.0);
    let two = [
        Monitor::new([0, 0, 2560, 1440], [0, 0, 2560, 1392], 1.25),
        Monitor::new([2560, 0, 4480, 1080], [2560, 0, 4480, 1040], 1.0),
    ];
    assert_eq!(
        (two[0].area.w, two[0].area.h, two[0].work.h),
        (2048, 1152, 1114)
    );
    let place = xenode_float::stage::logical(&two, 2570.0, 20.0).expect("on the second screen");
    assert_eq!(place, at(2570.0, 20.0));
    let place = xenode_float::stage::logical(&two, 1280.0, 720.0).expect("on the first screen");
    assert_eq!(
        (place, two[0].physical(place)),
        (at(1024.0, 576.0), (1280, 720))
    );
    assert_eq!(xenode_float::stage::logical(&two, -5.0, 0.0), None);
}
