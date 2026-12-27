//! The ear that Windows brings along, for a PC without a speech model: only for what must not go to the server, or when that cannot be reached.
//!
//! It knows a few words, not a language: the name of the app, “stop”, and letters, digits and signs for a password. Nothing is downloaded, and no
//! sound leaves the PC.

use xenode_mind::{
    called::{Called, FREEFALL},
    mind::STOP,
};
use xenode_py::{Str, unique};

/// so sure at least that somebody calls it. Real calls had .59 to .99, and 4 of 100 other sentences came over .5. The server then reads what was really said
pub const CALLS: f64 = 0.45;
/// the same when nobody can read it once more
pub const ALONE: f64 = 0.55;
pub const LETTERS: f64 = 0.3;
/// seconds for an answer
pub const SLOW: f64 = 6.0;
pub const SAY: &[&str] = &[
    "done",
    "i am done",
    "i'm done",
    "that's it",
    "finished",
    "delete the last group",
    "remove the last group",
    "start over",
    "start again",
    "how many",
    "the last two",
    "last two",
    "stop",
    "cancel",
    "yes",
    "no",
    "okay",
    "repeat",
    "say that again",
    "help",
    "wait",
    "skip it",
    "none",
    "go to sleep",
];
/// Only what it does not mix up: no single letters (B, D and E sound alike), and one name for each sign
pub const NATO: &[&str] = &[
    "alpha", "bravo", "charlie", "delta", "echo", "foxtrot", "golf", "hotel", "india", "juliet",
    "kilo", "lima", "mike", "november", "oscar", "papa", "quebec", "romeo", "sierra", "tango",
    "uniform", "victor", "whiskey", "yankee", "zulu", "x ray",
];
pub const DIGITS: &[&str] = &[
    "zero", "one", "two", "three", "four", "five", "six", "seven", "eight", "nine",
];
pub const SIGNS: &[&str] = &[
    "underscore",
    "at sign",
    "hash sign",
    "dollar sign",
    "percent sign",
    "question mark",
    "exclamation mark",
    "plus sign",
    "dot",
    "dash",
    "star",
    "slash",
    "space bar",
];

/// Which words are listened for.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Kind {
    /// Somebody calls the app, or says “stop”.
    Call,
    /// Letters, digits and signs.
    Spell,
}

fn one_of(words: impl IntoIterator<Item = impl AsRef<str>>) -> String {
    let items: String = words
        .into_iter()
        .map(|word| match word.as_ref() {
            rule if rule.starts_with('<') => rule.to_owned(),
            word => format!("<item>{}</item>", escape(word)),
        })
        .collect();
    format!("<one-of>{items}</one-of>")
}

fn escape(text: &str) -> String {
    text.replace('&', "&amp;")
        .replace('>', "&gt;")
        .replace('<', "&lt;")
}

/// What it listens for, as rules of the Speech Recognition Grammar Specification.
pub fn rules(called: &Called, kind: Kind) -> Vec<String> {
    match kind {
        Kind::Call => {
            let names = [FREEFALL, called.name()].map(Str::casefold);
            let names = unique(names.into_iter().filter(|name| !name.is_empty()));
            let hey = one_of(["hey", "hi", "hello", "okay"]);
            let call = format!("<item repeat='0-1'>{hey}</item>{}", one_of(names));
            let mut stops: Vec<&str> = STOP.iter().copied().filter(|one| one.is_ascii()).collect();
            stops.sort_unstable();
            stops.insert(0, "wake up");
            let more = format!("{call}<ruleref special='GARBAGE'/>");
            vec![call, more, one_of(stops)]
        }
        // One flat loop: it follows that much better than a nested one
        Kind::Spell => {
            let words = NATO
                .iter()
                .chain(DIGITS)
                .chain(SIGNS)
                .chain(&["capital", "double", "done"]);
            vec![
                format!("<item repeat='1-'>{}</item>", one_of(words)),
                one_of(SAY),
            ]
        }
    }
}
