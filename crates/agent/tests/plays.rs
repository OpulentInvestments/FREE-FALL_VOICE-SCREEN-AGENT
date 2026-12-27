//! Whole tasks on the invented screen: every question to the AI with its picture, every key and every line of the story is what the Python app has
//! done there. See migration/play.py and migration/plays/eyes.py.
#![cfg(windows)]

mod common;

use common::{Pretend, crc, work};
use serde_json::json;
use std::sync::{Arc, Mutex, PoisonError};
use xenode_theatre::{
    Theatre,
    play::{self, told, written},
};

#[test]
fn a_checksum() {
    assert_eq!(crc(b"123456789"), 0xCBF4_3926);
}

/// Play all pieces of a name, each with an empty memory. `XENODE_PLAYS`: only those of this name.
fn same(name: &str) {
    if std::env::var("XENODE_PLAYS").is_ok_and(|only| only != name) {
        return;
    }
    // The memory folder belongs to the process. Only one group may reset it at a time.
    static ONE: Mutex<()> = Mutex::new(());
    let _guard = ONE.lock().unwrap_or_else(PoisonError::into_inner);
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
    _ = std::fs::remove_dir_all(folder);
}

/// Made-up claims about days, prices, senders, numbers, saved files and sent messages: Rust believes and doubts the same ones, in the same words.
/// See migration/plays/facts.py: thousands of them can be made.
#[test]
fn claims_are_doubted_as_in_python() {
    same("facts");
}

/// The situations of test_agent.py and test_checks.py, for what the other pieces do not show.
#[test]
fn what_its_tests_ask_is_the_same_as_in_python() {
    same("work");
}

/// Passwords that are read out, and codes from a message: they go into their fields, and the AI hears only that. See migration/plays/forms_eyes.py.
#[test]
fn what_is_read_out_goes_into_its_field_as_in_python() {
    same("forms_eyes");
}

/// “Go to Reddit” while it is open in a tab. See migration/plays/tabs.py.
#[test]
fn a_site_that_is_open_comes_to_the_front_as_in_python() {
    same("tabs");
}

/// Frames, arrows and words of the AI around what is in the list, and windows that answer only the second time. See migration/plays/marks.py.
#[test]
fn marks_fit_to_what_is_in_the_list_as_in_python() {
    same("marks");
}

#[test]
fn whole_tasks_are_the_same_as_in_python() {
    same("eyes");
    same("more");
    same("daily");
}
