//! Chess on an invented board: every look, every click and every word is what the Python app has done there. See migration/plays/board.py.
#![cfg(windows)]

mod common;

use common::Pretend;
use serde_json::{Value, json};
use std::sync::Arc;
use xenode_agent::{Ahead, Eyes, Memo, Start, Ways};
use xenode_theatre::{
    Theatre,
    play::{self, told, written},
};

#[test]
fn games_are_played_like_in_python() {
    let folder = common::own_folder();
    std::fs::create_dir_all(&folder).expect("a folder");
    play::all("board", |play| {
        let args = &play.args;
        let stage = Arc::new(Theatre::new(play.piece.clone()));
        let desk = Pretend::new(&stage, args);
        let mut tasks = vec![(args["task"].clone(), Value::Null)];
        for one in args["then"].as_array().into_iter().flatten() {
            tasks.push((one[0].clone(), one[1].clone()));
        }
        let (mut out, mut memo) = (vec![], args["memo"].clone());
        for (task, answers) in tasks {
            if !answers.is_null() {
                desk.answers(&answers);
            }
            let known: Memo = if memo.is_null() {
                Memo::default()
            } else {
                serde_json::from_value(memo.clone()).expect("a memo")
            };
            let mut eyes = Eyes::new(Start {
                world: stage.clone(),
                line: desk.clone(),
                desk: desk.clone(),
                beside: Arc::new(|act| act()),
                own: play.piece.own,
                focus: 0,
                task: task.as_str().expect("a task"),
                memo: known,
                ways: Ways::default(),
                ahead: Ahead::default(),
            });
            let one = match eyes.work(args["seconds"].as_f64().unwrap_or(1800.0)) {
                Ok(one) => told(one),
                Err(why) => json!(format!("{why:?}")),
            };
            memo = json!({"chess": one["chess"]});
            out.push(one);
        }
        (stage.log().into_iter().map(written).collect(), json!(out))
    });
}
