//! What the recogniser of Windows understands of sound in files: hear FOLDER. Only for comparing with Python.

use std::time::Instant;
use xenode_mind::called::Called;
use xenode_sound::windows::{Kind, Windows};

fn main() {
    let folder = std::env::args().nth(1).expect("a folder");
    let list = std::fs::read_to_string(format!("{folder}/kinds.json")).expect("the list");
    let list: Vec<(String, String, i32, String)> = serde_json::from_str(&list).expect("a list");
    let began = Instant::now();
    let ear = Windows::new(&Called::new("Leo"));
    assert!(ear.there());
    eprintln!("loaded after {:?}", began.elapsed());
    let mut out = vec![];
    for (n, (kind, ..)) in list.iter().enumerate() {
        let pcm = std::fs::read(format!("{folder}/{n}.pcm")).expect("sound");
        let began = Instant::now();
        let kind = if kind == "spell" {
            Kind::Spell
        } else {
            Kind::Call
        };
        let (words, sure) = ear.heard(kind, &pcm);
        out.push((words, sure, began.elapsed().as_secs_f64()));
    }
    let out = serde_json::to_string(&out).expect("json");
    std::fs::write(format!("{folder}/rust.json"), out).expect("written");
}
