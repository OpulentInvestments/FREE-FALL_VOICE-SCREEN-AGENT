//! What the app is called. Its own name always works, and the user may give it another one: “Hey Ada, open my mail”.
//!
//! The ear writes such a name as it hears it: Eida for Ada, Skye for Skyle, and in the middle of another language in
//! the letters of that one. So it is compared by its sound, and only where somebody calls, at the beginning of a
//! phrase. Behind a “hey” it may be a little off. Without one it has to sound exactly like it, and something has to
//! follow that is said to an assistant: “Luna called me” is about somebody else.

use std::{collections::HashMap, sync::LazyLock};

use xenode_py::{Kind, Re, Str, difflib, re, re::escape, text::normal};

use crate::{sounds, tongues};

pub const FREEFALL: &str = "Freefall";

/// Short, clear for both ears, and no everyday words. Each was read to them by two voices.
pub const EASY: &[&str] = &["Ada", "Skyle", "Luna", "Leo", "Nova", "Iris"];

pub const HEY: &[&str] = &[
    "hey", "hi", "hai", "hello", "helo", "halo", "ok", "okay", "oi", "ei", "he", "yo",
];

/// What somebody says to an assistant right behind its name
pub static VERB: LazyLock<Re> = LazyLock::new(|| {
    Re::new(
        r"\W*(?:open|close|click|go|search|find|look|play|pause|type|write|note|add|read|tell|show|switch|scroll|press|start|stop|make|create|send|reply|turn|set|undo|copy|paste|what|who|how|when|where|why|can|could|please|wake|listen|minimi[sz]e|maximi[sz]e|take|put|move|save|download|help|wait|continue|cancel|draw|mark|remind|sleep)\b",
        "i",
    )
});

pub static WISH: LazyLock<Re> = LazyLock::new(|| {
    Re::new(
        r"\W*(?:(?:please|hey|hi|okay|ok|so|and|now|from now on|freefall|free fall)\W+)*(?:(?:i(?: (?:want to|would like to|will|am going to|wanna)|['’]?(?:ll|d like to|m going to))|can i|may i|could i|let me|let us|we will|i want you to be) ?(?:call(?:ed)? you|name you|called)|(?:change|set) your name (?:to|into)|your (?:new )?name (?:is(?: now)?|will be|should be|shall be)|you are (?:now )?called|you will be called|(?:listen|answer|respond|react) to the (?:name|word)|be called)\s+(.{2,30}?)(?:\W+(?:from now on|now|instead|please|always|okay|ok))*\W*",
        "i",
    )
});

/// Words that somebody says so often that a name like that would be called all the time.
const EVERYDAY: &[&str] = &[
    "yes", "no", "yeah", "sure", "now", "call", "book", "order", "will", "would", "then", "this",
    "that", "here", "there", "the", "and", "enough", "thanks", "thank", "sorry", "again", "back",
    "next", "one", "two", "three",
];

#[derive(Clone, Copy)]
enum Sound {
    Sign(&'static str),
    Letter(&'static str),
    Latin(&'static str),
    Silent,
    Nasal,
}

static SOUNDS: LazyLock<HashMap<char, Sound>> = LazyLock::new(|| {
    let mut all = HashMap::new();
    let mut add = |table: &'static [(&str, &str)], make: fn(&'static str) -> Sound| {
        for (sound, letters) in table {
            all.extend(letters.chars().map(|c| (c, make(sound))));
        }
    };
    add(sounds::SIGNS, Sound::Sign);
    add(sounds::LETTERS, Sound::Letter);
    add(sounds::LATIN, Sound::Latin);
    all.extend(sounds::SILENT.chars().map(|c| (c, Sound::Silent)));
    all.extend(sounds::NASAL.chars().map(|c| (c, Sound::Nasal)));
    all
});

/// In English letters, whatever script it was written in: லூனா and लूना are both “luna”. Only to compare how it sounds.
pub fn letters(text: &str) -> String {
    let mut out: Vec<String> = vec![];
    // A consonant has an “a” of its own, until something else is said.
    let shorten = |out: &mut Vec<String>| {
        if let Some(last) = out.last_mut().filter(|last| last.ends_with('a')) {
            last.pop();
        }
    };
    for c in normal::nfc(&text.casefold()).chars() {
        if c.is_ascii() {
            out.push(if c.is_alnum() {
                c.into()
            } else {
                String::new()
            });
            continue;
        }
        match SOUNDS.get(&c) {
            Some(Sound::Sign(vowel)) => {
                shorten(&mut out);
                out.push((*vowel).into());
            }
            Some(Sound::Silent) => shorten(&mut out),
            Some(Sound::Nasal) => out.push("n".into()),
            Some(Sound::Latin("")) => out.push(c.into()),
            Some(Sound::Latin(sound) | Sound::Letter(sound)) => out.push((*sound).into()),
            None => {}
        }
    }
    out.concat()
}

/// How it sounds, roughly: three vowels, and no difference between d and t, which some languages do not write.
pub fn key(text: &str) -> String {
    let mut text = letters(text);
    for (old, new) in [
        ("ph", "f"),
        ("ck", "k"),
        ("sh", "s"),
        ("ch", "s"),
        ("qu", "k"),
        ("x", "ks"),
        ("oo", "u"),
        ("ee", "i"),
        ("ea", "ia"),
    ] {
        text = text.replace(old, new);
    }
    if text.size() > 3 {
        text = re!(r"(?<=[^aeiou]{1}[aeiouy][^aeiouy])e$").sub("", &text); // Skyle: the last letter is not heard
    }
    let text: String = text
        .chars()
        .filter_map(|c| match c {
            'e' | 'y' => Some('i'),
            'o' | 'w' => Some('u'),
            'c' | 'q' | 'g' => Some('k'),
            'd' => Some('t'),
            'b' => Some('p'),
            'z' | 'j' => Some('s'),
            'v' => Some('f'),
            'h' => None,
            c => Some(c),
        })
        .collect();
    re!(r"(.)\1+").sub(r"\1", &text)
}

/// Whether this can be the name, behind a “hey”.
pub fn alike(heard: &str, wanted: &str) -> bool {
    let (a, b) = (key(heard), key(wanted));
    if a.is_empty() || b.is_empty() {
        return false;
    }
    if a == b || difflib::ratio(&a, &b) >= 0.8 {
        return true;
    }
    let bones = |one: &str| re!("[aiu]").sub("", one);
    let (first, second) = (re!("[aiu]+").all(&a), re!("[aiu]+").all(&b));
    !bones(&a).is_empty()
        && bones(&a) == bones(&b)
        && first.len() == second.len()
        && 2 * first
            .iter()
            .zip(&second)
            .filter(|(p, q)| p.last() == q.last())
            .count()
            >= first.len()
}

/// What the user calls it. "" when they have given it no name of their own.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Called(String);

impl Called {
    /// From now on it listens to this name as well.
    pub fn new(name: &str) -> Called {
        Called(if problem(name).is_empty() {
            name.squash()
        } else {
            String::new()
        })
    }

    pub fn name(&self) -> &str {
        &self.0
    }

    /// What to say to it: the user's own name for it, else its real one.
    pub fn now(&self) -> &str {
        if self.0.is_empty() { FREEFALL } else { &self.0 }
    }

    /// What follows behind the call that a phrase begins with, "" when that was all. None when nobody is called.
    pub fn call(&self, text: &str) -> Option<String> {
        let words = text.words();
        let at = words
            .iter()
            .take_while(|word| HEY.contains(&letters(word).as_str()))
            .count();
        let mine = [FREEFALL, &self.0];
        for one in &mine[..if self.0.is_empty() { 1 } else { 2 }] {
            let freefall = *one == FREEFALL;
            let size = one.words().len() + freefall as usize; // the ear also writes “free fall”
            for many in (1..=size).rev() {
                let Some(some) = words.get(at..at + many) else {
                    continue;
                };
                let (said, rest) = (some.concat(), words[at + many..].join(" "));
                if freefall && letters(&said) == "freefall"
                    || !freefall && at > 0 && alike(&said, one)
                {
                    return Some(rest);
                }
                if at == 0 && !freefall && key(&said) == key(one) {
                    let sure = letters(one).size() > 3 || letters(&said) == letters(one);
                    let last = some.last().unwrap_or(&"");
                    if sure
                        && (rest.is_empty()
                            || re!(r"[,.!?:]$").has(last)
                            || VERB.starts(&rest)
                            || tongues::WANTS.has(&rest))
                    {
                        return Some(rest);
                    }
                }
                // “Hanova”, “Himayath”: it was heard as one word with the “hey”
                if at == 0
                    && !freefall
                    && many == 1
                    && letters(one).size() > 3
                    && let Some(m) = re!(r"h(?:ey|ei|ai|ay|a|i|e)(.{3,})").matches(&letters(&said))
                    && key(&m[1]).starts_with(&key(one))
                {
                    return Some(rest);
                }
            }
        }
        None
    }

    /// The phrase with the real name in place of the user's own one: everything else in this program knows only that.
    pub fn plain(&self, text: &str) -> String {
        if self.0.is_empty() {
            return text.into();
        }
        let Some(rest) = self.call(text) else {
            return text.into();
        };
        let start = letters(&text.words().iter().take(3).copied().collect::<String>());
        if start.starts_any(&[
            "freefall",
            "heyfreefall",
            "hifreefall",
            "okfreefall",
            "okayfreefall",
        ]) {
            return text.into();
        }
        if rest.is_empty() {
            FREEFALL.into()
        } else {
            format!("{FREEFALL}, {rest}")
        }
    }

    /// The same for a few fixed phrases with the name at their end: “close Ada”.
    pub fn by_name(&self, text: &str) -> String {
        if self.0.is_empty() {
            return text.into();
        }
        Re::of(&format!(r"(?<!\w){}(?!\w)", escape(&self.0)), "i").sub(FREEFALL, text)
    }

    /// Whether somebody calls it here. Then it counts from any distance.
    pub fn there(&self, text: &str) -> bool {
        re!(r"\bfree ?fall\b", "i").has(text) || !self.0.is_empty() && self.call(text).is_some()
    }

    /// What the model should know about it. "" when there is only the real name.
    pub fn told(&self) -> String {
        let name = &self.0;
        if name.is_empty() {
            return String::new();
        }
        format!(
            "The user calls you {name}. It is your name as well as Freefall, and what is said to {name} is said to you."
        )
    }
}

/// Why this cannot be its name, in plain words. "" when it can.
pub fn problem(new: &str) -> String {
    let new = new.squash();
    let heard = letters(&new);
    if new.is_empty() || heard == "freefall" {
        return String::new();
    }
    static STRANGE: LazyLock<Re> =
        LazyLock::new(|| Re::new(&format!(r"[^\w\s'’{}-]|[\d_]", tongues::LETTERS), ""));
    if new.words().len() > 2 || new.size() > 24 || STRANGE.has(&new) {
        return "A name has one or two words, and only letters.".into();
    }
    if heard.size() < 3 || !re!("[aeiouy]").has(&heard) {
        return "That is too short to be heard for sure. Take a name with two syllables, such as Luna.".into();
    }
    if HEY.contains(&heard.as_str()) || VERB.is(&new) || EVERYDAY.contains(&heard.as_str()) {
        return format!(
            "“{new}” is an everyday word, so I would think all the time that you call me. Take another name."
        );
    }
    String::new()
}

/// The name that somebody wants to give it, "" for its own one again. None when this is no such wish.
pub fn wish(text: &str) -> Option<String> {
    let text = text.squash();
    let m = WISH.full(&text)?;
    let new = re!(r"^(?:just|by|as|again)\s+", "i").sub("", m[1].strip(" .,!?“”\"'"));
    if re!(r"(?:freefall|free fall)(?: again)?|(?:your )?(?:own|old|real|normal|first|usual)(?: name)?(?: again)?", "i").is(&new) {
        return Some(String::new());
    }
    if re!(
        r"(?:a|an|the|my|when|if|later|tomorrow|back|what|not)\b",
        "i"
    )
    .starts(&new)
        || re!(r"\d").has(&new)
    {
        return None; // “I will call you later”
    }
    let big = |word: &str| format!("{}{}", word.head(1).up(), word.tail(1));
    Some(
        new.words()
            .into_iter()
            .map(big)
            .collect::<Vec<_>>()
            .join(" "),
    )
}
