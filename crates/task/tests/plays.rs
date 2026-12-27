//! The way of a task through its process, as the Python app goes it: which plain commands Windows does alone, when the AI is asked, and what the
//! result says about it. See migration/plays/host.py.
#![cfg(windows)]

#[path = "../../agent/tests/common/mod.rs"]
mod common;

use common::Pretend;
use serde_json::{Value, json};
use std::sync::{Arc, Mutex, PoisonError};
use xenode_agent::Ahead;
use xenode_hands::world::World;
use xenode_secrets::Login;
use xenode_task::{Host, Order};
use xenode_theatre::{
    Theatre,
    play::{self, Play, written},
};

fn order(play: &Play) -> Order {
    let args = &play.args;
    let way = |name: &str| {
        args["ways"]
            .as_array()
            .is_some_and(|all| all.contains(&json!(name)))
    };
    Order {
        text: args["text"].as_str().unwrap_or("").into(),
        own: play.piece.own,
        focus: args["focus"].as_i64().unwrap_or(0) as isize,
        sees: args["sees"] == true,
        memo: args["memo"].clone(),
        asks_first: way("ask-first"),
        picture_always: way("picture-always"),
        step: serde_json::from_value(args["step"].clone()).expect("a step"),
        ..Order::default()
    }
}

/// The folder belongs to all tests here.
static ONE: Mutex<()> = Mutex::new(());

#[test]
fn a_task_goes_the_same_way_as_in_python() {
    same("host");
}

/// Signing in, and what was read out, on the way through the task process. See migration/plays/forms_host.py.
#[test]
fn signing_in_goes_the_same_way_as_in_python() {
    same("forms_host");
}

fn same(name: &str) {
    let _one = ONE.lock().unwrap_or_else(PoisonError::into_inner);
    let folder = common::own_folder();
    play::all(name, |play| {
        _ = std::fs::remove_dir_all(&folder);
        std::fs::create_dir_all(&folder).expect("a folder");
        if play.args["logins"].is_array() {
            let logins: Vec<Login> =
                serde_json::from_value(play.args["logins"].clone()).expect("logins");
            xenode_secrets::save(&xenode_secrets::file(), &logins, &[], &[0; 16])
                .expect("it is saved");
        }
        let stage = Arc::new(Theatre::new(play.piece.clone()));
        let desk = Pretend::new(&stage, &play.args);
        let (world, own): (Arc<dyn World>, u32) = (stage.clone(), play.piece.own);
        let mut ahead = Ahead::default();
        for step in play.args["before"].as_array().into_iter().flatten() {
            let word = |n: usize| step[n].as_str().unwrap_or("");
            match word(0) {
                "prepare" => ahead.prepare(&world, own, step[1] == true),
                "begin" => {
                    let hurried = step[3] == true;
                    ahead.begin(&world, own, word(1), word(2), Arc::new(move || hurried));
                }
                _ => {
                    let end = world.now() + step[1].as_f64().unwrap_or(0.0);
                    while world.now() < end {
                        world.sleep(0.05);
                    }
                }
            }
        }
        let host = Host {
            world,
            line: desk.clone(),
            desk: desk.clone(),
            beside: Arc::new(|act| act()),
            guard: Arc::new(|| Box::new(())),
            ahead,
        };
        let mut out = host.run(&order(play));
        out.shift_remove("total_ms");
        let quiet = |line: Value| match line[1].as_str() {
            Some("failure") => json!(["emit", "failure", {}]),
            _ => written(line),
        };
        (
            stage.log().into_iter().map(quiet).collect(),
            written(Value::Object(out)),
        )
    });
}
