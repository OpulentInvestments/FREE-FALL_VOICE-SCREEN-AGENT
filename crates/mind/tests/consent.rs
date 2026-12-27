//! The question about cookies: the button that refuses them is the one that the Python app takes, on pages as its tests know them and on made-up
//! ones. After test_consent.py.

use serde_json::{Value, json};
use xenode_fixtures::Fixtures;
use xenode_mind::{consent::refusal, rows::Row};

fn rows(all: &Value) -> Vec<Row> {
    serde_json::from_value(all.clone()).expect("rows")
}

#[test]
fn cookies_are_refused_as_in_python() {
    let all = Fixtures::read("ported").only(&["consent."]);
    all.check("consent.refusal", |call| {
        let rows = rows(&call.args()[0]);
        match refusal(&rows) {
            None => Value::Null,
            // The same button: its name and its place
            Some(one) => {
                let theirs: Option<Row> = serde_json::from_value(call.result().clone()).ok();
                if theirs.is_some_and(|them| them.title == one.title && them.rect == one.rect) {
                    call.result().clone()
                } else {
                    json!([one.title, one.rect])
                }
            }
        }
    });
    all.over();
}
