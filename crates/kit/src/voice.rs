//! What a window says when it is read out, and what can be pressed on it by its name.

use crate::{
    item::{Item, Look},
    sheet::Sheet,
};
use xenode_glass::colours;
use xenode_py::re;

/// Something that can be pressed or chosen.
#[derive(Clone, Debug, PartialEq)]
pub struct Choice {
    pub id: String,
    /// Which segment of a pick.
    pub part: usize,
    pub name: String,
    /// Three buttons may all be called “Choose”: this tells what each is about.
    pub long: String,
    /// "button", "switch", "choice", "segment" or "page"
    pub kind: &'static str,
    /// For whatever can be on and off.
    pub on: Option<bool>,
}

/// What is written on it, without its title. Never the content of a field.
pub fn texts(sheet: &Sheet) -> Vec<String> {
    sheet
        .placed()
        .iter()
        .filter_map(|one| match &one.item {
            Item::Words(one) if re!(r"[^\W_]").has(&one.text) && one.text != sheet.title => {
                Some(one.text.trim().to_owned())
            }
            _ => None,
        })
        .collect()
}

pub fn choices(sheet: &Sheet) -> Vec<Choice> {
    let mut all = Vec::new();
    for one in sheet.placed() {
        let mut add = |id: &str, part, name: &str, long: &str, kind, on| {
            all.push(Choice {
                id: id.to_owned(),
                part,
                name: name.replace('&', ""),
                long: long.to_owned(),
                kind,
                on,
            });
        };
        match &one.item {
            Item::Button(one) if one.enabled => {
                let long = if one.about.is_empty() {
                    &one.title
                } else {
                    &one.about
                };
                add(&one.id, 0, &one.title, long, "button", None);
            }
            Item::Switch(one) => add(&one.id, 0, &one.title, &one.title, "switch", Some(one.on)),
            Item::Choice(one) => {
                let long = if one.name.is_empty() {
                    &one.title
                } else {
                    &one.name
                };
                add(&one.id, 0, &one.title, long, "choice", Some(one.on));
            }
            Item::Pick(one) => {
                for (n, title) in one.options.iter().enumerate() {
                    let long = format!("{}, {title}", one.name);
                    // A sum of money has no letters: then the longer name is its name
                    let name = if re!("[A-Za-z]").has(title) {
                        title
                    } else {
                        &long
                    };
                    add(&one.id, n, name, &long, "segment", Some(n == one.now));
                }
            }
            Item::Dot(one) => {
                let label = colours::get(&one.set).label;
                add(
                    &one.id,
                    0,
                    label,
                    &format!("{label} colour"),
                    "choice",
                    Some(one.on),
                );
            }
            Item::Page(one) => add(&one.id, 0, &one.title, &one.title, "page", Some(one.on)),
            _ => {}
        }
    }
    all
}

/// The button that a yes presses: its name, and whether it can be pressed.
pub fn main(sheet: &Sheet) -> Option<(String, String, bool)> {
    sheet.placed().iter().find_map(|one| match &one.item {
        Item::Button(one) if one.look == Look::Main => {
            Some((one.id.clone(), one.title.clone(), one.enabled))
        }
        _ => None,
    })
}

/// A line with an end.
fn ended(line: &str) -> String {
    if line.ends_with(['.', '?', '!', ':']) {
        line.to_owned()
    } else {
        format!("{line}.")
    }
}

/// All of it, with the state of every switch.
pub fn read(sheet: &Sheet) -> String {
    let state = |on: Option<bool>| on.map_or("", |on| if on { ": on" } else { ": off" });
    let names: Vec<String> = choices(sheet)
        .iter()
        .map(|one| format!("{}{}", one.name, state(one.on)))
        .collect();
    let lines = std::iter::once(sheet.title.clone())
        .chain(texts(sheet))
        .chain([format!("You can say: {}, or close", names.join(", "))]);
    lines.map(|line| ended(&line)).collect::<Vec<_>>().join(" ")
}
