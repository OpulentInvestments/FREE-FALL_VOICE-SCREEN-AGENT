//! Days, times and numbers that go into a calendar or into an answer come from what was read, and a form is looked over before it is saved. After
//! test_facts.py of the Python app. The model answers from a script, and nothing on the screen of the user is touched.
#![cfg(windows)]

mod common;

use common::{Pretend, work};
use serde_json::{Value, json};
use std::sync::Arc;
use xenode_lines::proof::choice;
use xenode_theatre::{
    Theatre,
    play::{Play, told},
};

const BUTTON: i32 = 50000;
const COMBO: i32 = 50003;
const EDIT: i32 = 50004;
const OPTION: i32 = 50013;
const TEXT: i32 = 50020;

fn row(title: &str, kind: i32, y: i32) -> Value {
    json!({"title": title, "kind": kind, "rect": [40, y, 300, 34], "enabled": true, "selected": false})
}

fn field(title: &str, kind: i32, y: i32, value: &str) -> Value {
    let mut one = row(title, kind, y);
    one["value"] = value.into();
    one
}

/// What came of a task: the questions with their use, the names of what was clicked, and the end.
struct Came {
    asked: Vec<(String, String)>,
    clicked: Vec<String>,
    end: Value,
}

impl Came {
    fn uses(&self, what: &str) -> usize {
        self.asked.iter().filter(|one| one.0 == what).count()
    }

    fn first(&self, what: &str) -> &str {
        let found = self.asked.iter().find(|one| one.0 == what);
        found.map_or("", |one| &one.1)
    }

    /// What the model that sees the screen was asked the n-th time.
    fn seen(&self, n: usize) -> &str {
        let mut all = self.asked.iter().filter(|one| one.0 == "see");
        all.nth(n).map_or("", |one| &one.1)
    }

    fn clicks(&self, name: &str) -> usize {
        self.clicked.iter().filter(|one| *one == name).count()
    }

    fn status(&self) -> &str {
        self.end["status"].as_str().unwrap_or("")
    }
}

/// A calendar in a browser with these controls, more pages, and what happens when something is pressed. `answers`: what the model says.
fn go(task: &str, rows: &[Value], pages: Value, rules: Value, answers: Value, memo: Value) -> Came {
    let mut all = json!({"page": {"title": "Calendar", "rows": rows}});
    for (name, page) in pages.as_object().into_iter().flatten() {
        all[name] = page.clone();
    }
    let tab = json!({"title": "Calendar", "url": "https://calendar.example/", "page": "page", "active": true});
    let piece = json!({
        "windows": [{"hwnd": 11, "exe": "msedge.exe", "cls": "Chrome_WidgetWin_1", "pid": 110, "rect": [0, 0, 1000, 700], "tabs": [tab]}],
        "front": 11, "cursor": [640, 400], "screen": [0, 0, 1280, 800], "volume": 40, "pages": all, "rules": rules,
        "sites": [{"url": "https://www.google.com/search", "title": "Search", "page": "found"}],
    });
    let play = Play {
        title: task.into(),
        piece: serde_json::from_value(piece).expect("a piece"),
        act: "work".into(),
        args: json!({"task": task, "answers": answers, "memo": memo}),
        log: vec![],
        result: Value::Null,
        problem: None,
    };
    std::fs::create_dir_all(common::own_folder()).expect("a folder");
    let stage = Arc::new(Theatre::new(play.piece.clone()));
    let desk = Pretend::new(&stage, &play.args);
    let end = told(work(&stage, &desk, &play).expect("an end"));
    let mut came = Came {
        asked: vec![],
        clicked: vec![],
        end,
    };
    let named = |x: i64, y: i64| {
        let pages = play.piece.pages.values().flat_map(|page| &page.rows);
        let mut there = pages.filter(|r| {
            let [left, top, wide, high] = r.rect.map(i64::from);
            (left..left + wide).contains(&x) && (top..top + high).contains(&y)
        });
        there.next().map_or(String::new(), |r| r.title.clone())
    };
    for line in stage.log() {
        let word = |name: &str| line[1][name].as_str().unwrap_or("").to_owned();
        if line[0] == "ask" {
            came.asked.push((word("use"), word("text")));
        } else if line[1] == "target" && line[2]["verb"] == "click" {
            let at = |name: &str| line[2][name].as_i64().unwrap_or(-1);
            came.clicked.push(named(at("x"), at("y")));
        }
    }
    came
}

/// The form for an event. The model writes its title first: only what it has filled in itself is looked over.
fn form() -> Vec<Value> {
    vec![
        field("Add title", EDIT, 140, ""),
        field("Start date", EDIT, 200, "20 January 2027"),
        field("Start time", COMBO, 260, "8:30am"),
        row("Save", BUTTON, 320),
        row("Add location", BUTTON, 380),
    ]
}

const TITLE: &str = "type Add title: Rovers v United";

fn save(rows: &[Value], see: &[&str], proof: &[&str]) -> Came {
    let nothing = json!([]);
    go(
        "Keep the match",
        rows,
        json!({}),
        nothing,
        json!({"see": see, "proof": proof, "wish": ["yes"]}),
        Value::Null,
    )
}

// ---- before something is saved

#[test]
fn a_wrong_day_is_not_saved() {
    let wrong = "wrong: Start date has 20 January, it should be 21 January, as it was read";
    let came = save(&form(), &[TITLE, "click Save", "stuck: no"], &[wrong]);
    assert_eq!(came.clicks("Save"), 0);
    assert_eq!(came.uses("proof"), 1);
    assert!(
        came.first("proof").contains("20 January 2027"),
        "the form itself is shown to whoever looks it over"
    );
    assert!(
        came.seen(2).contains("it should be 21 January"),
        "and the model hears what is wrong"
    );
}

#[test]
fn the_same_form_is_not_asked_about_twice_and_the_user_decides_in_the_end() {
    let see = [
        TITLE,
        "click Save",
        "click Save",
        "click Save",
        "click Save",
    ];
    // After the first refusal the buttons of the browser are listed as well: that is another list, so it is looked over once more
    let came = save(&form(), &see, &["wrong: the day"; 9]);
    assert_eq!(
        (came.status(), came.uses("proof"), came.clicks("Save")),
        ("asked", 2, 0)
    );
    assert!(came.end["summary"].as_str().is_some_and(
        |told| told.contains("the day") && told.ends_with("Shall I save it like this?")
    ));
}

#[test]
fn a_right_one_is_saved() {
    let came = save(
        &form(),
        &[TITLE, "click Save", "done: It is saved."],
        &["ok"],
    );
    assert_eq!((came.clicks("Save"), came.uses("proof")), (1, 1));
}

#[test]
fn nobody_is_asked_where_nothing_can_be_wrong() {
    // Nothing was filled in, and a button that keeps nothing
    assert_eq!(
        save(&form(), &["click Save", "done: ok"], &[]).uses("proof"),
        0
    );
    let came = save(&form(), &[TITLE, "click Add location", "done: ok"], &[]);
    assert_eq!((came.clicks("Add location"), came.uses("proof")), (1, 0));
    // One word in one field, without a day or a number
    let list = [field("Add an item", EDIT, 140, ""), row("Add", BUTTON, 200)];
    let came = save(
        &list,
        &["type Add an item: milk", "click Add", "done: ok"],
        &[],
    );
    assert_eq!((came.clicks("Add"), came.uses("proof")), (1, 0));
    // Signing in: what stands there is only for the user
    let mut secret = field("Password", EDIT, 200, "");
    secret["sealed"] = true.into();
    let sign = [
        field("User", EDIT, 140, ""),
        secret,
        row("Submit", BUTTON, 260),
    ];
    let came = save(&sign, &["type User: a1", "click Submit", "done: ok"], &[]);
    assert_eq!((came.clicks("Submit"), came.uses("proof")), (1, 0));
    // That form is gone
    let mut start = form();
    start.push(row("Next", BUTTON, 440));
    let pages = json!({"other": {"title": "Calendar", "rows": [row("Create", BUTTON, 500), row("Back", BUTTON, 560)]}});
    let rules = json!([{"when": "click Next", "do": [{"page": [11, "other"]}]}]);
    let answers = json!([TITLE, "click Next", "click Create", "done: ok"]);
    let came = go("Keep the match", &start, pages, rules, answers, Value::Null);
    assert_eq!((came.clicks("Create"), came.uses("proof")), (1, 0));
}

// ---- before something is told

/// A search has found two matches on two days.
fn search(answers: &[&str], memo: Value) -> Came {
    let rows = [
        row("20 Jan 12:00 PM Rovers v United", TEXT, 140),
        row("21 Jan 1:30 AM Rovers v United", TEXT, 200),
    ];
    let start = [row("Welcome", TEXT, 140), field("Search", EDIT, 200, "")];
    let pages = json!({"found": {"title": "Search", "rows": rows}});
    go(
        "When is the match?",
        &start,
        pages,
        json!([]),
        json!({"see": answers, "page": []}),
        memo,
    )
}

const FIND: &str = "search: Rovers v United";

#[test]
fn times_from_a_search_are_read_first() {
    let claim = "done: At 12:00 PM on 20 January";
    let came = search(&[FIND, claim, claim, "stuck: asked too often"], Value::Null);
    assert_eq!((came.status(), came.uses("see")), ("done", 3), "only once");
    assert!(
        came.seen(2)
            .contains("Not told yet: “At 12:00 PM on 20 January”")
    );
    assert!(came.seen(2).contains("Take read on this page now"));
    // Nothing was looked up: it stands there, and is told at once
    let rows = [
        row("21 Jan 1:30 AM Rovers v United", TEXT, 140),
        row("Menu", BUTTON, 200),
    ];
    let answers = json!(["done: At 1:30 AM on 21 January", "stuck: asked too often"]);
    let came = go(
        "When is the match?",
        &rows,
        json!({}),
        json!([]),
        answers,
        Value::Null,
    );
    assert_eq!((came.status(), came.uses("see")), ("done", 1));
}

#[test]
fn after_reading_only_what_stands_nowhere_is_doubted() {
    let read = json!({"found": "21 Jan 1:30 AM"});
    let came = search(
        &[
            FIND,
            "done: At 1:30 AM on 21 January",
            "stuck: asked too often",
        ],
        read.clone(),
    );
    assert_eq!((came.status(), came.uses("see")), ("done", 2));
    let came = search(
        &[
            FIND,
            "done: At 8:45 PM on 21 January",
            "done: It is at 1:30 AM.",
        ],
        read,
    );
    assert_eq!((came.status(), came.uses("see")), ("done", 3));
    assert!(
        came.seen(2)
            .contains("45 stands nowhere in what you have seen"),
        "{}",
        came.seen(2)
    );
}

#[test]
fn an_answer_without_times_goes_out_at_once() {
    let came = search(
        &[
            FIND,
            "done: The search page is open.",
            "stuck: asked too often",
        ],
        Value::Null,
    );
    assert_eq!((came.status(), came.uses("see")), ("done", 2));
}

// ---- choosing

#[test]
fn which_choice_is_meant() {
    for (want, offers, name) in [
        ("12:00 pm", &["11:45am", "12:00pm"][..], "12:00pm"),
        (
            "2:30am",
            &["2:15am (45 mins)", "2:30am (1 hr)"],
            "2:30am (1 hr)",
        ),
        ("1:30am", &["11:30am"], ""),
        ("1", &["1:30am"], ""),
        ("Asha", &["Asha Rao", "Asha Iyer"], ""),
    ] {
        let offers: Vec<String> = offers.iter().map(|one| (*one).to_owned()).collect();
        assert_eq!(choice(want, &offers), name, "{want}");
    }
}

/// Choose in a list that shows a few of its choices, and has more further down. `held`: what the field says afterwards.
fn picked(option: &str, held: &str, shown: &[&str], further: &[&str]) -> Came {
    let offers = shown.iter().chain(further);
    let mut rules = vec![
        json!({"when": "click Start time", "do": shown.iter().enumerate().map(|(n, one)|
        json!({"row": [11, row(one, OPTION, 300 + 40 * n as i32)]})).collect::<Vec<_>>()}),
    ];
    for one in offers {
        let mut gone = vec![json!({"value": [11, "Start time", held]})];
        gone.extend(
            shown
                .iter()
                .chain(further)
                .map(|other| json!({"drop": [11, other]})),
        );
        rules.push(json!({"when": format!("click {one}"), "do": gone}));
    }
    let hidden: Vec<Value> = further.iter().map(|one| row(one, OPTION, 500)).collect();
    let rows = [
        field("Start time", COMBO, 140, "1:00am"),
        row("Next", BUTTON, 200),
    ];
    let pages = json!({"page": {"title": "Calendar", "rows": rows, "hidden": hidden}});
    let answers = json!([
        format!("pick Start time: {option}"),
        "done: It is set.",
        "done: It is not set."
    ]);
    go(
        "Set the time",
        &rows,
        pages,
        json!(rules),
        answers,
        Value::Null,
    )
}

#[test]
fn one_that_is_scrolled_away_is_found() {
    let came = picked("12:00pm", "12:00pm", &["8:00am", "8:30am"], &["12:00pm"]);
    assert!(
        came.seen(1)
            .contains("dropdown Start time #2 = \"12:00pm\""),
        "{}",
        came.seen(1)
    );
}

#[test]
fn a_price_filter_accepts_the_same_amount_with_different_formatting() {
    let came = picked("₹5000", "5,000", &["2,500", "5,000", "5,500"], &[]);
    assert!(came.seen(1).contains("= \"5,000\""), "{}", came.seen(1));
}

#[test]
fn a_numbered_link_can_be_clicked_when_its_label_is_masked() {
    let product = row("93475611223344556", xenode_mind::rows::LINK, 140);
    let came = go(
        "Open the first result",
        &[product, row("Another result", xenode_mind::rows::LINK, 220)],
        json!({"opened": {"title": "Result details", "rows": [row("Details", TEXT, 360)]}}),
        json!([{"when": "click 93475611223344556", "do": [{"page": [11, "opened"]}]}]),
        json!(["click link •••• #2", "done: Opened the result."]),
        Value::Null,
    );
    assert!(
        came.first("see").contains("link •••• #2"),
        "{}",
        came.first("see")
    );
    assert_eq!(came.clicks("93475611223344556"), 1);
    assert_eq!(came.clicks("Another result"), 0);
    assert!(came.seen(1).contains("Result details"));
}

#[test]
fn waits_for_search_results_before_looking_at_the_page_again() {
    let came = go(
        "Show the search results",
        &[row("Search", BUTTON, 140)],
        json!({"results": {"title": "Search results", "rows": [row("Three entries found", TEXT, 360)]}}),
        json!([{"when": "click Search", "do": [{"later": [2.0, [{"page": [11, "results"]}]]}]}]),
        json!(["click Search", "done: There are three entries."]),
        Value::Null,
    );
    assert_eq!(came.clicks("Search"), 1);
    assert!(
        came.seen(1).contains("Three entries found"),
        "{}",
        came.seen(1)
    );
}

#[test]
fn one_with_more_words_and_one_that_is_nowhere() {
    let came = picked(
        "2:30am",
        "2:30am",
        &["2:00am (30 mins)", "2:30am (1 hr)"],
        &[],
    );
    assert!(came.seen(1).contains("= \"2:30am\""), "{}", came.seen(1));
    let came = picked("9:10am", "", &["8:00am", "8:30am"], &["9:00am"]);
    assert!(
        came.seen(1).contains("= \"1:00am\""),
        "a near one is never taken"
    );
    assert!(
        came.seen(1).contains("pick"),
        "and the model hears that it did not work: {}",
        came.seen(1)
    );
}

#[test]
fn another_time_is_not_taken_for_it() {
    let came = picked("1:30am", "11:30am", &["1:30am"], &[]);
    assert!(came.seen(1).contains("= \"11:30am\""));
    let story = came.seen(1).split("Done so far:").nth(1).unwrap_or("");
    assert!(
        story.contains("pick") && !story.contains("into \"Start time\": 1:30am\n"),
        "{story}"
    );
}
