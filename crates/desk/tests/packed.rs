//! What an installer can take along, and what the app says when it is not there.
#![cfg(windows)]

mod common;

use common::Life;
use serde_json::{Value, json};
use std::{cell::RefCell, rc::Rc};
use xenode_desk::{packed::lacks, parts};

fn names() -> Vec<String> {
    lacks().into_iter().map(|one| one.0).collect()
}

#[test]
fn it_says_what_this_pc_lacks() {
    let mut life = Life::new(json!({"onboarded": true}));
    assert_eq!(
        names(),
        [
            "hearing",
            "reading",
            "chess",
            "languages of India",
            "typeface"
        ]
    );
    let lines: Rc<RefCell<Vec<String>>> = Rc::default();
    let paper = lines.clone();
    life.desk.log.live = true;
    life.desk.log.paper = Some(Box::new(move |line| {
        paper.borrow_mut().push(line.to_owned())
    }));
    life.desk.tell_lacks();
    assert_eq!(
        lines.borrow().as_slice(),
        ["LACKS   hearing, reading, chess, languages of India, typeface"]
    );
    // With its files each one is there
    for name in [
        "fonts/SuisseIntl-Regular.ttf",
        "stockfish/stockfish-windows-x86-64.exe",
        "models/ggml-silero-v6.2.0.bin",
    ] {
        life.write(name, "x");
    }
    assert_eq!(
        names(),
        ["hearing", "reading", "languages of India"],
        "a part of it is not enough"
    );
    for name in ["whisper", "ggml", "ggml-base", "ggml-cpu-x64"] {
        life.write(&format!("whisper/Release/{name}.dll"), "x");
    }
    for name in [
        "PP-OCRv6_det_small.onnx",
        "PP-OCRv6_rec_small.onnx",
        "onnxruntime.dll",
    ] {
        life.write(&format!("models/reading/{name}"), "x");
    }
    assert_eq!(names(), ["languages of India"]);
    assert!(parts::reads() && !parts::speech_model());
    for name in [
        "indic/transcribe.dll",
        "indic/ggml.dll",
        "models/Indic-Transcribe-flex-mixed-Q8_0.gguf",
    ] {
        life.write(name, "x");
    }
    assert!(names().is_empty() && parts::speech_model());
    lines.borrow_mut().clear();
    life.desk.tell_lacks();
    assert!(lines.borrow().is_empty());
}

#[test]
fn the_table_is_complete() {
    let all: Value =
        serde_json::from_str(include_str!("../../../src-tauri/parts.json")).expect("a table");
    for one in all.as_array().expect("a list") {
        let name = one["part"].as_str().expect("a name");
        let files = one["files"].as_array().expect("files");
        assert!(!files.is_empty() && one["without"].is_string(), "{name}");
        // What belongs to somebody else has its licence, and what may not be given away says so
        assert!(
            one["licences"].is_array() || one["own"].is_string(),
            "{name}"
        );
        for line in files {
            let name = line.as_str().or(line["to"].as_str()).expect("a file");
            assert!(
                !name.contains("..") && !name.contains('\\') && !name.starts_with('/'),
                "{name}"
            );
        }
    }
}
