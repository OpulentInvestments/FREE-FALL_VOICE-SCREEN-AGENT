//! The eyes and the hands of a program, one after the other, in invented games: every picture, every click and everything that is found is what the
//! live Python app has done and found there. See migration/plays/senses.py.
#![cfg(windows)]

use serde_json::{Value, json};
use std::{cell::RefCell, rc::Rc, sync::Arc, sync::atomic::Ordering};
use xenode_hands::{Line, world::World};
use xenode_program::{Args, Run, Stop as Ends, Value as Held, show};
use xenode_reflex::{
    Stop,
    colour::Color,
    fingers::Fingers,
    given::{self, Shared},
    senses::Reflex,
};
use xenode_screen::picture::Box4;
use xenode_theatre::{
    Effect, Theatre,
    play::{self, Play, written},
};

fn number(value: &Value) -> f64 {
    value.as_f64().expect("a number")
}

/// What a sense gives, as it is written down.
fn told(one: &Held) -> Value {
    if let Some(given::Held(one)) = one.as_thing() {
        let text = one.text().expect("a text");
        return json!([
            one.x,
            one.y,
            one.w,
            one.h,
            one.left,
            one.top,
            one.right,
            one.bottom,
            one.color().to_string(),
            text,
            one.t,
            one.to_string(),
        ]);
    }
    if let Some(one) = one.as_thing::<Color>() {
        return one.to_string().into();
    }
    match one {
        Held::None => Value::Null,
        Held::Bool(one) => json!(one),
        Held::Int(one) => json!(one),
        Held::Float(one) => json!(one),
        Held::Str(one) => one.as_str().into(),
        Held::List(all) => all.0.borrow().iter().map(told).collect(),
        other => panic!("nobody expects {other:?}"),
    }
}

/// What a program would hand over. `{"spot": n}` is the n-th thing that was found last.
fn held(one: &Value, last: &[Held]) -> Held {
    match one {
        Value::Null => Held::None,
        Value::Bool(one) => (*one).into(),
        Value::Number(one) => match one.as_i64() {
            Some(n) => n.into(),
            None => number(&json!(one)).into(),
        },
        Value::String(one) => one.as_str().into(),
        Value::Array(all) => Held::list(all.iter().map(|one| held(one, last)).collect()),
        Value::Object(one) => last[one["spot"].as_u64().expect("a number") as usize].clone(),
    }
}

/// This page has more parts than are looked at. Which of those of the same size are left out is up to the processor with numpy.
const MANY: &str = "a page that has many small things";

fn nearly_the_same(play: &Play, log: Vec<Value>) -> Vec<Value> {
    assert_eq!(play.log.len(), log.len());
    for (theirs, ours) in play.log.iter().zip(&log) {
        let (Some(theirs), Some(ours)) = (theirs[2].as_array(), ours[2].as_array()) else {
            assert_eq!(theirs, ours);
            continue;
        };
        assert_eq!(theirs.len(), ours.len());
        let both = theirs.iter().filter(|one| ours.contains(one)).count();
        assert!(
            both * 10 > theirs.len() * 7,
            "only {both} of {}",
            ours.len()
        );
    }
    play.log.clone()
}

fn senses(play: &Play) -> (Vec<Value>, Value) {
    let args = &play.args;
    let own = play.piece.own;
    let (stage, body, over) = play::on(Theatre::new(play.piece.clone()), own, vec![]);
    let win = stage.info(11).expect("a window");
    let mut hands = Fingers::new(&body, &win);
    hands.painted = args["painted"] == true;
    hands.silent = args["silent"].as_str().unwrap_or("").to_owned();
    let line = body.line.clone();
    hands.shown = Some(Box::new(move |x, y| {
        let told = xenode_hands::said([("x", x.into()), ("y", y.into()), ("verb", "fast".into())]);
        line.emit("target", told);
    }));
    let (there, line): (Arc<Theatre>, Arc<dyn Line>) = (stage.clone(), body.line.clone());
    let gone = args["gone"].as_i64().unwrap_or(0) as isize;
    hands.aside = Some(Box::new(move |x, y| {
        if there.window_at(x, y).is_none_or(|under| under.pid != own) {
            return false;
        }
        line.emit("aside", serde_json::Map::new());
        there.stage().happens(Effect::Gone(gone));
        true
    }));
    if let Some(some) = args["careful"].as_array().cloned() {
        hands.careful = Some(Box::new(move |x, y| {
            let holds = |one: &&Value| {
                let n = |k: usize| number(&one[k]) as i32;
                n(0) <= x && x < n(0) + n(2) && n(1) <= y && y < n(1) + n(3)
            };
            some.iter()
                .find(holds)
                .map_or(String::new(), |one| one[4].as_str().unwrap_or("").into())
        }));
    }
    let scale = match &args["scale"] {
        Value::Array(two) => (number(&two[0]), number(&two[1])),
        one => (number(one), number(one)),
    };
    let page: Box4 = std::array::from_fn(|n| number(&args["page"][n]) as i32);
    let [l, t, r, b] = win.rect;
    let world: Arc<dyn World> = stage.clone();
    let alive = Box::new(move || match over.load(Ordering::SeqCst) {
        true => Err(Stop::Over("the user stopped it".into())),
        false => Ok(()),
    });
    let lens = world.clone().lens(win.rect).expect("the window");
    let reflex = Reflex::new(
        lens,
        hands,
        world.reader(),
        (r - l, b - t),
        Some(page),
        scale,
        alive,
    );
    let shared: Shared = Rc::new(RefCell::new(reflex));
    let ways = given::given(&shared);
    let mut going = || Ok(());
    let mut run = Run::alone(&mut going);
    let mut last: Vec<Held> = vec![];
    for one in args["calls"].as_array().expect("calls") {
        let name = one[0].as_str().expect("a name");
        let plain = one[1].as_array().expect("arguments");
        let plain: Vec<Held> = plain.iter().map(|one| held(one, &last)).collect();
        let named = one[2].as_object().expect("arguments with names");
        let named = named
            .iter()
            .map(|(name, one)| (name.as_str().into(), held(one, &last)));
        let args = Args {
            named: named.collect(),
            plain,
        };
        // One key alone goes to the hands, and nothing else happens
        let way = match name {
            "write" => "type",
            name => name,
        };
        let result = if name == "key" {
            let down = matches!(args.plain[1], Held::Bool(true));
            let key = args.plain[0].as_str().expect("a key").to_owned();
            let done = shared
                .borrow_mut()
                .hands
                .key(&key, down)
                .map_err(Stop::from);
            done.map(|()| Held::None).map_err(Ends::from)
        } else {
            let way = ways
                .iter()
                .find(|one| one.0 == way)
                .expect("a sense or a hand");
            run.call(&way.1, args)
        };
        match result {
            Ok(gives) => {
                if !gives.is_none() || ["still", "read"].contains(&name) {
                    stage.write(json!(["gives", name, written(told(&gives))]));
                }
                if ["spots", "change", "flashes", "texts"].contains(&name) {
                    let found = gives.items().filter(|all| !all.is_empty());
                    last = found.unwrap_or(last);
                }
            }
            Err(Ends::Raise(why)) => {
                let why = show::error(&why).expect("words");
                stage.write(json!(["breaks", name, why]));
            }
            Err(Ends::Halt(why)) => stage.write(json!(["breaks", name, why])),
        }
    }
    let mut reflex = shared.borrow_mut();
    reflex.hands.release();
    let out = json!({
        "looks": reflex.looks, "clicks": reflex.hands.clicks, "keys": reflex.hands.keys, "at": reflex.hands.at,
        "time": reflex.time(),
    });
    let mut log: Vec<Value> = stage.log().into_iter().map(written).collect();
    if play.title == MANY {
        log = nearly_the_same(play, log);
    }
    (log, written(out))
}

#[test]
fn eyes_and_hands_are_the_same_as_in_python() {
    play::all("senses", senses);
}
