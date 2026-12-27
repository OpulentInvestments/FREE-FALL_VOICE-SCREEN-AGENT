//! Codex as the agent: what of the conversation reaches the model, and the way from a question to lines and back. The app server is pretended, and
//! the model is a server on this PC. These are the tests of test_codex.py, one for each.
#![cfg(windows)]

mod common;

use common::Server;
use serde_json::{Value, json};
use std::{
    sync::{
        Arc, Mutex, Weak,
        atomic::{AtomicBool, Ordering::SeqCst},
    },
    thread,
};
use xenode_cloud::client::Role::{self, Assistant, User};
use xenode_lines::guides;
use xenode_thinker::{
    Agent, Lost, Model, Set,
    codex::{AROUND, App, SCREEN, conversation},
};

fn said(texts: &[&str]) -> Value {
    let all: Vec<Value> = texts
        .iter()
        .map(|text| json!({"type": "input_text", "text": text}))
        .collect();
    json!({"type": "message", "role": "user", "content": all})
}

fn guide() -> Value {
    json!({"type": "message", "role": "developer", "content": [{"type": "input_text", "text": "the guide"}]})
}

fn answered(text: &str) -> Value {
    json!({"type": "message", "role": "assistant", "content": [{"type": "output_text", "text": text}]})
}

fn call(lines: &str) -> Value {
    json!({"type": "function_call", "name": "pc", "arguments": json!({"lines": lines}).to_string()})
}

fn result(texts: &[&str]) -> Value {
    let output = match texts {
        [one] => json!(one),
        all => all
            .iter()
            .map(|text| json!({"type": "input_text", "text": text}))
            .collect(),
    };
    json!({"type": "function_call_output", "output": output})
}

fn screen(text: &str) -> String {
    format!("{SCREEN}{text}")
}

fn around(text: &str) -> String {
    format!("{AROUND}{text}")
}

fn talk(all: &[(Role, &str)]) -> Vec<(Role, String)> {
    all.iter()
        .map(|(who, text)| (*who, (*text).to_owned()))
        .collect()
}

// ---- the conversation

#[test]
fn only_the_newest_screen_is_left() {
    let out = conversation(&[
        guide(),
        said(&["play a song", &around("Time: now"), &screen("old list")]),
        call("click Play #1"),
        result(&["Your lines did this: x", &screen("new list")]),
    ]);
    let last = format!(
        "Your lines did this: x\n{}\n{}",
        around("Time: now"),
        screen("new list")
    );
    assert_eq!(
        out,
        talk(&[
            (User, "play a song"),
            (Assistant, "click Play #1"),
            (User, &last)
        ])
    );
}

/// Only then it is stored once and read again. When it changes, all of it is paid for once more with every question.
#[test]
fn what_was_said_before_never_changes() {
    let steps = [
        (
            said(&["play a song", &around("Time: 1"), &screen("a")]),
            true,
        ),
        (call("click Play #1"), false),
        (result(&["Your lines did this: x", &screen("b")]), true),
        (call("done: It plays."), false),
        (result(&["The user has read your answer."]), false),
        (answered("It plays."), false),
        (said(&["louder", &around("Time: 2"), &screen("c")]), true),
        (call("volume up"), false),
        (result(&["Your lines did this: y", &screen("d")]), true),
    ];
    let (mut items, mut before, mut last) = (vec![guide()], vec![], vec![]);
    for (one, asks) in steps {
        items.push(one);
        if !asks {
            continue;
        }
        last = conversation(&items);
        assert_eq!(last[..before.len()], before[..]);
        before = last[..last.len() - 1].to_vec();
        let old = |(_, text): &(Role, String)| text.contains(SCREEN) || text.contains(AROUND);
        assert!(!before.iter().any(old), "{before:?}");
    }
    assert!(last.last().expect("a talk").1.contains("Time: 2"));
    assert!(!format!("{last:?}").contains("Time: 1"));
}

#[test]
fn the_end_of_a_task_and_the_next_one() {
    let out = conversation(&[
        said(&["one", &screen("a")]),
        call("done: One."),
        result(&["The user has read your answer."]),
        answered("One."),
        said(&["two", &screen("b")]),
    ]);
    let last = format!("The user has read your answer.\ntwo\n{}", screen("b"));
    assert_eq!(
        out,
        talk(&[(User, "one"), (Assistant, "done: One."), (User, &last)])
    );
}

#[test]
fn a_turn_that_was_broken_off() {
    let out = conversation(&[
        said(&["one", &screen("a")]),
        said(&["<turn_aborted>\nlong words of Codex"]),
        said(&["the other one", &screen("b")]),
    ]);
    assert_eq!(out.len(), 1);
    assert!(!out[0].1.contains("long words"));
}

#[test]
fn the_guide_for_a_conversation() {
    assert!(guides::TALK.contains("After each of your answers you get back what your lines did"));
    assert!(!guides::TALK.contains("Done so far"));
}

// ---- asking

/// The app server: it asks the model through `think`, and hands over its call.
struct Pretend {
    agent: Weak<Agent>,
    items: Mutex<Vec<Value>>,
    calls: Mutex<Vec<String>>,
    /// It has died.
    gone: AtomicBool,
}

impl Pretend {
    fn heard(&self, message: &Value) {
        if let Some(agent) = self.agent.upgrade() {
            agent.heard(Some(message));
        }
    }

    fn ends(&self, status: &str) {
        self.heard(&json!({"method": "turn/completed", "params": {"threadId": "t", "turn": {"id": "u", "status": status}}}));
    }

    fn add(&self, texts: &[Value], make: impl Fn(&[&str]) -> Value) {
        let texts: Vec<&str> = texts
            .iter()
            .filter_map(|one| one["text"].as_str())
            .collect();
        self.items.lock().expect("items").push(make(&texts));
    }

    fn think(&self) {
        let Some(agent) = self.agent.upgrade() else {
            return;
        };
        let input = self.items.lock().expect("items").clone();
        let Ok((new, _)) = agent.think(&json!({"input": input})) else {
            return self.ends("failed");
        };
        let (first, count) = (new[0].clone(), {
            let mut items = self.items.lock().expect("items");
            items.extend(new);
            items.len()
        });
        if first["type"] == "function_call" {
            let given = first["arguments"].as_str().expect("arguments");
            let given: Value = serde_json::from_str(given).expect("JSON");
            return self.heard(&json!({
                "id": count, "method": "item/tool/call",
                "params": {"threadId": "t", "turnId": "u", "tool": "pc", "arguments": given},
            }));
        }
        self.ends("completed");
    }
}

/// What the agent talks to.
struct Way(Arc<Pretend>);

impl App for Way {
    fn call(&self, method: &str, _: f64, params: Value) -> Result<Value, Lost> {
        let app = &self.0;
        if app.gone.load(SeqCst) {
            return Err(Lost("gone".into()));
        }
        app.calls.lock().expect("calls").push(method.to_owned());
        match method {
            "thread/start" => return Ok(json!({"thread": {"id": "t"}})),
            "turn/start" => {
                app.heard(&json!({"method": "turn/started", "params": {"threadId": "t", "turn": {"id": "u"}}}));
                app.add(params["input"].as_array().expect("input"), said);
                let app = app.clone();
                thread::spawn(move || app.think());
            }
            "turn/interrupt" => app.ends("interrupted"),
            _ => {}
        }
        Ok(json!({"turn": {"id": "u"}}))
    }

    fn send(&self, message: Value) -> Result<(), Lost> {
        if let Some(items) = message["result"]["contentItems"].as_array() {
            self.0.add(items, result);
            let app = self.0.clone();
            thread::spawn(move || app.think());
        }
        Ok(())
    }

    fn gone(&self) -> bool {
        false
    }

    fn close(&self) {}
}

struct Talk {
    agent: Arc<Agent>,
    app: Arc<Mutex<Option<Arc<Pretend>>>>,
    model: Server,
}

impl Talk {
    /// `gone`: the app server dies with the first word.
    fn new(answers: Vec<Value>, gone: bool) -> Talk {
        let model = Server::new(answers);
        let set = Set {
            provider: "local".into(),
            model: "model-1".into(),
            custom: model.base.clone(),
            codex: true,
            ..Set::default()
        };
        let app: Arc<Mutex<Option<Arc<Pretend>>>> = Arc::default();
        let made = app.clone();
        let start = move |agent: &Arc<Agent>| {
            let one = Arc::new(Pretend {
                agent: Arc::downgrade(agent),
                items: Mutex::default(),
                calls: Mutex::default(),
                gone: gone.into(),
            });
            *made.lock().expect("an app") = Some(one.clone());
            Ok(Arc::new(Way(one)) as Arc<dyn App>)
        };
        let agent = Agent::new(Model::new(set), Box::new(start), vec![], |_| {});
        Talk { agent, app, model }
    }

    fn ask(&self, parts: Value) -> Result<xenode_thinker::Answer, Lost> {
        let mut all = json!({"first": false, "said": "", "words": [], "context": "", "did": "", "screen": "list"});
        for (name, value) in parts.as_object().expect("parts") {
            all[name] = value.clone();
        }
        let e = json!({"text": "whole question", "effort": "none", "parts": all});
        self.agent.ask(&e, None, None)
    }

    fn lines(&self, parts: Value) -> String {
        self.ask(parts).expect("Codex works").expect("an answer").0
    }

    fn turns(&self) -> Vec<String> {
        let app = self.app.lock().expect("an app").clone().expect("an app");
        let calls = app.calls.lock().expect("calls").clone();
        calls
            .into_iter()
            .filter(|one| one.starts_with("turn/"))
            .collect()
    }

    /// What the model was told with its questions: all texts of each, in turn.
    fn asked(&self) -> Vec<Vec<String>> {
        let text = |one: &Value| match &one["content"] {
            Value::String(text) => text.clone(),
            parts => {
                let parts = parts.as_array().into_iter().flatten();
                parts.filter_map(|one| one["text"].as_str()).collect()
            }
        };
        let all = self.model.asked();
        all.iter()
            .map(|body| {
                let all = body["body"]["messages"]
                    .as_array()
                    .or(body["messages"].as_array());
                all.into_iter().flatten().map(text).collect()
            })
            .collect()
    }
}

#[test]
fn a_task_of_two_answers_and_its_end() {
    let talk = Talk::new(
        vec![json!("click Play #1"), json!("done: It plays.")],
        false,
    );
    let first = json!({"first": true, "said": "The user says: \"play\"", "context": "Time: now"});
    let (lines, meters) = talk.ask(first).expect("Codex works").expect("an answer");
    assert_eq!(lines, "click Play #1");
    assert!(!meters.is_empty(), "nobody counts what it costs");
    assert_eq!(
        talk.lines(json!({"did": "- it plays", "screen": "new list"})),
        "done: It plays."
    );
    assert_eq!(talk.turns(), ["turn/start"], "one turn for one task");
    let asked = talk.asked();
    let (last, history) = asked[1].split_last().expect("a question");
    let old = screen("list");
    assert!(history.iter().any(|text| text.contains("play")));
    // The guide names the word as well, so only the words of the conversation count
    assert!(
        !history[1..].iter().any(|text| text.contains(&old)),
        "{history:?}"
    );
    assert!(last.contains(&screen("new list")), "{last}");
    talk.agent
        .over(&json!({"status": "done", "summary": "It plays.", "last": ["checked"]}));
    assert!(talk.agent.rests(3.0));
    assert_eq!(
        talk.model.asked().len(),
        2,
        "the model is not asked for the last words"
    );
}

#[test]
fn the_user_speaks_while_it_works() {
    let talk = Talk::new(vec![json!("click Red #1"), json!("click Blue #2")], false);
    talk.lines(json!({"first": true, "said": "The user says: \"red\""}));
    let lines = talk.lines(json!({"words": ["no, the blue one"]}));
    assert_eq!(lines, "click Blue #2");
    assert_eq!(talk.turns(), ["turn/start", "turn/steer"]);
    let last = talk.asked()[1].last().cloned().expect("a question");
    assert!(last.contains("not carried out"), "{last}");
}

#[test]
fn an_error_of_the_provider_is_told_as_it_is() {
    let full = json!({"status": 429, "text": "Too many requests"});
    let talk = Talk::new(vec![full.clone(), full.clone(), full.clone(), full], false);
    let answer = talk.ask(json!({"first": true, "said": "x"}));
    let trouble = answer.expect("Codex works").expect_err("no answer");
    assert_eq!(trouble.code, "rate_limit", "{trouble:?}");
}

#[test]
fn without_codex_the_own_loop_works() {
    let talk = Talk::new(vec![], true);
    let answer = talk.ask(json!({"first": true, "said": "x"}));
    assert_eq!(answer.expect_err("it is gone"), Lost("gone".into()));
    assert!(!talk.agent.able(), "it is left alone for a while");
}
