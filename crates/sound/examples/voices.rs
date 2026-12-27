//! What Silero and the speech model make of sound in files, for comparing with Python (migration/voices.py): voices FOLDER OUT [indic|silero]
//! [processor]. The third word says which of the two is loaded first: both bring a library of the same name along.

use serde_json::json;
use std::time::Instant;
use xenode_sound::{indic::Indic, silero::Silero};

const NAMES: [&str; 5] = ["Settings", "Asha Rao", "Meera Shah", "Leo", "Spotify"];

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let (folder, out) = (&args[0], &args[1]);
    let has = |word: &str| args[2..].iter().any(|one| one == word);
    let model = |language: &str| {
        let began = Instant::now();
        let model = Indic::new(has("processor"), language).expect("the speech model");
        eprintln!("loaded after {:?}", began.elapsed());
        model
    };
    let (mut ear, mut words) = if has("indic") {
        let words = model("en");
        (Silero::new().expect("Silero"), words)
    } else {
        let ear = Silero::new().expect("Silero");
        (ear, model("en"))
    };
    let names = NAMES.map(str::to_owned);
    let mut all = vec![];
    for n in 0.. {
        let Ok(pcm) = std::fs::read(format!("{folder}/{n}.pcm")) else {
            break;
        };
        ear.reset();
        let scores = ear.scores(&pcm).expect("scores");
        words.language = if n % 4 == 0 { "ta" } else { "en" }.to_owned();
        words.asked = Box::new(move || n % 5 == 0);
        let began = Instant::now();
        let found = words.read(&pcm, &names).expect("words");
        let took = began.elapsed().as_secs_f64();
        all.push(json!([scores, found.text, found.sure, found.latin, took]));
    }
    std::fs::write(out, serde_json::to_string(&all).expect("JSON")).expect("written");
}
