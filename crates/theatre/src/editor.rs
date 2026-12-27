//! A field that behaves as a real one: a cursor in the middle of a text, words that are selected, what Ctrl and Z take back, and an app that
//! changes what was typed.

use crate::stage::Win;
use serde::{Deserialize, Serialize};
use xenode_hands::world::{At, Caret, Spot};
use xenode_mind::rows::{COMBO, DOC, EDIT, Row};
use xenode_py::{Str, text::is_mark};
use xenode_screen::{Seen, Unseen};

/// How a field behaves, as a piece tells it.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Editor {
    /// Where the cursor is, in letters. None: at the end.
    pub at: Option<usize>,
    /// Words that are selected at the beginning.
    pub chosen: String,
    /// So many times its text stands there.
    pub times: usize,
    /// It has several lines, though its kind does not say so.
    pub lines: bool,
    /// A classic field of Windows: it takes a whole text at once.
    pub classic: bool,
    /// It does not tell where the cursor is.
    pub mute: bool,
    /// Nothing that is typed arrives.
    pub deaf: bool,
    /// So many letters at most.
    pub most: usize,
    /// What the app makes of some words as soon as they stand there.
    pub fixes: Vec<(String, String)>,
    /// Seconds until what was typed can be read.
    pub late: f64,
    /// Backspace takes a letter with all its signs.
    pub whole: bool,
    /// For Ctrl and Z: "" everything that was typed in one go, "letters" each letter for itself, "none" there is no way back.
    pub back: String,
    /// How words are selected through Windows: "" as they should, "no" not at all, "wrong" others, "fault" the app does not answer.
    pub chooses: String,
}

/// What stands in a field, and which part of it is selected, in letters.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
struct Look {
    text: String,
    start: usize,
    end: usize,
}

/// A field while it is used.
#[derive(Clone, Debug, Default)]
pub struct Editing {
    how: Editor,
    now: Look,
    /// How it looked at which time, as long as somebody may still see that.
    seen: Vec<(f64, Look)>,
    old: Vec<Look>,
    new: Vec<Look>,
    /// The next letter belongs to the same step for Ctrl and Z.
    typing: bool,
    /// The first half of a letter that comes in two.
    half: Option<u16>,
}

fn cut(text: &str, from: usize, to: usize) -> &str {
    text.cut(from as isize, to as isize)
}

impl Editing {
    pub fn new(how: Editor, text: &str) -> Editing {
        let text = &text.repeat(how.times.max(1));
        let size = text.size();
        let place = text
            .place(&how.chosen)
            .filter(|_| !how.chosen.is_empty())
            .map(|at| (at, at + how.chosen.size()));
        let (start, end) = place.unwrap_or_else(|| {
            let at = how.at.unwrap_or(size).min(size);
            (at, at)
        });
        let now = Look {
            text: text.into(),
            start,
            end,
        };
        Editing {
            how,
            seen: vec![(f64::MIN, now.clone())],
            now,
            ..Editing::default()
        }
    }

    pub fn text(&self) -> &str {
        &self.now.text
    }

    pub fn is_classic(&self) -> bool {
        self.how.classic
    }

    /// The app itself has put another text there.
    pub fn becomes(&mut self, clock: f64, text: &str) {
        let end = text.size();
        self.shows(
            clock,
            Look {
                text: text.into(),
                start: end,
                end,
            },
        );
    }

    fn shows(&mut self, clock: f64, look: Look) {
        self.now = look;
        self.seen.push((clock, self.now.clone()));
    }

    /// Select this part. The same place twice: the cursor goes there.
    pub fn select(&mut self, clock: f64, from: usize, to: usize) {
        let size = self.now.text.size();
        let look = Look {
            start: from.min(size),
            end: to.min(size),
            ..self.now.clone()
        };
        self.typing = false;
        self.shows(clock, look);
    }

    /// What is selected goes, and this comes.
    fn change(&mut self, clock: f64, words: &str, typed: bool) {
        if self.how.deaf {
            return;
        }
        let joins = self.typing && typed && self.how.back != "letters";
        if !joins {
            self.old.push(self.now.clone());
        }
        self.new.clear();
        self.typing = typed;
        let Look { text, start, end } = &self.now;
        let (head, tail) = (cut(text, 0, *start), text.tail(*end as isize));
        let mut head = format!("{head}{words}");
        if self.how.most > 0 && head.size() + tail.size() > self.how.most {
            let left = self.how.most.saturating_sub(tail.size());
            head = head.head(left as isize).to_owned();
        }
        for (from, to) in &self.how.fixes {
            if let Some(rest) = head.strip_suffix(from.as_str()) {
                head = format!("{rest}{to}");
                break;
            }
        }
        let at = head.size();
        let look = Look {
            text: head + tail,
            start: at,
            end: at,
        };
        self.shows(clock, look);
    }

    /// One unit of UTF-16 comes from the keyboard.
    pub fn unit(&mut self, clock: f64, unit: u16) {
        let units = match self.half.take() {
            Some(half) => vec![half, unit],
            None if (0xD800..0xDC00).contains(&unit) => {
                self.half = Some(unit);
                return;
            }
            None => vec![unit],
        };
        self.change(clock, &String::from_utf16_lossy(&units), true);
    }

    /// A whole text comes at once.
    pub fn insert(&mut self, clock: f64, words: &str) {
        self.typing = false;
        self.change(clock, words, false);
    }

    /// A key that does something in a text. False when it does not.
    pub fn key(&mut self, clock: f64, combo: &str, lines: bool) -> bool {
        let Look { text, start, end } = self.now.clone();
        let size = text.size();
        let line = |at: usize| cut(&text, 0, at).rplace("\n").map_or(0, |n| n + 1);
        match combo {
            "backspace" | "delete" => {
                if start == end {
                    let letters: Vec<char> = text.chars().collect();
                    if combo == "delete" {
                        self.now.end = (end + 1).min(size);
                    } else {
                        self.now.start = start.saturating_sub(1);
                        while self.how.whole
                            && self.now.start > 0
                            && is_mark(letters[self.now.start])
                        {
                            self.now.start -= 1;
                        }
                    }
                }
                if self.now.start != self.now.end {
                    let before = Look { text, start, end };
                    let changes = self.old.len();
                    self.typing = false;
                    self.change(clock, "", false);
                    if let Some(old) = self.old.get_mut(changes) {
                        *old = before;
                    }
                }
            }
            "ctrl+z" | "ctrl+y" | "ctrl+shift+z" => {
                self.typing = false;
                let back = combo == "ctrl+z";
                let (from, to) = if back {
                    (&mut self.old, &mut self.new)
                } else {
                    (&mut self.new, &mut self.old)
                };
                if self.how.back != "none"
                    && let Some(look) = from.pop()
                {
                    to.push(self.now.clone());
                    self.shows(clock, look);
                }
            }
            "ctrl+a" => self.select(clock, 0, size),
            "ctrl+end" => self.select(clock, size, size),
            "ctrl+home" => self.select(clock, 0, 0),
            "home" => self.select(clock, line(start), line(start)),
            "end" => {
                let rest = text.tail(end as isize).place("\n");
                let at = rest.map_or(size, |n| end + n);
                self.select(clock, at, at);
            }
            "left" => {
                let at = if start < end {
                    start
                } else {
                    start.saturating_sub(1)
                };
                self.select(clock, at, at);
            }
            "right" => {
                let at = if start < end { end } else { end + 1 };
                self.select(clock, at, at);
            }
            "enter" | "shift+enter" => {
                if lines {
                    self.change(clock, "\n", true);
                }
            }
            _ => return false,
        }
        true
    }

    /// What somebody sees who looks at it now.
    fn look(&self, clock: f64) -> &Look {
        let mut seen = self.seen.iter().rev();
        let there = seen.find(|one| one.0 <= clock - self.how.late || self.how.late <= 0.0);
        there.map_or(&self.now, |one| &one.1)
    }

    pub fn shown(&self, clock: f64) -> &str {
        &self.look(clock).text
    }

    fn choose(&mut self, clock: f64, first: At, last: At) -> Seen<bool> {
        match &*self.how.chooses {
            "no" => return Ok(false),
            "fault" => return Err(Unseen::new("no answer")),
            _ => {}
        }
        let text = self.now.text.clone();
        let spot = |(words, nth): At| {
            let (mut from, mut found) = (0, None);
            for _ in 0..=nth {
                let at = from + text[from..].find(words)?;
                from = at + words.len();
                found = Some((at, from));
            }
            found
        };
        let (Some((begin, _)), Some((_, until))) = (spot(first), spot(last)) else {
            return Ok(false);
        };
        let count = |at: usize| text[..at].chars().count();
        let wrong = usize::from(self.how.chooses == "wrong");
        self.select(clock, count(begin) + wrong, count(until) + wrong);
        Ok(true)
    }
}

/// Whether somebody can type into this control.
fn takes(row: &Row) -> bool {
    [EDIT, COMBO, DOC].contains(&row.kind) && row.enabled && !row.readonly && !row.sealed
}

impl Win {
    /// The fields of its page that behave in a way of their own.
    pub fn editors(&mut self) {
        self.editing.clear();
        for (title, how) in &self.page.editors {
            if let Some(row) = self.page.rows.iter_mut().find(|row| row.title == *title) {
                let one = Editing::new(how.clone(), row.value());
                row.value = Some(one.text().to_owned());
                self.editing.insert(title.clone(), one);
            }
        }
    }

    /// The field with the cursor, when it is one of those that take something from the keyboard.
    pub fn editor(&mut self) -> Option<&mut Editing> {
        if self.bar.is_some() {
            return None;
        }
        let row = &self.page.rows[self.focused()?];
        if takes(row) {
            self.editing.get_mut(&row.title)
        } else {
            None
        }
    }

    /// Its text has changed: the control says so as well.
    pub fn edited(&mut self) {
        let Some(n) = self.focused() else { return };
        let row = &mut self.page.rows[n];
        if let Some(one) = self.editing.get(&row.title) {
            row.value = Some(one.text().to_owned());
        }
    }

    /// Whether the field with the cursor has several lines.
    pub fn several(&self) -> bool {
        self.focused().is_some_and(|n| {
            let row = &self.page.rows[n];
            row.kind == DOC
                || row.value().contains('\n')
                || self
                    .editing
                    .get(&row.title)
                    .is_some_and(|one| one.how.lines)
        })
    }

    pub fn caret(&self, clock: f64, size: Option<usize>) -> Caret {
        let (look, name, mute, lines) = if let Some(bar) = &self.bar {
            let name = "Address and search bar".to_owned();
            (self.plain(bar), name, false, false)
        } else {
            let Some(row) = self.focused().map(|n| &self.page.rows[n]) else {
                return Caret::Nowhere;
            };
            if row.sealed {
                return Caret::Secret;
            }
            // A web page is to be read
            if !takes(row) || row.kind == DOC && self.told.cls == "Chrome_WidgetWin_1" {
                return Caret::Nowhere;
            }
            let (look, mute) = match self.editing.get(&row.title) {
                Some(one) => (one.look(clock).clone(), one.how.mute),
                None => (self.plain(row.value()), false),
            };
            let lines = self.several() || look.text.contains('\n');
            (look, row.title.clone(), mute, lines)
        };
        let Look { text, start, end } = look;
        if mute {
            return Caret::In(Spot {
                text,
                lines,
                name,
                ..Spot::default()
            });
        }
        let from = size.map_or(0, |size| start.saturating_sub(size));
        Caret::In(Spot {
            before: Some(cut(&text, from, start).to_owned()),
            chosen: cut(&text, start, end).to_owned(),
            after: cut(&text, end, end + 1).to_owned(),
            text: if size.is_none() { text } else { String::new() },
            lines,
            name,
        })
    }

    /// The same for a field without a way of its own.
    fn plain(&self, text: &str) -> Look {
        let size = text.size();
        let (start, end) = self.chosen.unwrap_or((size, size));
        Look {
            text: text.into(),
            start: start.min(size),
            end: end.min(size),
        }
    }

    pub fn choose_words(&mut self, clock: f64, first: At, last: At) -> Seen<bool> {
        match self.editor() {
            Some(one) => one.choose(clock, first, last),
            None => Ok(false),
        }
    }
}
