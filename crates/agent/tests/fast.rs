//! Whole tasks through the agent and the local habit store. See migration/plays/fast.py.
#![cfg(windows)]

mod common;

use base64::{Engine, engine::general_purpose::STANDARD};
use flate2::read::ZlibDecoder;
use serde_json::{Value, json};
use std::{fs, io::Read, sync::Arc};
use xenode_memory::habits;
use xenode_theatre::{
    Theatre,
    play::{self, told, written},
};

fn saved() -> Vec<Value> {
    let mut kept = habits::load();
    for one in &mut kept {
        let row = one.as_object_mut().expect("a move");
        row.remove("last");
        if let Some(shot) = row.get_mut("shot") {
            let data = STANDARD
                .decode(shot.as_str().expect("packed picture"))
                .expect("base64");
            *shot = if data.is_empty() {
                Value::Null
            } else {
                let mut pixels = Vec::new();
                ZlibDecoder::new(&data[..])
                    .read_to_end(&mut pixels)
                    .expect("picture");
                json!(common::crc(&pixels))
            };
        }
    }
    kept
}

#[test]
fn programs_and_learned_moves_match_python() {
    let folder = common::own_folder();
    play::all("fast", |piece| {
        if folder.exists() {
            fs::remove_dir_all(&folder).expect("reset test folder");
        }
        fs::create_dir_all(&folder).expect("test folder");
        let stage = Arc::new(Theatre::new(piece.piece.clone()));
        let mut outcomes = Vec::new();
        for args in piece.args["tasks"].as_array().expect("tasks") {
            let desk = common::Pretend::new(&stage, args);
            let result =
                common::work_with_args(&stage, &desk, piece.piece.own, args).expect("task outcome");
            outcomes.push(json!({"result": told(result), "habits": saved()}));
        }
        (
            stage.log().into_iter().map(written).collect(),
            outcomes.into(),
        )
    });
    fs::remove_dir_all(folder).expect("remove test folder");
}
