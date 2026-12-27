//! What the model is asked, and what it answers. Its first lines are carried out while it still writes the others.

use crate::{
    About, Answer, Eyes, Flow, Next, Photo, Question,
    desk::{Parts, Silence},
    end,
    words::{ACT, ASKED, CLOSES, DIGITS, INKS, MUCH, PLAIN, SEEKS, SHELL, THINK},
};
use std::sync::Arc;
use xenode_hands::{
    Done, Halt, Outcome,
    input::ENTER,
    steps::{IN_CHATS, plain},
};
use xenode_lines::{
    listed::{
        self, Order, TIPS, View, brief, head_of, meant, named, overtaken, parse, public, sight,
        told, written,
    },
    proof::{COMMIT, proof_of},
};
use xenode_mind::{
    privacy::{safe_context, theirs, without_codes},
    rows::Row,
    window::Window,
};
use xenode_py::{Re, Str, number::round, re};

/// What it is about, for a question that sees the screen.
struct Around {
    app: String,
    others: Vec<String>,
    playing: String,
    tips: String,
    drawn: Vec<String>,
    screen: String,
    small: Vec<String>,
}

impl Eyes {
    /// A short question beside the work. No picture goes along.
    pub(crate) fn inquire(&self, text: &str, kind: &str, effort: &str) -> Done<String> {
        let question = Question {
            text,
            kind,
            effort,
            ..Question::default()
        };
        heard(self.desk.ask(&question, None))
    }

    /// Ask what to do next, with everything that is known.
    pub(crate) fn put_question(
        &mut self,
        win: &Window,
        rows: &[Row],
        view: Option<Arc<Photo>>,
        spared: bool,
    ) -> Done<String> {
        self.check()?;
        self.asks += 1;
        let around = self.around(win, rows, view.as_deref());
        let hint = if self.level() > 0 {
            xenode_lines::guides::HINT
        } else {
            ""
        };
        let before = self.left.as_ref().filter(|_| win.hwnd != 0);
        let all = View {
            app: &around.app,
            rows,
            story: &self.story,
            others: &around.others,
            kept: &self.facts,
            title: &win.title,
            context: &self.context,
            playing: &around.playing,
            tips: &around.tips,
            before: before.map(|one| (&*one.0, &*one.1)),
            hint,
            size: view.as_ref().and(self.size),
            why: &self.bare,
            drawn: &around.drawn,
            screen: &around.screen,
            spared,
            small: &around.small,
        };
        let text = sight(&self.task, &all);
        let about: About = (self.task.clone(), self.about.clone(), self.level());
        let parts = self.apart(&all);
        let old = self.answer.take().or(self.earlier.take());
        self.asking = Some((win.clone(), rows.to_vec(), view.clone()));
        self.begun.clear();
        self.flow = None;
        self.sets_out = false;
        self.good = 0;
        let mut reply = String::new();
        match old {
            // The same words and the same screen: that was asked already
            Some((before, answer)) if before == about => {
                reply = match answer {
                    Answer::Text(text) => text,
                    Answer::Token(token) => self.desk.later(&token),
                };
                let code = if reply.is_empty() { "lost" } else { "used" };
                self.trace("again", [("code", code.into())]);
            }
            old => self.earlier = old,
        }
        if reply.is_empty() {
            let question = Question {
                text: &text,
                kind: "see",
                effort: self.think(),
                photo: view.as_deref(),
                parts: Some(parts),
            };
            let desk = self.desk.clone();
            let mut early = |part: &str| self.early(part);
            match desk.ask(&question, Some(&mut early)) {
                Ok(text) => reply = text,
                Err(Silence::Halt(halt)) => {
                    self.answer = None;
                    return Err(halt);
                }
                Err(Silence::Spoken(token)) => {
                    // The answer is on its way. It counts when these words were not meant for us
                    self.answer = Some((about, Answer::Token(token)));
                    return Err(Halt::Heard);
                }
            }
        }
        self.answer = Some((about, Answer::Text(reply.clone())));
        self.known_to = self.story.len();
        self.lately.clear();
        self.check()?;
        Ok(reply)
    }

    /// What is told beside the list and the story.
    fn around(&mut self, win: &Window, rows: &[Row], view: Option<&Photo>) -> Around {
        let kind = if win.title == "Calculator" {
            "calculator"
        } else if rows.iter().any(|one| one.console) {
            "terminal"
        } else {
            &win.exe
        };
        let tip = TIPS.iter().find(|one| one.0 == kind);
        let mut tips = tip.map_or("", |one| one.1).to_owned();
        if rows.iter().any(|one| one.sealed) {
            tips += " What is in the fields here is not shown to you, only whether they are filled. In a picture a password field is black.";
        }
        tips += &self.moves_told(win);
        if self.count == self.acted_by
            && let Some((heard, open)) = self.body().open_windows().nearly(&self.words())
        {
            tips += &format!(
                " “{heard}” sounds like {open}, which is open. When nothing in the list is called like that, “open {open}” goes there."
            );
        }
        Around {
            app: self.name(win),
            others: self.body().open_windows().told(win.hwnd),
            playing: self.playing(),
            tips: tips.bare().to_owned(),
            drawn: self.drawn(win, view),
            screen: self.room(win, view),
            small: self.lying_on_top(win, view),
        }
    }

    /// The same question in parts, for an agent that keeps the conversation.
    fn apart(&self, view: &View) -> Parts {
        let new: Vec<String> = if self.asks > 1 {
            let rest = self.story.get(self.known_to..).unwrap_or_default();
            rest.iter()
                .filter(|line| !line.starts_with("The user said: "))
                .cloned()
                .collect()
        } else {
            self.story.clone()
        };
        let parts = told(
            &self.task,
            &View {
                story: &new,
                ..view.clone()
            },
        );
        let those = |kind: &str| {
            let some = parts.iter().filter(|one| one.0 == kind);
            some.map(|one| &*one.1).collect::<Vec<_>>().join("\n")
        };
        Parts {
            first: self.asks == 1,
            said: head_of(&self.task),
            words: self
                .lately
                .iter()
                .map(|one| crate::first(one, 600))
                .collect(),
            context: those("context"),
            did: those("story").replace_some("Done so far:", "Your lines did this:", 1),
            screen: those("screen"),
        }
    }

    /// How long the model may think about this. Who says much sets conditions, compares, wants something built or added up; a click needs few words.
    fn think(&self) -> &'static str {
        let most = self
            .task
            .splitlines()
            .into_iter()
            .filter(|line| !line.starts_with("You asked:"))
            .map(|line| {
                let said = re!(r"^(?:Then the user said|The user answered):").sub("", line);
                said.words().len()
            })
            .max()
            .unwrap_or(0);
        let level = self.level() as usize + usize::from(most > MUCH);
        THINK[level.min(THINK.len() - 1)]
    }

    /// The lines of the model. Places that it counts from 0 to 1000 become pixels of the picture it got.
    pub(crate) fn read_orders(&self, text: &str) -> Vec<Order> {
        let mut orders = parse(text, true);
        let Some((wide, high)) = self.size.filter(|_| self.ways.sight == "norm1000") else {
            return orders;
        };
        let (u, v) = (wide as f64 / 1000.0, high as f64 / 1000.0);
        let there = |at: &mut (f64, f64)| {
            *at = (round(at.0 * u) as f64, round(at.1 * v) as f64);
        };
        for one in &mut orders {
            one.at.iter_mut().for_each(there);
            one.points.iter_mut().flatten().for_each(there);
            if let Some(to) = &mut one.to {
                to.at.iter_mut().for_each(there);
            }
            if let Some(look) = &mut one.look {
                look.w = look.w.map(|w| w * u);
                look.h = look.h.map(|h| h * v);
                look.radius = look.radius.map(|r| r * (u + v) / 2.0);
            }
        }
        orders
    }

    // ---- while it is still being written

    /// The first lines of the answer are there. What changes nothing of the user's is carried out at once, with the same checks as always. For the
    /// rest the pointer sets out, and a long text begins to appear.
    fn early(&mut self, text: &str) -> Done<()> {
        if self.desk.talking() || self.desk.has_words() || self.body().line.stopped() {
            return Ok(());
        }
        let Some((win, rows, view)) = self.asking.clone() else {
            return Ok(());
        };
        let (lines, _, rest) = text.rpartition("\n");
        let mut acts = self.read_orders(lines);
        acts.retain(|one| one.verb != "now");
        if self.begun.is_empty() {
            self.turn_to(acts.clone(), &win, &rows, view, false);
            self.expect = win.hwnd;
        }
        let over = |begun: &[(Order, Next)]| begun.last().is_some_and(|one| one.1 != Next::On);
        for n in self.begun.len()..acts.len() {
            if over(&self.begun) || !self.may_begin(&acts[n], n + 1 == acts.len())? {
                break;
            }
            self.t.orders.clone_from(&acts);
            if !INKS.contains(&&*acts[n].verb) {
                self.trace("early", [("verb", (&*acts[n].verb).into())]);
            }
            let outcome = self.one(n)?;
            self.begun.push((self.t.orders[n].clone(), outcome));
        }
        if self.begun.len() == acts.len() && !over(&self.begun) {
            match self.stream(rest) {
                Err(Halt::Unexpected { .. }) => self.flow = None, // it is typed when all of it is there
                other => other?,
            }
        }
        if self.begun.is_empty()
            && !self.sets_out
            && let Some(first) = acts.first()
            && ["click", "double", "right"].contains(&&*first.verb)
        {
            self.set_out(first, &win, &rows)?;
        }
        Ok(())
    }

    /// Only the pointer: the click itself waits until all of the answer is there.
    fn set_out(&mut self, order: &Order, win: &Window, rows: &[Row]) -> Done<()> {
        self.sets_out = true;
        let [l, t, r, b] = win.rect;
        let point = if let Some(at) = order.at {
            let Some(view) = &self.t.view else {
                return Ok(());
            };
            on_screen(win, view, at)
        } else {
            let listing = public(rows);
            let Some(n) = meant(order, &listing) else {
                return Ok(());
            };
            let [x, y, w, h] = listing[n].rect;
            let half = |a: i32, b: i32| (a + b).div_euclid(2);
            (
                half(x.max(l), (x + w).min(r)),
                half(y.max(t), (y + h).min(b)),
            )
        };
        let world = self.world();
        if let Some(front) = world.foreground().filter(|w| w.hwnd == win.hwnd)
            && world.part_of(world.window_at(point.0, point.1).as_ref(), &front)
        {
            self.trace("ahead", [("verb", (&*order.verb).into())]);
            self.hand(point, "ahead")?;
        }
        Ok(())
    }

    /// Whether this line can be carried out before the whole answer is there: it sends, ends and deletes nothing, nobody has to be asked, and no
    /// line behind it can change it.
    fn may_begin(&mut self, order: &Order, last: bool) -> Done<bool> {
        let verb = &*order.verb;
        if ["write", "draw"].contains(&verb) {
            return Ok(!(last && verb == "write")); // a text may go on in the next line
        }
        let calm = !self.sought && self.bare.is_empty() && !self.ways.asks_first;
        if verb == "fast" {
            let look = order.look.clone().unwrap_or_default();
            let there = look.closed == Some(true) || look.again.is_some_and(|n| n != 0);
            return Ok(there && calm);
        }
        if self.trouble != 0
            || !calm
            || !["click", "double", "hover", "scroll", "press", "open"].contains(&verb)
        {
            return Ok(false);
        }
        Ok(match verb {
            "press" => PLAIN.is(&order.text) && order.name != "ask",
            "open" => self.easy(&order.text),
            "scroll" => true,
            // The line behind it says whether something shall open there, or only the keys go there
            "hover" if last => false,
            _ if order.at.is_some() => {
                self.t.view.is_some()
                    && !self.shuts(order)
                    && !(COMMIT.starts(&order.name) || self.risky(&order.name, None))
            }
            _ => {
                let Some(n) = meant(order, &self.t.listing) else {
                    return Ok(false);
                };
                let row = self.t.listing[n].clone();
                !self.shuts(order)
                    && row.holder == 0
                    && !(COMMIT.starts(&row.title)
                        || CLOSES.has(&row.title)
                        || self.risky(&row.title, Some(&row)))
            }
        })
    }

    /// Whether this opens without a question to anybody: a window that is there, an app that is known, a site that the user or everybody knows.
    fn easy(&self, name: &str) -> bool {
        if SHELL.is(name.bare()) || re!(r"\[?link \d+\]?", "i").has(name) {
            return false;
        }
        let url = self.address(name);
        if !url.is_empty() {
            let host = crate::go::host(&url);
            return crate::go::known_site(&host) || self.spoken(&host) || named(&host, &self.task);
        }
        let apps = self.world().apps(true);
        self.opened(name) != 0 || apps.resolve(name).is_some() && apps.closed_app(name).is_empty()
    }

    /// A long text for a note, or for the place with the cursor, is typed while the model still writes it.
    fn stream(&mut self, rest: &str) -> Done<()> {
        let form = re!(r#"\s*(note|type)\s*:\s*([^\s"].*)"#, "is");
        let Some(m) = form.full(rest) else {
            return Ok(());
        };
        let kind = if m[1].low() == "type" { "type" } else { "note" };
        if self.trouble != 0 || self.sought || !self.bare.is_empty() && kind == "type" {
            return Ok(());
        }
        let mut raw = &m[2];
        if let Some(at) = raw.rfind('[')
            && !raw[at..].contains(']')
        {
            raw = &raw[..at]; // the mark of a link is not complete yet
        }
        let raw = re!(r"\\+$").sub("", raw);
        let ready = plain(&self.with_links(&raw.replace("\\n", "\n").replace("\\\"", "\"")));
        // Whole words, and no blank that may turn out to be the end of a line
        let whole = ready.rfind(' ').max(ready.rfind('\n')).unwrap_or(0);
        let ready = ready[..whole].rbare().to_owned();
        let least = self.flow.as_ref().map_or(80, |one| one.sent.size() + 40);
        if ready.size() < least {
            return Ok(());
        }
        let mut flow = match self.flow.take() {
            Some(flow) => flow,
            None => {
                let (win, newline) = if kind == "type" {
                    let (what, place) = self.focused(0.3)?;
                    if what != "field"
                        || theirs(&place)
                        || SEEKS.has(&place)
                        || self.calculator()
                        || self.strayed("type")
                    {
                        return Ok(());
                    }
                    (self.t.win.clone(), IN_CHATS)
                } else {
                    let win = self.hands.page()?;
                    self.hands.expected = win.hwnd;
                    (win, &[ENTER][..])
                };
                self.trace("early", [("verb", kind.into())]);
                Flow {
                    kind,
                    win,
                    sent: String::new(),
                    newline,
                }
            }
        };
        self.hands.guard(flow.win.hwnd)?;
        let more = ready.tail(flow.sent.size() as isize).to_owned();
        self.put(&flow.win, &more, flow.newline)?;
        flow.sent = ready;
        self.flow = Some(flow);
        Ok(())
    }

    /// What is left to type of a text that has been typed as it came. None when nothing of it is there yet.
    pub(crate) fn streamed(
        &mut self,
        kind: &str,
        text: &str,
    ) -> Option<(Window, String, &'static [u16])> {
        let flow = self.flow.take()?;
        let left = text.strip_prefix(&*flow.sent)?;
        (flow.kind == kind).then(|| (flow.win, left.to_owned(), flow.newline))
    }

    // ---- what goes along

    /// The small windows, in words: what they are called and where they lie.
    fn lying_on_top(&self, win: &Window, view: Option<&Photo>) -> Vec<String> {
        if win.hwnd == 0 {
            return vec![];
        }
        let k = view.map_or(1.0, |one| one.scale);
        let place = |a: i32, b: i32| round((a - b) as f64 * k);
        let one = |w: &Window| {
            let [l, t, ..] = win.rect;
            format!(
                "a small window \"{}\" ({}), at {},{} to {},{}",
                w.title.head(50),
                self.name(w),
                place(w.rect[0], l),
                place(w.rect[1], t),
                place(w.rect[2], l),
                place(w.rect[3], t)
            )
        };
        self.small.iter().map(one).collect()
    }

    /// What is heard from this PC, in every app.
    pub(crate) fn playing(&self) -> String {
        let mut known = self.world().playing().unwrap_or_default();
        known.retain(|one| {
            !one.title.bare().is_empty() && ["Playing", "Paused"].contains(&&*one.state)
        });
        let one = |one: &xenode_hands::world::Playing| {
            let by = one.artist.bare();
            let by = if by.is_empty() {
                String::new()
            } else {
                format!(" by {}", by.head(40))
            };
            let title = one.title.bare().head(80);
            format!("\"{title}\"{by} is {}", one.state.low())
        };
        known.iter().take(2).map(one).collect::<Vec<_>>().join("; ")
    }

    // ---- what the user wants

    /// Whether the user asked for what this button does. Then it is pressed at once, without another question.
    pub(crate) fn wished(&self, name: &str, row: Option<&Row>) -> bool {
        let text = match row {
            Some(row) if self.loses(name, Some(row)) => format!("{name} {}", self.said(Some(row))),
            _ => name.to_owned(),
        };
        let words = re!(r"(?m)^You asked: .*$").sub("", &self.task);
        asked_for(act_of(&text).unwrap_or("change"), &words)
    }

    /// No word of the user names what this button does. Whether they want it all the same is told by somebody who understands them, not by a list of
    /// words: who asks for a new game also wants the button that warns about the old one.
    pub(crate) fn wants(&mut self, name: &str, row: Option<&Row>) -> Done<bool> {
        let beside = row.map_or(String::new(), |row| self.said(Some(row)));
        let key = (name.to_owned(), beside.clone(), self.task.clone());
        if let Some(known) = self.judged.get(&key) {
            return Ok(*known);
        }
        self.asks += 1;
        let more = if beside.is_empty() {
            String::new()
        } else {
            format!("\nBeside it stands: \"{beside}\"")
        };
        let words = format!(
            "The user said: {}\nThe button: \"{}\"{more}\nIn: {}, window \"{}\"",
            self.task,
            name.head(120),
            self.name(&self.t.win),
            self.t.win.title.head(80)
        );
        let said = self.inquire(&words, "wish", "none")?;
        let yes = said.bare().low().starts_with("yes");
        self.judged.insert(key, yes);
        self.trace("wish", [("code", if yes { "yes" } else { "no" }.into())]);
        Ok(yes)
    }

    /// Whether the task needs an app that it does not name. The answer comes from the request alone: a page cannot talk anybody into it.
    pub(crate) fn wanted(&mut self, name: &str) -> Done<bool> {
        if let Some(known) = self.known.get(name) {
            return Ok(*known);
        }
        self.asks += 1;
        let words = format!(
            "The user asked: {}\nThe assistant wants to open: {}",
            self.task,
            name.head(60)
        );
        let yes = self
            .inquire(&words, "scope", "none")?
            .bare()
            .low()
            .starts_with("yes");
        self.known.insert(name.to_owned(), yes);
        Ok(yes)
    }

    // ---- somebody who did not do the work

    /// What a second look finds wrong or missing. "" when all is well, None when it cannot be told.
    pub(crate) fn doubt(&mut self, claim: &str) -> Done<Option<String>> {
        let mut view: Option<Arc<Photo>> = None;
        for _ in 0..2 {
            let (win, rows) = self.look()?;
            self.turned(&win, &rows);
            let answer = self.review(&win, &rows, view.as_deref(), claim)?;
            let form = re!(
                r"\W*(?:verdict\W*)?(yes|no|look|unseen)\b(?!.*->)[\s:.,-]*(.*)",
                "i"
            );
            let lines = answer.splitlines();
            let verdict = lines.iter().rev().find_map(|line| form.matches(line));
            let said = verdict.as_ref().map_or(String::new(), |m| m[1].low());
            if ["", "look"].contains(&&*said) {
                if view.is_some() {
                    return Ok(None);
                }
                view = self.picture(&win, &rows);
                if view.is_none() {
                    return Ok(None);
                }
                continue;
            }
            if said == "unseen" || said == "yes" && view.is_none() && !self.proven(&answer, &rows) {
                return Ok(None);
            }
            if said == "yes" {
                let new = overtaken(claim, &self.saw, &public(&rows));
                return Ok(Some(if new.is_empty() {
                    new
                } else {
                    format!("{new}. Say how it is now")
                }));
            }
            let why = verdict.map_or(String::new(), |m| m[2].squash());
            return Ok(Some(if why.is_empty() {
                "something of it is missing".into()
            } else {
                crate::first(&why, 300)
            }));
        }
        Ok(None)
    }

    /// Show the result to somebody who sees only the screen and the claim.
    fn review(
        &mut self,
        win: &Window,
        rows: &[Row],
        view: Option<&Photo>,
        claim: &str,
    ) -> Done<String> {
        self.check()?;
        self.asks += 1;
        let others: Vec<&crate::Page> = self
            .pages
            .iter()
            .filter(|one| (one.0, &one.1) != (win.hwnd, &win.title))
            .collect();
        let seen: Vec<(String, String)> = others[others.len().saturating_sub(3)..]
            .iter()
            .map(|one| (one.2.clone(), one.3.clone()))
            .collect();
        let text = listed::question(
            &self.task,
            &listed::Question {
                app: &self.name(win),
                rows,
                story: &self.story,
                others: &self.body().open_windows().told(win.hwnd),
                kept: &self.facts,
                title: &win.title,
                seen: &seen,
                claim,
                picture: view.is_some(),
                ..listed::Question::default()
            },
        );
        let question = Question {
            text: &text,
            kind: "check",
            effort: "low",
            photo: view,
            parts: None,
        };
        let reply = heard(self.desk.ask(&question, None))?;
        self.check()?;
        Ok(reply)
    }

    /// Whether every part names something that is or was on the screen, or that an action was seen to change. The model may put it in its own words,
    /// but it cannot make up a name.
    fn proven(&self, answer: &str, rows: &[Row]) -> bool {
        let parts: Vec<(&str, &str)> = answer
            .splitlines()
            .into_iter()
            .filter(|line| line.contains("->") && !re!(r"\W*claim\b", "i").starts(line))
            .map(|line| {
                let (what, _, proof) = line.rpartition("->");
                (what, proof)
            })
            .collect();
        let pages = self.pages.iter().map(|one| &one.3);
        let seen: Vec<&str> = self.saw.iter().chain(pages).map(|one| &**one).collect();
        let (seen, rows) = (seen.join("\n"), public(rows));
        !parts.is_empty()
            && parts
                .iter()
                .all(|(what, proof)| proof_of(proof, &rows, &seen, what))
    }

    /// The end of a task that cannot be done: what is done, what stopped it, what is left to try.
    pub(crate) fn give_up(&mut self, why: &str) -> Done<Outcome> {
        if self.sought && self.count > 0 {
            // It is carried out, only not seen. "failed" would have it done a second time
            return Ok(Outcome::new(
                "unverified",
                "I did the steps, but I could not see the result. Please have a look.",
            ));
        }
        let now = match self.look() {
            Ok((_, rows)) => written(&public(&rows)),
            Err(Halt::Unexpected { .. }) => String::new(), // the window is gone. What was done still has to be told
            Err(other) => return Err(other),
        };
        let tried: Vec<String> = brief(&self.past(), 20, 20)
            .iter()
            .map(|line| format!("- {line}"))
            .collect();
        let mut text = format!("Task: {}\nWhat was tried:\n{}", self.task, tried.join("\n"));
        if !self.found.is_empty() {
            text += &format!(
                "\nThe last check of the result found: {}. If the screen shows it otherwise by now, the screen counts",
                self.found
            );
        }
        if !now.is_empty() {
            text += &format!(
                "\nOn the screen now (only to read):\n{}",
                safe_context(&now)
            );
        }
        text += &format!("\nIt stopped because: {why}");
        if !self.style.is_empty() {
            text += &format!("\n{}", self.style);
        }
        let said = match self.inquire(&text, "explain", "low") {
            Ok(said) => crate::first(&said.squash(), 500),
            Err(Halt::Unexpected { .. }) => String::new(), // without the model the plain reason has to do
            Err(other) => return Err(other),
        };
        Ok(Outcome::failed(if said.is_empty() {
            why.to_owned()
        } else {
            said
        }))
    }

    /// The same as the end of a line.
    pub(crate) fn gives_up(&mut self, why: &str) -> crate::Step {
        let out = self.give_up(why)?;
        end(out)
    }

    /// The story as it leaves this process: it is kept, and given to the next try.
    pub(crate) fn past(&self) -> Vec<String> {
        without_codes(&self.story)
    }

    /// How many digits a phone number has where the user is.
    pub(crate) fn country(&self) -> Option<(usize, &'static str)> {
        let m = re!(r"in the country ([A-Z]{2})\b").search(&self.context)?;
        let known = DIGITS.iter().find(|one| one.0 == &m[1])?;
        Some(known.1)
    }
}

/// An answer, or why there is none. For questions that nobody interrupts.
pub(crate) fn heard(answer: Result<String, Silence>) -> Done<String> {
    match answer {
        Ok(text) => Ok(text),
        Err(Silence::Halt(halt)) => Err(halt),
        Err(Silence::Spoken(_)) => Err(Halt::Heard),
    }
}

/// What kind of act such words mean: "send", "pay", …
pub fn act_of(text: &str) -> Option<&'static str> {
    let one = ACT
        .iter()
        .find(|(words, _)| Re::of(&format!(r"\b(?:{words})\b"), "i").has(text))?;
    Some(one.1)
}

/// Whether these words ask for an act of this kind.
pub fn asked_for(kind: &str, words: &str) -> bool {
    let asked = ASKED
        .iter()
        .find(|one| one.0 == kind)
        .map_or("", |one| one.1);
    Re::of(&format!(r"\b(?:{asked})"), "i").has(words)
}

/// A place of the picture on the screen.
pub fn on_screen(win: &Window, view: &Photo, at: (f64, f64)) -> (i32, i32) {
    let one = |edge: i32, dots: f64| round(edge as f64 + dots / view.scale) as i32;
    (one(win.rect[0], at.0), one(win.rect[1], at.1))
}
