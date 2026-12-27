//! What the recogniser of Windows understands of sound in files: hear FOLDER. Only for comparing with Python.

use std::time::{Duration, Instant};
use xenode_mind::called::Called;
use xenode_sound::{
    sapi::Ear,
    windows::{Kind, rules},
};

fn main() {
    let folder = std::env::args().nth(1).expect("a folder");
    let list = std::fs::read_to_string(format!("{folder}/kinds.json")).expect("the list");
    let list: Vec<(String, String, i32, String)> = serde_json::from_str(&list).expect("a list");
    let called = Called::new("Leo");
    let began = Instant::now();
    let ears = [Kind::Call, Kind::Spell].map(|kind| {
        Ear::new(&rules(&called, kind))
            .expect("an ear")
            .expect("English")
    });
    eprintln!("loaded after {:?}", began.elapsed());
    let mut out = vec![];
    for (n, (kind, ..)) in list.iter().enumerate() {
        let pcm = std::fs::read(format!("{folder}/{n}.pcm")).expect("sound");
        let began = Instant::now();
        let fresh = std::env::var_os("FRESH").map(|_| {
            Ear::new(&rules(
                &called,
                if kind == "spell" {
                    Kind::Spell
                } else {
                    Kind::Call
                },
            ))
            .expect("an ear")
            .expect("English")
        });
        let found = fresh
            .as_ref()
            .unwrap_or(&ears[usize::from(kind == "spell")])
            .hear(&pcm, Duration::from_secs(6))
            .expect("heard");
        let took = began.elapsed().as_secs_f64();
        let words: Vec<(String, f32, Vec<(String, f32)>)> = found
            .into_iter()
            .map(|one| (one.text, one.sure, one.words))
            .collect();
        out.push((words, took));
    }
    std::fs::write(
        format!("{folder}/rust.json"),
        serde_json::to_string(&out).expect("json"),
    )
    .expect("written");
}
