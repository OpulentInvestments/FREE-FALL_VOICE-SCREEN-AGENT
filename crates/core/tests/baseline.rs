use std::fs;

use serde_json::{Value, json, to_value};
use tempfile::tempdir;
use xenode_desktop_core::{
    ErrorCode,
    notes::{FILE_NAME, NotesStore},
    preview::{preview, preview_line},
};

#[test]
fn windows_lines_match_the_captured_parser() {
    let cases: Vec<Value> = serde_json::from_str(include_str!(
        "../../../migration/fixtures/command-lines.json"
    ))
    .unwrap();
    for case in cases {
        let input = case["input"].as_str().unwrap();
        let result = to_value(preview_line(input, 1)).unwrap();
        assert_eq!(result, case["expected"], "{input}");
    }
}

#[test]
fn command_preview_preserves_row_numbers_and_limits_input() {
    let lines = preview("click 10 20\r\n\r\npress delete").unwrap();
    assert_eq!(lines.len(), 3);
    assert!(lines[1].result.is_none());
    assert_eq!(lines[2].line, 3);
    assert_eq!(
        preview(&"a".repeat(65_537)).unwrap_err().code,
        ErrorCode::InvalidInput
    );
}

#[test]
fn notes_match_the_captured_operations_and_file_contents() {
    let directory = tempdir().unwrap();
    let file = directory.path().join(FILE_NAME);
    let store = NotesStore::new(directory.path().to_owned(), None);
    let cases: Vec<Value> =
        serde_json::from_str(include_str!("../../../migration/fixtures/app-notes.json")).unwrap();
    for case in cases {
        let args = case["args"].as_array().unwrap();
        let arg = |i: usize| args[i].as_str().unwrap();
        let op = case["op"].as_str().unwrap();
        let result = match op {
            "list" => store.list().map(|notes| {
                Value::Object(
                    notes
                        .into_iter()
                        .map(|item| (item.app, json!(item.lines)))
                        .collect(),
                )
            }),
            "add" => store
                .add(arg(0), arg(1))
                .map(|entry| json!([entry.app, entry.lines])),
            "lookup" => Ok(json!(
                store.for_app(arg(0)).map(|entry| (entry.app, entry.lines))
            )),
            "remove" => store.remove(arg(0)).map(|name| json!(name)),
            "clear" => store.clear().map(|()| Value::Null),
            other => panic!("unknown fixture operation {other}"),
        };
        match result {
            Ok(value) => assert_eq!(value, case["value"], "{op}"),
            Err(error) => assert_eq!(json!(error.message), case["error"], "{op}"),
        }
        let on_disk = if file.exists() {
            serde_json::from_slice(&fs::read(&file).unwrap()).unwrap()
        } else {
            Value::Null
        };
        assert_eq!(on_disk, case["file"], "{op}");
    }
}

#[test]
fn legacy_import_preserves_bytes_and_does_not_revive_cleared_notes() {
    let legacy = tempdir().unwrap();
    let local = tempdir().unwrap();
    let original = legacy.path().join(FILE_NAME);
    let bytes = br#"{"version":1,"apps":{"Editor":["Original"]}}"#;
    fs::write(&original, bytes).unwrap();
    let store = NotesStore::new(local.path().to_owned(), Some(original.clone()));
    assert_eq!(store.list().unwrap()[0].lines, ["Original"]);
    assert_eq!(fs::read(local.path().join(FILE_NAME)).unwrap(), bytes);
    store.clear().unwrap();
    assert!(store.list().unwrap().is_empty());
    assert_eq!(fs::read(&original).unwrap(), bytes);
}

#[test]
fn an_existing_destination_and_unreadable_data_are_not_overwritten() {
    let legacy = tempdir().unwrap();
    let local = tempdir().unwrap();
    let original = legacy.path().join(FILE_NAME);
    fs::write(&original, br#"{"apps":{"Editor":["Old"]}}"#).unwrap();
    let destination = local.path().join(FILE_NAME);
    fs::write(&destination, b"invalid data").unwrap();
    let store = NotesStore::new(local.path().to_owned(), Some(original));
    assert_eq!(
        store.add("Editor", "New").unwrap_err().code,
        ErrorCode::Storage
    );
    assert_eq!(fs::read(destination).unwrap(), b"invalid data");
}

#[test]
fn concurrent_writers_do_not_lose_one_anothers_notes() {
    let directory = tempdir().unwrap();
    let store = NotesStore::new(directory.path().to_owned(), None);
    std::thread::scope(|scope| {
        for value in 0..5 {
            let store = &store;
            scope.spawn(move || store.add("Editor", &format!("Note {value}")).unwrap());
        }
    });
    assert_eq!(store.list().unwrap()[0].lines.len(), 5);
}
