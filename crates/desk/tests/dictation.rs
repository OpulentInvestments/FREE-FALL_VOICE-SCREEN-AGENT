//! Writing by voice. What a phrase means is held against the Python app (migration/groups/dictation.py), and whole conversations are in talks.rs.
#![cfg(windows)]

mod common;

use common::Life;
use serde_json::{Value, json};
use xenode_desk::dictation::words;
use xenode_fixtures::Fixtures;
use xenode_mind::mind::bare;
use xenode_task::worker::Told;

#[test]
fn a_phrase_means_the_same() {
    let all = Fixtures::read("dictation");
    all.check("dictation.undecided", |c| {
        json!(words::undecided(c.text(0)))
    });
    all.check("dictation.said", |c| json!(words::said(c.text(0))));
    all.check("dictation.spelled", |c| json!(words::spelled(c.text(0))));
    all.check("dictation.wish", |c| {
        let Some(wish) = words::wish(c.text(0), c.text(1)) else {
            return Value::Null;
        };
        let which = (!wish.which.is_empty()).then_some(wish.which);
        json!([wish.act, wish.words, wish.other, which])
    });
    all.check("dictation.close_ones", |c| {
        let known: Vec<&str> = c.args()[1]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(Value::as_str)
            .collect();
        json!(words::close_ones(c.text(0), &known, 4, 0.5))
    });
    all.over();
}

#[test]
fn correct_is_sometimes_heard_with_a_comma() {
    let wish = |text: &str| words::wish(text, &bare(text));
    let meyer = wish("Correct, Meyer.").expect("a word");
    assert_eq!((meyer.act, meyer.words.as_str()), ("correct", "Meyer"));
    for text in [
        "Correct, go on.",
        "Correct, that is right.",
        "Correct, the second one is meant.",
        "Correct, send it.",
    ] {
        assert_eq!(wish(text), None, "{text}");
    }
}

struct Writer {
    life: Life,
    n: i64,
}

impl Writer {
    fn new() -> Writer {
        let mut life = Life::new(json!({
            "cloud_provider": "local", "cloud_models": {"local": "model-1"}, "cloud_endpoints": {"local": "http://127.0.0.1:9/v1"},
            "local_direct_tasks": true, "onboarded": true, "called": "Ada", "ear_server": "sarvam",
        }));
        let desk = &mut life.desk;
        (desk.listener.active, desk.listener.wanted) = (true, true);
        let events = life.world.0.borrow().events.clone();
        desk.log.live = true;
        desk.log.paper = Some(Box::new(move |line| {
            events.borrow_mut().push(json!(["log", line]))
        }));
        Writer { life, n: 0 }
    }

    /// Say it, and let the task process do whatever comes of it. Gives what it was told, and what the log says.
    fn say(&mut self, text: &str) -> Vec<Value> {
        if !self.life.desk.mine(text) {
            self.life.desk.hear(text, true);
        }
        self.life.wait(0.0);
        for _ in 0..4 {
            let Some(number) = self.life.desk.tasks.job.as_ref().map(|job| job.number) else {
                break;
            };
            self.n += 1;
            let sum = format!("{:016x}", self.n);
            let told = json!({"ev": "result", "status": "done", "summary": "Written.", "n": 5, "sum": sum});
            self.life.desk.task_told(number, Told::Event(told));
            let (code, reported) = (0, true);
            self.life
                .desk
                .task_told(number, Told::Ended { code, reported });
            self.life.wait(0.0);
        }
        let world = self.life.world.0.borrow();
        world.events.borrow_mut().drain(..).collect()
    }
}

/// The text goes to the task process, and into the field. Nobody else gets it: no log, no history, no AI, and none of the messages.
#[test]
fn what_is_dictated_is_kept_nowhere() {
    let mut writer = Writer::new();
    let mut kept: Vec<Value> = vec![];
    for text in [
        "Start dictation.",
        "My marker is four seven one one.",
        "Replace marker with beacon.",
        "Correct nowhere marker.",
        "Leave it",
        "Select the beacon",
        "Freefall, delete the word beacon",
        "Beacon. Stop dictation.",
        "Type a marker and a beacon",
        "Spell bravo echo alpha charlie oscar november",
    ] {
        let events = writer.say(text);
        assert!(events.iter().any(|one| one[0] == "log"), "{text}");
        kept.extend(
            events
                .into_iter()
                .filter(|one| one[0] != "task" && one[0] != "send"),
        );
    }
    // And now somebody thinks: it gets what was before this
    let events = writer.say("How are you today my friend?");
    assert!(
        events.iter().any(|one| one[1]["sees"] == true),
        "{events:?}"
    );
    kept.extend(events);
    let desk = &writer.life.desk;
    for step in &desk.plan.steps {
        kept.push(json!([step.what.arg, step.what.note, step.what.said]));
    }
    kept.push(json!([desk.plan.title, desk.plan.before, desk.doing()]));
    let kept = json!(kept).to_string().to_lowercase();
    for word in ["marker", "beacon", "4711", "four seven"] {
        assert!(!kept.contains(word), "{word}: {kept}");
    }
    assert!(kept.contains("(7 words, for the text that is being written)"));
}

/// Every word is written, also what would be a command otherwise. With the name in front it is one.
#[test]
fn only_with_the_name_it_is_a_command() {
    let mut writer = Writer::new();
    writer.say("Start dictation.");
    assert!(writer.life.desk.dictation_on());
    let order = |events: &[Value]| -> Value {
        let task = events.iter().find(|one| one[0] == "task");
        task.map_or(Value::Null, |one| one[1].clone())
    };
    let events = writer.say("Open my mail and send it.");
    assert_eq!(
        order(&events)["step"]["text"],
        json!(["Open my mail and send it."])
    );
    let product = xenode_desk::PRODUCT;
    for name in ["Freefall", "Hey Freefall", product] {
        let events = writer.say(&format!("{name}, open my mail"));
        assert_eq!(order(&events)["sees"], true, "{name}: {events:?}");
        assert!(writer.life.desk.dictation_on(), "it goes on after that");
    }
    let events = writer.say(&format!("I like {product} a lot"));
    let text = json!([format!("I like {product} a lot")]);
    assert_eq!(order(&events)["step"]["text"], text);
    writer.say(&format!("{product}, stop dictation"));
    assert!(!writer.life.desk.dictation_on());
}
