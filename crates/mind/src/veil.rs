//! What the user has read out for a field: a password, a code. It goes into that field and nowhere else, also when the field shows it to everybody
//! afterwards. So it is covered in every text and every picture that may leave this PC, and in the log.
//!
//! The words themselves are not kept. There is only a mark of each, by which it is known again. It lives in memory, and never on the disk.

use crate::privacy::HIDDEN;
use serde::{Deserialize, Serialize};
use std::hash::{BuildHasher, DefaultHasher, Hasher, RandomState};

/// So many are kept in mind.
const MOST: usize = 60;
/// Fewer letters than this could stand anywhere.
const LEAST: usize = 3;
/// From here on it counts in the middle of a word as well.
const LONG: usize = 6;

#[derive(Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Veil {
    /// Made up for this run.
    key: u64,
    /// (how many letters, what comes of them)
    marks: Vec<(usize, u64)>,
}

impl std::fmt::Debug for Veil {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "Veil({})", self.marks.len())
    }
}

/// The letters that count, with their places in the text. Pages put blanks and strokes into codes.
fn letters(text: &str) -> Vec<(char, usize, usize)> {
    let counts = |c: char| {
        !c.is_whitespace() && !matches!(c, '-' | '\u{2010}'..='\u{2015}' | '\u{200b}'..='\u{200f}')
    };
    text.char_indices()
        .filter(|(_, c)| counts(*c))
        .map(|(at, c)| (c.to_lowercase().next().unwrap_or(c), at, at + c.len_utf8()))
        .collect()
}

impl Veil {
    pub fn is_empty(&self) -> bool {
        self.marks.is_empty()
    }

    fn mark(&self, letters: &[(char, usize, usize)]) -> u64 {
        let mut hash = DefaultHasher::new();
        hash.write_u64(self.key);
        for (c, ..) in letters {
            hash.write_u32(*c as u32);
        }
        hash.finish()
    }

    /// From now on this is covered.
    pub fn hide(&mut self, secret: &str) {
        let letters = letters(secret);
        if letters.len() < LEAST {
            return;
        }
        if self.marks.is_empty() {
            self.key = RandomState::new().build_hasher().finish();
        }
        let mark = (letters.len(), self.mark(&letters));
        self.marks.retain(|one| *one != mark);
        self.marks.push(mark);
        if self.marks.len() > MOST {
            self.marks.remove(0);
        }
    }

    /// The places of what is hidden, from the first to the last.
    fn found(&self, text: &str) -> Vec<(usize, usize)> {
        let mut out: Vec<(usize, usize)> = vec![];
        if self.marks.is_empty() {
            return out;
        }
        let letters = letters(text);
        for (size, mark) in &self.marks {
            for some in letters.windows(*size) {
                let (from, to) = (some[0].1, some[size - 1].2);
                let around = (text[..from].chars().next_back(), text[to..].chars().next());
                // A number of the list on the screen is none
                let joined = |c: Option<char>| c.is_some_and(|c| c.is_alphanumeric() || c == '#');
                let alone = !joined(around.0) && !joined(around.1);
                if (*size >= LONG || alone) && self.mark(some) == *mark {
                    out.push((from, to));
                }
            }
        }
        out.sort_unstable();
        out.dedup();
        out
    }

    /// Something of it stands there.
    pub fn covers(&self, text: &str) -> bool {
        !self.found(text).is_empty()
    }

    /// The text without it.
    pub fn cover(&self, text: &str) -> String {
        let mut out = String::with_capacity(text.len());
        let mut at = 0;
        for (from, to) in self.found(text) {
            if from >= at {
                out += &text[at..from];
                out += HIDDEN;
            }
            at = at.max(to);
        }
        out + &text[at..]
    }

    /// Also what the other one hides.
    pub fn join(&mut self, other: &Veil) {
        if self.marks.is_empty() {
            self.clone_from(other);
        } else if self.key == other.key {
            for mark in &other.marks {
                if !self.marks.contains(mark) {
                    self.marks.push(*mark);
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_is_covered_wherever_it_stands() {
        let mut veil = Veil::default();
        assert_eq!(
            veil.cover("field Message = \"marigold-77\""),
            "field Message = \"marigold-77\""
        );
        veil.hide("Marigold-77");
        veil.hide("482913");
        veil.hide("1234");
        for (text, covered) in [
            (
                "field Message #4 = \"marigold-77\" (cursor here)",
                "field Message #4 = \"••••\" (cursor here)",
            ),
            (
                "new: text \"Mari gold 77\", button \"Send\"",
                "new: text \"••••\", button \"Send\"",
            ),
            ("x=marigold-77&y=1", "x=••••&y=1"),
            ("Code 482-913, again 482 913.", "Code ••••, again ••••."),
            ("row 1234: 12345 #1234 a1234", "row ••••: 12345 #1234 a1234"),
            ("marigold", "marigold"),
            ("", ""),
        ] {
            assert_eq!(veil.cover(text), covered);
            assert_eq!(veil.covers(text), text != covered);
        }
    }

    #[test]
    fn the_words_themselves_are_nowhere() {
        let mut veil = Veil::default();
        veil.hide("marigold-77");
        veil.hide("ab"); // that could stand anywhere
        assert_eq!(veil.marks.len(), 1);
        let told = format!("{veil:?} {}", serde_json::to_string(&veil).expect("text"));
        assert!(!told.to_lowercase().contains("gold"), "{told}");
        // Another process knows it by its mark
        let mut other: Veil =
            serde_json::from_str(&serde_json::to_string(&veil).expect("text")).expect("a veil");
        assert_eq!(other.cover("is it marigold-77?"), "is it ••••?");
        other.hide("rosebud9");
        veil.join(&other);
        assert_eq!(veil.cover("rosebud9 marigold-77"), "•••• ••••");
        for n in 0..100 {
            veil.hide(&format!("secret number {n}"));
        }
        assert_eq!(veil.marks.len(), MOST);
    }
}
