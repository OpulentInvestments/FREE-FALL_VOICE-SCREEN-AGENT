//! Writing by voice and changing words in a field: every key, every look and every result is what the Python app has done on the same stage. See
//! migration/plays/dictate.py.
#![cfg(windows)]

use serde_json::{Value, json};
use xenode_fixtures::Fixtures;
use xenode_hands::{
    dictate, input,
    world::{Caret, World},
};
use xenode_mind::writing::written;
use xenode_py::Str;
use xenode_theatre::{
    Theatre,
    play::{self, Play, told},
};

/// What stands in the field with the cursor, and where the cursor is.
fn field(stage: &Theatre) -> Value {
    let world: &dyn World = stage;
    let Some(win) = world.foreground() else {
        return Value::Null;
    };
    let spot = match stage.caret(&win, None) {
        Ok(Caret::In(spot)) => spot,
        Ok(Caret::Nowhere) => return Value::Null,
        Ok(Caret::Secret) => return json!("secret"),
        Err(why) => return json!(why.0),
    };
    let text = if spot.text.size() < 2000 {
        json!(spot.text)
    } else {
        json!([spot.text.size(), spot.text.tail(-40)])
    };
    let at = spot.before.map(|before| before.size());
    json!([
        text,
        at,
        spot.chosen.head(2000),
        spot.after,
        spot.lines,
        spot.name
    ])
}

/// Python finds the page of a program as “my document”, and then does not click into it: right before the click it looks for it among the usual
/// controls, and a page is none of them. Here the click is made.
const MEANT: &str = "a document";

#[test]
fn the_same_as_python() {
    play::all("dictate", |play| {
        let (log, result) = act(play);
        if play.title == MEANT {
            assert_eq!(result[0][0]["status"], "done");
            assert_eq!(result[0][1][0], "Tea and milk");
            assert_eq!(play.result[0][0]["reason"], "no_field");
            return (play.log.clone(), play.result.clone());
        }
        (log, result)
    });
}

fn act(play: &Play) -> (Vec<Value>, Value) {
    let (stage, body) = play::open(&play.piece, vec![]);
    let names: Vec<String> = serde_json::from_value(play.args["names"].clone()).unwrap_or_default();
    let focus = play.args["focus"].as_i64().unwrap_or(0) as isize;
    let (mut out, mut mark) = (vec![], json!({}));
    for step in play.args["steps"].as_array().expect("steps") {
        let (kind, mut order) = (step[0].as_str().expect("a kind"), step[1].clone());
        let all = order.as_object_mut().expect("an order");
        if let Some(wait) = all.remove("wait") {
            body.world.sleep(wait.as_f64().expect("seconds"));
        }
        if kind == "press" {
            let codes: Vec<u16> = serde_json::from_value(order["codes"].clone()).expect("keys");
            stage.send(&input::shortcut(&codes));
            continue;
        }
        if all.remove("mark") == Some(json!(true)) {
            all.extend(mark.as_object().expect("a mark").clone());
        }
        let result = dictate::run(&body, focus, names.clone(), kind, &order);
        if let Some(sum) = result.more.get("sum") {
            mark = json!({"n": result.more["n"], "sum": sum});
        }
        out.push(json!([told(result), field(&stage)]));
    }
    (stage.log(), Value::Array(out))
}

/// Said word by word, in the end the same stands there as if it had been written at once.
#[test]
fn the_end_is_the_same_as_written_at_once() {
    let mut many = 0;
    for play in play::load("dictate") {
        if !play.title.starts_with("word by word ") {
            continue;
        }
        let order = &play.args["steps"][0][1];
        let last = play.piece.later.iter().max_by(|a, b| a.0.total_cmp(&b.0));
        let words = serde_json::to_value(&last.expect("words").1[0]).expect("JSON");
        let words = words["voice"]
            .as_str()
            .and_then(|one| one.strip_prefix("words "));
        let words: Value = serde_json::from_str(words.expect("words")).expect("JSON");
        assert_eq!(words["final"], true);
        let before = play.piece.pages["home"].rows[0].value().to_owned();
        let names = ["Meier".to_owned()];
        let want = written(
            words["text"].as_str().expect("words"),
            &before,
            &names,
            order["how"] == "typed",
        );
        let (_, result) = act(&play);
        assert_eq!(
            result[0][1][0],
            json!(format!("{before}{want}")),
            "{}",
            play.title
        );
        many += 1;
    }
    assert!(many >= 66, "{many}");
}

#[test]
fn texts_are_compared_like_in_python() {
    let all =
        Fixtures::read("dictate").only(&["dictate._plain", "dictate._equal", "dictate.stamp"]);
    all.check("dictate._plain", |c| json!(dictate::plain(c.text(0))));
    all.check("dictate._equal", |c| {
        json!(dictate::equal(c.text(0), c.text(1)))
    });
    all.check("dictate.stamp", |c| json!(dictate::stamp(c.text(0))));
    all.over();
}

/// A result says how it went, never what the text is.
#[test]
fn nothing_that_was_written_is_in_a_report() {
    for play in play::load("dictate") {
        let words: Vec<String> = serde_json::to_string(&play.args["steps"])
            .expect("JSON")
            .split(|c: char| !c.is_alphanumeric())
            .filter(|word| word.chars().count() > 4)
            .map(str::to_lowercase)
            .collect();
        let known = [
            "undo", "redo", "typed", "write", "words", "field", "first", "please", "false",
            "message",
        ];
        for line in &play.log {
            if line[0] != "emit" {
                continue;
            }
            let told = line.to_string().to_lowercase();
            for word in &words {
                let own =
                    known.contains(&&**word) || play.title.to_lowercase().contains(word.as_str());
                assert!(
                    own || !told.contains(word.as_str()),
                    "{}: {told}",
                    play.title
                );
            }
        }
    }
}
