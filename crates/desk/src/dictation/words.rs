//! What a phrase means while somebody writes by voice: an order to write, a change of words that stand there, letters, or only text.

use std::sync::LazyLock;
use xenode_mind::{
    mind::{FOLLOW, bare},
    product, spelling,
};
use xenode_py::{Re, difflib::Matcher, re, text::Str};

/// “Start dictation”, and what comes behind it is the first text.
pub(super) static START: LazyLock<Re> = LazyLock::new(|| {
    Re::new(
        r"\W*(?:please )?(?:(?:start|begin) (?:the )?(?:dictation|dictating)|take (?:a )?dictation|dictation (?:mode|on))\b[\s,.:!]*(.*)",
        "is",
    )
});
/// “Write this into my note”
pub(super) static INTO: LazyLock<Re> = LazyLock::new(|| {
    Re::new(
        r"\W*(?:please |can you |could you )?(?:write|take|put) (?:this|the following)(?: down)?(?: (?:into|in|to|on|onto) (?P<place>(?:my|the|this) [\w ]{2,40}?))?(?: please)?[\s.:,!]*",
        "i",
    )
});
/// “… stop dictation”
pub(super) static END: LazyLock<Re> = LazyLock::new(|| {
    Re::new(
        r"\W*(.*?)[\s,]*\b(?:please )?(?:(?:stop|end|finish|quit) (?:the )?(?:dictation|dictating)|dictation off)\W*",
        "is",
    )
});
/// Said in the same breath: it is not written at all.
pub(super) static GONE: LazyLock<Re> =
    LazyLock::new(|| Re::new(r".*[,.!?…]\s+scratch that\W*", "is"));
/// “Type …”: only this.
pub(super) static TYPE: LazyLock<Re> = LazyLock::new(|| {
    Re::new(
        r"\W*(?:(?:please|can you|could you|and|then|now|ok|okay)\W+)*type(?: out)?[\s,.:]+(\S.*)",
        "is",
    )
});
/// A text that somebody has to make up, a place to go to, or more than typing: that is a task.
pub(super) static TASK: LazyLock<Re> = LazyLock::new(|| {
    Re::new(
        r"(?:a|an|the|my|some|another)\s+(?:\w+\s+){0,3}?(?:e?mail|message|letter|note|reply|answer|poem|story|text|list|summary|report|paragraph|comment|post|review|essay|password|passphrase|pin|code)\b|(?:in|into|me|up)\b|(?:it|that|this|something)\W*$|.*\b(?:and|then) (?:press|hit|click|send|open|save|go|search|submit)\b|.*\bin(?:to)? (?:the|this) (?:\w+ ){0,3}(?:field|box|bar)\W*$",
        "is",
    )
});
/// The end of a phrase that is no text when more follows: “stop”, “scratch”.
pub(super) static ENDS: LazyLock<Re> = LazyLock::new(|| {
    Re::new(
        r"[\s,.;]*\b(?:please )?(?:stop|end|finish|quit)(?: the)?(?: dicta\w*)?\W*$|[\s,.;]*\bscratch(?: that)?\W*$",
        "i",
    )
});

/// Which one is meant, as it is heard.
pub(super) const PLACES: &[(&str, i64)] = &[
    ("first", 1),
    ("second", 2),
    ("third", 3),
    ("fourth", 4),
    ("fifth", 5),
    ("won", 1),
    ("to", 2),
    ("too", 2),
    ("for", 4),
];
pub(super) const LEAVE: &[&str] = &[
    "dont",
    "leave it",
    "neither",
    "no",
    "no thanks",
    "none",
    "none of them",
    "none of these",
    "nope",
    "nothing",
];
pub(super) const SPELL: &[&str] = &[
    "i will spell it",
    "ill spell it",
    "let me spell it",
    "let me spell that",
    "spell",
    "spell it",
    "spell that",
];
pub(super) const HOW: &str = "Say it like this: capital mike, alpha, romeo, seven.";
/// A phrase that begins like this may become a command. It is not written before that is clear.
pub(super) const COMMANDS: &[&str] = &[
    "begin",
    "correct",
    "delete",
    "dictation",
    "end",
    "finish",
    "quit",
    "redo",
    "replace",
    "scratch",
    "select",
    "spell",
    "start",
    "stop",
    "take",
    "undo",
];
const ARTICLES: &[&str] = &["a", "an", "another", "my", "some", "the"];
const POINTS: &[&str] = &[
    "all",
    "as",
    "down",
    "every",
    "everything",
    "exactly",
    "here",
    "it",
    "out",
    "something",
    "that",
    "there",
    "this",
    "what",
    "whatever",
    "when",
    "while",
];

/// What comes behind the name of the app. With the name it is a command, also while everything is written down.
pub(super) fn called(text: &str) -> Option<String> {
    let name = re!(
        r"^\W*(?:(?:hey|hi|ok|okay)\W+)?(?:freefall|free fall)\b\W*",
        "i"
    );
    let after = |text: &str| Some(text[name.matches(text)?.end()..].bare().to_owned());
    after(text).or_else(|| after(&product::heard(text)?))
}

/// Whether “type …” may still turn into a task, such as “type a letter to my landlord”, or into “type what I am saying”.
pub fn undecided(words: &str) -> bool {
    if TASK.starts(words) || FOLLOW.starts(&format!("type {words}")) {
        return true;
    }
    let key = bare(words);
    let known = key.words();
    let known = &known[..known.len().saturating_sub(1)]; // the last word may be only half of one
    let open = known
        .first()
        .is_some_and(|one| ARTICLES.contains(one) || POINTS.contains(one));
    known.len() < if open { 5 } else { 1 }
}

/// The ear likes to put what follows on “type” into quotation marks. Nobody has said these.
pub fn said(words: &str) -> String {
    let words = words.bare();
    let marked = words.starts_with(['"', '“']);
    let rest = words.tail(1);
    if !marked || re!(r#"[\"“”]"#).has(rest.rstrip(" .\"”")) {
        return words.to_owned();
    }
    re!(r#"[\"”](\W*)$"#).sub(r"\1", rest).bare().to_owned()
}

/// The characters, when somebody spells here. "" for ordinary words: it takes one word of the spelling alphabet, or single letters.
pub fn spelled(text: &str) -> String {
    let (chars, unknown) = spelling::characters(text);
    let text = text.casefold();
    let words = re!(r"[^\W\d_]+").all(&text);
    let clear = words.iter().any(|word| spelling::is_word(word))
        || words.len() > 1 && words.iter().all(|word| word.size() == 1);
    if clear && unknown.is_empty() {
        chars
    } else {
        String::new()
    }
}

/// A change that somebody asks for.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Wish {
    pub act: &'static str,
    pub words: String,
    /// What comes instead of them, or the last word of a longer part.
    pub other: String,
    /// "first", "last", "all" or "": it was not said.
    pub which: &'static str,
}

/// The change that a phrase asks for. `key`: the phrase as commands are compared.
pub fn wish(text: &str, key: &str) -> Option<Wish> {
    let act = match key {
        "scratch that" | "scratch it" | "delete the last phrase" | "take that back" => "scratch",
        "delete that" => "delete",
        "correct that" => "correct",
        "undo" | "undo that" => "undo",
        "redo" | "redo that" => "redo",
        "select all" | "select everything" => "all",
        _ if SPELL.contains(&key) => "spell",
        _ => "",
    };
    if !act.is_empty() {
        return Some(Wish {
            act,
            words: String::new(),
            other: String::new(),
            which: "",
        });
    }
    let line = re!(r"^\W*(?:please\W+)?").sub("", text);
    let line = line.strip(" .!?,");
    if re!(r"[.!?]\s").has(line) {
        return None; // several sentences are no command
    }
    // “Correct Meyer” is sometimes heard as “Correct, Meyer.” But “Correct, that is it” agrees with something
    let line = re!(
        r"^(select|correct), (?!(?:yes|yeah|no|that|this|it|go|do|please|thanks?|and|but|so|now|you|i|we|he|she|they|send|continue|carry|next|exactly|right|okay|ok|both|all|none|cancel|stop|delete|remove|open|close|save|add|put|write|type|make|click|press|the|a|my)\b)(\S+(?: \S+)?)$",
        "i"
    )
    .sub(r"\1 \2", line);
    let (act, words, other, which) = if let Some(m) = re!(
        "replace (?:(all|every|the first|the last) )?(.+?) (?:with|by) (.+)",
        "i"
    )
    .full(&line)
    {
        let which = match m[1].low().rsplit(' ').next() {
            Some("all" | "every") => "all",
            Some("first") => "first",
            Some("last") => "last",
            _ => "",
        };
        ("replace", m[2].to_owned(), m[3].to_owned(), which)
    } else if let Some(m) = re!("select from (.+?) (?:to|until|till) (.+)", "i").full(&line) {
        ("range", m[1].to_owned(), m[2].to_owned(), "")
    } else if let Some(m) = re!("(select|correct|delete the words?) (.+)", "i").full(&line) {
        let act = match m[1].low().split(' ').next() {
            Some("select") => "select",
            Some("correct") => "correct",
            _ => "delete",
        };
        (act, m[2].to_owned(), String::new(), "")
    } else {
        return None;
    };
    let most = match act {
        "replace" => 12,
        "correct" => 4,
        _ => 6,
    };
    if words.words().len().max(other.words().len()) > most {
        return None; // a sentence that only begins like a command
    }
    Some(Wish {
        act,
        words: words.strip("\"“”' ,").to_owned(),
        other: other.strip("\"“” ,").to_owned(),
        which,
    })
}

/// `difflib.get_close_matches(word, known, most, least)`: the ones that look most like it, the best first.
pub fn close_ones<'a>(word: &str, known: &[&'a str], most: usize, least: f64) -> Vec<&'a str> {
    let mut found: Vec<(f64, &str)> = known
        .iter()
        .map(|one| (Matcher::text(one, word).ratio(), *one))
        .filter(|one| one.0 >= least)
        .collect();
    found.sort_by(|a, b| b.0.total_cmp(&a.0).then(b.1.cmp(a.1)));
    found.into_iter().take(most).map(|one| one.1).collect()
}
