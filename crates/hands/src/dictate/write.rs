//! Writing phrases at the cursor, also while they are still being said.

use super::{BACKSPACE, NEAR, Writer, plain, stamp};
use crate::{
    Done, Outcome,
    input::{CTRL, END},
    unexpected,
    world::Spot,
};
use serde_json::Value;
use xenode_mind::{
    window::Window,
    writing::{gap, steady, written},
};
use xenode_py::{Kind, Str, difflib::Matcher, re, text::is_mark};

/// Seconds without a word from the ear, in the middle of a phrase. Then what stands there is all.
const SILENT: f64 = 15.0;

/// What is made of the words.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum How {
    /// Sentences.
    #[default]
    Heard,
    /// They are written as they were said.
    Typed,
    /// They are letters that somebody has spelled.
    Spelled,
    /// They go on with a word.
    Glue,
}

/// What is to be written at the cursor. Without words it is only looked whether that is possible.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Text {
    pub text: Vec<String>,
    pub how: How,
    /// Click into the message box first, when the cursor is nowhere.
    pub look: bool,
    /// With a capital if the selected word has one, and without a full stop if it has none.
    pub like: bool,
    /// Go to the end of the text first.
    pub end: bool,
    /// The field to go to first, in the user's words.
    pub place: String,
    /// The words come one after the other, while they are being said.
    pub live: bool,
    /// Into what was opened for it just now.
    pub opened: bool,
}

impl Text {
    pub fn from(order: &Value) -> Text {
        let is = |name: &str| order[name] == true;
        let word = |name: &str| order[name].as_str().unwrap_or("");
        Text {
            text: match &order["text"] {
                Value::String(one) => vec![one.clone()],
                Value::Array(all) => all
                    .iter()
                    .filter_map(|one| Some(one.as_str()?.to_owned()))
                    .collect(),
                _ => vec![],
            },
            how: match word("how") {
                "typed" => How::Typed,
                "spelled" => How::Spelled,
                "glue" => How::Glue,
                _ => How::Heard,
            },
            look: is("look"),
            like: is("like"),
            end: is("end"),
            place: word("place").to_owned(),
            live: is("live"),
            opened: is("opened"),
        }
    }
}

/// The first letter is a big one.
fn big(text: &str) -> bool {
    text.first().is_some_and(|one| one.is_upper())
}

fn raised(text: &str) -> String {
    text.head(1).up() + text.tail(1)
}

/// In the middle of a text: no full stop before a small letter, and a space at the end.
fn joined(out: &str, after: &str) -> String {
    let out = match out.strip_suffix('.') {
        Some(rest) if after.is_lower() => rest,
        _ => out,
    };
    out.rstrip(" ").to_owned() + " "
}

fn one_line(text: &str) -> String {
    re!(r"\s*\n\s*").sub(" ", text)
}

fn text(letters: &[char]) -> String {
    letters.iter().collect()
}

/// What stands before the place where something is written.
fn left(was: &Spot) -> &str {
    was.before.as_deref().unwrap_or(&was.text)
}

/// This stands right before the cursor. Some apps make other quotation marks and blanks.
fn stands(now: &Spot, words: &str) -> bool {
    let before = now.before.as_deref();
    before.is_some_and(|before| plain(before).ends_with(&plain(words)))
}

/// Something goes on right behind the cursor.
fn goes_on(was: &Spot) -> bool {
    was.after.first().is_some_and(|one| one.is_alnum())
}

impl Writer {
    /// Write a phrase while it is still being said. The ear may take a word back: then it is changed here as well. In the end exactly the same
    /// stands there as if it had been written at once. Gives what was written.
    fn follow(&mut self, win: &Window, was: &Spot, how: How) -> Done<String> {
        let newline = Writer::newline(win);
        let wanted = |writer: &Writer, phrase: &str| {
            if phrase.is_empty() {
                return String::new();
            }
            let out = written(phrase, left(was), &writer.names, how == How::Typed);
            if was.lines { out } else { one_line(&out) }
        };
        let (mut typed, mut heard) = (Vec::<char>::new(), String::new());
        let mut last = self.body().now();
        loop {
            self.body().check()?;
            let told = self.body().line.message("words");
            let (paused, finished) = match told {
                Some(told) => {
                    told["text"].as_str().unwrap_or("").clone_into(&mut heard);
                    (told["paused"] == true, told["final"] == true)
                }
                None if self.body().now() - last < SILENT => {
                    self.body().sleep(0.015);
                    continue;
                }
                None => (false, true),
            };
            last = self.body().now();
            if was.before.is_none() && !finished {
                continue; // what stands in this field cannot be read, so nothing could be put right
            }
            let phrase = if finished {
                heard.clone()
            } else {
                steady(&heard, paused)
            };
            let mut out = wanted(self, &phrase);
            if finished && !out.is_empty() && goes_on(was) {
                out = joined(&out, &was.after);
            }
            let out: Vec<char> = out.chars().collect();
            let mut same = typed.iter().zip(&out).take_while(|(a, b)| a == b).count();
            let signs = |at: usize| {
                let mark = |text: &[char]| text.get(at).is_some_and(|one| is_mark(*one));
                mark(&typed) || mark(&out)
            };
            while same > 0 && signs(same) {
                same -= 1; // a letter and the sign on it belong together, as in Tamil or Hindi
            }
            if !finished && same == out.len() {
                continue; // nothing new, only the last word is open again
            }
            if same < typed.len() {
                let whole = text(&typed);
                let near = Some(typed.len() + 40);
                let now = self.settled(win, near, |now| stands(now, &whole))?;
                if !now.is_some_and(|now| stands(&now, &whole)) {
                    if !finished {
                        continue; // the app has changed it. It is not touched
                    }
                    if out.is_empty() {
                        return unexpected(
                            "I could not take back what I had begun to write. Please have a look",
                        );
                    }
                    return Ok(text(&out));
                }
                self.tap(win, &[BACKSPACE], typed.len() - same)?;
                if !whole.is_ascii() {
                    same = self.left_of(win, &typed, same)?;
                }
            }
            if same < out.len() {
                self.hands.put(win, &text(&out[same..]), newline)?;
            }
            typed = out;
            if finished {
                return Ok(text(&typed));
            }
        }
    }

    /// Some fields take away a whole letter with its signs at once. So much of what was typed is still there.
    fn left_of(&mut self, win: &Window, typed: &[char], same: usize) -> Done<usize> {
        let end = |many: usize| text(&typed[many.saturating_sub(40)..many]);
        if same == 0 {
            return Ok(same);
        }
        let left = end(same);
        let near = Some(typed.len() + 40);
        let now = self.settled(win, near, |now| stands(now, &left))?;
        let Some(now) = now.filter(|now| now.before.is_some() && !stands(now, &left)) else {
            return Ok(same);
        };
        let keep = (1..=same).rev().find(|n| stands(&now, &end(*n)));
        let keep = keep.unwrap_or(0);
        Ok(if same - keep < 12 { keep } else { same })
    }

    /// Write phrases at the cursor.
    pub(super) fn dictate(&mut self, order: &Text) -> Done<Outcome> {
        let mut win = if order.opened {
            self.opened()?
        } else {
            self.hands.front()?
        };
        if !order.place.is_empty() {
            win = self.go_to(win, &order.place)?;
        } else if order.look {
            win = self.go_to_field(win)?;
        }
        let mut was = self.spot(&win, Some(NEAR))?;
        if order.end && !order.text.is_empty() && was.before.is_some() && was.chosen.is_empty() {
            self.tap(&win, &[CTRL, END], 1)?;
            was = self.spot(&win, Some(NEAR))?;
        }
        let (mut out, how) = (String::new(), order.how);
        for phrase in &order.text {
            let there = format!("{}{out}", left(&was));
            if matches!(how, How::Spelled | How::Glue) {
                let phrase = if order.like && big(&was.chosen) {
                    raised(phrase)
                } else {
                    phrase.clone()
                };
                if how == How::Spelled {
                    out += gap(&there, &phrase);
                }
                out += &phrase;
                continue;
            }
            let mut phrase = written(phrase, &there, &self.names, how == How::Typed);
            if order.like && out.is_empty() && !was.chosen.is_empty() {
                // Said again: it stands in the same place
                if phrase.ends_with('.') && !was.chosen.ends_with('.') {
                    phrase.pop();
                }
                if big(&was.chosen) {
                    phrase = raised(&phrase);
                }
            }
            out += &phrase;
        }
        if out.contains('\n') && !was.lines {
            if out.bare().is_empty() {
                return self.refuse("one_line", "this field has only one line");
            }
            out = one_line(&out);
        }
        if order.live {
            self.body().step("write");
            out = self.follow(&win, &was, how)?;
        } else if goes_on(&was) && !out.is_empty() && how != How::Glue {
            out = joined(&out, &was.after);
        }
        if out.is_empty() {
            return Ok(Outcome::done("Ready.").with("empty", true));
        }
        if !order.live {
            self.body().step("write");
            self.hands.put(&win, &out, Writer::newline(&win))?;
        }
        let (good, got) = self.arrived(&win, &was, &out)?;
        self.verified(good);
        if !good {
            return Ok(Outcome::new(
                "unverified",
                "I wrote it, but I could not check it. Please have a look.",
            ));
        }
        let done = Outcome::done("Written.").with("big", order.like && big(&was.chosen));
        Ok(if got.is_empty() {
            done
        } else {
            done.with("n", got.size()).with("sum", stamp(&got))
        })
    }

    /// Whether it stands there now, and what of it. "" when the field does not tell where the cursor is.
    fn arrived(&self, win: &Window, was: &Spot, out: &str) -> Done<(bool, String)> {
        let Some(old) = &was.before else {
            let want = crate::steps::plain(&plain(out));
            let has = |now: &Spot| crate::steps::plain(&plain(&now.text)).contains(&want);
            let now = self.settled(win, None, has)?;
            return Ok((now.as_ref().is_some_and(has), String::new()));
        };
        let size = NEAR.max(2 * out.size());
        let now = self.settled(win, Some(size), |now| stands(now, out))?;
        let before = now.and_then(|now| now.before).unwrap_or_default();
        let mut got = before.tail(-(out.size() as isize)).to_owned();
        if plain(&got) != plain(out) {
            // The app has changed something on the way, such as a list or a misspelled word
            let anchor = old.tail(-40);
            let at = before.rfind(anchor);
            got = at.map_or(String::new(), |at| before[at + anchor.len()..].to_owned());
        }
        let good = Matcher::exact(&plain(out), &plain(&got)).ratio() > 0.85;
        Ok((good, got))
    }
}
