use std::fs;

use rusqlite::{Connection, params_from_iter, types::Value as SqlValue};
use serde_json::{Value, to_value};
use tempfile::tempdir;
use xenode_desktop_core::{
    ErrorCode,
    history::{FILE_NAME, TaskHistory, TaskRequest},
};

#[test]
fn reads_captured_task_details_from_the_original_schema_without_modifying_it() {
    let baseline: Value = serde_json::from_str(include_str!(
        "../../../migration/fixtures/task-history.json"
    ))
    .unwrap();
    let folder = tempdir().unwrap();
    let file = folder.path().join(FILE_NAME);
    let db = Connection::open(&file).unwrap();
    db.execute_batch(baseline["schema"].as_str().unwrap())
        .unwrap();
    for (table, statement) in [
        ("tasks", "INSERT INTO tasks VALUES (?,?,?,?,?)"),
        ("notes", "INSERT INTO notes VALUES (?,?,?,?)"),
        ("history", "INSERT INTO history VALUES (?,?,?,?,?,?)"),
    ] {
        for row in baseline["rows"][table].as_array().unwrap() {
            let values = row.as_array().unwrap().iter().map(|value| match value {
                Value::Null => SqlValue::Null,
                Value::String(text) => SqlValue::Text(text.to_owned()),
                Value::Number(number) if number.is_i64() => {
                    SqlValue::Integer(number.as_i64().unwrap())
                }
                Value::Number(number) => SqlValue::Real(number.as_f64().unwrap()),
                _ => panic!("unexpected SQL fixture value"),
            });
            db.execute(statement, params_from_iter(values)).unwrap();
        }
    }
    drop(db);
    let original = fs::read(&file).unwrap();
    let history = TaskHistory::new(file.clone());

    let expected_ids: Vec<_> = baseline["recent_two"]
        .as_array()
        .unwrap()
        .iter()
        .map(|task| task["id"].to_string())
        .collect();
    let actual = history.recent(2).unwrap();
    assert_eq!(
        actual.iter().map(|task| &task.id).collect::<Vec<_>>(),
        expected_ids.iter().collect::<Vec<_>>()
    );

    let mut expected = baseline["detail"].clone();
    let id = expected["task"]["id"].to_string();
    expected["task"]["id"] = Value::String(id.clone());
    let details = history.detail(TaskRequest { id }).unwrap().unwrap();
    assert_eq!(to_value(details).unwrap(), expected);
    assert!(
        history
            .detail(TaskRequest { id: "999".into() })
            .unwrap()
            .is_none()
    );
    assert_eq!(fs::read(file).unwrap(), original);
}

#[test]
fn missing_database_stays_missing_and_bad_ids_return_structured_errors() {
    let parent = tempdir().unwrap();
    let path = parent.path().join(FILE_NAME);
    let history = TaskHistory::new(path.clone());
    assert!(history.recent(100).unwrap().is_empty());
    assert!(
        history
            .detail(TaskRequest { id: "4".into() })
            .unwrap()
            .is_none()
    );
    assert_eq!(
        history
            .detail(TaskRequest {
                id: "9223372036854775808".into()
            })
            .unwrap_err()
            .code,
        ErrorCode::InvalidInput
    );
    assert!(!path.exists());
}
