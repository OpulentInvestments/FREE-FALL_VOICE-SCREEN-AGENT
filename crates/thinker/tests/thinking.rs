//! What the AI is asked, and in which order: the same questions of a task process, the same Codex, and a server that only exists for this test. The
//! requests that arrive there have to be those of the Python app. See migration/think.py.
#![cfg(windows)]

mod common;

use common::{Server, crc, told};
use serde_json::{Value, json};
use std::{
    path::PathBuf,
    sync::{Arc, Mutex},
    thread,
    time::Duration,
};
use xenode_thinker::{Agent, Model, Set, Thinker, codex, server::find};

const SKILL: &str = "---\nname: tea\ndescription: \"How the user likes their tea,   and when\"\n---\nAlways two spoons. Never milk.\n";

fn set(scene: &Value, server: &Server) -> Set {
    Set {
        provider: "local".into(),
        model: "model-1".into(),
        custom: server.base.clone(),
        codex: scene["set"]["agent"] != "own",
        quick: scene["quick"] == true,
        ..Set::default()
    }
}

#[test]
fn a_checksum() {
    assert_eq!(crc(b"123456789"), 0xCBF4_3926);
}

#[test]
fn the_ai_is_asked_the_same_as_by_the_python_app() {
    let home = std::env::temp_dir().join(format!("xenode-thinker-{}", std::process::id()));
    _ = std::fs::remove_dir_all(&home);
    // SAFETY: nothing else in this test looks at it meanwhile.
    unsafe { std::env::set_var("XENODE_HOME", &home) };
    let fixture =
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../migration/fixtures/thinker.json");
    let text = std::fs::read_to_string(fixture).expect("the scenes");
    let all: Vec<Value> = serde_json::from_str(&text).expect("the scenes");
    let (mut different, mut played) = (vec![], 0);
    for one in &all {
        let scene = &one["scene"];
        if scene["set"]["agent"] != "own" && find("").is_none() {
            println!("left out, Codex is not on this PC: {}", one["title"]);
            continue;
        }
        played += 1;
        let answers = scene["answers"].as_array().cloned().unwrap_or_default();
        let server = Server::new(answers);
        let skills = home.join("skills");
        _ = std::fs::remove_dir_all(&skills);
        if scene["skill"] == true {
            std::fs::create_dir_all(skills.join("tea")).expect("a folder");
            std::fs::write(skills.join("tea/SKILL.md"), SKILL).expect("a file");
        }
        let model = Model::new(set(scene, &server));
        let notes: Arc<Mutex<Vec<String>>> = Arc::default();
        let log = notes.clone();
        let agent = Agent::new(
            model.clone(),
            codex::started(home.join("codex")),
            vec![skills],
            move |note| log.lock().expect("notes").push(note.into()),
        );
        let thinker = Thinker {
            model: model.clone(),
            agent: agent.clone(),
        };
        for (n, step) in scene["steps"].as_array().expect("steps").iter().enumerate() {
            let before = server.asked().len();
            let mut replies = vec![];
            if let Some(asks) = step["asks"].as_array() {
                let mut jobs = vec![];
                for (n, e) in asks.iter().enumerate() {
                    if n > 0 {
                        thread::sleep(Duration::from_secs_f64(
                            step["apart"].as_f64().unwrap_or(0.0),
                        ));
                    }
                    let (thinker, e) = (thinker.clone(), e.clone());
                    jobs.push(thread::spawn(move || reply(&thinker, &e)));
                }
                replies.extend(jobs.into_iter().map(|job| job.join().expect("an answer")));
            } else if !step["over"].is_null() {
                agent.over(&step["over"]);
                thread::sleep(Duration::from_millis(100));
                assert!(agent.rests(6.0), "{}: the turn goes on", one["title"]);
            } else {
                let name = step["set"]["cloud_models"]["local"]
                    .as_str()
                    .expect("a model");
                model.choose(Set {
                    model: name.into(),
                    ..model.set()
                });
            }
            let asked: Vec<Value> = server.asked()[before..].iter().map(told).collect();
            let expected = &one["log"][n];
            for (what, mine) in [("asked", json!(asked)), ("replies", json!(replies))] {
                if mine != expected[what] {
                    different.push(format!(
                        "{}, step {n}, {what}\n  Python: {}\n  Rust:   {mine}",
                        one["title"], expected[what]
                    ));
                }
            }
        }
        assert_eq!(
            json!(*notes.lock().expect("notes")),
            one["logs"],
            "{}",
            one["title"]
        );
        agent.close();
    }
    _ = std::fs::remove_dir_all(&home);
    println!("{played} scenes");
    assert!(
        different.is_empty(),
        "{} different:\n{}",
        different.len(),
        different.join("\n\n")
    );
}

/// As the desk answers the task process.
fn reply(thinker: &Thinker, e: &Value) -> Value {
    let (text, tool, error) = match thinker.answer(e, Some(Arc::new(|_| {}))) {
        Ok((text, meters)) => (
            text,
            xenode_thinker::model::tool_calls(&meters),
            String::new(),
        ),
        Err(trouble) => (String::new(), 0, trouble.text),
    };
    json!({"cmd": "reply", "id": e["id"], "text": text, "tool": tool, "error": error})
}
