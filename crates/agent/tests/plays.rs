//! Whole tasks on the invented screen: every question to the AI with its picture, every key and every line of the story is what the Python app has
//! done there. See migration/play.py and migration/plays/eyes.py.
#![cfg(windows)]

mod common;

use common::{Pretend, crc};
use serde_json::{Value, json};
use std::sync::Arc;
use xenode_agent::{Ahead, Drawing, Eyes, Memo, Start, Ways};
use xenode_hands::{Body, Done, Outcome};
use xenode_theatre::{
    Theatre,
    play::{self, Play, told, written},
};

#[test]
fn a_checksum() {
    assert_eq!(crc(b"123456789"), 0xCBF4_3926);
}

fn ways(told: &Value) -> Ways {
    let yes = |name: &str| told[name] == true;
    Ways {
        asks_first: yes("asks_first"),
        always: yes("always"),
        sight: told["sight"].as_str().unwrap_or("").into(),
    }
}

fn memo(told: &Value) -> Memo {
    if told.is_null() {
        return Memo::default();
    }
    let ink: Vec<Drawing> = serde_json::from_value(told["ink"].clone()).unwrap_or_default();
    let memo: Memo = serde_json::from_value(told.clone()).expect("a memo");
    assert_eq!(memo.ink, ink);
    memo
}

fn work(stage: &Arc<Theatre>, desk: &Arc<Pretend>, play: &Play) -> Done<Outcome> {
    let (args, own) = (&play.args, play.piece.own);
    let task = args["task"].as_str().expect("a task");
    let world: Arc<dyn xenode_hands::world::World> = stage.clone();
    let mut ahead = Ahead::default();
    let before = args["before"].as_array().cloned().unwrap_or_default();
    for step in &before {
        match step[0].as_str() {
            Some("prepare") => ahead.prepare(&world, own, step[1] == true),
            Some("begin") => {
                let word = |n: usize| step[n].as_str().unwrap_or("");
                let hurried = step[3] == true;
                let there = ahead.begin(&world, own, word(1), word(2), Arc::new(move || hurried));
                stage.write(json!(["begun", there]));
            }
            _ => {
                let body = Body {
                    world: world.clone(),
                    line: desk.clone(),
                    own,
                };
                body.world.sleep(step[1].as_f64().unwrap_or(0.0));
            }
        }
    }
    if !before.is_empty()
        && let Some(out) = ahead.only_that(&**stage, task)
    {
        return Ok(out);
    }
    let mut eyes = Eyes::new(Start {
        world,
        line: desk.clone(),
        desk: desk.clone(),
        beside: Arc::new(|act| act()),
        own,
        focus: args["focus"].as_i64().unwrap_or(0) as isize,
        task,
        memo: memo(&args["memo"]),
        ways: ways(&args["ways"]),
        ahead,
    });
    eyes.work(args["seconds"].as_f64().unwrap_or(1800.0))
}

/// Play all pieces of a name, each with an empty memory.
fn same(name: &str) {
    let folder = common::own_folder();
    play::all(name, |play| {
        _ = std::fs::remove_dir_all(&folder);
        std::fs::create_dir_all(&folder).expect("a folder");
        let stage = Arc::new(Theatre::new(play.piece.clone()));
        let desk = Pretend::new(&stage, &play.args);
        let out = match work(&stage, &desk, play) {
            Ok(out) => told(out),
            Err(why) => json!(format!("{why:?}")),
        };
        (stage.log().into_iter().map(written).collect(), out)
    });
}

#[test]
fn whole_tasks_are_the_same_as_in_python() {
    same("eyes");
    same("more");
}
