//! Whole programs with their eyes and hands, in invented games: what they print and click, what is wrong with them and what ends them is what the live
//! Python app has seen. See migration/plays/playing.py.
#![cfg(windows)]

use serde_json::{Value, json};
use std::sync::{Arc, atomic::Ordering};
use xenode_hands::world::World;
use xenode_reflex::{
    fingers::Fingers,
    playing::{Stage, play as run},
};
use xenode_theatre::{
    Theatre,
    play::{self, Play, written},
};

/// Without the places in the memory.
fn place(text: &str) -> String {
    let mut out = String::new();
    let mut rest = text;
    while let Some(at) = rest.find("0x") {
        out += &rest[..at + 2];
        rest = &rest[at + 2..];
        let is = |b: &u8| b.is_ascii_digit() || (b'A'..=b'F').contains(b);
        if rest.bytes().take_while(is).count() == 16 {
            rest = &rest[16..];
        }
    }
    out + rest
}

fn playing(play: &Play) -> (Vec<Value>, Value) {
    let args = &play.args;
    let own = play.piece.own;
    let (stage, body, over) = play::on(Theatre::new(play.piece.clone()), own, vec![]);
    let win = stage.info(11).expect("a window");
    let mut hands = Fingers::new(&body, &win);
    hands.painted = args["painted"] == true;
    let line = body.line.clone();
    hands.shown = Some(Box::new(move |x, y| {
        let told = xenode_hands::said([("x", x.into()), ("y", y.into()), ("verb", "fast".into())]);
        line.emit("target", told);
    }));
    let number = |value: &Value| value.as_f64().expect("a number");
    let scale = match &args["scale"] {
        Value::Array(two) => (number(&two[0]), number(&two[1])),
        one => (number(one), number(one)),
    };
    let page = args["page"].as_array();
    let page = page.map(|all| std::array::from_fn(|n| number(&all[n]) as i32));
    let [l, t, r, b] = win.rect;
    let world: Arc<dyn World> = stage.clone();
    let set = Stage {
        lens: world.clone().lens(win.rect).expect("the window"),
        hands,
        reader: world.reader(),
        size: (r - l, b - t),
        page,
        scale,
    };
    let code = args["code"].as_str().expect("a program");
    let stopped = move || Ok(over.load(Ordering::SeqCst));
    let done = run(code, set, number(&args["seconds"]), stopped);
    assert!(done.broken.is_none());
    let said: Vec<String> = done.said.iter().map(|one| place(one)).collect();
    let out = json!({
        "fault": place(&done.fault), "why": done.why, "said": said, "seconds": done.seconds, "clicks": done.clicks,
        "keys": done.keys, "looks": done.looks, "at": done.at,
    });
    (stage.log().into_iter().map(written).collect(), written(out))
}

#[test]
fn programs_are_played_as_in_python() {
    play::all("playing", playing);
}
