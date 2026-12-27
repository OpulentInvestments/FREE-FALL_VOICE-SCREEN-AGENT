//! What is written for the words that were heard, and where words stand in a text (`dictate.py`).
//!
//! A sentence is made of what the ear has written: marks that were said as words, capital letters where the place asks for them, and the space
//! between what stands there and what comes.

use crate::{mind::NUMBERS, tamil, tongues};
use std::{collections::HashMap, sync::LazyLock};
use xenode_py::{
    Re,
    difflib::Matcher,
    re,
    text::{Kind, Str},
};

/// What a mark sticks to.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Sticks {
    Both,
    Left,
    Free,
}
use Sticks::{Both, Free, Left};

pub const MARKS: &[(&str, (&str, Sticks))] = &[
    ("comma", (",", Left)),
    ("full stop", (".", Left)),
    ("period", (".", Left)),
    ("question mark", ("?", Left)),
    ("exclamation mark", ("!", Left)),
    ("exclamation point", ("!", Left)),
    ("semicolon", (";", Left)),
    ("colon", (":", Left)),
    ("percent sign", ("%", Left)),
    ("new line", ("\n", Left)),
    ("newline", ("\n", Left)),
    ("next line", ("\n", Left)),
    ("new paragraph", ("\n\n", Left)),
    ("next paragraph", ("\n\n", Left)),
    ("open quote", ("\"", Free)),
    ("open quotes", ("\"", Free)),
    ("close quote", ("\"", Left)),
    ("close quotes", ("\"", Left)),
    ("unquote", ("\"", Left)),
    ("open bracket", ("(", Free)),
    ("open parenthesis", ("(", Free)),
    ("close bracket", (")", Left)),
    ("close parenthesis", (")", Left)),
    ("hash sign", ("#", Free)),
    ("hashtag", ("#", Free)),
    ("dash", ("-", Free)),
    ("ampersand", ("&", Free)),
    ("plus sign", ("+", Free)),
    ("equals sign", ("=", Free)),
    ("hyphen", ("-", Both)),
    ("underscore", ("_", Both)),
    ("slash", ("/", Both)),
    ("forward slash", ("/", Both)),
    ("backslash", ("\\", Both)),
    ("at sign", ("@", Both)),
    ("dot", (".", Both)),
];

/// Stand before a word whose first letter stays, and before a mark that is meant as a word.
const AS_IS: char = '\u{e000}';
const NAMED: char = '\u{e001}';

static MARK: LazyLock<Re> = LazyLock::new(|| {
    let mut names: Vec<&str> = MARKS.iter().map(|one| one.0).collect();
    names.sort_by_key(|name| std::cmp::Reverse(name.len()));
    let names = names.join("|");
    Re::new(&format!(r"(?<!{NAMED})\b({names})\b[,.;:!?]*"), "i")
});

/// “a new line of shoes”, “the word comma”: the word itself is meant.
static ARTICLE: LazyLock<Re> = LazyLock::new(|| {
    Re::new(
        r"\b(?:a|an|the|my|your|our|their|its|each|every|long|short|trial|same|polka|words?)\s+$",
        "i",
    )
});

fn numbers(most: usize) -> String {
    let words: Vec<&str> = NUMBERS.iter().take(most).map(|one| one.0).collect();
    words.join("|")
}

static NUMBER: LazyLock<String> = LazyLock::new(|| numbers(NUMBERS.len()));
static DIGIT: LazyLock<String> = LazyLock::new(|| numbers(10));

#[rustfmt::skip]
const CAPITAL: &[&str] = &["monday", "tuesday", "wednesday", "thursday", "friday", "saturday", "sunday", "january", "february", "april", "june", "july", "august", "september", "october", "november", "december", "i"];
#[rustfmt::skip]
const SMALL: &[&str] = &["a", "an", "and", "are", "as", "at", "because", "but", "by", "for", "from", "he", "her", "his", "if", "in", "is", "it", "my", "not", "of", "on", "or", "our", "she", "so", "that", "the", "their", "then", "there", "they", "this", "to", "today", "tomorrow", "was", "we", "when", "which", "while", "who", "will", "with", "would", "yesterday", "you", "your"];

/// A name comes next.
static CALLED: LazyLock<Re> = LazyLock::new(|| {
    Re::new(
        r"\b(?:dear|hi|hello|hey|mr|mrs|ms|miss|dr|prof|named|called)\.? *$",
        "i",
    )
});
static GREETING: LazyLock<Re> = LazyLock::new(|| {
    Re::new(
        r"(?:dear|hi|hello|hey|good (?:morning|afternoon|evening))\b|.*\b(?:regards|wishes|sincerely|faithfully|thanks|love|cheers)\W*$",
        "i",
    )
});

/// The first words of what is no text when more follows: “new line”, “scratch that”. They wait for the next word.
#[rustfmt::skip]
const BEGINS: &[&str] = &["all", "at", "cap", "capital", "caps", "close", "end", "equals", "exclamation", "finish", "forward", "full", "hash", "literal", "new", "next", "numeral", "open", "percent", "plus", "question", "quit", "scratch", "stop"];

/// “seven” is 7. Anything else stays what it is.
fn digit(word: &str) -> String {
    let small = word.low();
    let known = NUMBERS.iter().find(|one| one.0 == small);
    known.map_or(word.to_owned(), |one| one.1.to_string())
}

/// Numbers in a row are digits: “nine eight seven six” is a phone number, “one of them” is not.
fn figures(text: &str) -> String {
    let (number, one) = (&*NUMBER, &*DIGIT);
    let text =
        Re::of(&format!(r"\bnumerals? ({number})\b"), "i").sub_with(text, 0, |m| digit(&m[1]));
    let text = Re::of(
        &format!(r"\b(\d+|{number}) point ((?:\d+|{one})(?: (?:{one}))*)\b"),
        "i",
    )
    .sub_with(&text, 0, |m| {
        let broken: String = m[2].words().into_iter().map(digit).collect();
        format!("{}.{broken}", digit(&m[1]))
    });
    Re::of(&format!(r"\b(?:{one})(?:[ -](?:{one})){{2,}}\b"), "i")
        .sub_with(&text, 0, |m| m[0].split([' ', '-']).map(digit).collect())
}

/// What stands after the last end of a line.
fn last_line(text: &str) -> &str {
    text.rsplit('\n').next().unwrap_or("")
}

/// A quotation mark at the end of this text opens something.
pub fn quoted(text: &str) -> bool {
    text.ends_with('“') || text.ends_with('"') && last_line(text).times("\"") % 2 == 1
}

/// A sentence begins after this text. None: it cannot be told.
pub fn begins(before: &str) -> Option<bool> {
    let line = before.rstrip(" \t");
    let Some(last) = line.last().filter(|last| *last != '\n') else {
        return Some(true);
    };
    if quoted(line) || ":([{#@".contains(last) {
        return None;
    }
    let end = line.rstrip("\"'”’)]").last();
    Some(end.is_some_and(|end| ".!?…".contains(end)))
}

/// The space between what stands there and what comes.
pub fn gap(before: &str, text: &str) -> &'static str {
    let (Some(last), Some(first)) = (before.last(), text.first()) else {
        return "";
    };
    if last.is_space() || ",.;:!?%)]}…\n” ".contains(first) {
        return "";
    }
    let joined = last == '-' && before.cut(-2, -1).first().is_some_and(|one| one != ' ');
    if quoted(before) || "([{/\\@#_".contains(last) || joined {
        return "";
    }
    " "
}

/// The first letter as the place asks for it: the ear begins every phrase with a capital.
fn first(words: &str, before: &str, names: &[String]) -> String {
    let word = re!(r"\S*").matches(words).map_or("", |m| m.g(0));
    let core = re!(r"^\W+|\W+$").sub("", word);
    let now = begins(before);
    let (Some(new), Some(letter)) = (now, core.first()) else {
        return words.into();
    };
    if words.starts_with(AS_IS) || !letter.is_alpha() || re!(r"\w[@.]\w").has(&core) {
        return words.into();
    }
    let Some(at) = words.find(letter) else {
        return words.into();
    };
    let changed = |letter: String| {
        let rest = words[at..].tail(1);
        format!("{}{letter}{rest}", &words[..at])
    };
    if new {
        return changed(letter.to_string().up());
    }
    let small = core.low();
    let follows = words[word.len()..].lbare().head(2);
    let name = follows.first().is_some_and(|one| one.is_upper())
        && !["I", "I ", "I'"].contains(&follows)
        && word == core
        && !SMALL.contains(&&*small);
    let folded = core.casefold();
    if name
        || core.tail(1) != core.tail(1).low()
        || CAPITAL.contains(&&*small)
        || small.starts_with("i'")
        || names.iter().any(|one| one.casefold() == folded)
        || CALLED.has(before) && !SMALL.contains(&&*small)
    {
        return words.into();
    }
    changed(letter.to_string().low())
}

/// What to write for a phrase when `before` stands left of the cursor. `names`: the user's own words. `typed`: these very words, without a
/// sentence made of them.
pub fn written(heard: &str, before: &str, names: &[String], typed: bool) -> String {
    let heard = figures(&tamil::signs(heard).squash());
    let heard = re!(r"\ball caps (\w+)", "i").sub_with(&heard, 0, |m| m[1].up());
    let heard = re!(
        r"\b(\w+ )?(?:capital|cap) (?!(?:of|city|cities|gains?|letters?|punishment|market|is|was)\b)(\w)",
        "i"
    )
    .sub_with(&heard, 0, |m| {
        if m.has(1) && ARTICLE.has(&m[1]) {
            m[0].to_owned()
        } else {
            format!("{}{AS_IS}{}", &m[1], m[2].up())
        }
    });
    let marks: Vec<&str> = MARKS.iter().map(|one| one.0).collect();
    let literal = Re::of(&format!(r"\bliteral (?={})", marks.join("|")), "i");
    let heard = literal.sub_with(&heard, 0, |_| NAMED.to_string());
    let marks: Vec<_> = MARK
        .iter(&heard)
        .filter(|m| !ARTICLE.has(m.before()))
        .collect();
    let (mut out, mut at, mut tight) = (String::new(), 0, false);
    for mark in marks.iter().map(Some).chain([None]) {
        let end = mark.map_or(heard.len(), |m| m.start());
        let mut words = heard[at.min(end)..end].bare().to_owned();
        let said = mark.map(|m| m[1].low()).unwrap_or_default();
        let (char, sticks) = MARKS
            .iter()
            .find(|one| one.0 == said)
            .map_or(("", None), |one| (one.1.0, Some(one.1.1)));
        if at > 0 {
            words = re!(r"^[\s,.;:!?]+(?=\w|$)").sub("", &words); // the ear's own marks around a spoken one
        }
        if char.contains('\n') {
            let whole = format!("{before}{out}{words}");
            let line = last_line(&whole).bare();
            if !GREETING.starts(line) {
                words = words.rstrip(" ,").to_owned();
            }
            if line.words().len() < 4 {
                words = words.rstrip(".").to_owned();
            }
        } else if mark.is_some() {
            let own = if sticks == Some(Free) {
                " ,;:"
            } else {
                " ,.;:!?"
            };
            words = words.rstrip(own).to_owned();
        } else if words.ends_with('.')
            && !words.ends_with("..")
            && !re!(r"[.!?…]\s").has(&words)
            && (typed
                || words.words().len() < 3
                    && last_line(format!("{before}{out}").rstrip(" ")).is_empty())
        {
            words.pop(); // a name, an entry of a list, a word to search for
        }
        if !words.is_empty() {
            let there = format!("{before}{out}");
            if !(tight || typed && out.is_empty()) {
                words = first(&words, &there, names);
            }
            if !tight {
                out += gap(&there, words.trim_start_matches([AS_IS, NAMED]));
            }
            out += &words;
        }
        if let Some(mark) = mark {
            if sticks == Some(Free) {
                out += gap(&format!("{before}{out}"), "x");
            }
            out += char;
            tight = sticks == Some(Both);
            at = mark.end();
        }
    }
    out.replace([AS_IS, NAMED], "")
}

/// The part of an unfinished phrase that will hardly change any more. The last word may be only half of one, unless they pause.
pub fn steady(heard: &str, paused: bool) -> String {
    let mut words = heard.words();
    if !paused {
        words.pop();
    }
    while words
        .last()
        .is_some_and(|last| BEGINS.contains(&&*re!(r"\W").sub("", last).low()))
    {
        words.pop();
    }
    words.join(" ").rstrip(" .,;:!?…-").to_owned()
}

// ---- finding words again

fn same(word: &str) -> String {
    let word = re!("['’]").sub("", &word.casefold());
    let known = NUMBERS.iter().find(|one| one.0 == word);
    known.map_or(word, |one| one.1.to_string())
}

/// The words of a text, as they are compared, with their places in bytes.
fn tokens(text: &str) -> Vec<(usize, usize, String)> {
    static WORD: LazyLock<Re> = LazyLock::new(|| {
        let letter = format!(r"(?:[^\W_]|[{}])", tongues::LETTERS);
        Re::new(&format!("{letter}+(?:['’]{letter}+)*"), "")
    });
    WORD.iter(text)
        .map(|m| (m.start(), m.end(), same(&m[0])))
        .collect()
}

/// Words as they are compared: no case, no marks, no spaces.
pub fn key(words: &str) -> String {
    tokens(words).into_iter().map(|one| one.2).collect()
}

/// The places of these words, in bytes. When they stand nowhere like this, words that look much like them.
pub fn find(text: &str, words: &str) -> Vec<(usize, usize)> {
    let (tokens, want) = (tokens(text), key(words));
    if want.is_empty() {
        return vec![];
    }
    let (mut found, mut n) = (vec![], 0);
    while n < tokens.len() {
        let (mut joined, mut end) = (String::new(), n);
        while end < tokens.len() && joined.len() < want.len() && want.starts_with(&joined) {
            joined += &tokens[end].2;
            end += 1;
        }
        if joined == want {
            found.push((tokens[n].0, tokens[end - 1].1));
            n = end;
        } else {
            n += 1;
        }
    }
    if !found.is_empty() {
        return found;
    }
    let size = self::tokens(words).len();
    let (long, number) = (want.size(), want.is_digit());
    let mut known: HashMap<String, f64> = HashMap::new();
    let mut spots: Vec<((usize, usize), f64)> = vec![];
    for some in tokens.windows(size) {
        let other: String = some.iter().map(|one| &*one.2).collect();
        let alike = *known.entry(other).or_insert_with_key(|other| {
            if other.first() != want.first() || other.size().abs_diff(long) > 2 || number {
                return 0.0;
            }
            let match_ = Matcher::exact(&want, other);
            if match_.quick_ratio() >= 0.8 {
                match_.ratio()
            } else {
                0.0
            }
        });
        spots.push(((some[0].0, some[size - 1].1), alike));
    }
    let best = spots.iter().map(|one| one.1).fold(0.0, f64::max);
    if best < 0.8 {
        return vec![];
    }
    spots.retain(|one| one.1 == best);
    spots.into_iter().map(|one| one.0).collect()
}

/// How a part of a text can be found again: its first and its last line, each with the number of the same words before it.
pub type Ends<'a> = ((&'a str, usize), (&'a str, usize));

pub fn ends(text: &str, start: usize, end: usize) -> Option<Ends<'_>> {
    let part = &text[start..end];
    let lines: Vec<_> = re!(r"[^\n]+").iter(part).collect();
    let spot = |n: usize| {
        let line = &lines[n];
        let words = line.g(0);
        (words, text[..start + line.start()].times(words))
    };
    (!lines.is_empty()).then(|| (spot(0), spot(lines.len() - 1)))
}
