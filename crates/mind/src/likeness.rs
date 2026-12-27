//! How names sound: finds the name on the screen that was meant when something similar was heard. “Mirasha” is Meera Shah
//! then. The ear and everything that looks for a name by its sound use it.

use std::sync::LazyLock;

use xenode_py::{Kind, Re, Str, difflib::Matcher, re, text::combining, text::normal, unique};

use crate::names::sound;

/// so many names at most
pub const OFFERED: i64 = 6;

/// a name counts when it explains at least so many of the letters heard, beyond what fits by chance,
pub const LEAST: f64 = 2.0;

/// and at least such a part of what the best one explains. Unsuitable names lead astray
pub const SHARE: f64 = 0.5;

/// so many words at most are compared with one name
pub const WIDEST: i64 = 12;

/// a word that was heard at least so well is not doubted (499 recordings, 2026-12-24)
pub const SURE: f64 = 0.95;

pub static BONES: LazyLock<Vec<(Re, &str)>> = LazyLock::new(|| {
    vec![
        (Re::new("[^a-z0-9 ]", ""), ""),
        (Re::new("(?<=[aeo])w(?![aeiou])", ""), ""),
        (Re::new(r"\bkn", ""), "n"),
        (Re::new("sch|tch|ch|sh|zh", ""), "S"),
        (Re::new("ph", ""), "F"),
        (Re::new("th", ""), "T"),
        (Re::new("gh", ""), "K"),
        (Re::new("dg", ""), "S"),
        (Re::new("ck", ""), "K"),
        (Re::new("c(?=[eiy])", ""), "S"),
        (Re::new("x", ""), "KS"),
        (Re::new("[ckq]", ""), "K"),
        (Re::new("g(?=[eiy])", ""), "S"),
        (Re::new("g", ""), "K"),
        (Re::new("[szj]", ""), "S"),
        (Re::new("[dt]", ""), "T"),
        (Re::new("[bp]", ""), "P"),
        (Re::new("[fvw]", ""), "F"),
        (Re::new("[mn]", ""), "N"),
        (Re::new("l", ""), "L"),
        (Re::new("r", ""), "R"),
        (Re::new("[aeiouyh ]", ""), ""),
        (Re::new(r"(.)\1+", ""), r"\1"),
    ]
});

pub const SPOKEN: &[(&str, &str)] = &[
    ("b", "bee"),
    ("c", "see"),
    ("d", "dee"),
    ("f", "ef"),
    ("g", "jee"),
    ("h", "aitch"),
    ("j", "jay"),
    ("k", "kay"),
    ("l", "el"),
    ("m", "em"),
    ("n", "en"),
    ("p", "pee"),
    ("q", "kyu"),
    ("r", "ar"),
    ("s", "es"),
    ("t", "tee"),
    ("u", "you"),
    ("v", "vee"),
    ("w", "double"),
    ("x", "ex"),
    ("y", "wai"),
    ("z", "zee"),
    ("0", "zero"),
    ("1", "wan"),
    ("2", "tu"),
    ("3", "three"),
    ("4", "for"),
    ("5", "five"),
    ("6", "six"),
    ("7", "seven"),
    ("8", "eight"),
    ("9", "nine"),
    ("two", "tu"),
    ("to", "tu"),
    ("too", "tu"),
    ("four", "for"),
    ("one", "wan"),
];

/// What to do, not whom or what it is about: "Play" is no reason to think of a playlist
pub const FRAME: &[&str] = &[
    "a", "add", "album", "an", "call", "called", "can", "chat", "choose", "click", "close",
    "could", "find", "for", "freefall", "go", "hey", "i", "in", "me", "message", "name", "named",
    "on", "open", "pick", "play", "playlist", "please", "press", "put", "read", "reply", "search",
    "select", "send", "show", "song", "start", "switch", "tap", "tell", "the", "to", "video",
    "want", "will", "with", "would", "write", "you",
];

/// words that are no part of a name on their own
pub const SMALL: &[&str] = &[
    "a", "add", "album", "an", "and", "are", "at", "by", "call", "called", "can", "chat", "choose",
    "click", "close", "could", "did", "do", "does", "find", "for", "freefall", "from", "go", "her",
    "here", "hey", "his", "how", "i", "in", "is", "it", "me", "message", "my", "name", "named",
    "of", "on", "open", "or", "pick", "play", "playlist", "please", "press", "put", "read",
    "reply", "search", "select", "send", "show", "song", "start", "switch", "tap", "tell", "that",
    "the", "there", "these", "this", "to", "video", "want", "was", "what", "when", "where",
    "which", "who", "will", "with", "would", "write", "you", "your",
];

/// A word that was heard, and how sure that is.
pub type Heard = (String, f64);

fn letters(text: &str) -> String {
    normal::nfkd(text)
        .chars()
        .filter(|c| !combining(*c))
        .collect::<String>()
        .casefold()
}

/// Written as it is spoken: "2 mil G" is "tu mil jee", and "high" has nothing at its end.
pub fn aloud(text: &str) -> String {
    let text = re!(r"[^\w ]|_").sub("", &letters(text));
    let words: Vec<&str> = text
        .words()
        .into_iter()
        .map(|word| {
            SPOKEN
                .iter()
                .find(|(one, _)| *one == word)
                .map_or(word, |(_, said)| said)
        })
        .collect();
    re!("igh").sub("i", &re!(r"(?<=l)g\b").sub("j", &words.join(" ")))
}

/// The consonants, those that are mixed up as one: what stays of a name however it is misheard.
pub fn bones(text: &str) -> String {
    BONES.iter().fold(aloud(text), |text, (pattern, plain)| {
        pattern.sub(plain, &text)
    })
}

/// How well the bones of a name fit somewhere into those of a phrase, from 0 to 1.
fn within(name: &str, heard: &str) -> f64 {
    let heard: Vec<char> = heard.chars().collect();
    let mut row = vec![0; heard.len() + 1];
    for (n, a) in name.chars().enumerate() {
        let before = std::mem::replace(&mut row, vec![0; heard.len() + 1]);
        row[0] = n + 1;
        for (k, b) in heard.iter().enumerate() {
            row[k + 1] = (before[k + 1] + 1)
                .min(row[k] + 1)
                .min(before[k] + (a != *b) as usize);
        }
    }
    1.0 - row.into_iter().min().unwrap_or(0) as f64 / name.size() as f64
}

pub fn plain(text: &str) -> String {
    re!(r"\W").sub("", &letters(text))
}

pub fn sounds(text: &str) -> String {
    aloud(text).words().into_iter().map(sound).collect()
}

/// How many letters of a name are heard at the best place, beyond what fits by chance.
fn shared(name: &str, parts: &[String]) -> f64 {
    let size = name.size() as f64;
    let mut best = 0.0;
    for part in parts {
        let share = part.size() as f64 / size;
        if 0.5 < share && share < 2.0 {
            let m = Matcher::exact(name, part);
            let (a, b) = (size as usize, part.size());
            let quickest = 2.0 * a.min(b) as f64 / (a + b) as f64;
            if size * (2.0 * quickest - 1.0) > best && size * (2.0 * m.quick_ratio() - 1.0) > best {
                best = f64::max(best, size * (2.0 * m.ratio() - 1.0));
            }
        }
    }
    best
}

fn set(all: Vec<String>) -> Vec<String> {
    // The best share does not depend on the order, so any will do.
    unique(all)
        .into_iter()
        .filter(|one| !one.is_empty())
        .collect()
}

/// The few names that sound like something in the phrase, the likeliest one last, where it helps most.
///
/// `words`: what was heard, and how sure that is. Of a chat only the name is offered, not the message behind it.
pub fn alike(names: &[String], words: &[Heard]) -> Vec<String> {
    let said = words
        .iter()
        .map(|(word, _)| word.as_str())
        .collect::<Vec<_>>()
        .join(" ")
        .casefold();
    let mut words: Vec<Heard> = words
        .iter()
        .map(|(word, sure)| (re!(r"['’]s\b").sub("", word), *sure))
        .collect();
    let mut same: Vec<(String, String)> = vec![];
    for (word, _) in &words {
        let plain = plain(word);
        if word.head(1).is_upper() && plain.size() > 2 {
            let key = sound(&plain);
            match same.iter_mut().find(|(k, _)| *k == key) {
                Some(one) => one.1 = plain,
                None => same.push((key, plain)),
            }
        }
    }
    while words.len() > 1 && words[0].1 >= SURE && FRAME.contains(&plain(&words[0].0).as_str()) {
        words.remove(0);
    }
    let unsure: Vec<bool> = words.iter().map(|(_, sure)| *sure < SURE).collect();
    let telling: Vec<bool> = words
        .iter()
        .map(|(word, _)| !SMALL.contains(&plain(word).as_str()))
        .collect();
    let mut spans = vec![];
    for size in 1..=words.len().min(WIDEST as usize) {
        for at in 0..=words.len() - size {
            if unsure[at..at + size].contains(&true) && telling[at..at + size].contains(&true) {
                spans.push((at, at + size));
            }
        }
    }
    let joined = |make: fn(&str) -> String| {
        set(spans
            .iter()
            .map(|&(a, b)| words[a..b].iter().map(|(word, _)| make(word)).collect())
            .collect())
    };
    let (written, spoken) = (joined(plain), joined(sounds));
    let phrase = bones(
        &words
            .iter()
            .map(|(word, _)| word.as_str())
            .collect::<Vec<_>>()
            .join(" "),
    );
    let mut found: Vec<(String, f64)> = vec![];
    let note = |found: &mut Vec<(String, f64)>, name: String, much: f64| match found
        .iter_mut()
        .find(|(one, _)| *one == name)
    {
        Some(one) => one.1 = f64::max(one.1, much),
        None => found.push((name, much)),
    };
    for name in unique(names.iter().cloned()) {
        let parts = name.words();
        let (mut best, mut offer) = (0.0, String::new());
        // behind the name may be the message
        let mut sizes = vec![parts.len()];
        sizes.extend(1..=3.min(parts.len().saturating_sub(1)));
        for size in if unsure.contains(&true) {
            unique(sizes)
        } else {
            vec![]
        } {
            let piece = parts[..size].join(" ");
            let (own, plain) = (bones(&piece), plain(&piece));
            let least = match own.size() {
                0..=2 => 1.0,
                3..=4 => 0.66,
                _ => 0.5,
            };
            if plain.size() < 3
                || written.contains(&plain)
                || !own.is_empty() && within(&own, &phrase) < least
            {
                continue;
            }
            let sounds = sounds(&piece);
            let much = f64::max(
                shared(&plain, &written),
                shared(if sounds.is_empty() { "-" } else { &sounds }, &spoken),
            );
            // a part of a name has to fit clearly better than all of it
            if much > best + if best > 0.0 { 1.0 } else { 0.0 } {
                (best, offer) = (much, piece);
            }
        }
        if best >= LEAST {
            note(&mut found, offer, best);
            continue;
        }
        for part in parts.iter().take(2) {
            // "Mira" is written with full confidence where Meera is on the screen
            let plain = plain(part);
            let key = sound(&plain);
            if part.head(1).is_upper()
                && plain.size() > 2
                && same.iter().any(|(k, one)| *k == key && *one != plain)
            {
                note(&mut found, (*part).into(), 1.0);
            }
        }
    }
    let mut near: Vec<(String, f64)> = found
        .into_iter()
        .filter(|(name, _)| !said.contains(&name.casefold()))
        .collect();
    near.sort_by(|a, b| a.1.total_cmp(&b.1));
    let near = near.split_off(near.len().saturating_sub(OFFERED as usize));
    let Some(most) = near.last().map(|(_, much)| *much) else {
        return vec![];
    };
    near.into_iter()
        .filter(|(_, much)| *much >= SHARE * most)
        .map(|(name, _)| name)
        .collect()
}

/// How many letters have to be changed to get from one to the other.
pub fn apart(a: &str, b: &str) -> usize {
    let b: Vec<char> = b.chars().collect();
    let mut row: Vec<usize> = (0..=b.len()).collect();
    for (n, x) in a.chars().enumerate() {
        let before = std::mem::replace(&mut row, vec![n + 1]);
        for (k, y) in b.iter().enumerate() {
            row.push(
                (before[k + 1] + 1)
                    .min(row[k] + 1)
                    .min(before[k] + (x != *y) as usize),
            );
        }
    }
    row[b.len()]
}

/// Every consonant is where it belongs: Rain is not Train.
fn consonants(heard: &str, name: &str) -> bool {
    let all = |text: &str| -> Vec<String> { text.words().into_iter().map(bones).collect() };
    let (a, b) = (all(heard), all(name));
    if a.len() == b.len() {
        return a == b;
    }
    // “Educart” for “Add to cart”
    let once = |all: Vec<String>| re!(r"(.)\1+").sub(r"\1", &all.concat());
    once(a) == once(b)
}

/// The same sounds. A short name has to have all of them: Mario is not Maria.
pub fn same(heard: &str, name: &str) -> bool {
    let own = sounds(name);
    !own.is_empty() && consonants(heard, name) && apart(&sounds(heard), &own) <= own.size() / 8
}

/// A vowel or the end is another one: "two milg" for "Tu Mil Jaaye".
pub fn nearly(heard: &str, name: &str) -> bool {
    let (a, b) = (sounds(heard), sounds(name));
    b.size() > 5 && consonants(heard, name) && Matcher::exact(&a, &b).ratio() >= 0.8
}

/// The phrase with a name written as on the screen, at the first place that it fits; None when there is no such place.
pub fn with(
    words: &[Heard],
    name: &str,
    fits: impl Fn(&str, &str, f64) -> bool,
) -> Option<Vec<Heard>> {
    let own = name.words().len();
    for size in unique([own as isize, own as isize - 1, own as isize + 1]) {
        if size <= 0 {
            continue;
        }
        let size = size as usize;
        for at in 0..(words.len() + 1).saturating_sub(size) {
            let part = &words[at..at + size];
            let text = part
                .iter()
                .map(|(word, _)| word.as_str())
                .collect::<Vec<_>>()
                .join(" ");
            let m = re!(r"(\W*)(.*?)((?:['’]s)?\W*)", "s").full(&text)?;
            let sure = part
                .iter()
                .map(|(_, sure)| *sure)
                .fold(f64::INFINITY, f64::min);
            if !m[2].is_empty() && fits(&m[2], name, sure) {
                let new = format!("{}{name}{}", &m[1], &m[3]);
                let mut out = words[..at].to_vec();
                out.extend(new.words().into_iter().map(|word| (word.to_owned(), sure)));
                out.extend_from_slice(&words[at + size..]);
                return Some(out);
            }
        }
    }
    None
}
