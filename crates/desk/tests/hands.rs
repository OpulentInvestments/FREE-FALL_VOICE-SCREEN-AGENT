//! Mouse and keyboard on the windows of the app: hover, focus, lists, scrolling, dragging, hints, and the menu of the tray.
#![cfg(windows)]

mod common;

use common::{Life, fire};
use serde_json::json;
use xenode_cloud::keys;
use xenode_float::{
    Input, Key,
    stage::{Piece, Shape},
};
use xenode_glass::{Point, at};
use xenode_kit::{item::Item, paint::segments, sheet::id};

fn life(page: &str) -> Life {
    let mut life = Life::new(fire());
    keys::invent(&[("fireworks", "x")]);
    life.wait(0.5);
    life.desk.open_settings(page);
    life.wait(1.0);
    life
}

/// The middle of something, as it can be seen.
fn place(life: &Life, name: &str) -> Point {
    let sheet = &life.desk.window.as_ref().expect("a window").sheet;
    let one = sheet
        .placed()
        .iter()
        .find(|one| id(&one.item) == Some(name))
        .unwrap_or_else(|| panic!("no {name}"));
    let c = one.area.fine().centre();
    at(
        c.x,
        c.y - if one.inside { sheet.scroll as f64 } else { 0.0 },
    )
}

fn click(life: &mut Life, piece: Piece, at: Point) {
    life.desk.input(piece, Input::Move(at));
    let press = Input::Press {
        at,
        times: 1,
        shift: false,
    };
    life.desk.input(piece, press);
    life.desk.input(piece, Input::Release(at));
    life.wait(0.0);
}

fn click_on(life: &mut Life, name: &str) {
    life.desk
        .window
        .as_mut()
        .expect("a window")
        .sheet
        .show(name); // as somebody would scroll to it
    let at = place(life, name);
    click(life, Piece::Sheet, at);
}

fn key(life: &mut Life, key: Key) {
    life.desk.input(
        Piece::Sheet,
        Input::Key {
            key,
            shift: false,
            ctrl: false,
        },
    );
    life.wait(0.0);
}

fn write(life: &mut Life, text: &str) {
    for letter in text.chars() {
        life.desk.input(Piece::Sheet, Input::Text(letter.into()));
    }
    life.wait(0.0);
}

fn typed(life: &Life, name: &str) -> String {
    life.desk
        .window
        .as_ref()
        .expect("a window")
        .sheet
        .text(name)
        .to_owned()
}

fn page(life: &Life) -> String {
    life.desk
        .window_told()
        .1
        .split('.')
        .next()
        .unwrap_or("")
        .to_owned()
}

#[test]
fn the_window_is_in_the_middle_and_can_be_moved_and_closed() {
    let mut life = life("");
    let r = life.stage.area(Piece::Sheet);
    // A screen of 1920 x 1032 without the taskbar
    assert_eq!((r.x, r.y, r.w, r.h), (550, 176, 820, 680));
    assert_eq!(life.stage.0.borrow().focus, Some(Piece::Sheet));
    assert_eq!(life.stage.0.borrow().titles[&Piece::Sheet], "Settings");
    let press = |x, y| Input::Press {
        at: at(x, y),
        times: 1,
        shift: false,
    };
    life.desk.input(Piece::Sheet, press(500.0, 60.0));
    assert_eq!(life.stage.0.borrow().drags, Some(Piece::Sheet));
    life.stage.0.borrow_mut().drags = None;
    life.desk
        .input(Piece::Sheet, Input::Release(at(500.0, 60.0)));
    life.desk.input(Piece::Sheet, press(230.0, 600.0));
    assert_eq!(life.stage.0.borrow().drags, None, "only by its upper edge");
    life.desk
        .input(Piece::Sheet, Input::Release(at(230.0, 600.0)));
    click(&mut life, Piece::Sheet, at(772.0, 48.0));
    assert!(life.desk.window.is_none() && !life.stage.shown(Piece::Sheet));
    assert_eq!(
        life.stage.0.borrow().given,
        [77],
        "the keyboard goes back to where it was"
    );
}

#[test]
fn escape_closes_it_from_everywhere() {
    for name in ["", "page/3", "set/startup"] {
        let mut life = life("");
        if !name.is_empty() {
            click_on(&mut life, name);
        }
        key(&mut life, Key::Escape);
        assert!(life.desk.window.is_none(), "{name}");
    }
}

#[test]
fn pages_switches_and_segments() {
    let mut life = life("");
    click_on(&mut life, "page/5");
    assert_eq!(page(&life), "Safety");
    click_on(&mut life, "set/ask_first");
    assert!(life.desk.s.on("ask_first"));
    key(&mut life, Key::Tab);
    // The next one is the first of two words, and it counts
    key(&mut life, Key::Right);
    assert_eq!(life.desk.s.text("takeover"), "stop");
    key(&mut life, Key::Left);
    assert_eq!(life.desk.s.text("takeover"), "pause");
    // With the keyboard on one that does not count, an arrow only moves on
    key(&mut life, Key::Tab);
    key(&mut life, Key::Left);
    assert_eq!(life.desk.s.text("takeover"), "pause");
    key(&mut life, Key::Tab);
    write(&mut life, " ");
    assert_eq!(life.desk.s.text("takeover"), "stop");
    // A press that ends somewhere else is none
    let (a, b) = (place(&life, "set/drawing"), place(&life, "set/ask_first"));
    life.desk.input(
        Piece::Sheet,
        Input::Press {
            at: a,
            times: 1,
            shift: false,
        },
    );
    life.desk.input(Piece::Sheet, Input::Move(b));
    life.desk.input(Piece::Sheet, Input::Release(b));
    assert!(life.desk.s.on_or("drawing", true) && life.desk.s.on("ask_first"));
}

#[test]
fn arrows_go_from_page_to_page() {
    let mut life = life("");
    click_on(&mut life, "page/1");
    key(&mut life, Key::Down);
    assert_eq!(page(&life), "Plan");
    key(&mut life, Key::Up);
    key(&mut life, Key::Up);
    assert_eq!(page(&life), "General");
    key(&mut life, Key::Up);
    assert_eq!(page(&life), "General");
}

#[test]
fn colours_by_mouse_and_by_arrow() {
    let mut life = life("");
    click_on(&mut life, "dot0/rose");
    assert_eq!(
        (life.desk.s.text("colors"), life.desk.theme.set.as_str()),
        ("rose", "rose")
    );
    key(&mut life, Key::Right);
    assert_eq!(life.desk.s.text("colors"), "sunset");
    // Below it is another row, which belongs to itself
    key(&mut life, Key::Down);
    assert_eq!(life.desk.s.text("colors"), "sunset");
}

#[test]
fn a_line_is_filled_in() {
    let mut life = life("Memory");
    click_on(&mut life, "fact");
    write(&mut life, "My name is Asha");
    assert_eq!(typed(&life, "fact"), "My name is Asha");
    key(&mut life, Key::Home);
    write(&mut life, "Hi. ");
    assert_eq!(typed(&life, "fact"), "Hi. My name is Asha");
    life.world.0.borrow_mut().clipboard = "!!".into();
    key(&mut life, Key::End);
    life.desk.input(
        Piece::Sheet,
        Input::Key {
            key: Key::Letter('V'),
            shift: false,
            ctrl: true,
        },
    );
    assert_eq!(typed(&life, "fact"), "Hi. My name is Asha!!");
    life.desk.input(
        Piece::Sheet,
        Input::Key {
            key: Key::Letter('A'),
            shift: false,
            ctrl: true,
        },
    );
    life.desk.input(
        Piece::Sheet,
        Input::Key {
            key: Key::Letter('C'),
            shift: false,
            ctrl: true,
        },
    );
    assert_eq!(life.world.0.borrow().clipboard, "Hi. My name is Asha!!");
    write(&mut life, "Likes tea");
    key(&mut life, Key::Enter);
    assert_eq!(xenode_memory::load().facts, ["Likes tea"]);
    assert_eq!(typed(&life, "fact"), "", "the page is made anew");
    // It is there now, and can be taken away again
    click_on(&mut life, "forget/Likes tea");
    assert!(xenode_memory::load().facts.is_empty());
}

#[test]
fn a_key_that_was_pasted_does_not_come_out_again() {
    let mut life = life("AI model");
    click_on(&mut life, "ai/key");
    write(&mut life, "sk-4711");
    for letter in ['A', 'C', 'X'] {
        life.desk.input(
            Piece::Sheet,
            Input::Key {
                key: Key::Letter(letter),
                shift: false,
                ctrl: true,
            },
        );
    }
    assert_eq!(life.world.0.borrow().clipboard, "");
}

#[test]
fn a_list_opens_and_closes() {
    let mut life = life("Voice");
    click_on(&mut life, "calls");
    assert!(life.stage.shown(Piece::List));
    let (box_, list) = (place(&life, "calls"), life.stage.area(Piece::List));
    let window = life.stage.area(Piece::Sheet);
    assert_eq!(
        list.y,
        window.y + box_.y as i32 - 18 + 35,
        "directly below the box"
    );
    // The fourth line: “Hey Luna”
    let row = xenode_kit::paint::row_high() as f64;
    let there = at(60.0, 5.0 + 3.5 * row);
    life.desk.input(Piece::List, Input::Move(there));
    life.desk.input(Piece::List, Input::Release(there));
    life.wait(0.0);
    assert!(!life.stage.shown(Piece::List));
    assert_eq!(
        (life.desk.s.text("called"), life.desk.called.now()),
        ("Luna", "Luna")
    );
    // A click beside it only closes it
    click_on(&mut life, "calls");
    let other = place(&life, "set/clean_sound");
    click(&mut life, Piece::Sheet, other);
    assert!(!life.stage.shown(Piece::List) && life.desk.s.on("clean_sound"));
    // By the keyboard: Space opens it, arrows and Enter choose, Esc closes only the list
    click_on(&mut life, "tones");
    key(&mut life, Key::Down);
    key(&mut life, Key::Enter);
    assert_eq!(life.desk.s.text("tone"), "friendly");
    write(&mut life, " ");
    assert!(life.stage.shown(Piece::List));
    key(&mut life, Key::Escape);
    assert!(!life.stage.shown(Piece::List) && life.desk.window.is_some());
    // Closed, an arrow goes to the next one, and a letter to the one that begins with it
    key(&mut life, Key::Down);
    assert_eq!(life.desk.s.text("tone"), "professional");
    write(&mut life, "p");
    assert_eq!(life.desk.s.text("tone"), "playful");
}

#[test]
fn another_name_is_kept() {
    let mut life = life("Voice");
    click_on(&mut life, "calls");
    key(&mut life, Key::End);
    for _ in 0..12 {
        key(&mut life, Key::Down);
    }
    key(&mut life, Key::Enter);
    click_on(&mut life, "name");
    write(&mut life, "ok");
    life.desk.listener.wanted = true;
    click_on(&mut life, "voice/name");
    assert!(!life.told().is_empty(), "it says why not");
    assert_eq!(life.desk.s.text("called"), "Ada");
    click_on(&mut life, "name");
    life.desk.input(
        Piece::Sheet,
        Input::Key {
            key: Key::Letter('A'),
            shift: false,
            ctrl: true,
        },
    );
    write(&mut life, "Chitti");
    key(&mut life, Key::Enter);
    assert_eq!(life.desk.s.text("called"), "Chitti");
}

#[test]
fn it_scrolls_with_the_wheel_the_bar_and_the_keyboard() {
    let mut life = life("Voice");
    let scroll = |life: &Life| life.desk.window.as_ref().expect("a window").sheet.scroll;
    let inside = at(500.0, 400.0);
    life.desk.input(Piece::Sheet, Input::Wheel(inside, -1.0));
    assert_eq!(scroll(&life), 60);
    life.desk
        .input(Piece::Sheet, Input::Wheel(at(100.0, 400.0), -1.0));
    assert_eq!(scroll(&life), 60, "not over the list of the pages");
    life.desk.input(Piece::Sheet, Input::Wheel(inside, -100.0));
    let most = scroll(&life);
    assert!(most > 300);
    key(&mut life, Key::PageUp);
    assert_eq!(scroll(&life), most, "the keyboard is somewhere else");
    click(&mut life, Piece::Sheet, at(215.0, 640.0)); // an empty place in the part that scrolls
    key(&mut life, Key::Up);
    assert_eq!(scroll(&life), most - 20);
    key(&mut life, Key::PageUp);
    assert_eq!(scroll(&life), 0);
    // The bar goes with the mouse
    let grip = at(792.0, 40.0);
    life.desk.input(
        Piece::Sheet,
        Input::Press {
            at: grip,
            times: 1,
            shift: false,
        },
    );
    life.desk
        .input(Piece::Sheet, Input::Move(at(792.0, 5000.0)));
    assert_eq!(scroll(&life), most);
    life.desk
        .input(Piece::Sheet, Input::Release(at(792.0, 5000.0)));
    // Tab brings what it goes to into sight
    life.desk.input(Piece::Sheet, Input::Wheel(inside, 100.0));
    for _ in 0..40 {
        key(&mut life, Key::Tab);
        let window = life.desk.window.as_ref().expect("a window");
        let (Some(name), Some((view, _))) = (window.sheet.focused(), window.sheet.view()) else {
            continue;
        };
        if window
            .sheet
            .placed()
            .iter()
            .any(|one| one.inside && id(&one.item) == Some(name))
        {
            let y = place(&life, name).y;
            assert!(y > view.y as f64 && y < (view.y + view.h) as f64, "{name}");
        }
    }
}

#[test]
fn a_switch_glides_and_not_when_windows_wants_less_movement() {
    let mut life = life("Safety");
    life.world.0.borrow_mut().wishes.reduce = false;
    life.desk.update("look", "dark");
    life.wait(1.0);
    let moves = |life: &mut Life| {
        let now = life.desk.now;
        life.desk.tick() - now
    };
    click_on(&mut life, "set/ask_first");
    let next = moves(&mut life);
    assert!(next <= 0.017, "{next}");
    life.wait(0.2);
    let next = moves(&mut life);
    assert!(next > 0.017, "{next}");
}

#[test]
fn a_new_shortcut_for_the_microphone() {
    let mut life = life("Voice");
    click_on(&mut life, "voice/key");
    assert!(
        life.desk
            .window_told()
            .1
            .contains("Press Ctrl + Alt and a letter")
    );
    life.desk.input(Piece::Sheet, Input::Shortcut('F' as u32));
    assert!(
        life.desk
            .window_told()
            .1
            .contains("Press Ctrl + Alt and a letter"),
        "that one is taken"
    );
    life.desk.input(Piece::Sheet, Input::Shortcut('J' as u32));
    life.wait(0.0);
    assert!(life.desk.window_told().1.contains("Ctrl + Alt + J"));
    assert_eq!(
        (
            life.desk.s.number("talk_key"),
            life.world.0.borrow().shortcuts.clone()
        ),
        (74.0, vec![(1, 74)])
    );
    // Another program has it
    life.world.0.borrow_mut().lets = false;
    click_on(&mut life, "voice/key");
    life.desk.input(Piece::Sheet, Input::Shortcut('K' as u32));
    life.wait(0.0);
    assert!(
        life.desk
            .window_told()
            .1
            .contains("Another program uses that one")
    );
    assert_eq!(life.desk.s.number("talk_key"), 74.0);
    // Esc only ends the waiting
    click_on(&mut life, "voice/key");
    key(&mut life, Key::Escape);
    assert!(life.desk.window.is_some() && life.desk.window_told().1.contains("Ctrl + Alt + J"));
}

#[test]
fn hints_come_when_the_mouse_rests() {
    let mut life = life("");
    let dot = place(&life, "dot0/candy");
    life.desk.input(Piece::Sheet, Input::Move(dot));
    life.wait(0.6);
    assert!(!life.stage.shown(Piece::Tip));
    life.wait(0.2);
    assert!(life.stage.shown(Piece::Tip));
    // On the next one it comes at once
    let next = place(&life, "dot0/berry");
    life.desk.input(Piece::Sheet, Input::Move(next));
    life.wait(0.05);
    assert!(life.stage.shown(Piece::Tip));
    life.desk.input(Piece::Sheet, Input::Move(at(230.0, 600.0)));
    life.wait(0.4);
    assert!(!life.stage.shown(Piece::Tip));
    // It goes away by itself, and with a click
    life.desk.input(Piece::Sheet, Input::Move(at(772.0, 48.0)));
    life.wait(0.8);
    assert!(life.stage.shown(Piece::Tip));
    life.wait(10.1);
    assert!(!life.stage.shown(Piece::Tip));
}

#[test]
fn the_pointer_shows_what_can_be_done() {
    let mut life = life("Memory");
    for (name, shape) in [
        ("page/1", Shape::Hand),
        ("fact", Shape::Text),
        ("memory/keep", Shape::Hand),
    ] {
        let at = place(&life, name);
        life.desk.input(Piece::Sheet, Input::Move(at));
        assert_eq!(life.stage.0.borrow().shapes[&Piece::Sheet], shape, "{name}");
    }
    life.desk.input(Piece::Sheet, Input::Move(at(230.0, 640.0)));
    assert_eq!(life.stage.0.borrow().shapes[&Piece::Sheet], Shape::Arrow);
}

#[test]
fn the_menu_of_the_tray() {
    let mut life = Life::new(json!({"onboarded": true}));
    life.desk.begin();
    life.wait(0.5);
    life.stage.0.borrow_mut().pointer = at(1900.0, 1060.0);
    life.desk.open_menu();
    life.wait(0.0);
    let r = life.stage.area(Piece::Menu);
    assert!(r.x + r.w <= 1920 && r.y + r.h <= 1080, "{r:?}");
    assert_eq!(life.stage.0.borrow().focus, Some(Piece::Menu));
    let row = xenode_kit::paint::row_high() as f64;
    let settings = at(60.0, 7.0 + 2.0 * row + 11.0 + 1.5 * row);
    click(&mut life, Piece::Menu, settings);
    assert!(!life.stage.shown(Piece::Menu) && life.desk.window.is_some());
    // By the keyboard, and closed when the keyboard goes somewhere else
    life.desk.open_menu();
    for key in [Key::Up, Key::Enter] {
        life.desk.input(
            Piece::Menu,
            Input::Key {
                key,
                shift: false,
                ctrl: false,
            },
        );
    }
    assert_eq!(life.desk.over, Some(0), "the last line quits");
    let mut life = {
        drop(life);
        Life::new(json!({"onboarded": true}))
    };
    life.desk.open_menu();
    life.desk.input(Piece::Menu, Input::Focus(false));
    assert!(!life.stage.shown(Piece::Menu));
}

#[test]
fn a_provider_of_ones_own() {
    let mut life = life("AI model");
    click_on(&mut life, "ai/who");
    key(&mut life, Key::Up); // from the chosen one up to the first, and once more: nothing
    key(&mut life, Key::Escape);
    let options = life
        .desk
        .window
        .as_ref()
        .expect("a window")
        .sheet
        .placed()
        .iter()
        .find_map(|one| match &one.item {
            Item::Drop(one) if one.id == "ai/who" => Some(one.options.len()),
            _ => None,
        });
    life.desk.window_does(vec![xenode_kit::sheet::Did::Pick(
        "ai/who".into(),
        options.expect("a list") - 1,
    )]);
    click_on(&mut life, "ai/name");
    write(&mut life, "Example AI");
    click_on(&mut life, "ai/where");
    write(&mut life, "http://example.com/v1");
    click_on(&mut life, "ai/add");
    assert!(life.desk.window_told().1.contains("AI model"));
    assert!(
        life.desk.s.get("custom_providers").is_null(),
        "without encryption only at home"
    );
    click_on(&mut life, "ai/where");
    life.desk.input(
        Piece::Sheet,
        Input::Key {
            key: Key::Letter('A'),
            shift: false,
            ctrl: true,
        },
    );
    write(&mut life, "https://ai.example.com/v1/");
    key(&mut life, Key::Enter);
    assert_eq!(
        life.desk.s.of("cloud_endpoints", "custom-1"),
        "https://ai.example.com/v1"
    );
    assert_eq!(
        life.desk.s.get("custom_providers")["custom-1"]["name"],
        "Example AI"
    );
    click_on(&mut life, "ai/remove");
    assert!(life.desk.s.get("custom_providers")["custom-1"].is_null());
    assert_eq!(life.desk.s.of("cloud_endpoints", "custom-1"), "");
}

#[test]
fn segments_lie_where_they_are_painted() {
    let life = life("");
    let sheet = &life.desk.window.as_ref().expect("a window").sheet;
    let pick = sheet.placed().iter().find_map(|one| match &one.item {
        Item::Pick(pick) if pick.id == "look" => {
            Some((one.area, segments(&pick.options, one.area)))
        }
        _ => None,
    });
    let (whole, parts) = pick.expect("the look");
    assert_eq!(
        parts.last().map(|one| one.x + one.w + 3),
        Some(whole.x + whole.w)
    );
}
