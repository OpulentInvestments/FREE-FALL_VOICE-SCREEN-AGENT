//! Changing words that stand in the field already: choosing, replacing, deleting, and taking back.

use super::{BACKSPACE, LIMIT, Writer, equal, stamp};
use crate::{
    Done, Outcome,
    input::{CTRL, END, ENTER},
};
use serde_json::Value;
use xenode_mind::{
    window::Window,
    writing::{begins, ends, find, key},
};
use xenode_py::{Kind, Str, re};

/// A part of a text, from here to there, in bytes.
type Part = (usize, usize);

/// Which one is meant, when the words stand there several times.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Which {
    /// Nobody has said it.
    #[default]
    Unsaid,
    All,
    First,
    Last,
    /// 1 is the first one.
    Number(i64),
    /// Something that is no number.
    Unknown,
}

/// What is to be done with the words in the field.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Change {
    /// "undo", "redo", "all", "select", "range", "word", "phrase", "scratch", "replace", "delete"
    pub act: String,
    /// The words that are meant, else the selection.
    pub a: String,
    /// What comes instead of them, or where a range ends.
    pub b: String,
    pub which: Which,
    /// How long the phrase was that was written last, and how to know it again.
    pub n: usize,
    pub sum: String,
    /// With a capital if the selected word has one.
    pub like: bool,
}

impl Change {
    pub fn from(order: &Value) -> Change {
        let word = |name: &str| order[name].as_str().unwrap_or("").to_owned();
        Change {
            act: word("act"),
            a: word("a"),
            b: word("b"),
            which: match &order["which"] {
                Value::Null => Which::Unsaid,
                Value::Number(n) => Which::Number(n.as_i64().unwrap_or(0)),
                one => match one.as_str().unwrap_or("") {
                    "all" => Which::All,
                    "first" => Which::First,
                    "last" => Which::Last,
                    _ => Which::Unknown,
                },
            },
            n: order["n"].as_u64().unwrap_or(0) as usize,
            sum: word("sum"),
            like: order["like"] == true,
        }
    }
}

impl Writer {
    fn again(&mut self, win: &Window, act: &str, text: &str, reads: bool) -> Done<Outcome> {
        self.body().step(act);
        let key = if act == "undo" { b'Z' } else { b'Y' };
        self.tap(win, &[CTRL, key.into()], 1)?;
        if !reads && text.is_empty() {
            return Ok(Outcome::new(
                "unverified",
                "I tried it, but I can't read this field. Please have a look.",
            ));
        }
        let now = self.settled(win, None, |now| now.text != text)?;
        if now.is_some_and(|now| now.text == text) {
            return self.refuse("same", format!("there was nothing to {act}"));
        }
        Ok(Outcome::done("Done."))
    }

    /// Change what stands in the field.
    pub(super) fn edit(&mut self, order: &Change) -> Done<Outcome> {
        let act = &*order.act;
        let win = self.hands.front()?;
        let was = self.spot(&win, None)?;
        if matches!(act, "undo" | "redo") {
            return self.again(&win, act, &was.text, was.before.is_some());
        }
        let text = was.text;
        let before = was.before.filter(|before| text.starts_with(before));
        let Some(before) = before.filter(|_| text.size() < LIMIT) else {
            return self.refuse(
                "unreadable",
                "I can write here, but I can't change words in this field. Say “undo that” to take back the last ones",
            );
        };
        let (at, chosen) = (before.len(), &*was.chosen);
        let picked = (at, at + chosen.len());
        if act == "all" {
            self.tap(&win, &[CTRL, b'A'.into()], 1)?;
            return Ok(Outcome::done("Selected."));
        }
        let mut spans = self.meant(order, &text, &before, chosen)?;
        let many = spans.len();
        match order.which {
            Which::All => {}
            Which::Unsaid if many > 1 => {
                let out = Outcome::failed("These words stand there several times.");
                return Ok(out.with("reason", "many").with("count", many));
            }
            Which::Unsaid => {}
            which => {
                let at = match which {
                    Which::First => Some(0),
                    Which::Last => Some(many - 1),
                    Which::Number(n) if n > 0 => usize::try_from(n - 1).ok(),
                    Which::Number(0) => Some(many - 1),
                    _ => None,
                };
                let Some(one) = at.and_then(|at| spans.get(at).copied()) else {
                    return self.refuse("none", "there are not so many");
                };
                spans = vec![one];
            }
        }
        // It can lie beyond the end where the field and Windows count a last end of a line in two ways
        let rest = text.get(picked.1..).unwrap_or("");
        let at_end = rest.bare().is_empty();
        let (start, end) = spans[0];
        let near = !order.a.is_empty() && act != "range" && key(&text[start..end]) != key(&order.a);
        let told = |out: Outcome| if near { out.with("alike", true) } else { out };
        if matches!(act, "select" | "range" | "word" | "phrase") {
            self.pick(&win, &text, spans[0])?;
            return Ok(told(Outcome::done("Selected.").with("end", at_end)));
        }
        self.body().step("change the text");
        let new = self.changed(&win, order, &text, &spans, picked)?;
        let now = self.settled(&win, None, |now| equal(&now.text, &new))?;
        let good = now.as_ref().is_some_and(|now| equal(&now.text, &new));
        self.verified(good);
        if !good {
            return self.taken_back(&win, &text, now.is_some_and(|now| equal(&now.text, &text)));
        }
        if at_end && spans[spans.len() - 1].1 < text.rbare().len() {
            self.tap(&win, &[CTRL, END], 1)?; // writing goes on where it was
        }
        Ok(told(Outcome::done("Changed.")))
    }

    /// Put other words in the place of these parts, the last one first. Gives the text as it should be then. `picked`: what is selected.
    fn changed(
        &mut self,
        win: &Window,
        order: &Change,
        text: &str,
        spans: &[Part],
        picked: Part,
    ) -> Done<String> {
        let act = &*order.act;
        let other = if act == "replace" { &*order.b } else { "" };
        let mut new = text.to_owned();
        for (mut start, mut end) in spans.iter().rev().copied() {
            let mut words = other.to_owned();
            let big = text[start..end].first().is_some_and(|one| one.is_upper());
            if !words.is_empty() && big && (order.like || begins(&text[..start]) == Some(true)) {
                words = words.head(1).up() + words.tail(1);
            }
            if !order.a.is_empty() && words.is_empty() {
                // And the space beside it
                let next = text[end..].first();
                if text[..start].ends_with(' ') && !next.is_some_and(|one| one.is_alnum()) {
                    start -= 1;
                } else if next == Some(' ') {
                    end += 1;
                }
            }
            if act == "scratch" {
                self.tap(win, &[BACKSPACE], text[start..end].size())?;
            } else {
                if (start, end) != picked {
                    self.pick(win, text, (start, end))?;
                }
                if words.is_empty() {
                    self.tap(win, &[BACKSPACE], 1)?;
                } else {
                    self.hands.put(win, &words, &[ENTER])?;
                }
            }
            new.replace_range(start..end, &words);
        }
        Ok(new)
    }

    /// It is not as it should be. `untouched`: nothing has happened at all.
    fn taken_back(&mut self, win: &Window, text: &str, untouched: bool) -> Done<Outcome> {
        if untouched {
            return Ok(Outcome::failed("That did not work. The text is as it was."));
        }
        self.tap(win, &[CTRL, b'Z'.into()], 1)?;
        let now = self.settled(win, None, |now| equal(&now.text, text))?;
        Ok(Outcome::failed(
            if now.is_some_and(|now| equal(&now.text, text)) {
                "That went wrong, I took it back."
            } else {
                "That went wrong. Say “undo that” until the text is right again."
            },
        ))
    }

    /// The places in the text that an order is about.
    fn meant(&mut self, order: &Change, text: &str, before: &str, chosen: &str) -> Done<Vec<Part>> {
        let (act, at) = (&*order.act, before.len());
        let lost = "I can't find these words";
        if act == "range" {
            for (start, end) in find(text, &order.a) {
                if let Some((_, last)) = find(&text[end..], &order.b).first() {
                    return Ok(vec![(start, end + last)]);
                }
            }
            return self.refuse("none", lost);
        }
        if !order.a.is_empty() {
            let found = find(text, &order.a);
            return if found.is_empty() {
                self.refuse("none", lost)
            } else {
                Ok(found)
            };
        }
        if act == "word" {
            let word = re!(r"[^\W_]+(?:['’-][^\W_]+)*(?=[\W_]*$)").search(before);
            return match word {
                Some(word) => Ok(vec![(word.start(), word.end())]),
                None => self.refuse("none", "there is no word before the cursor"),
            };
        }
        if matches!(act, "scratch" | "phrase") || chosen.is_empty() && order.n > 0 {
            let last = before.tail(-(order.n as isize));
            if order.n > 0 && stamp(last) == order.sum {
                let words = if act == "phrase" { last.lbare() } else { last };
                return Ok(vec![(at - words.len(), at)]);
            }
            return self.refuse(
                "moved",
                "your last words have changed, or the cursor is somewhere else. So I left them",
            );
        }
        if chosen.is_empty() {
            return self.refuse("none", "I don't know which words. Select them first");
        }
        Ok(vec![(at, at + chosen.len())])
    }

    /// Select this part, and make sure that it is what is selected now.
    fn pick(&mut self, win: &Window, text: &str, (start, end): Part) -> Done<()> {
        self.body().check()?;
        let part = &text[start..end];
        let good = ends(text, start, end).is_some_and(|(first, last)| {
            let chosen = self.body().world.choose_words(win, first, last);
            chosen.unwrap_or(false)
        });
        let now = if good {
            self.settled(win, None, |now| equal(&now.chosen, part))?
        } else {
            None
        };
        let there = now.is_some_and(|now| {
            equal(&now.chosen, part) && now.before.as_deref() == Some(&text[..start])
        });
        if !there {
            let why = "I could not select these words, so I changed nothing";
            return self.refuse("select", why);
        }
        Ok(())
    }
}
