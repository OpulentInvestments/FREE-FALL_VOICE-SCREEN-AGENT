//! What is said aloud, and what of a phrase was only its echo, held against the Python app. See migration/groups/voice.py.
#![cfg(windows)]

use serde_json::json;
use xenode_desk::voice;
use xenode_fixtures::Fixtures;

#[test]
fn the_voice_is_the_same() {
    let all = Fixtures::read("voice");
    all.check("spoken.short", |c| {
        json!(voice::short(
            c.text(0),
            c.arg(1, "limit").as_u64().unwrap_or(160) as usize
        ))
    });
    all.check("spoken.aloud", |c| json!(voice::aloud(c.text(0))));
    all.check("spoken.words", |c| json!(voice::words(c.text(0))));
    all.check("spoken.without_echo", |c| {
        json!(voice::without_echo(c.text(0), c.text(1)))
    });
    all.check("spoken.interrupts", |c| {
        json!(voice::interrupts(c.text(0), c.text(1)))
    });
    all.over();
}
