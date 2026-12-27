//! A file that the Python app has written can be read here, and the other way round. Windows seals it only for this user, so nothing of it can be
//! kept as a fixture: both have to be there at the same time.
//!
//!     XENODE_PYTHON=python.exe XENODE_LIVE=folder of the Python app   cargo test -p xenode-secrets --test both
#![cfg(windows)]

use serde_json::Value;
use std::{
    fs,
    io::Write,
    path::Path,
    process::{Command, Stdio},
};
use xenode_secrets::*;

fn hex(bytes: &[u8]) -> String {
    if bytes.is_empty() {
        return "-".into();
    }
    bytes.iter().map(|one| format!("{one:02x}")).collect()
}

fn python(what: &str, file: &Path, key: &[u8], more: &[String], given: &str) -> Option<String> {
    let (python, live) = (
        std::env::var("XENODE_PYTHON").ok()?,
        std::env::var("XENODE_LIVE").ok()?,
    );
    let script = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../migration/logins.py");
    let mut run = Command::new(python)
        .arg("-B")
        .arg(script)
        .args([&live, what])
        .arg(file)
        .arg(hex(key))
        .args(more)
        .env("PYTHONUTF8", "1")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .expect("Python");
    let mut into = run.stdin.take().expect("a way in");
    into.write_all(given.as_bytes()).expect("given");
    drop(into);
    let out = run.wait_with_output().expect("an end");
    assert!(out.status.success());
    Some(
        String::from_utf8(out.stdout)
            .expect("text")
            .trim_end()
            .to_owned(),
    )
}

#[test]
fn either_app_reads_what_the_other_has_written() {
    let all = fs::read_to_string(
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../migration/fixtures/logins.json"),
    );
    let all: Value = serde_json::from_str(&all.expect("fixtures")).expect("fixtures");
    let folder = std::env::temp_dir().join(format!("xenode-both-{}", std::process::id()));
    fs::create_dir_all(&folder).expect("a folder");
    let salt = [7; 16];
    let mut many = 0;
    for key in [
        vec![],
        stretch("kilo papa romeo delta echo mike", &salt).to_vec(),
    ] {
        let salt = if key.is_empty() { OPEN } else { salt };
        for case in all["the text in the file"]
            .as_array()
            .expect("cases")
            .iter()
            .take(5)
        {
            let text = case["result"].as_str().expect("text");
            let logins: Vec<Login> = serde_json::from_str(text).expect("logins");
            // From here to Python
            let mine = folder.join("mine.bin");
            save(&mine, &logins, &key, &salt).expect("saved");
            let Some(read) = python("read", &mine, &key, &[], "") else {
                return println!("left out: XENODE_PYTHON and XENODE_LIVE are not set");
            };
            assert_eq!(read, text);
            // From Python to here
            let theirs = folder.join("theirs.bin");
            python("write", &theirs, &key, &[hex(&salt)], text);
            assert_eq!(load(&theirs, &key).expect("opened"), logins);
            assert_eq!(
                locked(&theirs).expect("a file"),
                (salt != OPEN).then_some(salt)
            );
            assert_eq!(
                fs::read(&theirs).expect("a file")[..20],
                fs::read(&mine).expect("a file")[..20]
            );
            many += 1;
        }
    }
    _ = fs::remove_dir_all(&folder);
    println!("{many} files in each direction");
}
