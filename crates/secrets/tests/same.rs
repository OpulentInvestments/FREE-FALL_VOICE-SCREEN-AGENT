//! The store does what the Python app does with the same input.
#![cfg(windows)]

use serde_json::{Value, json};
use xenode_fixtures::Fixtures;
use xenode_secrets::*;

fn bytes(hex: &str) -> Vec<u8> {
    (0..hex.len() / 2)
        .map(|n| u8::from_str_radix(&hex[2 * n..2 * n + 2], 16).expect("two digits"))
        .collect()
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|one| format!("{one:02x}")).collect()
}

fn logins(all: &Value) -> Vec<Login> {
    serde_json::from_value(all.clone()).expect("logins")
}

#[test]
fn it_is_the_same_as_in_python() {
    let all = Fixtures::read("logins");
    all.check("vault.origin", |call| origin(call.text(0)).into());
    all.check("vault.domain", |call| domain(call.text(0)).into());
    all.check("vault.stretch", |call| {
        hex(&stretch(call.text(0), &bytes(call.text(1)))).into()
    });
    all.check("vault.code", |call| {
        let kind = match call.text(3) {
            "sha256" => Kind::Sha256,
            "sha512" => Kind::Sha512,
            _ => Kind::Sha1,
        };
        let (at, digits) = (call.args()[1].as_f64(), call.args()[2].as_u64());
        code_of(
            call.text(0),
            at.expect("a time"),
            digits.expect("digits") as usize,
            kind,
        )
        .into()
    });
    all.check("the text in the file", |call| {
        written(&logins(&call.args()[0])).as_str().into()
    });
    all.check("vault.export", |call| {
        export(&logins(&call.args()[0])).as_str().into()
    });
    all.check("vault.make", |call| {
        let (length, sets) = (call.args()[0].as_u64(), call.args()[1].as_u64());
        let mut gave = call.args()[2].as_array().expect("numbers").iter();
        let made = make(
            length.expect("a length") as usize,
            &SETS[..sets.expect("sets") as usize],
            |_| gave.next().and_then(Value::as_u64).expect("a number") as usize,
        );
        json!(made.as_str())
    });
    all.over();
}
