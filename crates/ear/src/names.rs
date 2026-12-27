//! Names that a person might say, from the window in front: chats, links, songs, tabs and buttons. They stay on this PC.

use serde_json::{Map, Value};
use std::collections::HashSet;
use xenode_hands::{Body, Line, named::usable, windows::app_windows};
use xenode_mind::{
    launcher::BROWSER_EXES,
    names::PRESSABLE,
    onpage,
    rows::{Row, TEXT},
    window::Area,
};
use xenode_py::{Str, re};

/// a line of a list, of a tree, of a table
pub const ROWS: &[i32] = &[50007, 50024, 50029];
pub const FRAME_OF_WINDOW: &[&str] = &[
    "minimize",
    "maximize",
    "restore",
    "close",
    "back",
    "refresh",
    "app bar",
    "tab bar",
    "new tab",
    "close tab",
    "search tabs",
    "play",
    "pause",
];
/// So many names at most.
const MOST: usize = 400;

/// The names among these: what a control is called, and its kind.
pub fn names_of<'a>(entries: impl IntoIterator<Item = (&'a str, i32)>) -> Vec<String> {
    let mut found: Vec<String> = vec![];
    for (title, kind) in entries {
        let title = title.bare();
        let song = re!(r"play (.+) by (.+)", "i").full(title);
        let parts = match &song {
            Some(song) => vec![song.g(1).to_owned(), song.g(2).to_owned()],
            None => vec![re!(r"^play (?!all\b)", "i").sub("", title)],
        };
        for part in parts {
            let part = re!(r"^\d+\w*\s+").sub("", &part);
            let mut name = re!(r"[,|(\[]|\s\d|\s[-–·•]\s|:\s").split(&part)[0]
                .bare()
                .to_owned();
            if ROWS.contains(&kind) {
                // "Meena Iyer can you call me back": the name comes first
                let words = name.words();
                name = words[..words.len().min(9)].join(" ").head(60).to_owned();
            }
            let size = name.size();
            if 2 < size
                && size <= 60
                && name.words().len() <= 9
                && !re!(r"\d{2}|[/\\@=<>{}]").has(&name)
                && re!(r"[^\W\d_]{2}").has(&name)
                && !found.contains(&name)
                && !FRAME_OF_WINDOW.contains(&name.low().as_str())
                && !re!(r"(?i)pin|otp|code|password").is(name.words()[0])
            {
                found.push(name);
            }
        }
    }
    found.truncate(MOST);
    found
}

/// The names in a window. What can be played comes first, under the name that the page has for it alone.
pub fn names_on(rows: &[Row], area: Area) -> Vec<String> {
    let songs = if rows.iter().any(|row| !row.value().is_empty()) {
        onpage::items(rows, area)
    } else {
        vec![]
    };
    let songs = songs.iter().map(|one| (one.title.as_str(), TEXT));
    let rest = rows
        .iter()
        .filter(|row| row.kind == TEXT || PRESSABLE.contains(&row.kind))
        .map(|row| (row.title.as_str(), row.kind));
    names_of(songs.chain(rest))
}

/// Nobody to tell anything, and nothing that stops it: names are only looked at.
pub struct Nobody;

impl Line for Nobody {
    fn emit(&self, _: &str, _: Map<String, Value>) {}
    fn stopped(&self) -> bool {
        false
    }
}

/// The names in the window in front, for their spelling.
pub fn on_screen(body: &Body) -> Vec<String> {
    let world = &*body.world;
    let Some(win) = app_windows(world, body.own).into_iter().next() else {
        return vec![];
    };
    if !usable(body, &win, &HashSet::new(), false) || world.hangs(win.hwnd) {
        return vec![];
    }
    let states = BROWSER_EXES.contains(&win.exe.as_str());
    match world.rows(&win, states) {
        Ok(rows) => names_on(&rows, win.rect),
        Err(_) => vec![],
    }
}
