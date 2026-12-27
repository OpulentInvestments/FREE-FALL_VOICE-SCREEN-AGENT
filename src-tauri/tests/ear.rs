//! The program as the process that listens: it is started with `--ear`, and says in plain words what it lacks. No microphone, no model, no key: the
//! folder is empty, and `XENODE_HARMLESS` is set.
#![cfg(windows)]

use serde_json::{Value, json};
use std::{
    os::windows::process::CommandExt,
    path::Path,
    process::{Command, Stdio},
};

const NO_WINDOW: u32 = 0x0800_0000;

#[test]
fn an_ear_without_a_model_says_so_and_ends() {
    let home = Path::new(env!("CARGO_TARGET_TMPDIR")).join("no-ear");
    _ = std::fs::remove_dir_all(&home);
    std::fs::create_dir_all(&home).expect("a folder");
    let out = Command::new(env!("CARGO_BIN_EXE_xenode-desktop"))
        .args(["--ear", "0", "--language", "ta", "--server", "sarvam"])
        .env("XENODE_HOME", &home)
        .env("XENODE_PARTS", &home)
        .env("XENODE_HARMLESS", "1")
        .stdin(Stdio::null())
        .creation_flags(NO_WINDOW)
        .output()
        .expect("the program");
    let text = String::from_utf8(out.stdout).expect("text");
    let told: Vec<Value> = text
        .lines()
        .map(|line| serde_json::from_str(line).expect("JSON"))
        .collect();
    let text = "The speech model is missing on this PC.";
    assert_eq!(
        told,
        [json!({"event": "error", "why": "local", "text": text})]
    );
    assert!(out.status.success());
}
