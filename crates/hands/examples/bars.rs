//! Tabs, the address and scrolling in a browser on a desktop that nobody sees: bars DESKTOP OUT.json
//!
//! The same is done by migration/bars.py. No key is pressed and no pointer moves: the browser does it itself.

use serde_json::{Value, json};
use std::{thread::sleep, time::Duration};
use windows::{
    Win32::{Foundation::GENERIC_ALL, System::StationsAndDesktops::*},
    core::HSTRING,
};
use xenode_hands::{
    real::Real,
    world::{Tab, World},
};

fn main() {
    let args: Vec<String> = std::env::args().collect();
    // SAFETY: this thread has no window. The desktop stays open until the program is over.
    unsafe {
        let desktop = OpenDesktopW(
            &HSTRING::from(&args[1]),
            DESKTOP_CONTROL_FLAGS(0),
            false,
            GENERIC_ALL.0,
        );
        SetThreadDesktop(desktop.expect("that desktop")).expect("we are there");
    }
    let world = Real::new();
    let mut all = world.top_windows().into_iter();
    let win = all.find(|w| w.exe == "msedge.exe").expect("a browser");
    let free = &mut || true;
    let mut out: Vec<Value> = vec![];
    let tabs = || world.tabs(&win).expect("its tabs");
    let told = |out: &mut Vec<Value>| {
        sleep(Duration::from_millis(600));
        let one = |tab: &Tab| json!([tab.title, tab.rect, tab.active, tab.host]);
        out.push(json!(["tabs", tabs().iter().map(one).collect::<Vec<_>>()]));
        out.push(json!(["address", world.address(&win, false)]));
    };
    _ = world.rows(&win, true);
    sleep(Duration::from_secs(1));
    told(&mut out);
    out.push(json!([
        "address with the cursor",
        world.address(&win, true)
    ]));
    for turn in 0..2 {
        for (way, amount) in [
            ("up", "top"),
            ("down", "bit"),
            ("down", "page"),
            ("down", "lot"),
            ("down", "bottom"),
            ("down", "page"),
            ("up", "page"),
            ("up", "top"),
            ("up", "bit"),
        ] {
            sleep(Duration::from_millis(300));
            let moved = world.scroll(&win, way, amount, free);
            out.push(json!([format!("{way} {amount}"), moved]));
        }
        let chosen = world.choose_tab(&win, &tabs()[turn + 1], true, free);
        out.push(json!(["choose", chosen.expect("an answer")]));
        told(&mut out);
    }
    let gone = Tab {
        title: "x".into(),
        rect: [1, 2, 3, 4],
        active: false,
        host: "x".into(),
    };
    let chosen = world.choose_tab(&win, &gone, true, free);
    out.push(json!(["a tab that has moved", chosen.expect("an answer")]));
    let chosen = world.choose_tab(&win, &tabs()[0], false, free);
    out.push(json!(["choose by its title", chosen.expect("an answer")]));
    told(&mut out);
    let keep = tabs()
        .into_iter()
        .find(|tab| tab.active)
        .expect("one")
        .title;
    let closed = world.close_tabs(&win, &mut |title| title != keep, free);
    out.push(json!(["close", closed.expect("an answer")]));
    sleep(Duration::from_millis(600));
    told(&mut out);
    std::fs::write(&args[2], serde_json::to_string_pretty(&out).expect("JSON")).expect("written");
}
