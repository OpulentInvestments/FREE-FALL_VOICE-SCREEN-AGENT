//! What somebody spells, as characters. Local words only: nothing here asks a model or writes a log.
//!
//! Every letter is a small one unless "capital" stands before it: speech recognition writes capitals as it likes.
//! Rather no answer than a wrong one: whoever calls this asks again when there is a word that is no character.

use std::sync::LazyLock;

use xenode_py::{Kind, Re, Str, re};

use crate::tongues;

pub const NATO: &[(&str, &str)] = &[
    ("a", "alpha alfa"),
    ("b", "bravo"),
    ("c", "charlie charley"),
    ("d", "delta"),
    ("e", "echo"),
    ("f", "foxtrot fox"),
    ("g", "golf"),
    ("h", "hotel"),
    ("i", "india"),
    ("j", "juliet juliett juliette"),
    ("k", "kilo"),
    ("l", "lima"),
    ("m", "mike"),
    ("n", "november"),
    ("o", "oscar"),
    ("p", "papa"),
    ("q", "quebec"),
    ("r", "romeo"),
    ("s", "sierra"),
    ("t", "tango"),
    ("u", "uniform"),
    ("v", "victor"),
    ("w", "whiskey whisky"),
    ("x", "xray"),
    ("y", "yankee"),
    ("z", "zulu"),
];

pub const WORDS: &[(&str, &str)] = &[
    ("alpha", "a"),
    ("alfa", "a"),
    ("bravo", "b"),
    ("charlie", "c"),
    ("charley", "c"),
    ("delta", "d"),
    ("echo", "e"),
    ("foxtrot", "f"),
    ("fox", "f"),
    ("golf", "g"),
    ("hotel", "h"),
    ("india", "i"),
    ("juliet", "j"),
    ("juliett", "j"),
    ("juliette", "j"),
    ("kilo", "k"),
    ("lima", "l"),
    ("mike", "m"),
    ("november", "n"),
    ("oscar", "o"),
    ("papa", "p"),
    ("quebec", "q"),
    ("romeo", "r"),
    ("sierra", "s"),
    ("tango", "t"),
    ("uniform", "u"),
    ("victor", "v"),
    ("whiskey", "w"),
    ("whisky", "w"),
    ("xray", "x"),
    ("yankee", "y"),
    ("zulu", "z"),
];

pub const DIGITS: &[(&str, &str)] = &[
    ("zero", "0"),
    ("null", "0"),
    ("one", "1"),
    ("two", "2"),
    ("three", "3"),
    ("four", "4"),
    ("five", "5"),
    ("six", "6"),
    ("seven", "7"),
    ("eight", "8"),
    ("nine", "9"),
    ("niner", "9"),
];

/// How a lone letter is written down when it is heard as a word. Only letters that no digit or symbol sounds like.
pub const NAMES: &[(&str, &str)] = &[
    ("bee", "b"),
    ("sea", "c"),
    ("dee", "d"),
    ("gee", "g"),
    ("jay", "j"),
    ("kay", "k"),
    ("pee", "p"),
    ("queue", "q"),
    ("cue", "q"),
    ("tee", "t"),
    ("tea", "t"),
    ("vee", "v"),
    ("zee", "z"),
    ("zed", "z"),
    ("ex", "x"),
];

pub const SYMBOLS: &[(&str, &str)] = &[
    ("at sign", "@"),
    ("at symbol", "@"),
    ("at the rate", "@"),
    ("at the rate of", "@"),
    ("at the rate sign", "@"),
    ("at rate", "@"),
    ("hash sign", "#"),
    ("hash symbol", "#"),
    ("hash", "#"),
    ("hashtag", "#"),
    ("pound sign", "#"),
    ("number sign", "#"),
    ("dollar sign", "$"),
    ("dollar", "$"),
    ("euro sign", "€"),
    ("percent sign", "%"),
    ("percent", "%"),
    ("ampersand", "&"),
    ("and sign", "&"),
    ("asterisk", "*"),
    ("star", "*"),
    ("exclamation mark", "!"),
    ("exclamation point", "!"),
    ("exclamation", "!"),
    ("question mark", "?"),
    ("full stop", "."),
    ("period", "."),
    ("dot", "."),
    ("point", "."),
    ("comma", ","),
    ("semicolon", ";"),
    ("colon", ":"),
    ("underscore", "_"),
    ("hyphen", "-"),
    ("minus", "-"),
    ("dash", "-"),
    ("minus sign", "-"),
    ("plus", "+"),
    ("plus sign", "+"),
    ("equals", "="),
    ("equals sign", "="),
    ("equal sign", "="),
    ("backslash", r"\"),
    ("forward slash", "/"),
    ("slash", "/"),
    ("vertical bar", "|"),
    ("pipe", "|"),
    ("tilde", "~"),
    ("tilda", "~"),
    ("caret", "^"),
    ("double quote", r#"""#),
    ("quotation mark", r#"""#),
    ("single quote", "'"),
    ("apostrophe", "'"),
    ("backtick", "`"),
    ("open bracket", "("),
    ("close bracket", ")"),
    ("left bracket", "("),
    ("right bracket", ")"),
    ("open parenthesis", "("),
    ("close parenthesis", ")"),
    ("square bracket open", "["),
    ("square bracket close", "]"),
    ("open square bracket", "["),
    ("close square bracket", "]"),
    ("open curly bracket", "{"),
    ("close curly bracket", "}"),
    ("open curly brace", "{"),
    ("close curly brace", "}"),
    ("less than", "<"),
    ("less than sign", "<"),
    ("greater than", ">"),
    ("greater than sign", ">"),
    ("space", " "),
    ("space bar", " "),
];

/// never mere punctuation of a transcript
pub const SIGNS: &str = r"@#$€%&*_+=\\/|~^<>(){}\[\]";

static MOST: LazyLock<usize> = LazyLock::new(|| {
    SYMBOLS
        .iter()
        .map(|(name, _)| name.words().len())
        .max()
        .unwrap_or(1)
});

fn find(table: &[(&'static str, &'static str)], word: &str) -> Option<&'static str> {
    table
        .iter()
        .find(|(name, _)| *name == word)
        .map(|(_, sign)| *sign)
}

pub fn is_word(word: &str) -> bool {
    find(WORDS, word).is_some()
}

/// (characters, words that are none)
pub fn characters(heard: &str) -> (String, Vec<String>) {
    let text = re!(r"\bx[\s-]*rays?\b", "i").sub("xray", &heard.replace('’', "'"));
    let text = re!(r"\bfox[\s-]+trot\b", "i").sub("foxtrot", &text);
    static NAMED: LazyLock<Re> =
        LazyLock::new(|| Re::new(&format!(r"([{SIGNS}])\s*(?:signs?|symbols?)\b"), "i"));
    let text = NAMED.sub(r"\1 ", &text); // "$ sign"
    // "A as in apple", also written "A is an apple"
    let text = re!(
        r"\b([a-z])\s*(?:(?:as|is) (?:in|an?)|for|like)\s+\1[a-z]+\b",
        "i"
    )
    .sub(r"\1", &text);
    if let Some(money) = re!(r"[$€£]\s?\d").search(&text) {
        return (String::new(), vec![money[0].into()]); // "four, dollar sign" is written "$4": the order is lost
    }
    static PARTS: LazyLock<Re> = LazyLock::new(|| {
        let letters = tongues::LETTERS;
        Re::new(
            &format!(r"(?:[^\W\d_]|[{letters}])+(?:'[^\W\d_]+)?|\d|[{SIGNS}]"),
            "",
        )
    });
    static SIGN: LazyLock<Re> = LazyLock::new(|| Re::new(&format!("[{SIGNS}]"), ""));
    let raw = PARTS.all(&text);
    let parts: Vec<String> = raw.iter().map(|part| part.casefold()).collect();
    let (mut out, mut unknown, mut n, mut big, mut times) = (String::new(), vec![], 0, false, 1);
    let case = |n: usize| parts.get(n).is_some_and(|part| part == "case") as usize;
    while n < parts.len() {
        let part = parts[n].as_str();
        let size = (1..=(*MOST).min(parts.len() - n))
            .rev()
            .find(|k| find(SYMBOLS, &parts[n..n + k].join(" ")).is_some());
        if ["capital", "uppercase", "upper", "big"].contains(&part) {
            (big, n) = (true, n + 1 + case(n + 1));
            continue;
        }
        if ["small", "lowercase", "lower", "letter", "digit", "number"].contains(&part) {
            n += 1 + case(n + 1);
            continue;
        }
        if ["double", "triple"].contains(&part) && n + 1 < parts.len() {
            (times, n) = (if part == "double" { 2 } else { 3 }, n + 1);
            continue;
        }
        let sign = match size {
            Some(size) => find(SYMBOLS, &parts[n..n + size].join(" ")),
            None if part.is_digit() || SIGN.is(part) => Some(part),
            None => find(WORDS, part)
                .or_else(|| find(DIGITS, part))
                .or_else(|| find(NAMES, part))
                .or((part.size() == 1).then_some(part)),
        };
        if let Some(sign) = sign {
            out += &(if big { sign.up() } else { sign.to_owned() }).repeat(times);
        } else if raw[n].is_upper() && part.size() <= 8 && !big && times == 1 {
            out += part; // "KXBT": letters written as one word
        } else {
            unknown.push(part.to_owned());
        }
        (big, times, n) = (false, 1, n + size.unwrap_or(1));
    }
    (out, unknown)
}

/// A code read out by the user: exactly `length` digits, or "" when it is anything else.
pub fn digits(heard: &str, length: usize) -> String {
    let (text, unknown) = characters(heard);
    let fits = unknown.is_empty() && text.size() == length && text.is_decimal();
    if fits { text } else { String::new() }
}
