//! Text by voice: writing at the cursor what was heard, and changing words that already stand in a field.
//!
//! Everything happens on this PC. What is written or read here is in no report, no log and no question to a model: a result says how it went,
//! never what the text is.

mod change;
mod write;

pub use change::Change;
pub use write::{How, Text};

use crate::{
    Body, Done, Outcome,
    input::{self, ENTER, SHIFT},
    named::{self, Pick, Wish},
    steps::{Hands, plain as lines_plain},
    unexpected,
    world::{Caret, Spot},
};
use serde_json::Value;
use sha2::{Digest, Sha256};
use std::collections::HashSet;
use xenode_mind::{
    names::{self, Hit},
    rows::{DOC, EDIT, Row},
    window::{Area, Window},
};
use xenode_py::{Str, re};
use xenode_screen::caret::LIMIT;

/// Seconds until a field shows what was typed.
const PATIENCE: f64 = 1.5;
/// Seconds until something that was opened has a page to write on.
const OPENS: f64 = 5.0;
/// So many letters before the cursor are read when nobody needs all of them.
const NEAR: usize = 400;
/// Enter is a new line there. Elsewhere it may send.
const PAGES: &[&str] = &["notepad.exe", "winword.exe", "wordpad.exe", "soffice.bin"];
const BROWSERS: &[&str] = &["msedge.exe", "chrome.exe", "firefox.exe", "brave.exe"];
const BACKSPACE: u16 = 0x08;

/// A field for looking something up is no place for a text.
fn seeks(name: &str) -> bool {
    re!(r"\b(?:search|find|filter|address|url|go to)\b", "i").has(name)
}

/// To know a phrase again without keeping or reporting it.
pub fn stamp(text: &str) -> String {
    let whole = format!("{:x}", Sha256::digest(text.as_bytes()));
    whole[..16].to_owned()
}

/// Quotation marks and blanks of one kind: some apps make others of them.
pub fn plain(text: &str) -> String {
    text.replace(['’', '‘'], "'")
        .replace(['“', '”'], "\"")
        .replace('\u{a0}', " ")
}

pub fn equal(one: &str, other: &str) -> bool {
    let flat = |text: &str| lines_plain(&plain(text)).casefold();
    flat(one) == flat(other)
}

/// The hands that write.
pub struct Writer {
    hands: Hands,
    /// The user's own words: their first letter stays as it is.
    names: Vec<String>,
    /// Why it was not done, for whoever has ordered it.
    reason: &'static str,
}

/// Carry out one order of the desk: "dictate" or "edit". `names`: the user's own words.
pub fn run(body: &Body, focus: isize, names: Vec<String>, kind: &str, order: &Value) -> Outcome {
    let mut writer = Writer {
        hands: Hands::new(body.clone(), focus),
        names,
        reason: "",
    };
    let out = body.run(|| match kind {
        "edit" => writer.edit(&Change::from(order)),
        _ => writer.dictate(&Text::from(order)),
    });
    if out.is("failed") && !out.more.contains_key("reason") {
        out.with("reason", writer.reason)
    } else {
        out
    }
}

impl Writer {
    fn body(&self) -> &Body {
        &self.hands.body
    }

    fn refuse<T>(&mut self, reason: &'static str, why: impl Into<String>) -> Done<T> {
        self.reason = reason;
        unexpected(why)
    }

    /// Press keys together, so many times, and look before each time.
    fn tap(&mut self, win: &Window, codes: &[u16], times: usize) -> Done<()> {
        self.hands.guard(win.hwnd)?;
        let body = self.body();
        for _ in 0..times {
            body.check()?;
            if body.world.front() != win.hwnd {
                return unexpected("the window in front changed, so I stopped");
            }
            body.send(&input::chord(codes))?;
            body.sleep(0.004);
        }
        Ok(())
    }

    /// The keys for the end of a line in this window.
    fn newline(win: &Window) -> &'static [u16] {
        if PAGES.contains(&&*win.exe) {
            &[ENTER]
        } else {
            &[SHIFT, ENTER]
        }
    }

    // ---- the field

    /// The field with the cursor. `size`: so many letters before the cursor. None: all of the text.
    fn see(&self, win: &Window, size: Option<usize>) -> Caret {
        self.body().world.caret(win, size).unwrap_or_default()
    }

    /// The same. Without a field, or in one for a password, this step ends.
    fn spot(&mut self, win: &Window, size: Option<usize>) -> Done<Spot> {
        match self.see(win, size) {
            Caret::In(spot) => Ok(spot),
            Caret::Secret => self.refuse(
                "secret",
                "that is a password field. Say “my password is” and the password, and I write it there",
            ),
            Caret::Nowhere => self.refuse(
                "no_field",
                "the cursor is not in a text field. Say “click” and its name",
            ),
        }
    }

    /// The field once it is as wanted, or as it is after a moment.
    fn settled(
        &self,
        win: &Window,
        size: Option<usize>,
        good: impl Fn(&Spot) -> bool,
    ) -> Done<Option<Spot>> {
        let body = self.body();
        let end = body.now() + PATIENCE;
        loop {
            let now = match self.see(win, size) {
                Caret::In(spot) => Some(spot),
                _ => None,
            };
            if now.as_ref().is_some_and(&good) || body.now() > end {
                return Ok(now);
            }
            body.check()?;
            body.sleep(0.04);
        }
    }

    /// The cursor is in the address bar, and not on the page.
    fn in_address(&self, win: &Window) -> bool {
        self.body().world.address(win, true).is_some()
    }

    fn click(&self, name: &str, wait: f64, pick: Pick, more: &[i32]) -> Done<bool> {
        let named = HashSet::new();
        let wish = Wish {
            wait,
            pick: Some(pick),
            more,
            ..Wish::new(name, &named)
        };
        Ok(named::click(self.body(), &wish)?.is_some())
    }

    /// Like a person who clicks into the message box first, when there is only one.
    fn go_to_field(&mut self, win: Window) -> Done<Window> {
        let nothing = re!(r"(?:new tab|about:blank|untitled)", "i");
        let on_page =
            ["msedge.exe", "chrome.exe"].contains(&&*win.exe) && !nothing.starts(&win.title);
        let there = self.see(&win, Some(NEAR)) != Caret::Nowhere;
        if there && !(on_page && self.in_address(&win)) {
            return Ok(win);
        }
        self.click("the text box", 0.6, &names::writing_place, &[])?;
        let win = self.hands.front()?;
        self.settled(&win, Some(NEAR), |_| true)?;
        Ok(win)
    }

    /// Click into the field that the user named, such as “my note”. Else into the only one there is, when it is just called that.
    fn go_to(&mut self, win: Window, place: &str) -> Done<Window> {
        let words = re!(r"^(?:my|the|this) ").sub("", &names::norm(place));
        let browser = BROWSERS.contains(&&*win.exe);
        if re!(r"(?:note|document|text|page|file|editor|letter|message)s?").is(&words)
            && let Caret::In(now) = self.see(&win, Some(NEAR))
            && !seeks(&now.name)
            && !(browser && self.in_address(&win))
        {
            return Ok(win); // no name, only what everybody calls it, and the cursor is in one
        }
        let pick = |rows: &[Row], _: Area| -> Option<Hit> {
            let field = |(_, row): &(usize, &Row)| {
                row.is(&[EDIT, DOC]) && row.enabled && !seeks(&row.title)
            };
            let fields: Vec<(usize, &Row)> = rows.iter().enumerate().filter(field).collect();
            let of = |fits: &dyn Fn(&str) -> bool| -> Vec<(usize, &Row)> {
                let some = fields.iter().filter(|(_, row)| fits(&row.title));
                some.copied().collect()
            };
            let mut named = of(&|title| names::norm(title).contains(&words));
            if named.is_empty() {
                named = of(&|title| names::alike(&words, title, false) >= 0.86);
            }
            let any = re!(r"\b(?:note|document|text|page|file|editor|field|box|letter|message)s?$");
            let (at, row) = match (&named[..], &fields[..]) {
                ([one], _) => *one,
                (_, [one]) if any.has(&words) => *one,
                _ => return None,
            };
            Some(Hit {
                row: row.clone(),
                at,
                fit: 4.0,
                holder: None,
                rank: None,
            })
        };
        let more: &[i32] = if browser { &[] } else { &[DOC] }; // there the whole page is a document
        if !self.click(place, 1.0, &pick, more)? {
            let why = format!(
                "I can't tell which field is “{place}”. Say “click” and its name, then “start dictation”"
            );
            return self.refuse("no_field", why);
        }
        let win = self.hands.front()?;
        self.settled(&win, Some(NEAR), |_| true)?;
        Ok(win)
    }

    /// The window that was opened for this, once it has a page to write on. The user's own notes are never typed into.
    fn opened(&mut self) -> Done<Window> {
        let world = self.body().world.clone();
        let own = self.body().own;
        let end = self.body().now() + OPENS;
        loop {
            if let Some(win) = world.foreground().filter(|win| win.pid != own) {
                if win.exe == "notepad.exe" {
                    self.hands.expected = win.hwnd;
                    return self.hands.page();
                }
                if world.protected(Some(&win)).is_none()
                    && let Caret::In(now) = self.see(&win, Some(NEAR))
                    && now.lines
                    && !seeks(&now.name)
                {
                    return self.hands.front();
                }
            }
            if self.body().now() > end {
                return self.refuse("no_field", "there is no page to write on yet");
            }
            self.body().check()?;
            self.body().sleep(0.06);
        }
    }

    /// Whether it stands there as it was meant, for the log.
    fn verified(&self, good: bool) {
        let p = f64::from(u8::from(good));
        self.body()
            .emit("verify", [("method", "field text".into()), ("p", p.into())]);
    }
}
