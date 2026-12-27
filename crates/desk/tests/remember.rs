//! What the user wants kept: which phrases are about that, held against the Python app, and the tests of tests/benchmark/test_memory.py by their
//! meaning. Whole conversations are in migration/talking/remember.py.
#![cfg(windows)]

mod common;

use common::Life;
use serde_json::{Value, json};
use xenode_cloud::keys;
use xenode_desk::{
    private::words as private,
    remember::{self, Wish},
};
use xenode_fixtures::Fixtures;
use xenode_memory::{self as memory, Kind};
use xenode_mind::{launcher::Apps, product};
use xenode_task::worker::Told;

fn apps() -> Apps {
    let all = [
        ("paint", "paint-id"),
        ("snipping tool", "snip-id"),
        ("photos", "photos-id"),
        ("command prompt", "cmd-id"),
        ("obs studio", "obs-id"),
    ];
    Apps::new(all.map(|(name, id)| (name.to_owned(), id.to_owned())))
}

#[test]
fn phrases_are_taken_for_the_same() {
    let (all, apps) = (Fixtures::read("remember"), apps());
    all.check("remember.yours", |c| {
        json!(product::plain(&remember::yours(c.text(0))))
    });
    all.check("remember.sentence", |c| {
        json!(remember::sentence(c.text(0)))
    });
    all.check("remember.meant", |c| {
        json!(remember::meant(c.text(0), c.text(1)))
    });
    all.check("remember.fixed", |c| {
        json!(remember::fixed(&xenode_mind::mind::bare(c.text(0))))
    });
    all.check("remember.complete", |c| {
        json!(remember::complete(c.text(0), &apps))
    });
    all.check("remember.taken", |c| {
        json!(remember::taken(c.text(0), &apps))
    });
    all.check("remember.whole", |c| match remember::wish(c.text(0)) {
        None => Value::Null,
        Some(Wish::Company(here)) => json!(["company", here]),
        Some(Wish::All(only)) => json!(["all", only.map_or("", |kind| kind.name())]),
        Some(Wish::Half(asks, between)) => json!(["half", asks, between]),
        Some(Wish::Command(phrase, request)) => json!(["command", phrase, request]),
        Some(Wish::Word(word)) => json!(["word", word]),
        Some(Wish::Fact(fact)) => json!(["fact", fact]),
        Some(Wish::Forget(what)) => json!(["forget", what]),
        Some(Wish::About(what)) => json!(["about", what]),
    });
    all.check("private.request", |c| json!(private::request(c.text(0))));
    all.check("private.numbers", |c| json!(private::numbers(c.text(0))));
    all.over();
}

// ---- a conversation with somebody whose provider is on the internet

struct Talk(Life);

impl Talk {
    fn new() -> Talk {
        Talk::with(json!({}))
    }

    fn with(set: Value) -> Talk {
        let mut all = json!({
            "cloud_provider": "fireworks", "cloud_models": {"fireworks": "model-1"}, "fireworks_direct_tasks": true, "onboarded": true,
            "voice_replies": true,
        });
        for (name, value) in set.as_object().into_iter().flatten() {
            all[name] = value.clone();
        }
        let mut life = Life::new(all);
        keys::invent(&[("fireworks", "x")]);
        (life.desk.listener.active, life.desk.listener.wanted) = (true, true);
        Talk(life)
    }

    fn hear(&mut self, text: &str) {
        if !self.0.desk.mine(text) {
            self.0.desk.hear(text, true);
        }
        self.0.wait(0.0);
    }

    /// The last thing that it said.
    fn told(&self) -> &str {
        &self.0.desk.voice.last
    }

    /// What was given to task processes since this was asked last.
    fn tasks(&self) -> Vec<Value> {
        let events = self.0.world.0.borrow().events.clone();
        let all = std::mem::take(&mut *events.borrow_mut());
        let tasks = all.into_iter().filter(|one| one[0] == "task");
        tasks.map(|one| one[1].clone()).collect()
    }

    fn texts(&self) -> Vec<String> {
        let text = |one: Value| one["text"].as_str().unwrap_or("").to_owned();
        self.tasks().into_iter().map(text).collect()
    }

    /// The running task has done its work.
    fn done(&mut self) {
        let number = self.0.desk.tasks.job.as_ref().expect("a task").number;
        let told = json!({"ev": "result", "status": "done", "summary": "Done."});
        self.0.desk.task_told(number, Told::Event(told));
        self.ends();
    }

    /// The process of the running task is gone.
    fn ends(&mut self) {
        let number = self.0.desk.tasks.job.as_ref().expect("a task").number;
        let over = Told::Ended {
            code: 0,
            reported: true,
        };
        self.0.desk.task_told(number, over);
        self.0.wait(0.0);
    }

    /// The running task asks for a yes, and what it is answered.
    fn confirm(&mut self, summary: &str) {
        let number = self.0.desk.tasks.job.as_ref().expect("a task").number;
        let asks = json!({"ev": "confirm", "id": "7", "summary": summary});
        self.0.desk.task_told(number, Told::Event(asks));
        self.0.wait(1.0);
    }
}

fn fact(text: &str) {
    assert_eq!(memory::add(Kind::Fact, &[text]), "", "{text}");
}

fn commands() -> Vec<(String, String)> {
    memory::load().commands
}

fn named(commands: &[(&str, &str)]) -> Vec<(String, String)> {
    let one = |one: &(&str, &str)| (one.0.to_owned(), one.1.to_owned());
    commands.iter().map(one).collect()
}

#[test]
fn it_says_what_it_understood() {
    let mut talk = Talk::new();
    talk.hear("Remember that my doctor is Dr. Rao.");
    assert!(talk.told().contains("your doctor is Dr. Rao"));
    assert!(
        talk.told().contains("internet"),
        "the first time it says where it goes"
    );
    talk.hear("Please remember that I'm allergic to nuts.");
    assert_eq!(talk.told(), "Okay: you're allergic to nuts.");
    talk.hear("Freefall, remember my sister is Asha.");
    assert_eq!(
        memory::load().facts,
        [
            "my doctor is Dr. Rao",
            "I'm allergic to nuts",
            "my sister is Asha"
        ]
    );
    assert!(talk.tasks().is_empty());
}

#[test]
fn the_name_of_the_product_in_front_is_no_part_of_a_fact() {
    let mut talk = Talk::new();
    talk.0.desk.plain = false;
    let name = product::PRODUCT;
    talk.hear(&format!("{name}, remember that I like tea."));
    talk.hear("Remember that.");
    talk.hear(&format!("{name}, my doctor is Dr. Rao."));
    talk.hear("Remember that I like the film Freefall.");
    let known = [
        "I like tea",
        "my doctor is Dr. Rao",
        "I like the film Freefall",
    ];
    assert_eq!(memory::load().facts, known);
    assert_eq!(
        talk.told(),
        "Okay: you like the film Freefall.",
        "it is a word of theirs"
    );
}

#[test]
fn other_sentences_with_these_words_are_requests() {
    let mut talk = Talk::new();
    for text in [
        "Remember to buy milk tomorrow.",
        "I remember that evening.",
        "Do you remember the film?",
        "Remember this page.",
        "Remember that is important.",
        "Add the word milk to the list.",
        "Forget the wiki and open Paint instead.",
        "When I say something at home nobody ever listens to me.",
        "What do you know about black holes?",
    ] {
        talk.hear(text);
        assert_eq!(talk.texts(), [text]);
        talk.hear("Stop.");
        talk.ends();
    }
    assert_eq!(memory::load(), memory::Data::default());
}

#[test]
fn a_pause_in_the_middle_is_allowed() {
    let mut talk = Talk::new();
    talk.hear("Remember that.");
    assert!(talk.told().ends_with('?'));
    talk.hear("My doctor is Dr. Rao.");
    assert_eq!(memory::load().facts, ["My doctor is Dr. Rao"]);
    talk.hear("When I say good morning.");
    talk.hear("Open mail and calendar.");
    assert_eq!(
        commands(),
        named(&[("good morning", "Open mail and calendar")])
    );
    talk.hear("Add the word.");
    talk.hear("Kaveen.");
    assert_eq!(memory::words(), ["Kaveen"]);
}

#[test]
fn a_pause_at_every_place() {
    let mut talk = Talk::new();
    for part in ["When I say", "Good night.", "Go to sleep."] {
        talk.hear(part);
    }
    assert_eq!(commands(), named(&[("good night", "Go to sleep")]));
    assert!(!talk.0.desk.listener.asleep);
}

#[test]
fn another_command_instead_of_the_other_half() {
    let mut talk = Talk::new();
    fact("I like tea");
    for half in ["Remember that.", "Add the word."] {
        talk.hear(half);
        talk.hear("Open Paint.");
        assert_eq!(talk.texts(), ["Open Paint."]);
        talk.done();
    }
    talk.hear("Remember that.");
    talk.hear("Help.");
    assert!(talk.told().contains("in your own words"));
    talk.hear("Remember that.");
    talk.hear("Forget that I like tea.");
    assert!(memory::load().facts.is_empty() && memory::words().is_empty());
}

#[test]
fn stop_and_no_end_the_half_sentence() {
    let mut talk = Talk::new();
    for end in ["Stop.", "No."] {
        talk.hear("Remember that.");
        talk.hear(end);
        talk.hear("The kettle is on.");
        talk.hear("Stop.");
        talk.0.wait(2.0);
    }
    assert!(memory::load().facts.is_empty());
}

#[test]
fn an_older_answer_to_the_same_is_named() {
    let mut talk = Talk::new();
    talk.hear("Remember that my doctor is Dr. Rao.");
    talk.hear("Remember that my doctor is Dr. Mehta.");
    assert!(talk.told().contains("your doctor is Dr. Rao"));
    assert_eq!(
        memory::load().facts.len(),
        2,
        "nothing is thrown away unasked"
    );
}

#[test]
fn a_secret_is_refused_and_not_said_back() {
    let mut talk = Talk::new();
    talk.hear("Remember that my password is tango seven.");
    assert!(talk.told().contains("password") && !talk.told().contains("tango"));
    assert!(memory::load().facts.is_empty() && talk.tasks().is_empty());
}

#[test]
fn five_at_a_time() {
    let mut talk = Talk::new();
    talk.hear("What do you know about me?");
    assert!(talk.told().contains("nothing"));
    for one in ["tea", "milk", "bread", "cheese", "soup", "rice"] {
        fact(&format!("I like {one}"));
    }
    memory::add(Kind::Command, &["good morning", "open mail"]);
    talk.hear("What do you know about me?");
    for one in ["7 things", "You like tea", "You like soup", "read on"] {
        assert!(talk.told().contains(one), "{one}");
    }
    assert!(!talk.told().contains("rice"));
    talk.hear("Read on.");
    assert!(talk.told().contains("rice") && talk.told().contains("open mail"));
    assert!(!talk.told().contains("read on"));
}

#[test]
fn a_question_about_one_thing() {
    let mut talk = Talk::new();
    talk.hear("What do you know about my doctor?");
    assert_eq!(talk.told(), "I know nothing about that.");
    assert!(talk.tasks().is_empty(), "that is no question for an AI");
    fact("my doctor is Dr. Rao");
    fact("I like tea");
    talk.hear("What do you know about my doctor?");
    assert_eq!(talk.told(), "Your doctor is Dr. Rao.");
}

#[test]
fn forgetting_names_what_goes() {
    let mut talk = Talk::new();
    fact("my doctor is Dr. Rao");
    talk.hear("Forget my doctor.");
    assert_eq!(talk.told(), "Forgotten: your doctor is Dr. Rao.");
    assert!(memory::load().facts.is_empty());
    talk.hear("Forget my doctor.");
    assert!(talk.told().contains("nothing"));
}

#[test]
fn a_loose_match_is_asked_about() {
    let mut talk = Talk::new();
    fact("my doctor's name is Dr. Rao");
    talk.hear("Forget my name.");
    assert!(talk.told().contains("Your doctor's name is Dr. Rao"));
    assert!(talk.told().ends_with("Shall I?"));
    talk.hear("No.");
    assert_eq!(memory::load().facts.len(), 1);
    talk.hear("Forget everything about my doctor's name.");
    assert!(memory::load().facts.is_empty());
}

#[test]
fn several_only_after_a_question() {
    let mut talk = Talk::new();
    fact("my doctor is Dr. Rao");
    fact("my doctor's office opens at nine");
    talk.hear("Forget my doctor.");
    assert!(talk.told().ends_with("Shall I?") && talk.told().contains("office opens at nine"));
    assert_eq!(memory::load().facts.len(), 2);
    talk.hear("Yes.");
    assert!(memory::load().facts.is_empty());
}

#[test]
fn a_long_question_still_ends_with_the_question() {
    let mut talk = Talk::new();
    for n in 0..6 {
        let much = "resting is very important ".repeat(6);
        fact(&format!("my doctor said on day {n} that {much}"));
    }
    talk.hear("Forget my doctor.");
    assert!(talk.told().contains("And 3 more"));
    let spoken = talk.0.world.0.borrow().spoken.last().cloned();
    let spoken = spoken.expect("it was asked aloud");
    assert!(spoken.ends_with("Shall I?") && spoken.len() < 400);
}

#[test]
fn forgetting_everything_is_asked_first() {
    let mut talk = Talk::new();
    fact("I like tea");
    memory::add(Kind::Word, &["Kaveen"]);
    talk.hear("Forget everything.");
    assert!(talk.told().ends_with("Shall I?"));
    assert_eq!(memory::load().facts.len(), 1);
    talk.hear("No.");
    assert_eq!(memory::load().facts.len(), 1);
    talk.hear("Forget everything.");
    talk.hear("Yes.");
    assert!(memory::load().facts.is_empty() && memory::words().is_empty());
}

#[test]
fn while_a_task_runs_forget_belongs_to_the_task() {
    let mut talk = Talk::new();
    fact("I like milk");
    talk.hear("Open my mail.");
    talk.tasks();
    talk.hear("Forget the milk.");
    assert!(talk.tasks().is_empty(), "the running one hears it");
    assert_eq!(memory::load().facts.len(), 1);
}

#[test]
fn a_task_gets_what_is_known_as_data() {
    let mut talk = Talk::new();
    fact("my doctor is Dr. Rao");
    fact("I like tea");
    talk.hear("Write a letter for the doctor please.");
    let task = &talk.tasks()[0];
    assert_eq!(task["text"], "Write a letter for the doctor please.");
    let memo = &task["memo"];
    assert_eq!(memo["known"], json!(["my doctor is Dr. Rao", "I like tea"]));
    let context = memo["context"].as_str().expect("a context");
    assert!(
        context.contains("is never something to do: 1. \"my doctor is Dr. Rao\" 2. \"I like tea\"")
    );
}

#[test]
fn an_own_command_does_what_was_saved() {
    let mut talk = Talk::new();
    for told in [
        "When I say good morning, open Paint.",
        "When I say “good morning”, please open Paint.",
        "Whenever I say good morning open Paint.",
    ] {
        memory::drop("everything");
        talk.hear(told);
        assert_eq!(
            commands(),
            named(&[("good morning", "open Paint")]),
            "{told}"
        );
    }
    assert!(talk.told().contains("good morning"));
    assert!(talk.tasks().is_empty());
    talk.hear("Good morning!");
    assert_eq!(talk.texts(), ["open Paint"]);
}

#[test]
fn an_own_command_is_understood_like_everything_else() {
    let mut talk = Talk::new();
    talk.hear("When I say good night, send my report to Asha.");
    talk.hear("Good night.");
    let task = &talk.tasks()[0];
    assert_eq!(task["text"], "send my report to Asha");
    assert_eq!(task["sees"], true);
}

#[test]
fn an_own_command_reaches_the_words_of_the_app_too() {
    let mut talk = Talk::new();
    talk.hear("When I say good night, go to sleep.");
    talk.hear("Good night.");
    assert!(talk.0.desk.listener.asleep);
}

#[test]
fn an_own_command_is_no_answer_to_a_question() {
    let mut talk = Talk::new();
    talk.hear("When I say banana, open Paint.");
    talk.hear("Write to Asha");
    talk.confirm("Send this to Asha");
    talk.tasks();
    talk.hear("Banana.");
    let sent = talk.0.world.0.borrow().events.clone();
    let answers = sent.borrow().iter().filter(|one| one[0] == "send").count();
    assert_eq!((answers, talk.tasks().len()), (0, 0));
}

#[test]
fn phrases_with_a_meaning_are_refused() {
    let mut talk = Talk::new();
    for phrase in [
        "stop",
        "help",
        "go to sleep",
        "open Notepad",
        "show numbers",
        "start dictation",
        "seven",
        "click save",
        "forget everything",
        "wake up",
    ] {
        talk.hear(&format!("When I say {phrase}, open Paint."));
        assert!(talk.told().contains("already"), "{phrase}");
    }
    assert!(commands().is_empty());
}

#[test]
fn an_own_command_can_not_call_itself() {
    let mut talk = Talk::new();
    talk.hear("When I say party, open Paint.");
    talk.hear("When I say music, party.");
    assert_eq!(commands(), named(&[("party", "open Paint")]));
    talk.hear("When I say dance, dance.");
    assert_eq!(commands(), named(&[("party", "open Paint")]));
}

#[test]
fn what_a_name_means_is_a_fact() {
    let mut talk = Talk::new();
    talk.hear("When I say mum, I mean Asha Rao.");
    assert_eq!(memory::load().facts, ["When I say mum, I mean Asha Rao"]);
    assert!(commands().is_empty());
    assert_eq!(
        memory::lines("Call mum"),
        ["When I say mum, I mean Asha Rao"]
    );
}

#[test]
fn an_own_command_can_be_forgotten() {
    let mut talk = Talk::new();
    fact("I like tea");
    talk.hear("What are my commands?");
    assert!(talk.told().contains("when I say"));
    talk.hear("When I say good morning, open Paint.");
    talk.hear("What are my commands?");
    assert!(!talk.told().contains("tea") && talk.told().contains("open Paint"));
    talk.hear("Forget the command good morning.");
    assert!(commands().is_empty());
}

#[test]
fn a_word_as_it_is_heard_or_spelled() {
    let mut talk = Talk::new();
    for (text, word) in [
        ("Add the word Kaveen.", "Kaveen"),
        ("Add the name Asha Rao.", "Asha Rao"),
        ("Add the word Kaveen to my vocabulary.", "Kaveen"),
        ("Add the word K-A-V-E-E-N.", "Kaveen"),
        (
            "Add the word kilo alpha victor double echo november.",
            "Kaveen",
        ),
        (
            "Add the word Kavin, spelled K, A, V, double E, N.",
            "Kaveen",
        ),
    ] {
        memory::drop("everything");
        talk.hear(text);
        assert_eq!(memory::words(), [word], "{text}");
    }
    assert!(talk.told().contains("Kaveen"));
}

#[test]
fn a_spelling_that_was_not_understood_is_asked_again() {
    let mut talk = Talk::new();
    talk.hear("Add the word Kaveen, spelled K A kettle V.");
    assert!(memory::words().is_empty());
    assert!(talk.told().contains("spell"));
}

#[test]
fn with_company_nothing_personal_is_spoken() {
    let mut talk = Talk::new();
    let spoken = |talk: &Talk| talk.0.world.0.borrow().spoken.clone();
    fact("my doctor is Dr. Rao");
    fact("my doctor's office opens at nine");
    talk.hear("Someone is here.");
    assert!(talk.0.desk.s.on("quiet"));
    assert!(talk.told().contains("you can talk again"));
    talk.hear("What do you know about me?");
    assert_eq!(talk.told(), "It is on the screen.");
    assert!(talk.0.told().contains("Dr. Rao"));
    talk.0.world.0.borrow_mut().spoken.clear();
    talk.hear("Forget my doctor.");
    assert_eq!(spoken(&talk), ["It is on the screen."]);
    let shown = talk.0.told();
    assert!(shown.contains("Dr. Rao") && shown.ends_with("Shall I?"));
    talk.hear("Yes.");
    assert!(memory::load().facts.is_empty());
    talk.hear("You can talk again.");
    assert!(!talk.0.desk.s.on("quiet"));
    fact("I like tea");
    talk.hear("What do you know about me?");
    assert!(talk.told().contains("You like tea"));
}

#[test]
fn it_is_said_back_from_the_other_side() {
    for (told, back) in [
        ("my doctor is Dr. Rao", "your doctor is Dr. Rao"),
        (
            "I am 40 and I was born in Goa",
            "you are 40 and you were born in Goa",
        ),
        (
            "Asha drives me to my office",
            "Asha drives you to your office",
        ),
        ("the red car is mine", "the red car is yours"),
    ] {
        assert_eq!(remember::yours(told), back);
    }
}
