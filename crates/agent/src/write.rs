//! Texts: into a field, to where the cursor is, a choice in a list. What is written is read back.

use crate::{
    Eyes, Next, Secret, Step, end, on_if, put_in,
    words::{ANEW, DESTROYS, DIGITS, MAKES, PHONE, REWRITE, SEEKS, THERE},
};
use serde_json::{Map, Value};
use xenode_hands::{
    Done, Outcome,
    input::{CTRL, END, ENTER, ESCAPE},
    steps::{IN_CHATS, plain},
};
use xenode_lines::{
    listed::{FIELDS, Order, again, meant},
    proof::{choice, squeezed, wrong_length},
};
use xenode_mind::{
    rows::{CELL, DOC, MENU, OPTION, ROW, Row, TEXT, TREE, middle},
    styles, tongues,
    window::Window,
};
use xenode_py::{Re, Str, re, re::escape, unique};

/// What came of something that the user has read out. What it was is in none of it.
#[derive(Clone, Debug, Default)]
pub struct Said {
    /// "done", "blocked" or "failed"
    pub status: &'static str,
    /// Where it was put, or why not: "blind", "none", "size", …
    pub seen: String,
    /// How many letters it had.
    pub size: usize,
    /// The field.
    pub name: String,
    /// So many small fields, one for each digit.
    pub boxes: usize,
    pub want: Option<usize>,
    pub have: Option<usize>,
    pub summary: Option<String>,
}

impl Said {
    pub fn blocked(seen: &str, summary: &str) -> Said {
        Said {
            status: "blocked",
            seen: seen.into(),
            summary: Some(summary.into()),
            ..Said::default()
        }
    }

    pub fn told(&self) -> Map<String, Value> {
        let good = self.status == "done";
        let some = |one: Value| if good { one } else { Value::Null };
        xenode_hands::said([
            ("status", self.status.into()),
            ("seen", (&*self.seen).into()),
            ("size", some(self.size.into())),
            ("name", some((&*self.name).into())),
            ("boxes", some(self.boxes.into())),
            ("want", self.want.into()),
            ("have", self.have.into()),
            ("summary", self.summary.clone().into()),
        ])
    }
}

/// Whether a text ends in this way, as a pattern sees it.
fn ends(text: &str, long: bool) -> bool {
    if long {
        re!(r"\n$").has(text)
    } else {
        re!(r"\s$").has(text)
    }
}

impl Eyes {
    /// What has the keyboard: "field", "cell", "line" of a terminal, "button", "secret" or "", and its name.
    pub(crate) fn focused(&mut self, wait: f64) -> Done<(&'static str, String)> {
        let until = self.now() + wait;
        loop {
            self.check()?;
            let win = self.window()?;
            let (kind, name) = self.world().focus_name(&win).unwrap_or_default();
            if ["field", "line"].contains(&kind) || self.now() >= until {
                let name = if !name.is_empty() {
                    name
                } else if kind != "field" {
                    String::new()
                } else if self.cursor.is_empty() {
                    "a field".into()
                } else {
                    self.cursor.clone()
                };
                return Ok((kind, name));
            }
            self.sleep(0.06);
        }
    }

    // ---- into a field of the list

    /// They want Tanglish, and this is in Tamil letters: the model gets one chance to write it as they want it. It may stay when they have named
    /// Tamil now.
    fn other_letters(&mut self, text: &str) -> bool {
        if self.rewrote || !self.writes.ends_with(styles::LATIN) || !tongues::OTHER.has(text) {
            return false;
        }
        self.rewrote = true;
        let line = format!(
            "type \"{}\": not typed yet. The user has set that messages are written in {}, with English letters only. Write the same words like that. Only when they have just named another language for this text, or it is no message, write the line again as it was",
            text.head(80),
            styles::name(&self.writes)
        );
        self.tell(line, false);
        true
    }

    pub(crate) fn on_type(&mut self, order: &mut Order) -> Step {
        order.text = self.with_links(&order.text);
        if self.other_letters(&order.text) {
            return Ok(Next::Again);
        }
        let row = if order.verb == "type" && order.at.is_none() {
            meant(order, &self.t.listing).map(|n| &self.t.listing[n])
        } else {
            None
        };
        if let Some(row) = row {
            let otp = |r: &Row| re!(r"\botp\b", "i").has(&r.title);
            let phone = PHONE.has(&row.title)
                || re!(r"\bnumber\b", "i").has(&row.title) && self.t.rows.iter().any(otp);
            let country = self.country();
            let heard = wrong_length(&order.text, country);
            if phone && heard > 0 {
                // Heard wrongly. A code would go to somebody else, or to nobody
                let size = country.map_or(DIGITS[0].1.0, |one| one.0);
                return self.asks(format!(
                    "I heard {heard} digits for the phone number, and it needs {size}. Please say all {size} once more, in small groups."
                ));
            }
        }
        let said = self.type_it(order)?;
        if said == Next::On {
            if !SEEKS.has(&self.cursor) {
                put_in(&mut self.entered, &self.cursor, &order.text);
            }
            self.was_typed(&order.text);
        }
        Ok(said)
    }

    fn was_typed(&mut self, text: &str) {
        self.t.did.push(format!("new: text \"{}\"", text.head(200)));
        self.t.typed.push(text.to_owned());
    }

    fn type_it(&mut self, order: &Order) -> Step {
        let verb = &*order.verb;
        let Some(row) = self.goal(order)? else {
            return Ok(Next::Again);
        };
        let name = if row.title.is_empty() {
            "the field without a name"
        } else {
            &row.title
        };
        let short = crate::first(name, 60);
        if !row.is(FIELDS) {
            return self.refuse(format!("{verb} into \"{name}\": refused, that is no field"));
        }
        if self.sought && !SEEKS.has(name) {
            return self.only_look(&format!("{verb} into \"{short}\""));
        }
        if MAKES.starts(name) && THERE.starts(&self.task) {
            return self.refuse(format!(
                "{verb} into \"{short}\": refused, the task means something that is there already. If it is nowhere, write stuck and say that it is not there"
            ));
        }
        if self.taken.remove(&(name.to_owned(), order.text.clone())) {
            return self.refuse(format!(
                "{verb} into \"{short}\": refused once, the same text was taken already. Look whether it is there"
            ));
        }
        let win = self.t.win.clone();
        let good = self.fill(&win, &row, &order.text, verb == "type")?;
        name.clone_into(&mut self.cursor);
        if good {
            self.did();
            put_in(&mut self.typed, name, &order.text);
        }
        let tail = if !good {
            ": that did not work"
        } else if self.kept_text {
            ": written at the end, the old text is still there"
        } else {
            ""
        };
        self.tell(format!("type into \"{short}\"{tail}"), good);
        on_if(good)
    }

    /// Put the cursor into a field. True when it is there and the field is no secret one.
    fn ready(&mut self, win: &Window, row: &Row) -> Done<bool> {
        if (!row.focused || self.hands.field(win).is_none()) && !self.press_on(win, row, "click")? {
            return Ok(false);
        }
        let until = self.now() + 1.0;
        while self.hands.field(win).is_none() {
            if self.now() >= until {
                return Ok(false);
            }
            self.check()?;
            self.sleep(0.04);
        }
        Ok(true)
    }

    /// Write into a field, and look whether it is there. A password field takes what is written, and tells nobody what is in it. Whether something
    /// is in it can be seen.
    fn fill(&mut self, win: &Window, row: &Row, text: &str, replace: bool) -> Done<bool> {
        self.kept_text = false;
        if row.console {
            if self.focused(0.0)?.0 != "line" && !self.press_on(win, row, "click")? {
                return Ok(false);
            }
            self.put(win, text, IN_CHATS)?;
            return Ok(true);
        }
        if row.sealed {
            return self.fill_sealed(win, row, text);
        }
        if !self.ready(win, row)? {
            return Ok(false);
        }
        self.hands.guard(win.hwnd)?;
        let held = self.hands.field(win).map_or(String::new(), |one| one.1);
        let mut text = text.to_owned();
        if !held.bare().is_empty() {
            let lines: Vec<&str> = held
                .splitlines()
                .into_iter()
                .map(Str::bare)
                .filter(|line| !line.is_empty())
                .collect();
            let long = row.kind == DOC || held.bare().contains('\n');
            // A text of the person's is only replaced by a new version of itself, or when that is what they asked for
            let kept = lines.iter().filter(|line| text.contains(**line)).count();
            let safe = !long || REWRITE.has(&self.task) || kept * 2 >= lines.len();
            if replace && held.size() < 400 && safe {
                self.hands.chord(CTRL, b'A' as u16)?;
            } else {
                self.kept_text = replace;
                self.hands.chord(CTRL, END)?;
                let gap = if ends(&held, long) {
                    ""
                } else if long {
                    "\n"
                } else {
                    " "
                };
                text = format!("{gap}{text}");
            }
        }
        self.body().step("type the text");
        // Shift+Enter: in a chat a plain Enter would send the message
        self.put(win, &text, IN_CHATS)?;
        let there = self.hands.settle(win, text.bare(), 1.0)?;
        Ok(there.contains(plain(&text).bare()))
    }

    fn fill_sealed(&mut self, win: &Window, row: &Row, text: &str) -> Done<bool> {
        if !self.press_on(win, row, "click")? {
            return Ok(false);
        }
        let world = self.world();
        let secret = || {
            world
                .focus_name(win)
                .is_ok_and(|(kind, _)| kind == "secret")
        };
        let until = self.now() + 1.0;
        while !secret() && self.now() < until {
            self.sleep(0.04);
        }
        self.hands.guard(win.hwnd)?;
        if !secret() {
            return Ok(false);
        }
        self.hands.chord(CTRL, b'A' as u16)?;
        self.hands.write(text, &[ENTER])?;
        self.seals = None;
        let found = world.sealed(win)?;
        // Some apps do not say so
        Ok(found
            .iter()
            .find(|one| one.focused)
            .is_none_or(|one| one.filled != Some(false)))
    }

    // ---- to where the cursor is

    pub(crate) fn on_here(&mut self, order: &mut Order) -> Step {
        if self.strayed("type") {
            return Ok(Next::Again);
        }
        if let Some(pane) = self.t.rows.iter().find(|r| r.console).cloned() {
            let what = format!("run the command: {}", order.text);
            if DESTROYS.has(&order.text)
                && !(self.wished("delete", None) || self.wants(&what, None)?)
            {
                return self.refuse(format!(
                    "type \"{}\": refused, that takes something away, and the user did not ask for it. When the task cannot go on without it, write ask",
                    order.text.head(60)
                ));
            }
            if !["line", "field"].contains(&self.focused(0.0)?.0) {
                let win = self.t.win.clone();
                self.press_on(&win, &pane, "click")?; // a tab or a button had the keyboard
            }
        }
        order.text = self.with_links(&order.text);
        let said = match self.streamed("type", &plain(&order.text)) {
            Some((win, left, newline)) => {
                if !left.is_empty() {
                    self.put(&win, &left, newline)?;
                }
                self.did();
                let line = format!("type \"{}\" where the cursor was", order.text.head(60));
                self.tell(line, true);
                Next::On
            }
            None => self.type_here(&order.text)?,
        };
        if said == Next::On {
            self.was_typed(&order.text);
        }
        Ok(said)
    }

    fn type_here(&mut self, text: &str) -> Step {
        let sums = self.calculator();
        let (kind, place) = if sums {
            ("field", "the calculator".to_owned())
        } else {
            let wait = if self.painted() { 0.0 } else { 1.0 };
            self.focused(wait)?
        };
        if sums && !re!(r"[\d\s.,+*/×÷()=−-]+").is(text) {
            return self.refuse("type: refused, the calculator only takes numbers and signs");
        }
        if kind == "button" {
            return self.refuse("type: refused, the cursor is in no field");
        }
        if self.sought && !sums && !SEEKS.has(&place) {
            return self.only_look("type");
        }
        // Without a field nothing can be read back
        self.hands.keys = !["field", "cell", "secret"].contains(&kind);
        let written = self.here(text);
        self.hands.keys = false;
        let good = written? || sums || kind != "field";
        self.did();
        let tail = if good { "" } else { ": it does not show there" };
        self.tell(
            format!("type \"{}\" where the cursor was{tail}", text.head(60)),
            good,
        );
        on_if(good)
    }

    /// Type into what has the cursor. What is selected there is replaced, as when a person types. In a password field nothing shows what was
    /// written there.
    fn here(&mut self, text: &str) -> Done<bool> {
        let secret = self.focused(0.0)?.0 == "secret";
        let win = self.window()?;
        if secret {
            self.hands.guard(win.hwnd)?;
            self.hands.write(text, &[ENTER])?;
            self.seals = None;
            return Ok(true);
        }
        self.body().step("type the text");
        self.put(&win, text, IN_CHATS)?;
        if self.hands.keys {
            return Ok(true);
        }
        let there = self.hands.settle(&win, text.bare(), 1.0)?;
        Ok(there.contains(plain(text).bare()))
    }

    /// What the user has read out, into its field or to where the cursor is.
    pub(crate) fn say_it(&mut self, one: &Secret) -> Done<Said> {
        let win = self.window()?;
        self.hands.guard(win.hwnd)?;
        if !one.blind {
            return Ok(Said::blocked("none", "I don't see a field for that here."));
        }
        self.hands.write(&one.text, &[ENTER])?;
        Ok(Said {
            status: "done",
            seen: "blind".into(),
            size: one.text.size(),
            ..Said::default()
        })
    }

    // ---- a choice in a list

    pub(crate) fn on_pick(&mut self, order: &Order) -> Step {
        let said = self.pick_it(order)?;
        if said == Next::On {
            put_in(&mut self.entered, &order.name, &order.text);
        }
        Ok(said)
    }

    fn pick_it(&mut self, order: &Order) -> Step {
        let Some(row) = self.goal(order)? else {
            return Ok(Next::Again);
        };
        self.options.clear();
        let short = crate::first(&row.title, 60);
        if self.sought && !SEEKS.has(&row.title) {
            return self.only_look(&format!("pick in \"{short}\""));
        }
        if self.risky(&order.text, None) {
            let what = format!("Choose \"{}\" in \"{short}\"", order.text.head(60));
            if !self.allowed(&what)? {
                return end(Outcome::new("blocked", "Okay, I left it.").with("kept", true));
            }
        }
        let win = self.t.win.clone();
        let chosen = self.choose(&win, &row, &order.text)?;
        let good = chosen != Some(false);
        if good {
            self.did();
        }
        let tail = if chosen.is_none() {
            ": the list does not say what is chosen now, look whether it is right".into()
        } else if good {
            String::new()
        } else if self.options.is_empty() {
            ": that did not work".into()
        } else {
            let some = &self.options[..self.options.len().min(40)];
            format!(
                ". This part of the list shows: {}. Scroll in it or type the value into the field. Never take another one because it is near",
                some.join(", ")
            )
        };
        let line = format!("pick {} in \"{short}\"{tail}", order.text);
        self.tell(line, good);
        on_if(good)
    }

    /// What a list offers that was not there before it was opened, and the one that is wanted.
    fn offered(
        &mut self,
        win: &Window,
        known: &[(String, i32)],
        option: &str,
    ) -> (Vec<Row>, Option<Row>) {
        let mut rows = self.read(win);
        rows.retain(|r| {
            r.is(&[ROW, OPTION, MENU, TREE, CELL, TEXT])
                && !known.iter().any(|one| one.0 == r.title && one.1 == r.kind)
        });
        let titles: Vec<String> = rows.iter().map(|r| r.title.clone()).collect();
        let name = choice(option, &titles);
        let item = rows
            .iter()
            .find(|r| !name.is_empty() && r.title == name)
            .cloned();
        (rows, item)
    }

    /// None: what is chosen now cannot be read.
    fn choose(&mut self, win: &Window, row: &Row, option: &str) -> Done<Option<bool>> {
        let rows = self.read(win);
        let before = crate::look::sign(win, &rows);
        let known: Vec<(String, i32)> = rows.into_iter().map(|r| (r.title, r.kind)).collect();
        if !self.press_on(win, row, "click")? {
            return Ok(Some(false));
        }
        self.changed(&before, 0.5)?;
        let win = self.window()?;
        let (mut offers, mut item) = self.offered(&win, &known, option);
        if !offers.is_empty() && item.is_none() && self.uncover(&win, option, &offers) {
            (offers, item) = self.offered(&win, &known, option);
        }
        // The list of a plain dropdown is a small window of its own. It takes keys: typing jumps to the option
        let world = self.world();
        let apart = item.as_ref().is_some_and(|item| {
            let (x, y) = middle(item.rect);
            world
                .window_at(x, y)
                .is_some_and(|under| under.hwnd != win.hwnd)
        });
        let pressed = match &item {
            Some(item) if !apart => self.press_on(&win, item, "click")?,
            _ => false,
        };
        if pressed {
            self.changed(&before, 0.5)?;
        } else if !offers.is_empty() && item.is_none() {
            self.options = offers.iter().map(|r| crate::first(&r.title, 40)).collect();
            self.key(ESCAPE)?;
            self.sleep(0.1);
            return Ok(Some(false));
        } else {
            self.hands.guard(win.hwnd)?;
            self.hands.write(option, &[ENTER])?; // a plain list jumps to what is typed
            self.sleep(0.05);
            self.check()?;
            self.key(ENTER)?;
            self.sleep(0.1);
        }
        let front = self.window()?;
        let rows = self.read(&front);
        let now = again(row, &rows).map_or("", |n| rows[n].value());
        let held = squeezed(now);
        if held.is_empty() {
            return Ok(None);
        }
        // “1:30am” is not “11:30am”, and “2:30am (1 hr)” leaves “2:30am” in the field
        let want = escape(&squeezed(option));
        let there = Re::of(&format!(r"(?<!\w)(?<!\d[.,:]){want}(?!\w)"), "").has(&held);
        let same = || item.is_some_and(|item| !choice(&held, &[item.title]).is_empty());
        Ok(Some(there || same()))
    }

    /// A long list shows only a few of its choices. The one that is wanted is scrolled into view when the list has it.
    fn uncover(&mut self, win: &Window, option: &str, offers: &[Row]) -> bool {
        let world = self.world();
        let kinds = offers.iter().map(|r| r.kind).filter(|kind| *kind != TEXT);
        for kind in unique(kinds) {
            let Ok(names) = world.names(win, kind) else {
                continue;
            };
            let name = choice(option, &names);
            if !name.is_empty() && world.bring(win, kind, &name, offers[0].rect) == Ok(true) {
                self.sleep(0.15);
                return true;
            }
        }
        false
    }

    // ---- a mark in a text

    pub(crate) fn on_select(&mut self, order: &Order) -> Step {
        if self.strayed("select") {
            return Ok(Next::Again);
        }
        let good = self.world().mark(&self.t.win, &order.text) == Ok(true);
        let tail = if good {
            ""
        } else {
            ": these words are not in the text with the cursor. Click into it first, and copy them exactly"
        };
        self.tell(format!("select \"{}\"{tail}", order.text.head(60)), good);
        on_if(good)
    }

    /// Whether the user wants something new although it is there: “open Reddit in a new tab”.
    pub(crate) fn anew(&self) -> bool {
        ANEW.has(&self.task)
    }
}
