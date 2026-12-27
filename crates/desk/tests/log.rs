//! The log of what the app does: what is in it, what never is, and that it can be switched off. By the meaning of tests/benchmark/test_journal.py
//! of the Python app, and its three rules for lines held against it.
#![cfg(windows)]

mod common;

use common::Life;
use serde_json::{Value, json};
use xenode_desk::log::{self, MOST};
use xenode_fixtures::Fixtures;

#[test]
fn lines_are_covered_in_the_same_way() {
    let all = Fixtures::read("journal");
    all.check("journal.cover", |c| json!(log::cover(c.text(0))));
    all.check("journal.safe", |c| {
        json!(log::safe(
            c.text(0),
            c.arg(1, "most").as_u64().unwrap_or(MOST as u64) as usize
        ))
    });
    all.check("journal.front", |c| json!(log::front(c.text(0))));
    all.over();
}

fn life() -> Life {
    let mut life = Life::new(
        json!({"cloud_provider": "groq", "cloud_models": {"groq": "some-model"}, "speech": "ta"}),
    );
    life.desk.log.live = true;
    life
}

fn text(_: &Life) -> String {
    let mut all: Vec<_> = std::fs::read_dir(log::folder())
        .into_iter()
        .flatten()
        .flatten()
        .map(|one| one.path())
        .collect();
    all.sort();
    all.iter()
        .filter_map(|one| std::fs::read_to_string(one).ok())
        .collect()
}

fn answered(life: &mut Life, e: Value, answer: &str) {
    life.desk.log_answered(&e, Ok((answer, &json!({}))), 1.0);
}

#[test]
fn a_task_from_the_words_to_the_end() {
    let mut life = life();
    life.desk.begin_log();
    life.desk.log_heard("add a cube", true, "");
    life.desk.log_event(&json!({"ev": "start"}));
    let e = json!({
        "use": "see", "effort": "low", "image": "x",
        "text": "The user says: \"add a cube\"\nIn front: Blender, window \"Unsaved\"\nmore",
    });
    let used = json!({"input": 7000, "cached": 5700, "output": 30});
    life.desk.log_answered(
        &e,
        Ok((
            "now: Add a cube\nhover at 500,300: 3D view\npress shift+a",
            &used,
        )),
        1.24,
    );
    let story = [
        "hover \"3D view\": the pointer is there",
        "press shift+a: pressed",
        "press enter: the picture changed",
    ];
    life.desk
        .log_event(&json!({"ev": "progress", "story": story[..2]}));
    life.desk
        .log_event(&json!({"ev": "progress", "story": story}));
    life.desk.log_event(&json!({"ev": "result", "status": "done", "summary": "A cube is there.", "total_ms": 4300, "calls": 2}));
    let text = text(&life);
    let kinds: Vec<&str> = text
        .lines()
        .filter_map(|line| line.split_whitespace().nth(1))
        .collect();
    assert_eq!(
        kinds,
        [
            "START", "HEARD", "LOOKS", "MODEL", "DID", "DID", "DID", "END"
        ]
    );
    for part in [
        "Freefall · groq · some-model · ear: Tamil",
        "add a cube",
        "Blender, window \"Unsaved\"",
        "may think: low",
        "1.2 s (in 7000, of it read again 5700, out 30): now: Add a cube / hover at 500,300: 3D view / press shift+a",
        "done after 4.3 s, 2 questions: A cube is there.",
    ] {
        assert!(text.contains(part), "{part}\n{text}");
    }
}

#[test]
fn what_a_long_task_did_is_noted_once() {
    let mut life = life();
    let lines: Vec<String> = (0..60)
        .map(|n| format!("click Next #{n}: a new page"))
        .collect();
    life.desk.log_event(&json!({"ev": "start"}));
    for n in 1..=60 {
        // Older lines drop out
        let (old, new) = lines[..n].split_at(n.saturating_sub(20));
        let old: Vec<&String> = old.iter().skip(1).step_by(2).collect();
        let story: Vec<&String> = old[old.len().saturating_sub(20)..]
            .iter()
            .copied()
            .chain(new)
            .collect();
        life.desk
            .log_event(&json!({"ev": "progress", "story": story}));
    }
    let done: Vec<String> = text(&life)
        .lines()
        .filter_map(|line| line.split_once("DID     ").map(|one| one.1.to_owned()))
        .collect();
    assert_eq!(done, lines);
    life.desk.log_event(&json!({"ev": "start"}));
    life.desk
        .log_event(&json!({"ev": "progress", "story": [lines[59]]}));
    assert_eq!(
        text(&life).matches(&lines[59]).count(),
        2,
        "the next task may do the same"
    );
}

#[test]
fn a_line_that_is_told_in_another_way_is_no_new_story() {
    let mut life = life();
    let lines: Vec<String> = (0..9)
        .map(|n| format!("click \"Number {n}\": ok"))
        .collect();
    let (first, then, next) = (
        "click \"Delete\": it was about to be done",
        "click \"Delete\": another page is there",
        "click \"Next\": ok",
    );
    let story = |some: &[String], more: &[&str]| {
        let all: Vec<&str> = some
            .iter()
            .map(String::as_str)
            .chain(more.iter().copied())
            .collect();
        json!({"ev": "progress", "story": all})
    };
    life.desk.log_event(&story(&lines, &[first]));
    life.desk.log_event(&story(&lines, &[then, next]));
    life.desk
        .log_event(&story(&lines[4..], &[then, next, "done"]));
    let text = text(&life);
    for line in lines.iter().map(String::as_str).chain([
        "about to be done",
        "another page is there",
        "\"Next\"",
    ]) {
        assert_eq!(text.matches(line).count(), 1, "{line}");
    }
}

#[test]
fn a_phrase_is_noted_once() {
    let mut life = life();
    life.desk.log_heard("Click on payments", true, "Reach");
    life.desk.log_heard("Click on payments", true, "");
    assert_eq!(text(&life).matches("Click on payments").count(), 1);
}

#[test]
fn no_password_and_no_code() {
    let mut life = life();
    for said in [
        "my password is tiger77",
        "மேலே என் password வந்து tiger77",
        "मेरा password है tiger77",
        "the code is 482913",
        "S0mmer!tiger77",
        "K, X, B, T, seven, seven",
        "sk-tiger77tiger77tiger77tiger77",
    ] {
        life.desk.log_heard(said, true, "");
        life.desk.write_log("SAYS", said, "");
        answered(
            &mut life,
            json!({"use": "see", "text": said}),
            &format!("now: Sign in\ntype Password #4: tiger77\nsay: {said}"),
        );
        life.desk.log_event(
            &json!({"ev": "progress", "story": [format!("click \"Next\": new: text \"{said}\"")]}),
        );
        life.desk
            .log_event(&json!({"ev": "result", "status": "done", "summary": said}));
    }
    life.desk.log_event(
        &json!({"ev": "progress", "story": ["new: text \"Your verification code is 482913\""]}),
    );
    answered(
        &mut life,
        json!({"use": "see", "text": ""}),
        "type Password #4: tiger77\ntype PIN #5: 4821\ntype Message #6: see you at 5",
    );
    let text = text(&life);
    assert!(text.contains("[kept private]") && text.contains("see you at 5"));
    for secret in ["482913", "tiger77", "4821"] {
        assert!(!text.contains(secret), "{secret}");
    }
}

#[test]
fn after_a_question_for_a_secret_nothing_that_is_typed_is_noted() {
    let mut life = life();
    life.desk.log_event(
        &json!({"ev": "result", "status": "asked", "summary": "What is your password?"}),
    );
    answered(
        &mut life,
        json!({"use": "see", "text": ""}),
        "type Name #2: blue horse",
    );
    assert!(!text(&life).contains("blue horse"));
    life.wait(181.0);
    answered(
        &mut life,
        json!({"use": "see", "text": ""}),
        "type Name #2: blue horse",
    );
    assert!(text(&life).contains("blue horse"));
}

#[test]
fn what_is_dictated_is_only_counted() {
    let mut life = life();
    life.desk
        .log_heard("dear Asha I will be late today", true, "Dictation");
    assert!(
        text(&life).contains("(7 words, for the text that is being written)")
            && !text(&life).contains("Asha")
    );
}

#[test]
fn switched_off_nothing_is_written() {
    let mut life = life();
    for (name, value) in [("activity_log", false), ("private", true)] {
        let before = life.desk.s.clone();
        life.desk.s.put(name, value);
        life.desk.log_heard("hello", true, "");
        life.desk.s = before;
    }
    life.desk.log.live = false;
    life.desk.log_heard("hello", true, "");
    assert_eq!(text(&life), "");
}

#[test]
fn errors_and_odd_things_never_stop_anything() {
    let mut life = life();
    life.desk.log_answered(
        &json!({"use": "see"}),
        Err(("No internet.", "network")),
        3.0,
    );
    life.desk.log_event(&json!({}));
    life.desk.log_event(&json!({"ev": "progress"}));
    life.desk
        .log_event(&json!({"ev": "failure", "failure": "ValueError", "path": "eyes:10"}));
    life.desk.write_log("SAYS", &"x".repeat(9000), "");
    let text = text(&life);
    assert!(text.contains("network"));
    assert!(text.lines().all(|line| line.chars().count() < 1700));
}

#[test]
fn old_days_go_and_all_of_it_can_be_deleted() {
    let mut life = life();
    for n in 0..60 {
        life.write(&format!("logs/activity/2020-01-{n:02}.log"), "old");
    }
    life.desk.write_log("SAYS", "new", "");
    let files = || {
        std::fs::read_dir(log::folder())
            .into_iter()
            .flatten()
            .flatten()
            .count()
    };
    assert_eq!(files(), 45);
    life.write("logs/activity/mine.txt", "not a log");
    life.write("logs/runs/one.jsonl", "{}");
    assert_eq!(life.desk.clear_log(), 46);
    assert_eq!(files(), 1);
}

#[test]
fn nobody_ends_in_the_mode_without_eyes() {
    let mut life = Life::new(json!({"eyes": false}));
    life.desk.log.live = true;
    life.desk.begin_log();
    assert_eq!(life.desk.s.get("eyes"), &json!(true));
    let all = text(&life);
    assert_eq!(all.matches("eyes: false").count(), 1, "{all}");
    drop(life); // its folder goes with it
    // With the usual settings there is no such line
    let mut life = Life::new(json!({"eyes": true}));
    life.desk.log.live = true;
    life.desk.begin_log();
    assert!(!text(&life).contains("eyes: false"));
}
