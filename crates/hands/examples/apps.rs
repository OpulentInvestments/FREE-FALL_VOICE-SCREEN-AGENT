//! How many apps the Start menu has, and how long it takes to ask: apps [FILE]. The names go only into that file.

fn main() {
    let began = std::time::Instant::now();
    let all = xenode_hands::startmenu::listed().expect("the Start menu");
    println!("{} apps in {} ms", all.len(), began.elapsed().as_millis());
    if let Some(path) = std::env::args().nth(1) {
        let text = serde_json::to_string(&all).expect("JSON");
        std::fs::write(path, text).expect("written");
    }
}
