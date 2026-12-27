//! The app set up, changed and closed by voice alone. By the meaning of tests/benchmark/test_setup.py of the Python app.
#![cfg(windows)]

mod common;

use common::Life;
use serde_json::{Value, json};
use xenode_cloud::keys;
use xenode_desk::{settings::PAGES, window::Page};
use xenode_kit::{item::Item, sheet::Did, voice};

fn life() -> Life {
    let s = json!({
        "onboarded": true, "plan": "key", "cloud_provider": "openai", "openai_direct_tasks": true, "gemini_live_start": true,
        "voice_replies": false,
    });
    let mut life = Life::new(s);
    keys::invent(&[("openai", "x")]);
    life.desk.listener.wanted = true;
    life.desk.listener.active = true;
    life.desk.listener.up = true;
    life.wait(1.0);
    life
}

/// One phrase, and what is said in answer.
fn hear(life: &mut Life, text: &str) -> String {
    life.desk.voice.last.clear();
    life.desk.mine(text);
    life.answer();
    life.wait(0.05);
    life.desk.voice.last.clone()
}

fn now(life: &Life) -> (&'static str, usize) {
    match &life.desk.window.as_ref().expect("a window").page {
        Page::Settings(state) => ("settings", state.now),
        Page::Welcome(state) => ("welcome", state.i),
    }
}

fn open(life: &mut Life, page: &str) {
    life.desk.open_settings(page);
    life.wait(1.0);
}

// ---- the first start

#[test]
fn from_nothing_to_the_first_command() {
    let mut life = Life::new(json!({"plan": "key", "cloud_provider": "openai"}));
    keys::invent(&[("openai", "x")]);
    life.desk.begin();
    life.wait(1.0);
    let state = |life: &Life| {
        (
            now(life),
            life.desk.listener.wanted,
            life.desk.setup.on,
            life.desk.allowed(),
        )
    };
    assert_eq!(state(&life), (("welcome", 0), true, true, false));
    hear(&mut life, "Get started.");
    assert_eq!(state(&life), (("welcome", 1), true, true, false));
    hear(&mut life, "Next.");
    assert_eq!(state(&life), (("welcome", 2), true, true, false));
    // The last page wants a clear yes
    hear(&mut life, "Next.");
    assert_eq!(now(&life), ("welcome", 2));
    life.wait(1.0);
    let told = hear(&mut life, "Yes, I allow it.");
    assert!(life.desk.window.is_none());
    assert!(
        life.desk.allowed()
            && life.desk.s.on("onboarded")
            && life.desk.listener.wanted
            && !life.desk.setup.on
    );
    assert!(told.contains("open Notepad"), "{told}");
    assert!(life.desk.over.is_none());
}

#[test]
fn who_closes_the_first_start_ends_the_app() {
    let mut life = Life::new(json!({}));
    life.desk.begin();
    life.wait(1.0);
    hear(&mut life, "Close.");
    assert_eq!(life.desk.over, Some(0));
    assert!(!life.desk.allowed() && !life.desk.s.on("onboarded"));
}

#[test]
fn without_a_key_it_does_not_go_on() {
    let mut life = Life::new(json!({"plan": "key", "cloud_provider": "openai"}));
    life.desk.begin();
    life.wait(1.0);
    hear(&mut life, "Next.");
    hear(&mut life, "Next.");
    assert_eq!(now(&life), ("welcome", 1));
    let sheet = &life.desk.window.as_ref().expect("a window").sheet;
    assert!(
        !voice::choices(sheet)
            .iter()
            .any(|one| one.name == "Continue")
    );
    hear(&mut life, "Back.");
    assert_eq!(now(&life), ("welcome", 0));
}

#[test]
fn a_yes_from_before_does_not_count() {
    let mut life = Life::new(json!({"plan": "key", "cloud_provider": "openai", "onboarded": true}));
    keys::invent(&[("openai", "x")]);
    life.desk.begin_setup();
    life.desk.listener.wanted = true;
    for _ in 0..2 {
        life.desk
            .window_does(vec![Did::Press("welcome/next".into())]);
        life.answer();
    }
    let told = hear(&mut life, "Yes.");
    assert!(told.contains("again"), "{told}");
    assert_eq!(now(&life), ("welcome", 2));
    life.wait(1.0);
    hear(&mut life, "Okay, I allow it.");
    assert!(life.desk.window.is_none() && life.desk.allowed());
}

// ---- what is changed by voice

#[test]
fn speak_slower_as_the_ear_writes_it() {
    let mut life = life();
    for text in ["Speaks lower.", "Speak slower.", "Talk a bit slower."] {
        life.desk.s.put("voice_rate", 1);
        let told = hear(&mut life, text);
        assert!(told.contains("slower"), "{text}: {told}");
        hear(&mut life, "Keep it.");
    }
}

#[test]
fn the_voice_needs_an_answer() {
    let mut life = life();
    let told = hear(&mut life, "Speak slower.");
    assert_eq!(
        (life.desk.s.number("voice_rate"), life.desk.voice.rate),
        (-1.0, -1)
    );
    assert!(told.contains("keep it"), "{told}");
    hear(&mut life, "Keep it.");
    life.wait(90.0);
    assert_eq!(life.desk.s.number("voice_rate"), -1.0);
    let told = hear(&mut life, "Speak louder.");
    assert!(told.contains("already at its end"), "{told}");
}

#[test]
fn without_an_answer_all_goes_back() {
    let mut life = life();
    hear(&mut life, "Speak faster.");
    hear(&mut life, "Speak faster.");
    hear(&mut life, "Wait longer.");
    assert_eq!(
        (
            life.desk.s.number("voice_rate"),
            life.desk.s.number("pause")
        ),
        (5.0, 1.0)
    );
    life.desk.voice.last.clear();
    life.wait(21.0);
    assert_eq!(
        (
            life.desk.s.number("voice_rate"),
            life.desk.s.number("pause")
        ),
        (1.0, 0.0)
    );
    assert!(
        life.desk.voice.last.contains("back"),
        "{}",
        life.desk.voice.last
    );
}

#[test]
fn no_puts_it_back_at_once() {
    let mut life = life();
    hear(&mut life, "Speak faster.");
    hear(&mut life, "No.");
    assert_eq!(life.desk.s.number("voice_rate"), 1.0);
}

#[test]
fn how_long_a_pause_may_be() {
    let mut life = life();
    hear(&mut life, "Wait longer.");
    hear(&mut life, "Wait longer.");
    assert_eq!(life.desk.s.number("pause"), 1.5);
    hear(&mut life, "Keep it.");
    hear(&mut life, "Wait less.");
    hear(&mut life, "Wait less.");
    assert_eq!(life.desk.s.number("pause"), 0.0, "as it was at first");
    let told = hear(&mut life, "Wait less.");
    assert!(told.contains("already"), "{told}");
}

#[test]
fn a_worker_that_is_still_loading_gets_its_time() {
    let mut life = life();
    hear(&mut life, "Wait longer.");
    life.desk.listener.up = false;
    life.wait(21.0);
    assert_eq!(life.desk.s.number("pause"), 1.0);
    life.wait(60.0);
    assert_eq!(life.desk.s.number("pause"), 0.0);
}

#[test]
fn with_a_voice_and_without() {
    let mut life = life();
    hear(&mut life, "Speak more.");
    assert!(life.desk.s.on("voice_replies") && life.desk.voice.on);
    assert_eq!(
        life.world.0.borrow().spoken.last().map(String::as_str),
        Some("I speak from now on.")
    );
    hear(&mut life, "Speak less.");
    assert!(!life.desk.s.on("voice_replies") && !life.desk.voice.on);
    // The last words that are heard
    assert_eq!(
        life.world.0.borrow().spoken.last().map(String::as_str),
        Some("From now on I only show what I say, my questions too.")
    );
}

#[test]
fn captions_and_colours() {
    let mut life = life();
    let size = life.desk.float.caption.larger;
    hear(&mut life, "Larger captions.");
    assert!(life.desk.float.caption.larger > size);
    hear(&mut life, "Captions at the bottom.");
    assert_eq!(life.desk.s.text("caption_place"), "bottom");
    let told = hear(&mut life, "Change your colour to candy.");
    assert_eq!(
        (life.desk.s.text("colors"), life.desk.theme.set.as_str()),
        ("candy", "candy"),
        "{told}"
    );
}

#[test]
fn start_with_windows() {
    let mut life = life();
    hear(&mut life, "Start with Windows.");
    assert!(!life.world.0.borrow().starts);
    hear(&mut life, "Yes.");
    assert!(life.world.0.borrow().starts);
    hear(&mut life, "Don't start with Windows.");
    hear(&mut life, "Yes.");
    assert!(!life.world.0.borrow().starts);
    life.world.0.borrow_mut().lets = false;
    hear(&mut life, "Start with Windows.");
    let told = hear(&mut life, "Yes.");
    assert!(told.contains("did not let me"), "{told}");
    assert!(!life.desk.s.on("startup"));
}

#[test]
fn a_question_waits_and_then_it_is_a_no() {
    let mut life = life();
    hear(&mut life, "Start with Windows.");
    life.desk.voice.last.clear();
    life.wait(65.0);
    assert!(
        life.desk.voice.last.contains("Shall I?"),
        "it is asked once more"
    );
    life.wait(300.0);
    assert!(life.desk.own.question.is_none() && !life.world.0.borrow().starts);
    // Something else than an answer: it is not asked any more
    hear(&mut life, "Start with Windows.");
    assert!(!life.desk.mine("Open Paint and draw a small house."));
    assert!(life.desk.own.question.is_none());
}

#[test]
fn names_languages_and_ways_to_write() {
    let mut life = life();
    hear(&mut life, "I will call you Ada.");
    assert_eq!(
        (life.desk.s.text("called"), life.desk.called.now()),
        ("Ada", "Ada")
    );
    hear(&mut life, "From now on reply to me in English.");
    assert_eq!(life.desk.s.text("answers_in"), "en");
    let told = hear(&mut life, "Switch to Tamil.");
    assert!(told.contains("not on this PC yet"), "{told}");
    life.world.0.borrow_mut().model = true;
    let told = hear(&mut life, "Switch to Tamil.");
    assert!(
        told.contains("Tamil and English") && life.desk.s.text("speech") == "ta",
        "{told}"
    );
}

#[test]
fn words_for_apps_are_left_alone() {
    let mut life = life();
    for text in [
        "Open Paint.",
        "Open settings.",
        "Scroll down.",
        "Write hello.",
    ] {
        assert!(!life.desk.mine(text), "{text}");
    }
}

#[test]
fn heard_but_not_allowed_to_act() {
    let mut life = life();
    life.desk.s.put("openai_direct_tasks", false);
    let told = hear(&mut life, "Tidy up my desktop please.");
    assert!(told.contains("set up hands-free"), "{told}");
}

// ---- the windows

#[test]
fn settings_are_opened_read_and_closed() {
    let mut life = life();
    hear(&mut life, "Freefall settings.");
    life.wait(1.0);
    assert_eq!(now(&life), ("settings", 0));
    hear(&mut life, "Safety.");
    assert_eq!(now(&life), ("settings", 5));
    let told = hear(&mut life, "Read it.");
    assert!(
        told.contains("Let Freefall draw on my screen: on"),
        "{told}"
    );
    hear(&mut life, "Next page.");
    assert_eq!(now(&life), ("settings", 6));
    hear(&mut life, "Back.");
    assert_eq!(now(&life), ("settings", 5));
    for text in [
        "Close.",
        "Close it.",
        "Close settings.",
        "Go away.",
        "Exit.",
    ] {
        open(&mut life, "");
        hear(&mut life, text);
        assert!(life.desk.window.is_none(), "{text}");
    }
}

#[test]
fn a_switch_by_its_name() {
    let mut life = life();
    open(&mut life, "Safety");
    let told = hear(&mut life, "Turn off let Freefall draw on my screen.");
    assert!(
        !life.desk.s.on("drawing") && told.contains("is off"),
        "{told}"
    );
    let told = hear(&mut life, "Turn on let Freefall draw on my screen.");
    assert!(
        life.desk.s.on("drawing") && told.contains("is on"),
        "{told}"
    );
    // What is hard to take back is asked about first
    open(&mut life, "General");
    let told = hear(
        &mut life,
        "Turn on open Freefall when I sign in to Windows.",
    );
    assert!(
        told.contains("Shall I?") && !life.world.0.borrow().starts,
        "{told}"
    );
    hear(&mut life, "Yes.");
    assert!(life.world.0.borrow().starts);
}

#[test]
fn something_else_is_an_ordinary_request() {
    let mut life = life();
    open(&mut life, "");
    assert!(!life.desk.mine("Open Paint."));
    assert!(life.desk.window.is_some());
}

#[test]
fn windows_decides_whether_it_starts_with_it() {
    let mut life = life();
    life.desk.s.put("startup", true);
    open(&mut life, "");
    let sheet = &life.desk.window.as_ref().expect("a window").sheet;
    let on = voice::choices(sheet)
        .into_iter()
        .find(|one| one.id == "set/startup")
        .and_then(|one| one.on);
    assert_eq!(on, Some(false));
}

#[test]
fn a_secret_is_never_read_out() {
    let mut life = life();
    open(&mut life, "AI model");
    life.desk
        .window
        .as_mut()
        .expect("a window")
        .sheet
        .write("ai/key", "marker-4711");
    let told = hear(&mut life, "Read it.");
    assert!(!told.is_empty() && !told.contains("4711"), "{told}");
}

#[test]
fn nothing_is_without_a_name() {
    let mut life = life();
    for (page, _) in PAGES {
        open(&mut life, page);
        let sheet = &life.desk.window.as_ref().expect("a window").sheet;
        for one in sheet.placed() {
            let name = match &one.item {
                Item::Button(one) => &one.title,
                Item::Line(one) => &one.name,
                Item::Drop(one) => &one.name,
                Item::Switch(one) => &one.title,
                Item::Choice(one) => &one.title,
                Item::Pick(one) => &one.name,
                _ => continue,
            };
            assert!(
                name.chars().any(char::is_alphabetic),
                "{page}: {:?}",
                one.item
            );
        }
    }
}

#[test]
fn a_key_is_kept_in_windows_and_never_on_the_page() {
    let mut life = life();
    keys::invent(&[]);
    open(&mut life, "AI model");
    life.stage.0.borrow_mut().clipboard = "OPENAI_API_KEY=\"sk-example-4711\"\n".into();
    life.world
        .0
        .borrow_mut()
        .answers
        .push_back(Ok(json!([{"id": "gpt-6.1-terra"}, {"id": "gpt-6-luna"}])));
    hear(&mut life, "Paste the key.");
    let kept = keys::saved("openai", "https://api.openai.com/v1");
    assert_eq!(kept.expect("asked"), Some("sk-example-4711".into()));
    let asked = format!("{:?}", life.world.0.borrow().asked);
    assert!(asked.contains("Models") && !asked.contains("4711"));
    let settings = life.desk.s.get("cloud_models").to_string()
        + &life.desk.s.get("cloud_endpoints").to_string();
    assert!(!settings.contains("4711"));
    let told = life.desk.window_told().1;
    assert!(told.contains("Remove key"), "{told}");
    // The model by its name
    assert!(life.desk.mine("Use the model luna"));
    assert_eq!(life.desk.s.of("cloud_models", "openai"), "gpt-6-luna");
}

#[test]
fn help_shows_the_whole_list() {
    let mut life = life();
    let told = hear(&mut life, "What can I say?");
    assert!(told.contains("Open my mail"), "{told}");
    assert!(
        life.told().contains("Settings: Freefall settings"),
        "{}",
        life.told()
    );
}

#[test]
fn say_that_again() {
    let mut life = life();
    let first = hear(&mut life, "Speak slower.");
    life.desk.mine("Say that again.");
    assert_eq!(life.desk.voice.last, first);
}

#[test]
fn the_same_words_give_the_same_settings_as_before() {
    // A file of the Python app, with names that nobody here knows
    let own = json!({"called": "Ada", "something_new": {"a": [1, 2]}, "caption_size": 19, "voice_replies": true});
    let mut life = Life::new(own);
    life.desk.update("pause", 1.5);
    let text = std::fs::read_to_string(xenode_home::file("desk-settings.json")).expect("saved");
    let saved: Value = serde_json::from_str(&text).expect("JSON");
    assert_eq!(saved["something_new"], json!({"a": [1, 2]}));
    assert_eq!(
        (saved["pause"].clone(), saved["caption_size"].clone()),
        (json!(1.5), json!(19))
    );
}

#[test]
fn only_its_whole_name_means_the_app() {
    let mut life = life();
    let product = xenode_desk::PRODUCT;
    let first = product.split_whitespace().next().expect("a name");
    // The first word of the name is a company as well, and a website that is worked on every day
    for text in [
        format!("close {first}"),
        format!("restart {first}"),
        format!("open {first} admin panel"),
        format!("what does {first} Labs do"),
        // Not for the app itself: whoever gets this gets it word for word
        format!("write to Asha that {product} is ready"),
        format!("open {product} admin panel"),
    ] {
        assert!(!life.desk.mine(&text), "{text}");
        assert!(life.desk.own.question.is_none(), "{text}");
        assert_eq!(
            (life.desk.over, life.told()),
            (None, String::new()),
            "{text}"
        );
    }
    hear(&mut life, &format!("open {product} settings"));
    assert_eq!(now(&life), ("settings", 0));
    life.desk.close(xenode_float::stage::Piece::Sheet);
    assert!(life.desk.mine(&format!("Please close {product}.")));
    assert!(life.desk.own.question.is_some(), "it asks before it closes");
    assert!(life.desk.mine("no"));
    assert!(life.desk.mine(&format!("restart {product}")));
    life.wait(3.0);
    assert_eq!(life.desk.over, Some(xenode_desk::AGAIN));
}
