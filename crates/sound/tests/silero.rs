//! Whether somebody speaks: the same numbers as in Python, for invented sound (migration/voices.py).
//!
//! The network and its library are no part of the repository. So this only looks at something where they are: in the folder `XENODE_PARTS`, or
//! where the app finds them.
#![cfg(windows)]

#[path = "common/invented.rs"]
mod invented;

use serde_json::Value;
use xenode_sound::silero::{Silero, there};

/// Another processor computes the last places a little differently.
const NEARLY: f64 = 0.002;

#[test]
fn it_hears_what_python_hears() {
    if !there() {
        eprintln!("Silero is not on this PC: nothing was compared");
        return;
    }
    let file = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../migration/fixtures/silero.json"
    );
    let text = std::fs::read_to_string(file).expect("the fixture");
    let runs: Vec<Vec<Value>> = serde_json::from_str(&text).expect("JSON");
    let (mut ear, mut twin) = (Silero::new().expect("an ear"), Silero::new().expect("two"));
    let (mut most, mut many) = (0.0_f64, 0);
    for (n, run) in runs.iter().enumerate() {
        ear.reset();
        twin.reset();
        for (k, step) in run.iter().enumerate() {
            let sound = step[0].as_array().expect("a sound");
            let some = Value::from(sound[1..].to_vec());
            let pcm = if sound[0] == "noise" {
                invented::noise(&some)
            } else {
                invented::vowel(&some)
            };
            let scores = twin.scores(&pcm).expect("scores");
            let wanted = step[2].as_array().expect("scores");
            assert_eq!(scores.len(), wanted.len(), "run {n}, step {k}");
            for (mine, wanted) in scores.iter().zip(wanted) {
                most = most.max((f64::from(*mine) - wanted.as_f64().expect("a number")).abs());
                many += 1;
            }
            let said = ear.speech(&pcm, step[1] == true).expect("an answer");
            assert_eq!(said, step[3] == true, "run {n}, step {k}");
        }
    }
    println!("{many} scores, at most {most:.6} apart");
    assert!(most < NEARLY, "{most}");
}
