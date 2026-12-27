//! Lists, the menu of the tray and hints, held against the Python app. See migration/popups.py.
#![cfg(windows)]

use serde_json::Value;
use xenode_fixtures::pictures::Pictures;
use xenode_glass::{paint::Canvas, text};
use xenode_kit::paint::{Wear, list, menu, tip};

#[test]
fn what_opens_over_windows_is_the_same() {
    if let Ok(file) = std::env::var("XENODE_TYPEFACE") {
        text::typeface(Some(file.into()));
    }
    let mut pictures = Pictures::open("popups");
    let texts = |value: &Value| -> Vec<String> {
        value
            .as_array()
            .into_iter()
            .flatten()
            .map(|one| one.as_str().unwrap_or("").to_owned())
            .collect()
    };
    for scene in pictures.scenes.clone() {
        let dark = scene["dark"].as_bool();
        // They were recorded in a dark Windows
        let wear = Wear {
            system: true,
            ..Wear::new(dark.unwrap_or(true), "lavender", true)
        };
        let (wide, high) = Pictures::size(&scene);
        let name = scene["name"].as_str().unwrap_or("");
        let now = scene["now"].as_u64().map(|n| n as usize);
        let mut canvas = Canvas::new(wide, high).expect("a canvas");
        let whole = canvas.whole();
        match scene["kind"].as_str().unwrap_or("") {
            "list" => {
                let options = texts(&scene["options"]);
                assert_eq!(
                    (scene["wide"].as_i64(), list::high(&options)),
                    (Some(wide as i64), high),
                    "{name}"
                );
                let mut scroll = 0;
                list::reveal(&options, now.expect("one is chosen"), &mut scroll);
                assert_eq!(
                    scroll as i64,
                    -scene["first"][1].as_i64().expect("a place"),
                    "{name}"
                );
                canvas.paint(whole, 1.0, |p| {
                    list::draw(p, wide, &options, now, scroll, &wear)
                });
            }
            "menu" => {
                let lines: Vec<menu::Line> = texts(&scene["lines"])
                    .into_iter()
                    .map(|one| {
                        let (name, keys) = one.split_once('\t').unwrap_or((&one, ""));
                        (!name.is_empty()).then(|| (name.to_owned(), keys.to_owned()))
                    })
                    .collect();
                assert_eq!(menu::size(&lines), (wide, high), "{name}");
                canvas.paint(whole, 1.0, |p| menu::draw(p, &lines, now, &wear));
            }
            _ => {
                let words = scene["text"].as_str().unwrap_or("");
                assert_eq!(tip::size(words, dark.is_some()), (wide, high), "{name}");
                canvas.paint(whole, 1.0, |p| {
                    tip::draw(p, words, dark.is_some().then_some(&wear), true)
                });
            }
        }
        // The hints are written by Windows in its own coarse way
        let allowed = if name.starts_with("tip") { 8.0 } else { 0.8 };
        pictures.check(&scene, canvas.dots(), allowed);
    }
    pictures.over();
}
