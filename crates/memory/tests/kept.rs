//! What is kept, refused and forgotten, in the files of an invented user. By the meaning of the classes `Ways` and `Kept` in
//! tests/benchmark/test_memory.py of the Python app.

use std::{
    fs,
    path::PathBuf,
    sync::{
        Mutex, MutexGuard, PoisonError,
        atomic::{AtomicUsize, Ordering},
    },
};
use xenode_memory::{self as memory, Data, Kind};

/// The folder is the same for the whole process. So one test goes after the other.
static ONE: Mutex<()> = Mutex::new(());

struct Own(PathBuf, #[allow(dead_code)] MutexGuard<'static, ()>);

impl Own {
    fn new() -> Own {
        static COUNT: AtomicUsize = AtomicUsize::new(0);
        let alone = ONE.lock().unwrap_or_else(PoisonError::into_inner);
        let n = COUNT.fetch_add(1, Ordering::Relaxed);
        let folder = std::env::temp_dir().join(format!("xenode-kept-{}-{n}", std::process::id()));
        xenode_home::live_in(&folder.join("new")); // it is not there yet
        Own(folder, alone)
    }

    fn file(&self, name: &str) -> PathBuf {
        self.0.join("new").join(name)
    }
}

impl Drop for Own {
    fn drop(&mut self) {
        _ = fs::remove_dir_all(&self.0);
    }
}

fn fact(text: &str) -> String {
    memory::add(Kind::Fact, &[text])
}

fn learned(text: &str) -> String {
    memory::add(Kind::Learned, &[text])
}

fn word(text: &str) -> String {
    memory::add(Kind::Word, &[text])
}

fn command(phrase: &str, request: &str) -> String {
    memory::add(Kind::Command, &[phrase, request])
}

#[test]
fn a_language_for_one_message_changes_nothing_for_good() {
    let _own = Own::new();
    for text in [
        "They want replies written in English, not Tanglish.",
        "They want replies written in Tanglish (Tamil in Latin letters).",
        "The user prefers messages in Hinglish",
        "They want answers in Tamil",
    ] {
        assert_eq!(fact(text), memory::SETTING, "{text}");
        assert_eq!(learned(text), memory::SETTING, "{text}");
    }
    for text in [
        "Their name is Omar",
        "They speak Tamil",
        "Asha wants messages in English",
        "They like English films",
        "They teach English in a school",
    ] {
        assert_eq!(fact(text), "", "{text}");
    }
    assert_eq!(memory::load().facts.len(), 5);
}

#[test]
fn what_was_kept_like_that_before_goes_away() {
    let own = Own::new();
    fs::create_dir_all(own.0.join("new")).expect("a folder");
    let before = r#"{"facts": ["Their name is Omar", "They want replies written in English, not Tanglish"], "commands": {}, "learned": []}"#;
    fs::write(own.file("memory.json"), before).expect("written");
    assert_eq!(
        memory::tidy(),
        ["They want replies written in English, not Tanglish"]
    );
    assert_eq!(memory::load().facts, ["Their name is Omar"]);
    assert!(memory::tidy().is_empty());
}

#[test]
fn what_was_told_is_still_there_after_a_restart() {
    let own = Own::new();
    assert_eq!(memory::load(), Data::default());
    assert_eq!(fact("my doctor is Dr. Rao"), "");
    assert_eq!(command("Good morning!", "open mail"), "");
    assert_eq!(word("Kaveen"), "");
    let now = memory::load();
    assert_eq!(now.facts, ["my doctor is Dr. Rao"]);
    assert_eq!(
        now.commands,
        [("good morning".to_owned(), "open mail".to_owned())]
    );
    assert!(now.learned.is_empty());
    assert_eq!(memory::words(), ["Kaveen"]);
    let text = fs::read_to_string(own.file("words.txt")).expect("the ear reads this file");
    assert_eq!(text.split_whitespace().collect::<Vec<_>>(), ["Kaveen"]);
}

#[test]
fn the_same_twice_is_kept_once() {
    let _own = Own::new();
    for text in ["my doctor is Dr. Rao", "I like tea", "My doctor is Dr Rao."] {
        fact(text);
    }
    assert_eq!(memory::load().facts, ["I like tea", "My doctor is Dr Rao"]);
    word("Kaveen");
    word("kaveen");
    assert_eq!(memory::words().len(), 1);
}

#[test]
fn a_damaged_file_loses_nothing() {
    let own = Own::new();
    fact("I like tea");
    for broken in [
        &b""[..],
        br#"{"facts": ["I li"#,
        b"[]",
        b"\xff\xfe\x00",
        br#"{"facts": 7, "commands": []}"#,
    ] {
        fs::write(own.file("memory.json"), broken).expect("written");
        assert_eq!(memory::load().facts, ["I like tea"], "{broken:?}");
    }
    fact("I like cake");
    assert_eq!(memory::load().facts, ["I like tea", "I like cake"]);
}

#[cfg(windows)]
#[test]
fn a_file_that_cannot_be_read_is_not_overwritten() {
    use std::os::windows::fs::OpenOptionsExt;
    let own = Own::new();
    fact("I like tea");
    {
        let alone = |name: &str| {
            let mut how = fs::OpenOptions::new();
            how.read(true).share_mode(0);
            how.open(own.file(name)).expect("opened")
        };
        let _in_use = (alone("memory.json"), alone("memory.bak"));
        assert!(memory::load().facts.is_empty());
        assert_eq!(fact("I like cake"), memory::LOCKED);
    }
    assert_eq!(memory::load().facts, ["I like tea"]);
}

#[test]
fn forgotten_is_forgotten_everywhere_on_the_disk() {
    let own = Own::new();
    fact("my doctor is Dr. Rao");
    fact("I like tea");
    word("Raovani");
    assert_eq!(
        memory::drop("my doctor"),
        Some(vec!["my doctor is Dr. Rao".to_owned()])
    );
    memory::drop("the word Raovani");
    let all = fs::read_dir(own.0.join("new")).expect("the folder");
    let mut many = 0;
    for file in all {
        let file = file.expect("a file").path();
        let text = fs::read_to_string(&file).expect("a text");
        assert!(!text.contains("Rao"), "{}", file.display());
        many += 1;
    }
    assert_eq!(many, 4, "two files, and a copy of each");
}

#[test]
fn only_what_was_named_is_forgotten() {
    let _own = Own::new();
    for text in [
        "my doctor is Dr. Rao",
        "my dentist is Dr. Mehta",
        "Kaveen is my brother",
    ] {
        fact(text);
    }
    word("Kaveen");
    let gone = |what: &str| memory::drop(what).expect("it could be opened");
    assert!(gone("my").is_empty());
    assert!(gone("the doctor in Delhi").is_empty());
    assert_eq!(gone("the word Kaveen"), ["the word Kaveen"]);
    assert_eq!(memory::load().facts.len(), 3);
    assert_eq!(
        gone("that my dentist is Dr. Mehta"),
        ["my dentist is Dr. Mehta"]
    );
    assert_eq!(gone("everything").len(), 2);
}

#[test]
fn what_the_agent_notes_by_itself() {
    let _own = Own::new();
    assert_eq!(learned("Listens to music on YouTube Music"), "");
    fact("my doctor is Dr. Rao");
    assert_eq!(
        learned("My doctor is Dr Rao."),
        "",
        "the user has said so already"
    );
    let now = memory::load();
    assert_eq!(now.facts, ["my doctor is Dr. Rao"]);
    assert_eq!(now.learned, ["Listens to music on YouTube Music"]);
    assert_eq!(
        memory::known("play something", 60, 4000),
        ["my doctor is Dr. Rao", "Listens to music on YouTube Music"]
    );
    assert_ne!(learned("The PIN is 4 8 2 9 1 7"), "");
    for n in 0..80 {
        learned(&format!("likes colour {n}"));
    }
    assert_eq!(memory::load().learned.len(), 60);
    let few = memory::known("Call my doctor", 5, 4000);
    assert_eq!(
        (few[0].as_str(), few.len(), few[4].as_str()),
        ("my doctor is Dr. Rao", 5, "likes colour 79")
    );
    let one = (Kind::Fact, "likes colour 79".to_owned());
    assert_eq!(
        memory::clear(&[one]),
        Some(vec!["likes colour 79".to_owned()])
    );
    assert!(
        !memory::load()
            .learned
            .contains(&"likes colour 79".to_owned())
    );
}

#[test]
fn secrets_are_refused() {
    let _own = Own::new();
    for text in [
        "my password is tango",
        "my PIN is 4471",
        "the door code is 4471",
        "the door code is four four seven one",
        "the code for the gate is 4 7 1",
        "my card is 4111 1111 1111 1111",
        "my card is four one one one one one one one",
        "my one-time code is 482 913",
    ] {
        assert_ne!(fact(text), "", "{text}");
        assert_ne!(
            command("good morning", &format!("type {text}")),
            "",
            "{text}"
        );
    }
    assert_ne!(word("482913"), "");
    assert_eq!(memory::load(), Data::default());
    for text in [
        "my daughter was born in 2011",
        "I live at 14 Lake Road",
        "I take two pills at eight",
    ] {
        assert_eq!(fact(text), "", "{text}");
    }
}

#[test]
fn words_with_a_meaning_are_no_name_for_a_command() {
    let _own = Own::new();
    for phrase in [
        "stop",
        "Yes.",
        "no",
        "wait",
        "continue",
        "okay",
        "try again",
        "undo that",
        "",
        "!",
    ] {
        assert_ne!(command(phrase, "open mail"), "", "{phrase}");
    }
    for phrase in ["good morning", "lights", "my mail"] {
        assert_eq!(command(phrase, "open mail"), "", "{phrase}");
    }
}

#[test]
fn a_command_neither_answers_questions_nor_calls_another() {
    let _own = Own::new();
    for request in ["yes", "Send it.", "banana"] {
        assert_ne!(command("banana", request), "", "{request}");
    }
    assert_eq!(command("good morning", "open mail"), "");
    assert_ne!(command("banana", "good morning"), "");
}

#[test]
fn there_is_a_limit() {
    let _own = Own::new();
    assert_ne!(fact(&"x ".repeat(300)), "");
    assert_ne!(word("one two three four five six"), "");
    for n in 0..60u8 {
        let name = format!("Na{}{}", (97 + n / 26) as char, (97 + n % 26) as char);
        assert_eq!(word(&name), "");
    }
    assert_ne!(word("Ravi"), "");
}

#[test]
fn only_what_fits_the_request_is_given() {
    let _own = Own::new();
    for text in [
        "my doctor is Dr. Rao",
        "my wife is Priya",
        "I like tea",
        "my doctor's office opens at nine",
    ] {
        fact(text);
    }
    assert!(memory::lines("Open my mail.").is_empty());
    let both = ["my doctor's office opens at nine", "my doctor is Dr. Rao"];
    assert_eq!(memory::lines("Book a visit at the doctor's office"), both);
    assert_eq!(
        memory::lines("Write to my doctors"),
        both,
        "the newest first"
    );
    for n in 0..20 {
        fact(&format!("my doctor said thing {} {n}", "x".repeat(90)));
    }
    let found = memory::lines("doctor");
    assert!(found.len() <= 8);
    assert!(found.iter().map(String::len).sum::<usize>() <= 600);
}

fn practice<'a>(pixels: &'a [u8]) -> xenode_memory::habits::Move<'a> {
    xenode_memory::habits::Move {
        place: "game.exe|targets",
        title: "Targets",
        words: "Play this for me",
        what: "hit the targets",
        code: "click(1, 2)",
        seconds: 0.,
        scale: (0.9, 0.9),
        size: (1366, 893),
        shot: Some(pixels),
        took: 2.,
    }
}

#[test]
fn learned_moves_require_the_same_screen_and_wish() {
    use xenode_memory::habits::{at_once, keep};
    let _home = Own::new();
    let pixels = [20; 1024];
    let mut clock_changed = pixels;
    clock_changed[..4].fill(200);
    let m = practice(&pixels);
    keep(&m).expect("saved");
    for words in [
        m.words,
        "play it again please",
        "Can you do that once more?",
    ] {
        assert!(at_once(m.place, words, m.size, Some(&clock_changed)).is_ok());
    }
    for words in ["What does this page say?", "play some music"] {
        assert_eq!(
            at_once(m.place, words, m.size, m.shot).unwrap_err(),
            "words"
        );
    }
    assert_eq!(
        at_once("another place", m.words, m.size, m.shot).unwrap_err(),
        "new"
    );
    assert_eq!(
        at_once(m.place, m.words, (800, 600), m.shot).unwrap_err(),
        "size"
    );
    assert!(
        at_once(m.place, m.words, m.size, Some(&[200; 1024]))
            .unwrap_err()
            .starts_with("looks ")
    );
}

#[test]
fn practice_replaces_old_moves_and_remembers_the_words() {
    use xenode_memory::habits::*;
    let _home = Own::new();
    let mut m = practice(&[80; 100]);
    m.words = "Whack all of them";
    keep(&m).expect("saved");
    m.words = "Beat this";
    m.code = "click(3, 4)";
    keep(&m).expect("replaced");
    let all = known(m.place);
    assert_eq!(all.len(), 1);
    assert_eq!(all[0]["code"], m.code);
    assert_eq!(all[0]["runs"], 2);
    assert!(at_once(m.place, "whack all of them", m.size, m.shot).is_ok());
    went(&all[0], false);
    assert_eq!(
        at_once(m.place, m.words, m.size, m.shot).unwrap_err(),
        "failed"
    );
    went(&all[0], true);
    assert!(at_once(m.place, m.words, m.size, m.shot).is_ok());
    went(&all[0], false);
    went(&all[0], false);
    assert!(known(m.place).is_empty());
}

#[test]
fn advice_is_replaced_by_a_working_move_and_storage_is_bounded() {
    use xenode_memory::habits::*;
    let _home = Own::new();
    let mut m = practice(&[80; 100]);
    remember(
        m.place,
        &[
            ("click(1, 1)".into(), "it broke off".into()),
            ("click(2, 2)".into(), "then it ended".into()),
        ],
    );
    assert!(tale(m.place).contains("click(1, 1)\n-> it broke off"));
    assert!(known(m.place).is_empty());
    keep(&m).expect("saved");
    assert!(tale(m.place).is_empty());
    m.code = "type('password: invented')";
    assert!(keep(&m).is_none());
    for n in 0..89 {
        keep(&Move {
            place: &format!("game.exe|room {n}"),
            ..practice(&[80; 100])
        })
        .expect("saved");
    }
    assert_eq!(load().len(), 80);
    assert_eq!(clear(), 80);
    assert!(load().is_empty());
}
