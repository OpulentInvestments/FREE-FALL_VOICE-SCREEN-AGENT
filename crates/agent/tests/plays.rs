//! Whole tasks on the invented screen: every question to the AI with its picture, every key and every line of the story is what the Python app has
//! done there. See migration/play.py and migration/plays/eyes.py.
#![cfg(windows)]

mod common;

use common::{Pretend, crc, work};
use serde_json::json;
use std::sync::Arc;
use xenode_theatre::{
    Theatre,
    play::{self, told, written},
};

#[test]
fn a_checksum() {
    assert_eq!(crc(b"123456789"), 0xCBF4_3926);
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
