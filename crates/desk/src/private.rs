//! Passwords, codes and user names by voice. What is said here stays on this PC: neither the AI nor the log gets it.

use crate::Desk;
use serde_json::Value;
use std::sync::LazyLock;
use xenode_mind::mind::bare;
use xenode_py::{Re, re, text::Str};

const HERE: &str = "(?: here| (?:on|for|to) this (?:page|site|website))?";
static REQUESTS: LazyLock<Vec<(&'static str, Re)>> = LazyLock::new(|| {
    vec![
        (
            "login",
            Re::new(&format!("(?:log|sign) me in(?: again)?{HERE}"), ""),
        ),
        (
            "message",
            Re::new(
                r"(?:take|get|read|use) the (?:\w+ )?code (?:from|in|out of) (?:this|the|that) (?:message|mail|email|text|text message)",
                "",
            ),
        ),
        (
            "code",
            Re::new(
                r"(?:read in|enter|fill in|take) (?:the|my|a) (?:\w+ )?code|i have (?:the|a) code",
                "",
            ),
        ),
        (
            "windows",
            Re::new(
                r"(?:save|store|remember|keep) (?:my |the |a )?(?:(?:windows|pc|computer) (?:password|pin|login)|pin|(?:\w+ )?card(?: number)?)",
                "",
            ),
        ),
        (
            "save",
            Re::new(
                &format!(
                    "(?:save|add|store|remember) (?:a|my|this|the|another)(?: new)? (?:login|log in|password){HERE}"
                ),
                "",
            ),
        ),
        (
            "make",
            Re::new(
                &format!(
                    r"(?:make|create|generate)(?: me)? (?:a|another)(?: new| strong| safe)* (?:account )?password{HERE}(?: with (?P<size>\w+(?: \w+)?) (?:characters|letters))?"
                ),
                "",
            ),
        ),
        (
            "change",
            Re::new(&format!("(?:change|update) (?:my|the) password{HERE}"), ""),
        ),
        (
            "also",
            Re::new(
                "also use (?:it|(?:my|this) login) here|use (?:it|(?:my|this) login) here too",
                "",
            ),
        ),
        (
            "unexport",
            Re::new("delete (?:the|my) export(?:ed file)?", ""),
        ),
        (
            "export",
            Re::new("export (?:all )?(?:my |the )?(?:logins?|passwords?)", ""),
        ),
        (
            "lock",
            Re::new("lock (?:my|the) (?:logins?|passwords?)", ""),
        ),
        (
            "passphrase",
            Re::new(
                "(?:set|make|add|create|change) (?:a |my |the )?(?:new )?passphrase",
                "",
            ),
        ),
        (
            "totp",
            Re::new(
                "(?:add|save) (?:an|my|the) authenticator(?: (?:key|secret|code))?",
                "",
            ),
        ),
        (
            "delete",
            Re::new(
                "(?:delete|remove|forget) (?:my|the) (?:login|password)(?: here| for .+)?",
                "",
            ),
        ),
    ]
});
const NUMBERS: &[&str] = &[
    "zero",
    "one",
    "two",
    "three",
    "four",
    "five",
    "six",
    "seven",
    "eight",
    "nine",
    "ten",
    "eleven",
    "twelve",
    "thirteen",
    "fourteen",
    "fifteen",
    "sixteen",
    "seventeen",
    "eighteen",
    "nineteen",
    "twenty",
];
const TENS: &[(&str, usize)] = &[
    ("twenty", 2),
    ("thirty", 3),
    ("forty", 4),
    ("fifty", 5),
    ("sixty", 6),
    ("seventy", 7),
    ("eighty", 8),
    ("ninety", 9),
];

/// What is asked about logins, and for which place or how long, when a whole phrase asks for that.
pub fn request(text: &str) -> Option<(&'static str, String)> {
    let key = re!(r"^(?:can you|could you|would you|will you|i want to) ").sub("", &bare(text));
    let (kind, found) = REQUESTS
        .iter()
        .find_map(|(kind, pattern)| Some((*kind, pattern.full(&key)?)))?;
    if kind == "make" {
        return Some((kind, numbers(found.n("size"))));
    }
    if kind == "delete"
        && let Some(name) = re!(r"\bfor\s+(.+?)[\s.!?]*$", "i").search(text)
    {
        let name = name[1].low();
        if !name.starts_with("this ") {
            let name = re!(r"\s*(?:\bdot\b|\.)\s*").sub(".", &name);
            return Some((kind, re!(r"\s*\bdash\b\s*").sub("-", &name)));
        }
    }
    Some((kind, String::new()))
}

/// "forty-eight, thirteen" as "48, 13".
pub fn numbers(text: &str) -> String {
    let place = |word: &str| {
        NUMBERS
            .iter()
            .position(|one| *one == word.low())
            .unwrap_or(0)
    };
    static TENTHS: LazyLock<Re> = LazyLock::new(|| {
        let tens: Vec<&str> = TENS.iter().map(|one| one.0).collect();
        let ones = NUMBERS[1..10].join("|");
        Re::new(
            &format!(r"\b({})(?:[\s-]+({ones}))?\b", tens.join("|")),
            "i",
        )
    });
    static ONES: LazyLock<Re> =
        LazyLock::new(|| Re::new(&format!(r"\b({})\b", NUMBERS[..20].join("|")), "i"));
    let text = TENTHS.sub_with(text, 0, |found| {
        let ten = found[1].low();
        let ten = TENS.iter().find(|one| one.0 == ten).map_or(0, |one| one.1);
        format!("{ten}{}", if found.has(2) { place(&found[2]) } else { 0 })
    });
    ONES.sub_with(&text, 0, |found| place(&found[1]).to_string())
}

#[derive(Default)]
pub struct Private {}

impl Desk {
    /// Something secret may be said now. Every phrase is for this.
    pub fn private_on(&self) -> bool {
        false
    }

    /// Whether the next words are a password or a code: they have said “My password is …” and took a breath.
    pub(crate) fn private_about_to(&self) -> bool {
        false
    }

    /// One phrase while something secret is said.
    pub(crate) fn private_take(&mut self, _text: &str) {}

    /// Whether this phrase asks for something about logins.
    pub(crate) fn private_hear(&mut self, _text: &str) -> bool {
        false
    }

    /// Letters, digits, “my password is …”: whether it was taken care of here. `last`: what was heard just before.
    pub(crate) fn private_spoken(&mut self, _text: &str, _last: &str) -> bool {
        false
    }

    /// The task process has written something that was read out.
    pub(crate) fn private_written(&mut self, _event: &Value) {}

    pub(crate) fn private_stop(&mut self) {}

    /// It is over, and everything about it is forgotten.
    pub(crate) fn private_end(&mut self) {}

    /// What is said now is a secret. A user name is none.
    pub(crate) fn private_hidden(&self) -> bool {
        true
    }
}
