//! What is typed: one line with a caret, a choice, and a way back. Without a window, it only knows its text.

use unicode_segmentation::UnicodeSegmentation;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Key {
    Left,
    Right,
    Up,
    Down,
    Tab,
    PageUp,
    PageDown,
    Home,
    End,
    Delete,
    Back,
    Enter,
    Escape,
    /// A letter that is pressed together with Ctrl, as a capital one.
    Letter(char),
}

/// What has to be done after a key.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum After {
    Nothing,
    Changed,
    Send,
    Escape,
    Copy(String),
    Cut(String),
    Paste,
}

#[derive(Clone, Debug, Default, PartialEq)]
struct Before {
    text: String,
    caret: usize,
}

#[derive(Clone, Debug, Default)]
pub struct Entry {
    text: String,
    /// Where the caret is, and where the choice began. Both count bytes.
    caret: usize,
    anchor: usize,
    /// Letters that are still being put together, as for Tamil or Chinese. They stand at the caret.
    pub open: String,
    undo: Vec<Before>,
    redo: Vec<Before>,
    /// The last change was one more letter: one step back takes all of them.
    typing: bool,
}

/// As many letters fit into it.
const MOST: usize = 4000;

fn separates(letter: char) -> bool {
    ".,?!@#$:;-<>[](){}=/+%&^*'\"`~|\\".contains(letter)
}

impl Entry {
    pub fn text(&self) -> &str {
        &self.text
    }

    /// As it is shown: what cannot be printed is a blank, and the letters that are being put together stand in it.
    pub fn shown(&self) -> String {
        let plain = |text: &str| -> String {
            text.chars()
                .map(|one| {
                    if one < ' ' || matches!(one, '\u{2028}' | '\u{2029}' | '\u{fffc}') {
                        ' '
                    } else {
                        one
                    }
                })
                .collect()
        };
        format!(
            "{}{}{}",
            plain(&self.text[..self.caret]),
            plain(&self.open),
            plain(&self.text[self.caret..])
        )
    }

    pub fn blank(&self) -> bool {
        self.text.trim().is_empty()
    }

    pub fn empty(&self) -> bool {
        self.text.is_empty() && self.open.is_empty()
    }

    /// Where the caret is in what is shown.
    pub fn caret(&self) -> usize {
        // Every sign that is replaced by a blank is counted anew
        self.shown_at(self.caret) + self.open.len()
    }

    fn shown_at(&self, byte: usize) -> usize {
        self.text[..byte]
            .chars()
            .map(|one| {
                if one < ' ' || matches!(one, '\u{2028}' | '\u{2029}' | '\u{fffc}') {
                    1
                } else {
                    one.len_utf8()
                }
            })
            .sum()
    }

    fn real_at(&self, shown: usize) -> usize {
        self.text
            .char_indices()
            .map(|(byte, _)| byte)
            .chain([self.text.len()])
            .find(|byte| self.shown_at(*byte) >= shown)
            .unwrap_or(self.text.len())
    }

    /// The chosen part of what is shown, from and to.
    pub fn choice(&self) -> Option<(usize, usize)> {
        (self.caret != self.anchor && self.open.is_empty()).then(|| {
            let (from, to) = self.range();
            (self.shown_at(from), self.shown_at(to))
        })
    }

    fn range(&self) -> (usize, usize) {
        (self.caret.min(self.anchor), self.caret.max(self.anchor))
    }

    pub fn chosen(&self) -> &str {
        let (from, to) = self.range();
        &self.text[from..to]
    }

    /// Another text, as if there had never been one before.
    pub fn set(&mut self, text: &str) {
        *self = Entry {
            text: text.chars().take(MOST).collect(),
            ..Entry::default()
        };
        (self.caret, self.anchor) = (self.text.len(), self.text.len());
    }

    pub fn clear(&mut self) {
        self.set("");
    }

    fn remember(&mut self, typing: bool) {
        if !(typing && self.typing) {
            self.undo.push(Before {
                text: self.text.clone(),
                caret: self.caret,
            });
        }
        self.typing = typing;
        self.redo.clear();
    }

    fn put(&mut self, text: &str) {
        let (from, to) = self.range();
        let room =
            MOST.saturating_sub(self.text.chars().count() - self.text[from..to].chars().count());
        let text: String = text.chars().take(room).collect();
        self.text.replace_range(from..to, &text);
        self.caret = from + text.len();
        self.anchor = self.caret;
    }

    /// Letters come in at the caret, instead of what is chosen.
    pub fn insert(&mut self, text: &str) {
        if text.is_empty() {
            return;
        }
        self.remember(self.caret == self.anchor && text.chars().count() == 1);
        self.put(text);
    }

    fn before(&self, byte: usize) -> usize {
        self.text[..byte]
            .grapheme_indices(true)
            .next_back()
            .map_or(0, |one| one.0)
    }

    fn after(&self, byte: usize) -> usize {
        self.text[byte..]
            .grapheme_indices(true)
            .nth(1)
            .map_or(self.text.len(), |one| byte + one.0)
    }

    fn word_before(&self, byte: usize) -> usize {
        let letters: Vec<(usize, char)> = self.text[..byte].char_indices().collect();
        let mut n = letters.len();
        while n > 0 && letters[n - 1].1.is_whitespace() {
            n -= 1;
        }
        if n > 0 && separates(letters[n - 1].1) {
            while n > 0 && separates(letters[n - 1].1) {
                n -= 1;
            }
        } else {
            while n > 0 && !letters[n - 1].1.is_whitespace() && !separates(letters[n - 1].1) {
                n -= 1;
            }
        }
        letters.get(n).map_or(byte, |one| one.0)
    }

    fn word_after(&self, byte: usize) -> usize {
        let letters: Vec<(usize, char)> = self.text[byte..].char_indices().collect();
        let mut n = 0;
        let is = |n: usize, check: fn(char) -> bool| letters.get(n).is_some_and(|one| check(one.1));
        if is(0, separates) {
            while is(n, separates) {
                n += 1;
            }
        } else {
            while is(n, |one| !one.is_whitespace() && !separates(one)) {
                n += 1;
            }
        }
        while is(n, char::is_whitespace) {
            n += 1;
        }
        letters.get(n).map_or(self.text.len(), |one| byte + one.0)
    }

    fn go(&mut self, to: usize, keep: bool) {
        self.caret = to;
        if !keep {
            self.anchor = to;
        }
        self.typing = false;
    }

    fn remove(&mut self, to: usize) -> After {
        if self.caret == self.anchor {
            if to == self.caret {
                return After::Nothing;
            }
            self.remember(false);
            self.anchor = to;
        } else {
            self.remember(false);
        }
        self.put("");
        After::Changed
    }

    pub fn key(&mut self, key: Key, shift: bool, ctrl: bool) -> After {
        let (from, to) = self.range();
        let chosen = from != to;
        match key {
            Key::Enter => return After::Send,
            Key::Escape => return After::Escape,
            Key::Left if chosen && !shift && !ctrl => self.go(from, false),
            Key::Right if chosen && !shift && !ctrl => self.go(to, false),
            Key::Left if ctrl => self.go(self.word_before(self.caret), shift),
            Key::Right if ctrl => self.go(self.word_after(self.caret), shift),
            Key::Left => self.go(self.before(self.caret), shift),
            Key::Right => self.go(self.after(self.caret), shift),
            Key::Home => self.go(0, shift),
            Key::End => self.go(self.text.len(), shift),
            Key::Delete if shift && chosen => return self.cut(),
            Key::Delete => {
                return self.remove(if ctrl {
                    self.word_after(self.caret)
                } else {
                    self.after(self.caret)
                });
            }
            Key::Back => {
                // One sign of a letter goes at a time: of “கி” first the sign, then the letter
                let one = self.text[..self.caret]
                    .char_indices()
                    .next_back()
                    .map_or(0, |one| one.0);
                return self.remove(if ctrl {
                    self.word_before(self.caret)
                } else {
                    one
                });
            }
            Key::Letter('A') => {
                self.anchor = 0;
                self.caret = self.text.len();
                self.typing = false;
            }
            Key::Letter('C') if chosen => return After::Copy(self.chosen().to_owned()),
            Key::Letter('X') if chosen => return self.cut(),
            Key::Letter('V') => return After::Paste,
            Key::Letter('Z') if !shift => return self.back(),
            Key::Letter('Y' | 'Z') => return self.again(),
            Key::Letter(_) | Key::Up | Key::Down | Key::Tab | Key::PageUp | Key::PageDown => {
                return After::Nothing;
            }
        }
        After::Changed
    }

    fn cut(&mut self) -> After {
        let text = self.chosen().to_owned();
        self.remember(false);
        self.put("");
        After::Cut(text)
    }

    fn swap(&mut self, one: Before) -> Before {
        let now = Before {
            text: std::mem::replace(&mut self.text, one.text),
            caret: self.caret,
        };
        (self.caret, self.anchor) = (one.caret, one.caret);
        self.typing = false;
        now
    }

    fn back(&mut self) -> After {
        let Some(one) = self.undo.pop() else {
            return After::Nothing;
        };
        let now = self.swap(one);
        self.redo.push(now);
        After::Changed
    }

    fn again(&mut self) -> After {
        let Some(one) = self.redo.pop() else {
            return After::Nothing;
        };
        let now = self.swap(one);
        self.undo.push(now);
        After::Changed
    }

    /// A click before this byte of what is shown. `keep`: the choice goes on to there.
    pub fn click(&mut self, shown: usize, keep: bool) {
        self.go(self.real_at(shown), keep);
    }

    /// The whole word at this byte.
    pub fn choose_word(&mut self, shown: usize) {
        let at = self.real_at(shown);
        let end = self.word_after(at);
        let end = at + self.text[at..end].trim_end().len();
        let start = if self.text[..at].ends_with(char::is_whitespace) {
            at
        } else {
            self.word_before(at)
        };
        (self.anchor, self.caret) = (start, end.max(at));
        self.typing = false;
    }

    pub fn choose_all(&mut self) {
        self.key(Key::Letter('A'), false, true);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn typed(text: &str) -> Entry {
        let mut entry = Entry::default();
        for one in text.chars() {
            entry.insert(&one.to_string());
        }
        entry
    }

    #[test]
    fn letters_come_and_go() {
        let mut entry = typed("open mail");
        assert_eq!(entry.key(Key::Back, false, false), After::Changed);
        assert_eq!(entry.text(), "open mai");
        entry.key(Key::Home, false, false);
        entry.key(Key::Delete, false, true);
        assert_eq!(entry.text(), "mai");
        entry.key(Key::Letter('Z'), false, true);
        assert_eq!(entry.text(), "open mai");
        entry.key(Key::Letter('Z'), false, true);
        assert_eq!(entry.text(), "open mail");
        entry.key(Key::Letter('Z'), false, true);
        assert_eq!(
            entry.text(),
            "",
            "what was typed in one go goes in one step"
        );
        entry.key(Key::Letter('Y'), false, true);
        assert_eq!(entry.text(), "open mail");
    }

    #[test]
    fn a_choice_is_replaced() {
        let mut entry = typed("open mail now");
        entry.key(Key::Left, true, true);
        assert_eq!(entry.chosen(), "now");
        entry.insert("later");
        assert_eq!(entry.text(), "open mail later");
        entry.choose_word(6);
        assert_eq!(entry.chosen(), "mail");
        assert_eq!(
            entry.key(Key::Letter('X'), false, true),
            After::Cut("mail".into())
        );
        assert_eq!(entry.text(), "open  later");
        entry.choose_all();
        assert_eq!(
            entry.key(Key::Letter('C'), false, true),
            After::Copy("open  later".into())
        );
    }

    #[test]
    fn a_tamil_letter_is_one_step_for_the_caret() {
        let mut entry = typed("கிளி");
        entry.key(Key::Left, false, false);
        entry.insert("x");
        assert_eq!(entry.text(), "கிxளி");
        entry.key(Key::End, false, false);
        entry.key(Key::Back, false, false);
        assert_eq!(entry.text(), "கிxள", "the sign goes first, then the letter");
    }

    #[test]
    fn lines_become_one() {
        let mut entry = Entry::default();
        entry.insert("one\ntwo");
        assert_eq!(entry.text(), "one\ntwo");
        assert_eq!(entry.shown(), "one two");
        entry.insert(&"x".repeat(5000));
        assert_eq!(entry.text().chars().count(), 4000);
    }

    #[test]
    fn open_letters_stand_at_the_caret() {
        let mut entry = typed("ab");
        entry.key(Key::Left, false, false);
        entry.open = "வ".into();
        assert_eq!(entry.shown(), "aவb");
        assert_eq!(entry.caret(), 1 + "வ".len());
        assert_eq!(entry.text(), "ab");
    }
}
