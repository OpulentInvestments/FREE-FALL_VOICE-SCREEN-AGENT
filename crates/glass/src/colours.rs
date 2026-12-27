//! The colour sets that can be worn. Only the blossom, its button and the panel take the colour. Answers and the pointer are always dark.

pub use crate::tables::{DEFAULT, SETS};
use xenode_py::{re, text::Str};

/// work and rest: the blossom while it works and while it listens, from top to bottom. main: buttons. deep: the darkest shade of it.
/// ink: words on the light panel, and the ground of the dark one. tint: the light panel. words: what people call it.
#[derive(Debug)]
pub struct Set {
    pub name: &'static str,
    pub label: &'static str,
    pub work: [&'static str; 3],
    pub rest: [&'static str; 3],
    pub main: &'static str,
    pub deep: &'static str,
    pub ink: &'static str,
    pub tint: &'static str,
    pub words: &'static str,
}

pub fn known(name: &str) -> bool {
    SETS.iter().any(|one| one.name == name)
}

pub fn get(name: &str) -> &'static Set {
    SETS.iter()
        .find(|one| one.name == name)
        .or_else(|| SETS.iter().find(|one| one.name == DEFAULT))
        .unwrap_or(&SETS[0])
}

/// The set that somebody means by “purple” or “cotton candy”, or "".
pub fn called(word: &str) -> &'static str {
    let low = word.casefold();
    let said: Vec<&str> = re!(r"[a-z]+").all(&low);
    let mut best: Option<(usize, &'static str)> = None;
    for one in &SETS {
        for token in std::iter::once(one.name).chain(one.words.split_whitespace()) {
            let long = token.matches('+').count();
            // “dark green” is another one than “green”
            if token.split('+').all(|part| said.contains(&part))
                && best.is_none_or(|(most, _)| long > most)
            {
                best = Some((long, one.name));
            }
        }
    }
    best.map_or("", |(_, name)| name)
}

/// For a phrase without punctuation: the name of the set that is wanted, "" for a colour that there is not, None when it is about something else.
/// “Make it red” is about what is drawn on the screen, so the app's own colour has to be named.
pub fn asked(key: &str, now: &str) -> Option<&'static str> {
    if re!(
        r"(?:(?:show|give|take|use|try) (?:me )?)?(?:the )?(?:next|another|a different|a new) (?:colou?r )?(?:theme|scheme)|(?:change|switch) (?:(?:your|freefalls?)(?: own)? colou?rs?|(?:the |your |freefalls? )?(?:colou?r )?(?:theme|scheme))"
    )
    .is(key)
    {
        return Some(
            SETS.iter()
                .position(|one| one.name == now)
                .map_or(DEFAULT, |n| SETS[(n + 1) % SETS.len()].name),
        );
    }
    let found = re!(
        r"(?:(?:please )?(?:change|switch|set|turn|make) )?(?:(?:your|freefalls?)(?: own)? colou?rs?|(?:the |your |freefalls? )?(?:colou?r )?(?:theme|scheme))(?: (?:to|into|in|as))? (?:the )?(.+?)(?: colou?rs?| theme| one)?"
    )
    .full(key)?;
    let name = called(&found[1]);
    if !name.is_empty() {
        return Some(name);
    }
    // “Change the theme to dark” is about Windows
    re!(r"\b(?:your|freefalls?)\b").has(key).then_some("")
}
