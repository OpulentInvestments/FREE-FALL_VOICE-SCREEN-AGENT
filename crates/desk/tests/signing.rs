//! What is said while somebody signs in is understood as in Python. See migration/groups/signing.py.
#![cfg(windows)]

use serde_json::{Value, json};
use xenode_desk::private::words::*;
use xenode_fixtures::Fixtures;

#[test]
fn it_is_understood_as_in_python() {
    let all = Fixtures::read("signing");
    let first = |text: &str| text.chars().next().unwrap_or(' ');
    all.check("private.request", |call| match request(call.text(0)) {
        Some((kind, place)) => json!([kind, place]),
        None => Value::Null,
    });
    all.check("private.numbers", |call| numbers(call.text(0)).into());
    all.check("private.code", |call| code(call.text(0)).into());
    all.check("private.code_in", |call| match code_in(call.text(0)) {
        Some((code, sender)) => json!([code, sender]),
        None => Value::Null,
    });
    all.check("private.many", |call| {
        let n = call.args()[0].as_u64().expect("a number") as usize;
        many(n, call.text(1)).into()
    });
    all.check("private.spoken_place", |call| {
        spoken_place(call.text(0)).into()
    });
    all.check("private.user_name", |call| user_name(call.text(0)).into());
    all.check("private.spoken_user", |call| {
        spoken_user(call.text(0), call.args()[1] == true).into()
    });
    all.check("private.spoken_character", |call| {
        spoken_character(first(call.text(0))).into()
    });
    all.check("private.card", |call| card(call.text(0)).into());
    all.check("private.alike", |call| {
        alike(call.text(0), call.text(1)).into()
    });
    all.check("group", |call| {
        let (some, word) = group(call.text(0));
        json!([some, word])
    });
    all.check("nobody", |call| nobody(call.text(0)).into());
    all.check("shows", |call| shows(call.text(0)).into());
    all.check("shorter", |call| shorter(call.text(0)).into());
    all.check("anew", |call| anew(call.text(0)).into());
    all.over();
}
