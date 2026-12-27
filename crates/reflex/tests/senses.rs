//! The eyes and the hands of a program, one after the other, in invented games: every picture, every click and everything that is found is what the
//! live Python app has done and found there. See migration/plays/senses.py.
#![cfg(windows)]

use serde_json::{Value, json};
use std::{cell::RefCell, rc::Rc, sync::Arc, sync::atomic::Ordering};
use xenode_hands::{Line, input::Which, world::World};
use xenode_reflex::{Stop, colour::Wanted, fingers::Fingers, senses::Reflex, spot::Spot};
use xenode_screen::picture::Box4;
use xenode_theatre::{
    Effect, Theatre,
    play::{self, Play, written},
};

fn number(value: &Value) -> f64 {
    value.as_f64().expect("a number")
}

fn told(one: &Spot) -> Value {
    let text = one.text().expect("a text");
    json!([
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
    ])
}

/// What a call is given, as far as these pieces need it.
struct Given<'a> {
    args: Vec<Value>,
    more: &'a Value,
}

impl Given<'_> {
    fn number(&self, name: &str, nth: usize, other: f64) -> f64 {
        let said = self.args.get(nth).filter(|one| one.is_number());
        said.or_else(|| self.more.get(name)).map_or(other, number)
    }

    /// The box, and whether there is one at all.
    fn part(&self, body: &Reflex, nth: usize) -> Result<Box4, Stop> {
        match self.args.get(nth).filter(|one| !one.is_null()) {
            Some(one) => body.area(std::array::from_fn(|n| number(&one[n]))),
            None => Ok(body.page),
        }
    }

    fn colour(&self) -> (Option<Wanted>, String) {
        match self.more.get("color") {
            None => (None, "None".into()),
            Some(Value::String(name)) => (Some(Wanted::of(name)), name.clone()),
            Some(one) => {
                let exact = std::array::from_fn(|n| number(&one[n]) as u8);
                (Some(Wanted::Exact(exact)), one.to_string())
            }
        }
    }
}

type Spots = Vec<Rc<Spot>>;

/// One call. What it gives, and what it has found.
fn call(body: &mut Reflex, name: &str, given: &Given) -> Result<(Value, Option<Spots>), Stop> {
    let args = &given.args;
    let place = |body: &Reflex, one: &Value| {
        (
            number(&one[0]) / body.scale.0,
            number(&one[1]) / body.scale.1,
        )
    };
    let nothing = Ok((Value::Null, None));
    let found = |spots: Spots| {
        let all: Vec<Value> = spots.iter().map(|one| told(one)).collect();
        Ok((all.into(), Some(spots)))
    };
    let text = |one: &Value| one.as_str().unwrap_or("").to_owned();
    match name {
        "color" => {
            let (x, y) = place(body, &args[0]);
            Ok((body.color(x, y)?.to_string().into(), None))
        }
        "spots" => {
            let (part, (colour, told)) = (given.part(body, 0)?, given.colour());
            found(body.spots(part, colour.as_ref(), told, given.number("small", 9, 8.0))?)
        }
        "texts" => {
            let (part, digits) = (given.part(body, 0)?, given.more["digits"] == true);
            found(body.texts(part, digits)?)
        }
        "read" => {
            let (part, digits) = (given.part(body, 0)?, given.more["digits"] == true);
            Ok((body.read(part, digits)?.into(), None))
        }
        "find" => {
            let part = given.part(body, 1)?;
            let one = body.find(&text(&args[0]), part)?;
            Ok((one.map_or(Value::Null, |one| told(&one)), None))
        }
        "change" => {
            let part = given.part(body, 0)?;
            let seconds = given.number("seconds", 1, 5.0);
            found(body.change(part, seconds, given.number("small", 9, 6.0))?)
        }
        "still" => {
            let part = given.part(body, 0)?;
            let quiet = given.number("quiet", 1, 0.15);
            Ok((
                body.still(part, quiet, given.number("seconds", 9, 5.0))?
                    .into(),
                None,
            ))
        }
        "flashes" => {
            let part = given.part(body, 0)?;
            let count = given.number("count", 9, 0.0) as usize;
            let quiet = given.number("quiet", 1, 0.6);
            found(body.flashes(part, count, quiet, given.number("seconds", 9, 12.0))?)
        }
        "wait" => {
            body.wait(number(&args[0]))?;
            nothing
        }
        "click" => {
            let which = match given.more["button"].as_str() {
                Some("right") => Which::Right,
                Some("middle") => Which::Middle,
                _ => Which::Left,
            };
            let places = match &args[..] {
                [Value::Array(all)] if all[0].is_array() => {
                    all.iter().map(|one| place(body, one)).collect()
                }
                [one] => vec![place(body, one)],
                _ => vec![place(body, &json!(args))],
            };
            for one in places {
                let times = given.number("times", 9, 1.0) as usize;
                body.click(one, which, times, given.number("hold", 9, 0.0))?;
            }
            nothing
        }
        "move" => {
            let one = place(body, &json!(args));
            body.go(one)?;
            nothing
        }
        "drag" => {
            let way: Vec<(f64, f64)> = args.iter().map(|one| place(body, one)).collect();
            if way.len() < 2 {
                return Stop::value("a drag needs two places");
            }
            body.drag(&way, given.number("seconds", 9, 0.12))?;
            nothing
        }
        "press" => {
            body.press(&text(&args[0]))?;
            nothing
        }
        "hold" => {
            let names = match &args[0] {
                Value::Array(all) => all.iter().map(text).collect(),
                one => vec![text(one)],
            };
            body.hold(&names, number(&args[1]))?;
            nothing
        }
        "key" => {
            body.hands.key(&text(&args[0]), args[1] == true)?;
            nothing
        }
        "write" => {
            body.write(&text(&args[0]))?;
            nothing
        }
        "scroll" => {
            body.scroll(number(&args[0]) as i32)?;
            nothing
        }
        other => panic!("nobody knows {other}"),
    }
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
    let mut reflex = Reflex::new(
        lens,
        hands,
        world.reader(),
        (r - l, b - t),
        Some(page),
        scale,
        alive,
    );
    let last: RefCell<Spots> = RefCell::default();
    fn given(one: &Value, last: &Spots) -> Value {
        match one {
            Value::Object(one) => {
                let spot = &last[one["spot"].as_u64().expect("a number") as usize];
                json!([spot.x, spot.y, spot.right, spot.bottom, spot.left, spot.top])
            }
            Value::Array(all) => all.iter().map(|one| given(one, last)).collect(),
            other => other.clone(),
        }
    }
    for one in args["calls"].as_array().expect("calls") {
        let name = one[0].as_str().expect("a name");
        let mut args: Vec<Value> = {
            let last = last.borrow();
            one[1]
                .as_array()
                .expect("arguments")
                .iter()
                .map(|one| given(one, &last))
                .collect()
        };
        if ["spots", "color"].contains(&name)
            && args
                .first()
                .is_some_and(|one| one.as_array().is_some_and(|all| all.len() == 6))
        {
            // A thing stands for the box around it
            args[0] = json!([args[0][4], args[0][5], args[0][2], args[0][3]]);
        }
        let result = call(
            &mut reflex,
            name,
            &Given {
                args,
                more: &one[2],
            },
        );
        match result {
            Ok((gives, found)) => {
                if !gives.is_null() || ["still", "read"].contains(&name) {
                    stage.write(json!(["gives", name, written(gives)]));
                }
                if let Some(found) = found.filter(|all| !all.is_empty()) {
                    last.replace(found);
                }
            }
            Err(Stop::Raise(_, why) | Stop::Over(why)) => {
                stage.write(json!(["breaks", name, why]));
            }
            Err(Stop::Halt(halt)) => panic!("{halt:?}"),
        }
    }
    reflex.hands.release();
    let out = json!({
        "looks": reflex.looks, "clicks": reflex.hands.clicks, "keys": reflex.hands.keys, "at": reflex.hands.at,
        "time": reflex.time(),
    });
    drop(reflex);
    (stage.log().into_iter().map(written).collect(), written(out))
}

#[test]
fn eyes_and_hands_are_the_same_as_in_python() {
    play::all("senses", senses);
}
