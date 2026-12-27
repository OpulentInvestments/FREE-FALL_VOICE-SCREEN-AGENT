//! Words that mean “stop”, for the moment in which nothing else is known about a phrase.

use xenode_py::{Str, re};

const STOPS: &[&str] = &[
    "stop",
    "stop now",
    "stop it",
    "cancel",
    "cancel that",
    "never mind",
    "nevermind",
    "wait",
    "freefall stop",
    "free fall stop",
    "stop freefall",
];

/// Whether this is nothing but a “stop”.
pub fn stop_phrase(text: &str) -> bool {
    let key = re!(r"[^\w ]").sub("", &text.casefold());
    STOPS.contains(&key.bare())
}
