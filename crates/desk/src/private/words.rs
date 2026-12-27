//! What is said while somebody signs in, and what the app answers: requests, numbers, codes, user names, and how a place or a sign is said.

use std::{path::Path, sync::LazyLock};
use xenode_mind::{
    mind::bare,
    spelling::{NATO, SYMBOLS, characters},
};
use xenode_py::{Re, Str, difflib::Matcher, re, text::Kind};
use xenode_secrets::domain;

/// Whole phrases that ask for something about logins, and what each of them is about.
static REQUESTS: LazyLock<Vec<(&str, Re)>> = LazyLock::new(|| {
    [
        (
            "login",
            r"(?:log|sign) me in(?: again)?(?: here| (?:on|for|to) this (?:page|site|website))?",
        ),
        (
            "message",
            r"(?:take|get|read|use) the (?:\w+ )?code (?:from|in|out of) (?:this|the|that) (?:message|mail|email|text|text message)",
        ),
        (
            "code",
            r"(?:read in|enter|fill in|take) (?:the|my|a) (?:\w+ )?code|i have (?:the|a) code",
        ),
        (
            "windows",
            r"(?:save|store|remember|keep) (?:my |the |a )?(?:(?:windows|pc|computer) (?:password|pin|login)|pin|(?:\w+ )?card(?: number)?)",
        ),
        (
            "save",
            r"(?:save|add|store|remember) (?:a|my|this|the|another)(?: new)? (?:login|log in|password)(?: here| (?:on|for|to) this (?:page|site|website))?",
        ),
        (
            "make",
            r"(?:make|create|generate)(?: me)? (?:a|another)(?: new| strong| safe)* (?:account )?password(?: here| (?:on|for|to) this (?:page|site|website))?(?: with (?P<size>\w+(?: \w+)?) (?:characters|letters))?",
        ),
        (
            "change",
            r"(?:change|update) (?:my|the) password(?: here| (?:on|for|to) this (?:page|site|website))?",
        ),
        (
            "also",
            r"also use (?:it|(?:my|this) login) here|use (?:it|(?:my|this) login) here too",
        ),
        ("unexport", r"delete (?:the|my) export(?:ed file)?"),
        (
            "export",
            r"export (?:all )?(?:my |the )?(?:logins?|passwords?)",
        ),
        ("lock", r"lock (?:my|the) (?:logins?|passwords?)"),
        (
            "passphrase",
            r"(?:set|make|add|create|change) (?:a |my |the )?(?:new )?passphrase",
        ),
        (
            "totp",
            r"(?:add|save) (?:an|my|the) authenticator(?: (?:key|secret|code))?",
        ),
        (
            "delete",
            r"(?:delete|remove|forget) (?:my|the) (?:login|password)(?: here| for .+)?",
        ),
    ]
    .into_iter()
    .map(|(kind, pattern)| (kind, Re::new(pattern, "")))
    .collect()
});

const NUMBERS: [&str; 21] = [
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
const TENS: [&str; 8] = [
    "twenty", "thirty", "forty", "fifty", "sixty", "seventy", "eighty", "ninety",
];

/// (what, for which place or how long) when a whole phrase asks for something about logins.
pub fn request(text: &str) -> Option<(&'static str, String)> {
    let key = re!(r"^(?:can you|could you|would you|will you|i want to) ").sub("", &bare(text));
    let (kind, found) = REQUESTS
        .iter()
        .find_map(|(kind, pattern)| Some((*kind, pattern.full(&key)?)))?;
    if kind == "make" {
        return Some((kind, numbers(found.n("size"))));
    }
    let name = re!(r"\bfor\s+(.+?)[\s.!?]*$", "i")
        .search(text)
        .filter(|_| kind == "delete")
        .map(|name| name.g(1).low())
        .filter(|name| !name.starts_with("this "));
    let place = name.map_or(String::new(), |name| {
        let name = re!(r"\s*(?:\bdot\b|\.)\s*").sub(".", &name);
        re!(r"\s*\bdash\b\s*").sub("-", &name)
    });
    Some((kind, place))
}

fn place_of(all: &[&str], word: &str) -> usize {
    let word = word.low();
    all.iter().position(|one| *one == word).unwrap_or(0)
}

/// “forty-eight, thirteen” as “48, 13”.
pub fn numbers(text: &str) -> String {
    static BIG: LazyLock<Re> = LazyLock::new(|| {
        let small = NUMBERS[1..10].join("|");
        Re::new(
            &format!(r"\b({})(?:[\s-]+({small}))?\b", TENS.join("|")),
            "i",
        )
    });
    static SMALL: LazyLock<Re> =
        LazyLock::new(|| Re::new(&format!(r"\b({})\b", NUMBERS[..20].join("|")), "i"));
    let text = BIG.sub_with(text, 0, |found| {
        let one = if found.has(2) {
            place_of(&NUMBERS, found.g(2))
        } else {
            0
        };
        format!("{}{one}", place_of(&TENS, found.g(1)) + 2)
    });
    SMALL.sub_with(&text, 0, |found| place_of(&NUMBERS, found.g(1)).to_string())
}

/// The digits of a code that was read out, or "" when anything else was in it.
pub fn code(heard: &str) -> String {
    let text = re!(r"^\W*(?:(?:the|my|it|its|it's|code|is)\b\W*)+", "i").sub("", heard);
    let text = re!(r"\b(?:oh|o)\b", "i").sub("0", &text);
    let (found, unknown) = characters(&numbers(&text));
    if found.is_digit() && unknown.is_empty() {
        found
    } else {
        String::new()
    }
}

/// (code, who sent it) in the text of a message. Only digits right next to the word.
pub fn code_in(text: &str) -> Option<(String, String)> {
    let found = re!(
        r"\b(?:code|pin|password)\b[^.!?\d]{0,60}(\d{3}[ -]?\d{3})\b|\b(\d{3}[ -]?\d{3})\b[^.!?\d]{0,40}\bcode\b",
        "i"
    )
    .search(text)?;
    let digits = if found.has(1) { found.g(1) } else { found.g(2) };
    let sender = re!(r"^\W*From\s*:\s*(.{1,60})", "im").search(text);
    let sender = sender.map_or(String::new(), |found| found.g(1).squash());
    Some((re!(r"\D").sub("", digits), sender))
}

pub fn count(n: usize) -> String {
    NUMBERS
        .get(n)
        .map_or_else(|| n.to_string(), |name| (*name).to_owned())
}

/// “Eight characters”
pub fn many(n: usize, thing: &str) -> String {
    let more = if n == 1 { "" } else { "s" };
    format!("{} {thing}{more}", count(n).capitalize())
}

/// How a place is said: “example dot com”, or the name of the program.
pub fn spoken_place(place: &str) -> String {
    if !place.contains("://") {
        let name = Path::new(place).file_stem().unwrap_or_default();
        return name.to_string_lossy().into_owned();
    }
    let host = place.split("//").nth(1).unwrap_or("");
    let (host, _, port) = host.without_start("www.").partition(":");
    let host = host.replace('.', " dot ").replace('-', " dash ");
    if port.is_empty() {
        host
    } else {
        format!("{host} port {port}")
    }
}

/// What somebody says for a user name or an address, as it is written.
pub fn user_name(heard: &str) -> String {
    let text = heard.bare().rstrip(".,!?");
    let (spelled, unknown) = characters(text);
    if !spelled.is_empty() && unknown.is_empty() && text.words().len() > 1 {
        return spelled;
    }
    let mut text = text.to_owned();
    for (words, sign) in [
        (re!(r"\s+(?:at)\s+", "i"), "@"),
        (re!(r"\s+(?:dot)\s+", "i"), "."),
        (re!(r"\s+(?:underscore)\s+", "i"), "_"),
        (re!(r"\s+(?:dash|hyphen|minus)\s+", "i"), "-"),
        (re!(r"\s+(?:plus)\s+", "i"), "+"),
    ] {
        text = words.sub(sign, &text);
    }
    re!(r"\s+").sub("", &text).low()
}

/// `letters`: one by one, after it was misheard once.
pub fn spoken_user(user: &str, letters: bool) -> String {
    let (name, _, host) = user.partition("@");
    let name = if letters { spaced(name) } else { name.into() };
    let mut told = name.replace('.', " dot ").replace('_', " underscore ");
    if !host.is_empty() {
        told += " at ";
        told += &host.replace('.', " dot ").replace('-', " dash ");
    }
    told.squash()
}

/// A blank between each two of them.
pub fn spaced(text: &str) -> String {
    let mut out = String::with_capacity(2 * text.len());
    for c in text.chars() {
        if !out.is_empty() {
            out.push(' ');
        }
        out.push(c);
    }
    out
}

pub fn spoken_character(char: char) -> String {
    let small = char.to_string().low();
    let named = |table: &[(&'static str, &'static str)], name: &str| {
        table.iter().find(|one| one.0 == name).map(|one| one.1)
    };
    if let Some(name) = named(NATO, &small) {
        let first = name.split(' ').next().unwrap_or(name);
        let big = if char.is_uppercase() { "capital " } else { "" };
        return format!("{big}{first}");
    }
    if let Some(digit) = char.to_digit(10) {
        return NUMBERS[digit as usize].into();
    }
    let mut buffer = [0; 4];
    let sign = &*char.encode_utf8(&mut buffer);
    SYMBOLS
        .iter()
        .find(|one| one.1 == sign)
        .map_or_else(|| sign.to_owned(), |one| one.0.to_owned())
}

/// A number that could be on a bank card: the check of its last digit.
pub fn card(text: &str) -> bool {
    if !re!(r"\d{13,19}").is(text) {
        return false;
    }
    let digits = text.chars().rev().filter_map(xenode_py::text::decimal);
    let sum: u32 = digits
        .enumerate()
        .map(|(n, digit)| {
            let one = digit * (1 + n as u32 % 2);
            one / 10 + one % 10
        })
        .sum();
    sum.is_multiple_of(10)
}

/// Two places that a person may take for the same.
pub fn alike(one: &str, other: &str) -> bool {
    let name = |place: &str| match domain(place) {
        known if !known.is_empty() => known,
        _ => place.rpartition("//").2.to_owned(),
    };
    let (a, b) = (name(one), name(other));
    a.contains(b.split('.').next().unwrap_or("")) || Matcher::text(&a, &b).ratio() > 0.8
}

/// Nobody has a user name here, or nobody wants to say it.
pub fn nobody(key: &str) -> bool {
    re!(r"(?:there (?:is|s)|theres|i have|it has)? ?(?:none|nothing|no user ?name)|skip(?: it)?")
        .is(key)
}

/// A group of characters, and the word after it: “Kilo, papa. Done.” Either of them may be missing.
pub fn group(text: &str) -> (&str, String) {
    static COMMAND: LazyLock<Re> = LazyLock::new(|| {
        Re::new(
            r"(.*?)\W*\b(done|i'?m done|that'?s it|finished|(?:delete|remove) the last group|start over|start again|how many|(?:the |say the )?last two)\W*",
            "is",
        )
    });
    match COMMAND.full(text) {
        Some(found) => (&text[..found.g(1).len()], bare(found.g(2))),
        None => (text, String::new()),
    }
}

/// “What did you write?”
pub fn shows(key: &str) -> bool {
    re!(r"(?:show|read) (?:it|that|me|me that)(?: (?:to me|back|again|what you (?:heard|wrote)))?|what did you (?:hear|write|type|understand)|show me what you (?:heard|wrote|typed)").is(key)
}

/// “Delete the last two”: how many of the characters go away.
pub fn shorter(key: &str) -> Option<usize> {
    let cut = re!(r"(?:delete|remove|take (?:away|back|off)|erase|undo) (?:the )?last(?: (one|two|three|four|\d))?(?: (?:letters?|digits?|numbers?|characters?|ones?))?|(?:one|a) (?:letter|digit|character) back").full(key)?;
    Some(match cut.g(1) {
        "two" => 2,
        "three" => 3,
        "four" => 4,
        many => many
            .chars()
            .next()
            .and_then(xenode_py::text::decimal)
            .map_or(1, |n| n as usize),
    })
}

/// “That's wrong”: it is said again from the beginning.
pub fn anew(key: &str) -> bool {
    re!(r"(?:start|begin) (?:over|again|anew)|(?:thats|that is|that was|it was) (?:wrong|not right)|(?:clear|delete|erase) (?:it|that|all of it|everything)|say it again from the (?:start|beginning)|wrong").is(key)
}
