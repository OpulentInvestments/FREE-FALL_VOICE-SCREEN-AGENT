//! The lines of one answer, one after the other. Before each of them the user may have said something, and after most of them the screen is another
//! one than the model has seen.

use crate::{
    Eyes, Follow, Next, Photo, Step, Turn, at_words, end,
    look::sight_of,
    words::{AWAY, BESIDES, CODES, DEEDS, DOES, ROLLS, SEEKS, SHUTS, WEIGHS},
};
use std::{collections::VecDeque, sync::Arc};
use xenode_hands::{Done, Halt, Outcome};
use xenode_lines::{
    listed::{Order, public},
    proof::COMMIT,
};
use xenode_mind::{intent::strong, rows::Row, window::Window};
use xenode_py::{Str, number::round, re};

/// What may follow after something that Windows itself confirms.
const BESIDE: &[&str] = &[
    "done", "keep", "keeplink", "say", "volume", "media", "note", "noteadd", "remember", "learn",
    "forget", "always",
];

/// An order as the model has written it, in short.
pub fn line(order: &Order) -> String {
    let verb = match &*order.verb {
        "here" => "type",
        "noteadd" => "note add",
        other => other,
    };
    let what = if !order.name.is_empty() {
        order.name.clone()
    } else {
        order.at.map_or(String::new(), |(x, y)| {
            format!("at {},{}", round(x), round(y))
        })
    };
    let head = format!("{verb} {what}").squash().head(60).to_owned();
    if order.text.is_empty() {
        head
    } else if ["type", "add", "note", "note add", "pick"].contains(&verb) {
        format!("{head}: {}", order.text.head(40))
    } else if what.is_empty() {
        format!("{head} {}", order.text.head(40))
    } else {
        head
    }
}

impl Eyes {
    /// Do the lines of one answer. A result, or None: look again and ask for more.
    pub(crate) fn carry(
        &mut self,
        orders: Vec<Order>,
        win: &Window,
        rows: &[Row],
        view: Option<Arc<Photo>>,
    ) -> Done<Option<Outcome>> {
        let mut begun = VecDeque::from(std::mem::take(&mut self.begun));
        if begun.is_empty() {
            self.turn_to(orders, win, rows, view, true);
            self.expect = win.hwnd;
        } else {
            (self.t.orders, self.t.whole) = (orders, true);
        }
        self.back_to = self.late.take();
        if self.back_to.is_some() && !self.t.orders.iter().any(|one| one.verb == "none") {
            self.emit("heeded", [("ok", true.into()), ("code", "used".into())]);
        }
        if begun.is_empty() {
            self.stroke = None;
        }
        for n in 0..self.t.orders.len() {
            let order = &self.t.orders[n];
            let early = !["now", "odd"].contains(&&*order.verb);
            let outcome = if early && let Some((first, ends)) = begun.pop_front() {
                let same = |a: &Order, b: &Order| {
                    (&a.verb, &a.name, &a.text, a.at, &a.points)
                        == (&b.verb, &b.name, &b.text, b.at, &b.points)
                };
                if !same(order, &first) {
                    self.story.push(
                        "The rest of your answer did not fit to its beginning. Look how it is now"
                            .into(),
                    );
                    return Ok(None);
                }
                match ends {
                    Next::Later(what) => self.afterwards(n, what)?,
                    ends => ends,
                }
            } else {
                let verb = order.verb.clone();
                self.check()?;
                if !self.bare.is_empty() && !AWAY.contains(&&*verb) {
                    let why = &self.bare;
                    let line = format!("{verb}: not done, because {why}. Open what the task needs");
                    self.tell(line, false);
                    return Ok(None);
                }
                self.one(n)?
            };
            match outcome {
                Next::On => {}
                Next::Again => {
                    self.left_out(n);
                    return Ok(None);
                }
                Next::End(out) => return Ok(Some(*out)),
                Next::Later(what) => return Err(Halt::Fault(format!("{what:?} came too late"))),
            }
        }
        Ok(None)
    }

    /// From now on it is about this answer. `whole`: all of it is there.
    pub(crate) fn turn_to(
        &mut self,
        orders: Vec<Order>,
        win: &Window,
        rows: &[Row],
        view: Option<Arc<Photo>>,
        whole: bool,
    ) {
        self.t = Turn {
            win: win.clone(),
            rows: rows.to_vec(),
            listing: public(rows),
            view,
            orders,
            sure: true,
            whole,
            ..Turn::default()
        };
    }

    /// The lines behind this one were not carried out, because the screen had to be looked at first. When the model does not learn that, it takes
    /// them for done, or writes the same again and again.
    fn left_out(&mut self, n: usize) {
        let rest: Vec<String> = self.t.orders[n + 1..]
            .iter()
            .filter(|one| DOES.contains(&&*one.verb))
            .map(line)
            .collect();
        if !rest.is_empty() {
            let more = if rest.len() > 5 { "; and more" } else { "" };
            self.story.push(format!(
                "Not carried out, because the screen had to be looked at first: {}{more}",
                rest[..rest.len().min(5)].join("; ")
            ));
        }
    }

    /// The line that follows the one that is being carried out. None when it is the last, or not written yet.
    pub(crate) fn behind(&self) -> Option<&Order> {
        let rest = self.t.orders.get(self.t.at + 1..)?;
        rest.iter()
            .find(|one| !["now", "say", "keep", "odd"].contains(&&*one.verb))
    }

    /// Carry out one line.
    pub(crate) fn one(&mut self, n: usize) -> Step {
        let mut order = self.t.orders[n].clone();
        self.t.at = n;
        let (count, sure, began) = (self.count, self.t.sure, self.now());
        let (told, trouble) = (self.story.len(), self.trouble);
        // One more of the same picture
        let touches = |one: &Order| {
            ["click", "drag"].contains(&&*one.verb) && one.at.is_some() && one.points.is_none()
        };
        self.serial = self.hurry;
        self.hurry = touches(&order) && self.behind().is_some_and(touches);
        if order.verb != "drag" {
            self.stroke = None;
        }
        let result = self.carry_out(&mut order);
        if let Some(place) = self.t.orders.get_mut(n) {
            place.clone_from(&order);
        }
        let mut outcome = match result {
            Err(Halt::Unexpected {
                why,
                sign_in: false,
            }) if !why.contains("does not answer") => {
                self.body().let_go();
                // It looks again, and finds another way
                return self.refuse(format!("{}: not done, {why}", order.verb));
            }
            other => other?,
        };
        let verb = &*order.verb;
        if !["now", "keep", "say", "done"].contains(&verb) {
            self.trace_step(&order, began, told);
        }
        if !self.unwished.is_empty() {
            let what = std::mem::take(&mut self.unwished);
            outcome = self.refuse(format!(
                "{}: not done, the user did not ask for that. When the task cannot go on without it, write ask",
                what.head(120)
            ))?;
        }
        self.deeds += usize::from(DEEDS.contains(&verb) && outcome != Next::Again);
        if DOES.contains(&verb) {
            let line = if self.trouble > trouble && self.story.len() > told {
                self.story[self.story.len() - 1].clone()
            } else {
                String::new()
            };
            // They may be there already
            let there = re!(r"nothing (?:on the screen )?changed|this is the end of it").has(&line);
            self.failed = if there { String::new() } else { line };
        }
        if verb == "click" {
            self.cursor.clone_from(&order.name);
        }
        if self.count > count {
            let named = if order.name.is_empty() {
                order.text.partition(" x").0
            } else {
                &order.name
            };
            if ["click", "double", "press"].contains(&verb) && SHUTS.has(named) {
                self.shutting = true;
            }
            if verb != "fast"
                && let Some(mut way) = self.way.take()
                && let Some(mine) = self.mine
                && verb == "click"
                && way.len() < 4
                && order.text.is_empty()
            {
                way.push(mine);
                self.way = Some(way);
            }
            let confirmed = [
                "open", "search", "note", "noteadd", "close", "chess", "minimize", "others",
            ];
            self.t.sure = sure && confirmed.contains(&verb) && outcome != Next::Again;
            self.weighty = self.weighty || self.weighs(&order);
        }
        Ok(outcome)
    }

    /// One line for the log: what was done, where, and in one word how it went. No name and no text of the user is in it.
    fn trace_step(&self, order: &Order, began: f64, told: usize) {
        let line = match self.story.last() {
            Some(line) if self.story.len() > told => line,
            _ => "",
        };
        let code = CODES
            .iter()
            .find(|one| one.0.has(line))
            .map_or("ok", |one| one.1);
        let whole = |(x, y)| at_words((round(x) as f64, round(y) as f64));
        let (start, goal) = match (&order.points, &order.to) {
            (Some(points), _) if !points.is_empty() => {
                (points.first().copied(), points.last().copied())
            }
            (_, Some(to)) if order.verb == "drag" && order.at.is_some() && to.at.is_some() => {
                (order.at, to.at)
            }
            _ => (order.at, None),
        };
        let took = ((self.now() - began) * 1000.0).round_ties_even() as i64;
        let mut all = xenode_hands::said([
            ("stage", "step".into()),
            ("verb", (&*order.verb).into()),
            ("ms", took.into()),
            ("code", code.into()),
        ]);
        for (name, at) in [("start", start), ("target", goal)] {
            if let Some(at) = at {
                all.insert(name.into(), whole(at).into());
            }
        }
        self.emit_all("trace", all);
    }

    fn carry_out(&mut self, order: &mut Order) -> Step {
        match &*order.verb {
            "now" => self.on_now(order),
            "say" => self.on_say(order),
            "keep" => self.on_keep(&order.text),
            "keeplink" => self.on_keeplink(order),
            "done" => self.on_done(order),
            "ask" => self.on_ask(order),
            "stuck" => self.on_stuck(order),
            "none" => self.on_none(),
            "more" => self.on_more(),
            "look" => self.on_look(),
            "wait" => self.on_wait(),
            "watch" => self.on_watch(order),
            "open" => self.on_open(order),
            "search" => self.on_search(order),
            "minimize" => self.on_minimize(order),
            "close" => self.on_close(),
            "tab" => self.on_tab(),
            "others" => self.on_others(order),
            "small" => self.on_small(order),
            "click" | "double" | "right" => self.on_click(order),
            "hover" => self.on_hover(order),
            "drag" => self.on_drag(order),
            "press" => self.on_press(order),
            "scroll" => self.on_scroll(order),
            "type" | "add" => self.on_type(order),
            "here" => self.on_here(order),
            "pick" => self.on_pick(order),
            "select" => self.on_select(order),
            "find" => self.on_find(order),
            "read" => self.on_read(order),
            "note" => self.on_note(order),
            "noteadd" => self.on_noteadd(order),
            "allow" => self.on_allow(),
            "takecode" => self.on_takecode(),
            "entercode" => self.on_entercode(),
            "volume" | "media" => self.at_once(order),
            "write" => self.on_write(order),
            "draw" => self.on_draw(order),
            "change" => self.on_change(order),
            "erase" => self.on_erase(order),
            "fast" => self.on_fast(order),
            "chess" => self.on_chess(order),
            "remember" | "learn" => self.on_remember(order),
            "always" => self.on_always(order),
            "forget" => self.on_forget(order),
            other => Err(Halt::Fault(format!("nobody knows the line {other}"))),
        }
    }

    /// Whether this changed something of the user's: a text, a form, a file. A search or a move in a game did not.
    fn weighs(&self, order: &Order) -> bool {
        match &*order.verb {
            "type" | "add" | "here" => {
                let field = if order.name.is_empty() {
                    &self.cursor
                } else {
                    &order.name
                };
                !SEEKS.has(field)
            }
            "press" => WEIGHS.contains(&order.text.partition(" x").0),
            "pick" | "drag" => order.at.is_none(),
            "click" | "double" => COMMIT.starts(&order.name) || strong(&order.name),
            _ => false,
        }
    }

    /// What was put off until the whole answer is there.
    fn afterwards(&mut self, n: usize, what: Follow) -> Step {
        self.t.at = n;
        match what {
            Follow::Then { sure } => self.then(sure),
            Follow::GoOn => self.go_on(),
            Follow::Always => {
                let order = self.t.orders[n].clone();
                self.on_always(&order)
            }
        }
    }

    /// The lines behind the one that is being carried out.
    pub(crate) fn rest(&self) -> &[Order] {
        self.t.orders.get(self.t.at + 1..).unwrap_or_default()
    }

    /// After something that Windows itself confirms, “done” may follow in the same answer. Anything else needs the new screen.
    pub(crate) fn then(&mut self, sure: bool) -> Step {
        if !self.t.whole {
            return Ok(Next::Later(Follow::Then { sure }));
        }
        let rest = self.rest();
        let on = sure && !rest.is_empty() && rest.iter().all(|one| BESIDE.contains(&&*one.verb));
        crate::on_if(on)
    }

    /// After reading or scrolling nothing has to be asked anew when the next line only reads, keeps or scrolls on.
    pub(crate) fn go_on(&mut self) -> Step {
        if !self.t.whole {
            return Ok(Next::Later(Follow::GoOn));
        }
        let (rest, words) = (self.rest(), self.words());
        if self.t.orders[self.t.at].verb == "scroll"
            && !self.t.rolled.is_empty()
            && rest.iter().all(|one| one.verb == "done")
            && words.words().len() <= 12
            && ROLLS.has(&words)
            && !BESIDES.has(&words)
        {
            // That was all they wanted. Whoever is asked once more scrolls once more
            return end(Outcome::done(&self.t.rolled));
        }
        let on = ["read", "scroll", "keeplink", "done"];
        crate::on_if(rest.first().is_some_and(|one| on.contains(&&*one.verb)))
    }

    /// Another window came up by itself: a key or a text would go there.
    pub(crate) fn strayed(&mut self, doing: &str) -> bool {
        let front = self.world().foreground();
        if self.expect == 0 || front.is_some_and(|w| w.hwnd == self.expect) {
            return false;
        }
        self.story
            .push(format!("{doing}: not done, another window had come up"));
        true
    }

    /// From now on the picture of this window goes along.
    pub(crate) fn show_it(&mut self, win: &Window) {
        self.sights.insert(sight_of(win));
        self.asked_to_see.push(sight_of(win));
    }
}
