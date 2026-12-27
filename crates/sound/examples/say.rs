//! Writes phrases of the Windows voice into files, for comparing with Python: say LIST.json FOLDER. The list has `[voice, rate, words]` each, and the
//! files are called 0.pcm, 1.pcm and so on. Nothing is played.

#[path = "../tests/common/mod.rs"]
mod common;

fn main() {
    let mut args = std::env::args().skip(1);
    let (list, folder) = (args.next().expect("a list"), args.next().expect("a folder"));
    let list = std::fs::read_to_string(list).expect("the list");
    let list: Vec<(String, i32, String)> = serde_json::from_str(&list).expect("a list");
    for (n, (voice, rate, text)) in list.iter().enumerate() {
        let sound = common::say(voice, *rate, text).expect("the voice");
        std::fs::write(format!("{folder}/{n}.pcm"), &sound).expect("written");
        println!("{n} {} {text}", sound.len());
    }
}
