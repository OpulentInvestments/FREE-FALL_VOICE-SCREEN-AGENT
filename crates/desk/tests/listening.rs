//! What the conversations of migration/talking/ear.py do not show: how fast “stop” is, that nothing is done twice, and how listening begins.
#![cfg(windows)]

mod common;

use common::Life;
use serde_json::{Value, json};
use std::time::{Duration, Instant};
use xenode_cloud::keys;
use xenode_desk::ear;
use xenode_fixtures::Fixtures;
use xenode_task::worker::Told;

fn life(more: Value) -> Life {
    let mut all = json!({
        "cloud_provider": "local", "cloud_models": {"local": "model-1"}, "cloud_endpoints": {"local": "http://127.0.0.1:9/v1"},
        "local_direct_tasks": true, "onboarded": true, "called": "Ada", "ear_server": "sarvam",
    });
    for (name, value) in more.as_object().into_iter().flatten() {
        all[name] = value.clone();
    }
    let life = Life::new(all);
    life.world.0.borrow_mut().hears = true;
    life
}

fn listens(more: Value) -> Life {
    let mut life = life(more);
    life.desk.toggle_microphone();
    life.ear(json!({"event": "ready"}));
    life
}

/// What happened since the last time.
fn events(life: &Life) -> Vec<Value> {
    life.world
        .0
        .borrow()
        .events
        .borrow_mut()
        .drain(..)
        .collect()
}

#[test]
fn small_functions_are_the_same() {
    let all = Fixtures::read("listening");
    all.check("continuous.loudness", |c| {
        let hex = c.arg(0, "pcm")["$bytes"].as_str().unwrap_or("");
        let two = |n: usize| u8::from_str_radix(&hex[n..n + 2], 16).expect("a byte");
        let sound: Vec<u8> = (0..hex.len()).step_by(2).map(two).collect();
        json!(ear::loudness(&sound))
    });
    all.check("speech.stop_phrase", |c| json!(ear::stop_phrase(c.text(0))));
    all.over();
}

/// From the words of the ear to the line for the task process, while the AI is still answering.
#[test]
fn stop_reaches_the_task_at_once() {
    let mut longest = Duration::ZERO;
    for asks in [true, false] {
        let mut life = listens(json!({}));
        life.say("Open my mail");
        life.wait(1.0);
        let number = life.desk.tasks.job.as_ref().expect("a task").number;
        if asks {
            let e = json!({"ev": "ask", "id": "q1", "use": "see", "text": "In front: Notes", "effort": "low"});
            life.desk.task_told(number, Told::Event(e));
        }
        life.ear(json!({"event": "hearing"}));
        life.ear(json!({"event": "partial", "text": "Stop"}));
        life.ear(json!({"event": "quiet"}));
        events(&life);
        let began = Instant::now();
        life.ear(json!({"event": "final", "text": "Stop."}));
        longest = longest.max(began.elapsed());
        assert!(events(&life).contains(&json!(["send", {"cmd": "stop"}])));
        assert!(life.desk.listener.active, "it listens on");
        // What the AI still answers does nothing any more
        life.wait(0.5);
        let late: Vec<Value> = events(&life);
        assert!(!late.iter().any(|one| one[0] == "send"), "{late:?}");
        // One that does not end by itself is ended
        life.wait(1.1);
        assert!(events(&life).contains(&json!(["kill"])));
    }
    println!("“stop” takes {longest:?} from the words to the task process");
    assert!(longest < Duration::from_millis(100), "{longest:?}");
}

/// Two looks at the same time take half as long again.
#[test]
fn the_window_in_front_is_looked_at_by_one() {
    let mut life = listens(json!({}));
    life.ear(json!({"event": "hearing"}));
    assert_eq!(life.world.0.borrow().works.len(), 1, "nobody else looks");
    life.answer();
    life.ear(json!({"event": "nothing"}));
    life.desk.keep_ready();
    life.ear(json!({"event": "hearing"}));
    let prepares = json!(["spare", {"prepare": 0, "again": false}]);
    assert!(events(&life).contains(&prepares));
    assert!(life.world.0.borrow().works.is_empty());
}

#[test]
fn it_begins_with_the_app_or_waits_for_the_user() {
    for (starts, again, on) in [
        (false, false, false),
        (true, false, true),
        (false, true, true), // it listened before the crash
    ] {
        let mut life = life(json!({"gemini_live_start": starts}));
        life.desk.listen_from_now(again);
        life.wait(0.2);
        assert!(!life.desk.listener.wanted);
        life.wait(0.1);
        assert_eq!(life.desk.listener.active, on, "{starts} {again}");
        life.wait(1.0);
        let one = life.desk.listener.spare.is_some() || life.desk.listener.process.is_some();
        assert!(one, "an ear is loaded in any case");
    }
}

/// Nothing is set up yet: it is understood on this PC, only the welcome gets the words, and nothing is sent.
#[test]
fn the_first_start_works_by_voice_from_the_first_second() {
    let mut life = Life::new(json!({"plan": "key", "cloud_provider": "openai"}));
    keys::invent(&[("openai", "x")]);
    life.world.0.borrow_mut().hears = true;
    life.desk.begin();
    life.desk.listen_from_now(false);
    assert!(life.world.0.borrow().mic.borrow().open);
    assert!(life.desk.setup.on && life.desk.listener.active);
    life.ear(json!({"event": "ready"}));
    life.wait(0.5);
    let how = life.world.0.borrow().how.join(" ");
    assert!(!how.contains("--server"), "{how}");
    events(&life);
    life.ear(json!({"event": "hearing"}));
    life.ear(json!({"event": "partial", "text": "Open Paint and", "paused": true}));
    life.ear(json!({"event": "quiet"}));
    life.ear(json!({"event": "final", "text": "Open Paint and draw a house"}));
    life.wait(0.5);
    let did = events(&life);
    for one in &did {
        let kind = one[0].as_str().unwrap_or("");
        assert!(
            !matches!(kind, "task" | "ask" | "question" | "spare" | "warm"),
            "{one}"
        );
    }
    life.say("Get started.");
    life.say("Next.");
    life.wait(1.0);
    life.say("Yes, I allow it.");
    assert!(life.desk.window.is_none() && !life.desk.setup.on);
    assert!(
        life.desk.allowed() && life.desk.listener.active,
        "it goes on"
    );
    // Only from here on somebody else hears it
    life.answer();
    life.say("Open my mail");
    life.wait(0.5);
    assert!(events(&life).iter().any(|one| one[0] == "task"));
}

/// Whoever closes the app does not leave the microphone open.
#[test]
fn the_end_leaves_nothing_behind() {
    let mut life = listens(json!({}));
    life.desk.listener.keep = true;
    assert!(life.world.0.borrow().mic.borrow().open);
    life.desk.quit();
    let world = life.world.0.borrow();
    assert!(!world.mic.borrow().open && !world.ear_lives.get());
    assert!(life.desk.listener.process.is_none() && life.desk.listener.spare.is_none());
}

/// The way out of silence: nobody has to press anything.
#[test]
fn it_never_gives_up_by_itself() {
    let mut life = listens(json!({"ear_server": ""}));
    for n in 0..40 {
        match n % 4 {
            0 => life.world.0.borrow().mic.borrow_mut().broken = true,
            1 => life.world.0.borrow().mic.borrow_mut().broken = false,
            2 => life.world.0.borrow_mut().deaf = true,
            _ => life.world.0.borrow_mut().deaf = false,
        }
        let event = [
            json!({"event": "error", "text": "broken"}),
            json!({"event": "retry"}),
            json!({"event": "quiet"}),
        ];
        life.ear(event[n % 3].clone());
        life.wait([0.3, 7.0, 26.0, 1.5, 11.0][n % 5]);
        assert!(life.desk.listener.wanted);
    }
    life.world.0.borrow().mic.borrow_mut().broken = false;
    life.world.0.borrow_mut().deaf = false;
    life.wait(20.0);
    assert!(life.desk.listener.active);
    life.ear(json!({"event": "ready"}));
    assert_eq!(life.desk.listener.state, "Listening");
    life.say("Open my mail");
    assert!(life.desk.tasks.job.is_some());
}
