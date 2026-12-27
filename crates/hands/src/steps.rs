//! The hands for the steps of a task: write a note, add to it, type, press a shortcut. Nothing here asks a model or takes a picture.

use crate::{
    Body, Done, Halt, Outcome,
    input::{self, CTRL, END, ENTER, SHIFT, TAB},
    unexpected,
};
use serde_json::{Value, json};
use std::collections::HashSet;
use xenode_mind::window::Window;
use xenode_py::{Str, difflib::Matcher, re};
use xenode_screen::windows::AI_CHATS;

/// Seconds for each letter. Some editors mix the letters up when they come faster.
const LETTER: f64 = 0.006;
/// For programs that take one key after the other, each time they paint.
const SLOWER: f64 = 0.01;
/// For the windows of Edge, Chrome, WhatsApp and Teams, which keep up with any speed.
const QUICK: f64 = 0.0005;
const QUICK_CLASS: &str = "Chrome_WidgetWin_1";
const NOTEPAD: &str = "notepad.exe";
/// Where a text of several lines is written.
const PAGE: &str = "AXTextArea";

/// Text as it is compared: editors differ in line ends and blanks at line ends.
pub fn plain(text: &str) -> String {
    let text = re!(r"\r\n?|\v|\u2028").sub("\n", text);
    let lines: Vec<&str> = text.split('\n').map(Str::rbare).collect();
    lines.join("\n").bare().to_owned()
}

/// Where a note is, so that it can be found again.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Note {
    pub hwnd: isize,
    /// How it begins.
    pub start: String,
}

impl Note {
    pub fn told(&self) -> Value {
        json!({"hwnd": self.hwnd as i64, "start": self.start})
    }

    pub fn from(value: &Value) -> Option<Note> {
        Some(Note {
            hwnd: value.get("hwnd")?.as_i64()? as isize,
            start: value.get("start")?.as_str()?.to_owned(),
        })
    }
}

/// The hands, and what they know about where they are.
#[derive(Clone)]
pub struct Hands {
    pub body: Body,
    /// The window that was in front when the user began.
    pub focus: isize,
    /// Chats with an AI that the user has named.
    pub named: HashSet<String>,
    /// The window that is worked in. A key goes only there.
    pub expected: isize,
    /// There is no field that Windows knows: then the letters come from the keys of the keyboard.
    pub keys: bool,
}

impl Hands {
    pub fn new(body: Body, focus: isize) -> Hands {
        Hands {
            body,
            focus,
            named: HashSet::new(),
            expected: 0,
            keys: false,
        }
    }

    /// This window is in front, and from now on it is the one that is worked in. These are the own words of the user, so a page for signing in is
    /// open to them.
    pub fn guard(&mut self, hwnd: isize) -> Done<()> {
        self.body.guard(hwnd, true)?;
        self.expected = hwnd;
        Ok(())
    }

    /// A key with another one held.
    pub fn chord(&self, held: u16, code: u16) -> Done<()> {
        self.body.check()?;
        if self.expected != 0 {
            self.body.guard(self.expected, true)?;
        }
        self.body.send(&input::shortcut(&[held, code]))?;
        Ok(())
    }

    // ---- typing

    /// (what kind of field, what stands in it) where typing would go.
    pub fn field(&self, win: &Window) -> Option<(&'static str, String)> {
        self.body.world.focused_text(win).ok().flatten()
    }

    /// Type fast, but look before every letter: never into another window. `newline`: the keys for the end of a line.
    pub fn write(&self, text: &str, newline: &[u16]) -> Done<()> {
        let (body, world) = (&self.body, &self.body.world);
        let quick = world
            .info(self.expected)
            .is_some_and(|w| w.cls == QUICK_CLASS);
        let mut rest = if quick { QUICK } else { LETTER };
        let caps = self.keys && world.caps_lock();
        if self.keys {
            rest = rest.max(SLOWER);
        }
        for one in text.chars() {
            let events = if self.keys {
                input::stroke(one, newline, world.key_of(one, self.expected), caps)
            } else {
                input::letter(one, newline)
            };
            body.check()?;
            if world.front() != self.expected || world.shut_out() {
                return unexpected("the window in front changed while I was typing, so I stopped");
            }
            body.send(&events)?;
            let due = body.now() + rest;
            loop {
                let left = due - body.now();
                if left <= 0.0 {
                    break;
                }
                body.sleep(if left < 0.002 { 0.0 } else { 0.001 });
            }
        }
        Ok(())
    }

    /// A whole text at once where the editor allows it, else letter by letter.
    pub fn put(&mut self, win: &Window, text: &str, newline: &[u16]) -> Done<()> {
        self.guard(win.hwnd)?;
        if self.body.line.stopped() {
            return Err(Halt::Stopped);
        }
        if !self.body.world.insert(win, text) {
            self.write(text, newline)?;
        }
        Ok(())
    }

    /// The text of the field once it holds what was typed, or as it is after a moment.
    pub fn settle(&self, win: &Window, wanted: &str, seconds: f64) -> Done<String> {
        let (end, wanted) = (self.body.now() + seconds, plain(wanted));
        loop {
            let text = self.field(win).map_or(String::new(), |now| plain(&now.1));
            if text.contains(&wanted) || self.body.now() > end {
                return Ok(text);
            }
            self.body.check()?;
            self.body.sleep(0.08);
        }
    }

    /// The window to work in: the one that the user sees, not our own.
    pub fn front(&mut self) -> Done<Window> {
        let world = self.body.world.clone();
        let ours = |w: &Option<Window>| w.as_ref().is_none_or(|w| w.pid == self.body.own);
        let mut win = world.foreground();
        if self.focus != 0 && ours(&win) {
            self.body.focus(self.focus, 1.0)?;
            win = world.foreground();
        }
        let Some(win) = win.filter(|w| w.pid != self.body.own) else {
            return unexpected("no window is in front");
        };
        if AI_CHATS.contains(&&*win.exe) && !self.named.contains(&win.exe) {
            return unexpected(format!(
                "{} is in front. Name it if you want me to use it",
                win.app()
            ));
        }
        self.guard(win.hwnd)?;
        Ok(win)
    }

    // ---- Notepad

    /// True once an empty page of this Notepad has the cursor.
    fn blank(&self, hwnd: isize, seconds: f64) -> Done<bool> {
        let end = self.body.now() + seconds;
        loop {
            self.body.check()?;
            let front = self.body.world.foreground().filter(|w| w.hwnd == hwnd);
            if let Some((PAGE, text)) = front.and_then(|w| self.field(&w)) {
                return Ok(text.bare().is_empty()); // what is written on it stays: no use in waiting
            }
            if self.body.now() > end {
                return Ok(false);
            }
            self.body.sleep(0.06);
        }
    }

    /// An empty page of Notepad with the cursor in it. The user's own notes are never typed into.
    pub fn page(&mut self) -> Done<Window> {
        let world = self.body.world.clone();
        let mut win = world
            .foreground()
            .filter(|w| w.exe == NOTEPAD)
            .or_else(|| world.last_used(&world.windows_of(NOTEPAD)));
        for fresh in [false, true] {
            if fresh || win.is_none() {
                let before = world.top_windows().iter().map(|w| w.hwnd).collect();
                self.body.step("open \"notepad\"");
                self.body.open(NOTEPAD, "");
                let seconds = if fresh { 6.0 } else { 10.0 };
                win = self.body.wait_window(NOTEPAD, seconds, &before);
            }
            let Some(one) = &win else { break };
            if !self.body.focus(one.hwnd, 2.5)? {
                return unexpected("Notepad would not come to the front");
            }
            self.guard(one.hwnd)?;
            let now = || world.info(one.hwnd).unwrap_or_else(|| one.clone());
            if self.blank(one.hwnd, 0.8)? {
                return Ok(now());
            }
            if self.field(&now()).is_some() {
                self.body.step("press ctrl+n (new page)");
                self.chord(CTRL, b'N' as u16)?;
                if self.blank(one.hwnd, 1.5)? {
                    return Ok(now());
                }
            }
            // A message inside of Notepad blocks this window. It is the user's to answer: use a window of our own
        }
        unexpected("I could not get an empty Notepad page, so I typed nothing")
    }

    /// Write a note on an empty page of Notepad.
    pub fn note(&mut self, text: &str) -> Done<Outcome> {
        let text = plain(text);
        let win = self.page()?;
        self.guard(win.hwnd)?;
        self.body.step("write the note");
        self.put(&win, &text, &[ENTER])?;
        let now = self.settle(&win, &text, 2.5)?;
        Ok(self.written(&win, &text, &now, "The note is in Notepad."))
    }

    /// Whether the note stands there as it was meant.
    pub fn written(&self, win: &Window, text: &str, now: &str, good: &str) -> Outcome {
        let same = if now.contains(text) {
            1.0
        } else {
            let end = now.tail(-(text.size() as isize) - 200);
            Matcher::exact(text, end).ratio()
        };
        self.body.emit(
            "verify",
            [
                ("method", "Notepad text".into()),
                ("p", ((same * 100.0).round_ties_even() / 100.0).into()),
            ],
        );
        let note = Note {
            hwnd: win.hwnd,
            start: now.head(60).to_owned(),
        };
        let out = if same >= 0.97 {
            Outcome::done(good)
        } else if now.is_empty() {
            Outcome::new(
                "unverified",
                "I typed the note, but Notepad did not let me read it back.",
            )
        } else {
            Outcome::new(
                "unverified",
                "I typed the note, but it does not look right in Notepad. Please check it.",
            )
        };
        out.with("note", note.told())
    }

    /// Go on with the note that was written before. When it is gone, start a new one and say so.
    pub fn add(&mut self, text: &str, note: &Note) -> Done<Outcome> {
        let world = self.body.world.clone();
        let there = note.hwnd != 0 && world.state(note.hwnd).exists;
        let win = there.then(|| world.info(note.hwnd)).flatten();
        let mut found = None;
        if let Some(win) = win.filter(|w| w.exe == NOTEPAD)
            && self.body.focus(win.hwnd, 2.5)?
        {
            self.guard(win.hwnd)?;
            for _ in 0..10 {
                let now = world.info(win.hwnd).and_then(|w| self.field(&w));
                if let Some((PAGE, text)) = now
                    && !note.start.is_empty()
                    && plain(&text).starts_with(&note.start)
                {
                    found = Some((win.clone(), plain(&text)));
                    break;
                }
                self.body.step("press ctrl+tab (next page)");
                self.chord(CTRL, TAB)?;
                self.body.sleep(0.2);
            }
        }
        let Some((win, old)) = found else {
            let mut out = self.note(text)?;
            if out.is("done") {
                out.summary = "The earlier note is closed, so I started a new one.".into();
            }
            return Ok(out);
        };
        let mark = re!(r"\s*(?:[•\-*] |\d+[.)] )");
        let mut text = plain(text);
        let last = old.rsplit('\n').next().unwrap_or("");
        if let Some(bullet) = mark.matches(last) {
            let line = |(n, line): (usize, &str)| {
                if mark.starts(line) {
                    line.to_owned()
                } else {
                    next_mark(&bullet[0], n + 1) + line
                }
            };
            text = text
                .split('\n')
                .enumerate()
                .map(line)
                .collect::<Vec<_>>()
                .join("\n");
        }
        self.guard(win.hwnd)?;
        self.chord(CTRL, END)?;
        self.body.step("write into the note");
        let end = self.field(&win).map_or(String::new(), |now| now.1);
        let gap = if re!(r"[\r\n]\s*$").has(&end) {
            ""
        } else {
            "\n"
        };
        self.put(&win, &format!("{gap}{text}"), &[ENTER])?;
        let now = self.settle(&win, &text, 2.5)?;
        Ok(self.written(&win, &text, &now, "Added to the note."))
    }

    // ---- anywhere

    /// Press keys as in “ctrl+shift+t” or “down x5”.
    pub fn press(&mut self, keys: &str) -> Done<Outcome> {
        let win = self.front()?;
        let (combo, _, times) = keys.partition(" x");
        let names: Vec<&str> = combo.split('+').collect();
        let codes: Option<Vec<u16>> = names.iter().map(|name| input::code_of(name)).collect();
        let Some(codes) = codes else {
            return Err(Halt::Fault("there is no such key".into()));
        };
        self.body.step(&format!("press {keys}"));
        self.guard(win.hwnd)?;
        for turn in 0..times.parse::<u32>().unwrap_or(1) {
            self.body.check()?;
            if turn > 0 {
                self.body.sleep(0.03);
                if self.body.world.front() != self.expected {
                    return unexpected("the window in front changed, so I stopped");
                }
            }
            self.body.send(&input::chord(&codes))?;
        }
        let names: Vec<String> = names.iter().map(|name| name.title()).collect();
        let often = if times.is_empty() {
            String::new()
        } else {
            format!(" {times} times")
        };
        Ok(Outcome::done(format!(
            "Pressed {}{often}.",
            names.join("+")
        )))
    }
}

/// The keys for the end of a line in a chat, where Enter alone would send the message.
pub const IN_CHATS: &[u16] = &[SHIFT, ENTER];

/// “3. ” -> “4. ”, and “• ” stays as it is.
fn next_mark(mark: &str, n: usize) -> String {
    re!(r"(\s*)(\d+)([.)] )")
        .matches(mark)
        .map_or(mark.to_owned(), |m| {
            let number: usize = m[2].parse().unwrap_or(0);
            format!("{}{}{}", &m[1], number + n, &m[3])
        })
}
