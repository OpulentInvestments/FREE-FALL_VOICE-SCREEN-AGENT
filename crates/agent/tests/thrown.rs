//! Whole tasks that were thrown together by chance. See migration/plays/thrown.py. With another recording in the folder `XENODE_FIXTURES` it plays
//! that one.
#![cfg(windows)]

mod common;

use common::{Pretend, work};
use serde_json::json;
use std::sync::Arc;
use xenode_theatre::{
    Theatre,
    play::{self, told, written},
};

#[test]
fn whatever_happens_is_the_same_as_in_python() {
    let folder = common::own_folder();
    play::all("thrown", |play| {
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
