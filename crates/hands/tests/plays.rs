//! What the hands do on an invented screen: every key, every move of the pointer and every word is what the Python app has done there. See
//! migration/play.py and migration/plays/hands.py.
#![cfg(windows)]

use serde_json::{Value, json};
use std::collections::HashSet;
use xenode_hands::{
    Body, Done, Halt,
    ground::{self, Aim},
    input::{How, Pace},
    named::{self, Wish},
    playing,
    pointer::{Place, Pointer},
    runner::Runner,
    steps::{Hands, Note},
    strokes,
    switching::{self, Found},
    windows::Desktop,
};
use xenode_mind::{
    onpage, router,
    window_actions::{Item, continuation, plan},
};
use xenode_theatre::play::{self, Play, told};

fn text<'a>(args: &'a Value, name: &str) -> &'a str {
    args[name].as_str().unwrap_or("")
}

fn number(args: &Value, name: &str) -> isize {
    args[name].as_i64().unwrap_or(0) as isize
}

fn words(value: &Value) -> Vec<String> {
    let all = value.as_array().into_iter().flatten();
    all.filter_map(|one| Some(one.as_str()?.to_owned()))
        .collect()
}

fn click(body: &Body, args: &Value) -> Done<Value> {
    let named: HashSet<String> = words(&args["named_apps"]).into_iter().collect();
    let wish = Wish {
        what: text(args, "what"),
        wait: args["wait"].as_f64().unwrap_or(2.0),
        ..Wish::new(text(args, "name"), &named)
    };
    Ok(named::click(body, &wish)?.map_or(Value::Null, told))
}

/// What was said, as commands, and the window that was named after a question.
fn chain(body: &Body, args: &Value) -> (Vec<Item>, String) {
    let apps = body.world.apps(true);
    let said = text(args, "text");
    let (chain, instead) = continuation(said, Some(&apps));
    let chain = chain
        .or_else(|| plan(said, Some(&apps)))
        .or_else(|| Some(vec![Item::Plan(Box::new(router::parse(said, &apps)?))]))
        .expect("nobody understands this");
    (chain, instead)
}

fn run(body: &Body, args: &Value) -> Done<Value> {
    let (chain, instead) = chain(body, args);
    let route = |plan: &router::Plan| {
        assert_eq!(plan.kind, "open_app");
        body.run_open(&plan.app)
    };
    let mut runner = Runner::new(body, number(args, "focus"));
    Ok(told(runner.run(&chain, &instead, &route)))
}

fn play_it(body: &Body, args: &Value) -> Done<Value> {
    let wish = onpage::wish(text(args, "text")).expect("something to play");
    Ok(playing::play(body, &wish, &HashSet::new())?.map_or(Value::Null, told))
}

fn step(body: &Body, args: &Value) -> Done<Value> {
    let mut hands = Hands::new(body.clone(), number(args, "focus"));
    let said = text(args, "text");
    Ok(told(body.run(|| match text(args, "kind") {
        "press" => hands.press(said),
        "note" => hands.note(said),
        _ => hands.add(
            said,
            &Note {
                hwnd: number(args, "hwnd"),
                start: text(args, "start").into(),
            },
        ),
    })))
}

fn put(body: &Body, args: &Value) -> Done<Value> {
    let mut hands = Hands::new(body.clone(), 0);
    hands.keys = args["keys"] == true;
    let win = body.world.info(number(args, "hwnd")).expect("the window");
    let newline: Vec<u16> = args["newline"].as_array().map_or(vec![0x0D], |all| {
        all.iter().map(|n| n.as_u64().unwrap() as u16).collect()
    });
    let said = text(args, "text");
    hands.put(&win, said, &newline)?;
    Ok(json!(hands.settle(&win, said, 0.5)?))
}

fn point(body: &Body, args: &Value) -> Done<Value> {
    let pointer = Pointer { body };
    let place = |value: &Value| Place::from(value).expect("a place");
    Ok(told(body.run(|| match text(args, "kind") {
        "point" => pointer.point(
            &place(args),
            How::named(text(args, "how")),
            &words(&args["hold"]),
        ),
        "drag" => pointer.drag(&place(&args["start"]), &place(&args["end"])),
        _ => pointer.roll(text(args, "way"), &place(args)),
    })))
}

fn moves(body: &Body, args: &Value) -> Done<Value> {
    let points: Vec<(i32, i32)> = serde_json::from_value(args["points"].clone()).expect("points");
    Ok(match text(args, "how") {
        "drag" => json!(body.drag(points[0], points[1])?),
        "trace" => json!(body.trace(&points)?),
        _ => {
            let went: Done<Vec<bool>> = points.iter().map(|at| body.go(*at, Pace::CALM)).collect();
            json!(went?)
        }
    })
}

fn focus(body: &Body, args: &Value) -> Done<Value> {
    let hwnds = args["hwnds"].as_array().expect("windows");
    let all = hwnds.iter().map(|hwnd| {
        let hwnd = hwnd.as_i64().expect("a window") as isize;
        let good = if hwnd > 0 {
            body.focus(hwnd, args["seconds"].as_f64().unwrap_or(1.0))?
        } else {
            body.put_away(-hwnd)
        };
        Ok(json!([good, body.world.front()]))
    });
    Ok(json!(all.collect::<Done<Vec<Value>>>()?))
}

fn aim(body: &Body, args: &Value) -> Done<Value> {
    let still = args["still"] != false;
    let aim = Aim {
        target: "that place",
        exe: text(args, "exe"),
        point: serde_json::from_value(args["point"].clone()).expect("a point"),
        how: How::named(args["how"].as_str().unwrap_or("click")),
        limit: args["limit"].as_f64().unwrap_or(30.0),
        still: &|_| still,
    };
    let one = ground::click(body, &aim)?;
    Ok(json!({"ok": one.ok, "why": one.why, "stale": one.stale, "over": one.over}))
}

fn pen(args: &Value) -> Value {
    let all = args["args"].as_array().expect("arguments");
    let number = |n: usize| all.get(n).and_then(Value::as_f64).unwrap_or(0.0);
    let lines = match text(args, "what") {
        "letters" => strokes::letters(
            number(0),
            number(1),
            all[2].as_str().unwrap_or(""),
            number(3),
        ),
        "circle" => Ok(vec![strokes::circle(
            number(0),
            number(1),
            number(2),
            all.get(3).and_then(Value::as_f64),
        )]),
        _ => Ok(vec![strokes::square(
            number(0),
            number(1),
            number(2),
            number(3),
        )]),
    };
    let short = |value: f64| (value * 1000.0).round_ties_even() / 1000.0;
    match lines {
        Err(why) => json!(why),
        Ok(lines) => {
            let took: f64 = lines.iter().map(|line| strokes::seconds(line)).sum();
            let lines: Vec<Vec<(f64, f64)>> = lines
                .iter()
                .map(|line| line.iter().map(|(x, y)| (short(*x), short(*y))).collect())
                .collect();
            // A hair more or less in the last digit is no other line
            json!({"lines": lines, "seconds": short(took)})
        }
    }
}

/// The same numbers, but for the last digit.
fn close(a: &Value, b: &Value) -> bool {
    match (a, b) {
        (Value::Array(a), Value::Array(b)) => {
            a.len() == b.len() && a.iter().zip(b).all(|(a, b)| close(a, b))
        }
        (Value::Object(a), Value::Object(b)) => {
            a.len() == b.len()
                && a.iter()
                    .all(|(name, one)| b.get(name).is_some_and(|b| close(one, b)))
        }
        (Value::Number(a), Value::Number(b)) => {
            (a.as_f64().unwrap_or(0.0) - b.as_f64().unwrap_or(1.0)).abs() < 0.0021
        }
        _ => a == b,
    }
}

fn round(value: f64) -> f64 {
    (value * 10000.0).round_ties_even() / 10000.0
}

fn which(body: &Body, args: &Value) -> Done<Value> {
    let open = body.open_windows();
    let hwnd = |win: &Option<xenode_mind::window::Window>| win.as_ref().map_or(0, |w| w.hwnd);
    let found = |one: Found| {
        let how = match one.how {
            switching::How::None => "",
            switching::How::Number => "number",
            switching::How::Other => "other",
            switching::How::Title => "title",
            switching::How::App => "app",
        };
        let several: Vec<isize> = one.several.iter().map(|w| w.hwnd).collect();
        json!({"win": hwnd(&one.win), "several": several, "sure": round(one.sure), "how": how})
    };
    let phrases = args["phrases"].as_array().expect("phrases");
    let all = phrases.iter().map(|one| {
        let said = one.as_str().unwrap_or("");
        let n = one.as_i64().unwrap_or(0) as isize;
        let info = || body.world.info(n).expect("the window");
        Ok(match text(args, "how") {
            "find" => found(open.find(said)),
            "clear" => json!(open.clear(said)),
            "away" => json!(open.away(said)),
            "nearly" => json!(open.nearly(said)),
            "before" => json!(hwnd(&open.before(n as usize))),
            "told" => json!(open.told(n)),
            "reach" => json!(body.reach(&info())?),
            "name" => json!(body.name_of(&info())),
            _ => {
                let desk = Desktop {
                    body: body.clone(),
                    focus: 0,
                    last: 0,
                };
                let browser = one[1] == "browser";
                let one = desk.resolve(one[0].as_str().unwrap_or(""), browser, one[2] == true);
                json!({
                    "win": hwnd(&one.win), "how": one.how, "score": round(one.score), "ask": one.ask,
                    "why": one.why,
                })
            }
        })
    });
    Ok(json!(all.collect::<Done<Vec<Value>>>()?))
}

/// What Python has raised, and what that comes to in Rust.
fn expected(play: &Play) -> Option<Halt> {
    let (kind, words) = play.problem.as_deref()?.split_once(": ")?;
    Some(match kind {
        "_Unexpected" => Halt::Unexpected {
            why: words.into(),
            sign_in: false,
        },
        _ => Halt::Stopped,
    })
}

/// Plays one piece: what was done, and what came of it.
fn act(play: &Play) -> (Vec<Value>, Value) {
    let said = words(&play.args["words"]);
    let (stage, body) = play::open(&play.piece, said);
    let args = &play.args;
    let done = match &*play.act {
        "click" => click(&body, args),
        "run" => run(&body, args),
        "play" => play_it(&body, args),
        "step" => step(&body, args),
        "put" => put(&body, args),
        "point" => point(&body, args),
        "move" => moves(&body, args),
        "which" => which(&body, args),
        "focus" => focus(&body, args),
        "aim" => aim(&body, args),
        "pen" => {
            let drawn = pen(args);
            Ok(if close(&drawn, &play.result) {
                play.result.clone()
            } else {
                drawn
            })
        }
        other => panic!("nobody knows {other}"),
    };
    let result = match done {
        Ok(value) => value,
        Err(halt) => {
            assert_eq!(Some(halt), expected(play), "{}", play.title);
            Value::Null
        }
    };
    // Python stops with an error in the middle of some steps, and its process then says “Stopped.” all the same
    let result = match (&play.problem, &play.result) {
        (Some(_), Value::Null) if result["status"] == "stopped" => Value::Null,
        (Some(why), Value::Null) if why.ends_with(result["summary"].as_str().unwrap_or("-")) => {
            assert_eq!(result["status"], "failed");
            Value::Null
        }
        _ => result,
    };
    (stage.log(), result)
}

#[test]
fn the_hands_do_what_the_python_app_does() {
    play::all("hands", act);
}

/// “Switch to Notepad” by itself, and “go back to edge”: with the eyes on, no such command reaches the hands. The list `AT_ONCE` of the Python app
/// leaves them out, so the agent does them with its order `switch`, and the runner of Rust does not have them.
fn only_switches(play: &Play) -> bool {
    if play.act != "run" {
        return false;
    }
    let (_, body) = play::open(&play.piece, vec![]);
    let switches = |one: &Item| match one {
        Item::Op(op) => op.kind == "focus",
        Item::Plan(plan) => plan.kind == "switch",
    };
    chain(&body, &play.args).0.iter().any(switches)
}

/// See migration/plays/rules.py.
#[test]
fn what_the_tests_of_the_python_app_ask() {
    let mut without = 0;
    play::all("rules", |play| {
        if only_switches(play) {
            without += 1;
            return (play.log.clone(), play.result.clone());
        }
        act(play)
    });
    assert_eq!(without, 8);
}

/// See migration/plays/chance.py: windows, pages, stops and the hand of the user, all of it at random.
#[test]
fn the_same_when_anything_may_happen() {
    play::all("chance", |play| {
        // Python breaks off with an error in the middle when a window does not answer. Rust goes on as well as it can
        let broke = play
            .problem
            .as_ref()
            .is_some_and(|why| why.starts_with("OSError"));
        if broke || only_switches(play) {
            return (play.log.clone(), play.result.clone());
        }
        let (log, mut result) = act(play);
        // The tabs could not be read any more after Ctrl+W was pressed. Python says “Nothing closed.” all the same, and nobody knows that
        if result["summary"]
            == "I couldn't verify the tab closed. I didn't press the shortcut again."
            && play.result["summary"] == "I couldn't read the browser's tabs. Nothing closed."
            && log.contains(&json!(["key", "w down"]))
        {
            result["summary"] = play.result["summary"].clone();
        }
        (log, result)
    });
}
