//! A task from the first look to its end: look, ask, do, and listen to what the user says meanwhile.

use crate::{
    Eyes, Photo, Secret, Trail,
    act::line,
    end,
    go::{at_home, host},
    look::sign,
    words::{DOES, LOG_IN, LOOKS_FOR, TOOLBAR, TRIES, TURNS},
};
use serde_json::{Value, json};
use std::{collections::HashMap, sync::Arc};
use xenode_board::Table;
use xenode_hands::{Done, Halt, Outcome, said, sentence};
use xenode_lines::listed::{BROWSERS, Order, Point, brief, unclocked, written};
use xenode_mind::{
    consent, launcher::search_url, onpage, privacy, rows::Row, tongues, window::Window,
};
use xenode_py::{Str, re};

/// The same answers on the same screen, and how often.
type Again = HashMap<String, usize>;
/// The window, its list, and a picture of it.
type Look = (Window, Vec<Row>, Option<Arc<Photo>>);

impl Eyes {
    /// All of it. An error is only what nobody has thought of: Windows did not do what it always does.
    pub fn work(&mut self, seconds: f64) -> Done<Outcome> {
        let (body, until) = (self.body().clone(), self.now() + seconds);
        let result = body.safely(|| self.work_on(until));
        if result.is_err() {
            body.let_go();
        }
        _ = self.leave();
        let mut out = match result {
            Ok(out) => out,
            Err(Halt::Fault(why)) => return Err(Halt::Fault(why)),
            // The step waits, and goes on where it was
            Err(Halt::Unexpected { sign_in: true, .. }) => Outcome::new("asked", LOG_IN),
            Err(Halt::Unexpected { why, .. }) => Outcome::failed(sentence(&why)),
            Err(Halt::Stopped | Halt::Heard) => Outcome::new("stopped", "Stopped."),
        };
        self.learn_move(out.is("done"));
        let folder = &self.kept_in;
        if !folder.is_empty()
            && ["done", "unverified"].contains(&out.status)
            && !out.summary.casefold().contains(&folder.casefold())
        {
            out.summary = format!("{} It is in the folder {folder}.", out.summary.rbare());
        }
        let last = self.past().split_off(self.known_to.min(self.story.len()));
        let seen = self.asked_to_see.len().saturating_sub(12);
        out = out
            .with("asks", self.asks)
            .with("actions", self.count)
            .with("facts", json!(self.facts))
            .with("story", json!(self.past()))
            .with("heard", self.desk.heard())
            .with("last", json!(brief(&last, 20, 20)))
            .with("sighted", json!(self.asked_to_see[seen..]))
            .with("permitted", json!(self.opened_up));
        if let Some(note) = &self.noted {
            out = out.with("note", note.told());
        }
        if let Some(game) = self.table.as_ref().and_then(Table::note) {
            out = out.with("chess", game);
        }
        Ok(out)
    }

    fn work_on(&mut self, until: f64) -> Done<Outcome> {
        let mut seen = Again::new();
        match self.headstart() {
            Err(Halt::Heard) => self.listen()?,
            other => other?,
        }
        while self.turns - self.watched < TURNS && self.now() < until {
            match self.turn(&mut seen) {
                Err(Halt::Heard) => {
                    self.listen()?;
                    if self.late.is_some() {
                        seen.clear(); // “do it again” is no going round in circles
                    }
                }
                Ok(Some(out)) => return Ok(out),
                other => _ = other?,
            }
        }
        Ok(Outcome::new(
            "asked",
            "I have been at this for a long time. Shall I go on?",
        ))
    }

    /// What was opened while the user was still speaking belongs to this task. When they want something played or looked for there, the search of
    /// that site comes up at once as well. What to take from it is decided by who sees it.
    fn headstart(&mut self) -> Done<()> {
        let Some(started) = self.ahead.started.take() else {
            return Ok(());
        };
        if self.now() - started.at > 20.0 {
            return Ok(());
        }
        let name = started.name;
        self.patient = true;
        self.good = 1;
        self.trace("headstart", [("code", "opened".into())]);
        self.story.push(format!(
            "open {name}: {}. That was done while the user was still speaking. Do not open it again",
            started.what
        ));
        let words = tongues::plain(self.task.partition("\n").0);
        let song = onpage::wish(&words).filter(|one| !one.title.is_empty() && !one.here);
        let wanted = match song {
            Some(song) => song.title,
            None => LOOKS_FOR
                .search(&words)
                .map(|m| m[1].to_owned())
                .filter(|one| !re!(r"\b(?:and|then)\b", "i").has(one))
                .unwrap_or_default(),
        };
        let url = search_url(&name, &wanted).filter(|_| !wanted.is_empty());
        let (Some(url), Some(win)) = (url, self.world().foreground()) else {
            return Ok(());
        };
        if privacy::tells(&wanted) || !BROWSERS.contains(&&*win.exe) {
            return Ok(());
        }
        let shown = self.world().address(&win, false).unwrap_or_default();
        if !at_home(&shown, &host(&url)) {
            return Ok(());
        }
        self.t.win = win;
        let came = match self.visit(&url) {
            Err(Halt::Unexpected { why, .. }) => {
                self.why = why;
                String::new()
            }
            other => other?.0,
        };
        self.patient = true;
        let code = if came.is_empty() {
            "nothing"
        } else {
            "searched"
        };
        self.trace("headstart", [("code", code.into())]);
        let what = if came.is_empty() { &self.why } else { &came };
        let line = format!("search on {name} for \"{}\": {what}", wanted.head(80));
        self.story.push(line);
        Ok(())
    }

    /// What was said meanwhile belongs to the task from now on. Without words nothing has changed: then the answer from before still counts, when
    /// the screen is the same.
    fn listen(&mut self) -> Done<()> {
        self.loose = "";
        self.kept = None;
        if self.typing {
            self.typing = false;
            self.answer = None;
            self.story
                .push("The text was typed only in part, because the user began to speak".into());
        }
        for one in self.desk.handed() {
            self.write_out(&one)?;
        }
        let words = self.desk.taken();
        let code = if words.is_empty() { "noise" } else { "words" };
        self.trace("heard", [("code", code.into())]);
        self.late = (!words.is_empty()).then(|| (self.task.clone(), self.story.len()));
        self.lately.extend_from_slice(&words);
        self.checked = false;
        for text in &words {
            self.hands.named.extend(privacy::named_apps(text));
            self.story
                .push(format!("The user said: \"{}\"", text.head(300)));
            let (first, _, rest) = self.task.partition("\n");
            let rest = format!("{rest}\nThen the user said: \"{text}\"");
            let rest = rest.bare().tail(-3000);
            self.task = [first, rest]
                .into_iter()
                .filter(|part| !part.is_empty())
                .collect::<Vec<_>>()
                .join("\n");
        }
        let Some(last) = words.last() else {
            return Ok(());
        };
        self.trail.clear();
        self.ring = None;
        self.story.push(format!(
            "“{}” counts now. When it corrects or completes the task, go on with that. When it is something new, the task from before is over: do only the new thing, and then write done",
            last.squash().head(120)
        ));
        self.line.patient();
        (self.trouble, self.doubts) = (0, 0);
        self.failed.clear();
        self.acted_by = self.count;
        self.questioned = false;
        (self.deeds, self.held_back) = (0, 0);
        (self.sought, self.asked_again) = (false, false);
        self.found.clear();
        self.places.clear();
        Ok(())
    }

    /// A password, a code or letters that the user has read out: into the field that they are for, on this PC. The model learns only that.
    pub(crate) fn write_out(&mut self, one: &Secret) -> Done<()> {
        let what = match &*one.what {
            "password" => "a password",
            "pin" => "a PIN",
            "code" => "a code",
            "card" => "a card number",
            "cvv" => "a card code",
            _ => "something letter by letter",
        };
        // A field may show it to everybody afterwards, and the next look would tell the model
        let secret = ["password", "pin", "code", "card", "cvv"].contains(&&*one.what);
        if secret {
            self.desk.hide(&one.text);
        }
        let came = self.say_it(one).unwrap_or_else(|why| {
            let why = match why {
                Halt::Stopped => "_Stopped",
                Halt::Heard => "Heard",
                Halt::Unexpected { .. } => "_Unexpected",
                Halt::Fault(_) => "OSError",
            };
            self.trace("secret", [("code", why.into())]);
            Outcome::new("blocked", "I could not read this window.").with("seen", "none")
        });
        self.seals = None;
        self.kept = None;
        let good = came.is("done");
        let part = |name: &str| came.more.get(name).cloned().unwrap_or_default();
        let mut told = said([("status", came.status.into())]);
        for name in ["seen", "size", "name", "boxes", "want", "have"] {
            told.insert(name.into(), part(name));
        }
        let summary = Some(&*came.summary).filter(|text| !text.is_empty());
        told.insert("summary".into(), summary.into());
        self.emit_all("secret", told);
        let seen = part("seen");
        let code = seen.as_str().unwrap_or("done");
        self.trace("secret", [("code", code.into())]);
        let place = match part("name").as_str() {
            None | Some("") => "the place with the cursor".to_owned(),
            Some(name) => format!("the field “{name}”"),
        };
        self.story.push(if good {
            format!(
                "The user said {what}. It was written into {place} on this PC, and you do not see what it is. Go on from there"
            )
        } else {
            format!("The user said {what}, but no field for it was found here")
        });
        if good {
            self.did();
        }
        Ok(())
    }

    // ---- one turn

    /// Look, ask, do. A result, or None when there is more to do.
    fn turn(&mut self, seen: &mut Again) -> Done<Option<Outcome>> {
        let began = self.now();
        let ready = if self.turns == 0 {
            self.prepared()
        } else {
            None
        };
        let prepared = ready.is_some();
        let (win, rows, view) = match ready {
            Some(ready) => ready,
            None => {
                let (win, rows) = self.look()?;
                (win, rows, None)
            }
        };
        self.turns += 1;
        self.belongs(&win);
        self.check()?;
        if self.refuses(&win, &rows)? {
            return Ok(None);
        }
        let there = win.hwnd != 0;
        if there {
            self.turned(&win, &rows);
        }
        let spared = there && !self.must_see(&win, &rows);
        let view = if spared {
            None
        } else if view.is_none() && there {
            self.picture(&win, &rows)
        } else {
            view
        };
        if !prepared {
            self.still(&win); // else it was looked at twice already, some seconds apart
        }
        if self.turns == 1 && self.by_heart(&win, &rows)? {
            return Ok(None); // done already, from memory. Now somebody looks at what came of it
        }
        let scene = self.scene();
        self.spot = self.spot_of(&win, &rows, scene);
        let times = {
            let times = self.places.entry(self.spot).or_default();
            *times += 1;
            *times
        };
        // Here again, for the fourth time
        let round = !self.restless && there && times > 3;
        self.trouble += i32::from(round);
        let took = ((self.now() - began) * 1000.0).round_ties_even() as i64;
        let modality = if view.is_some() { "picture" } else { "text" };
        self.trace(
            "look",
            [
                ("ms", took.into()),
                ("turn", self.turns.into()),
                ("count", rows.len().into()),
                ("modality", modality.into()),
            ],
        );
        self.about = Some((win.hwnd, written(&rows), scene));
        let spared = spared && self.ways.sight != "none";
        let reply = self.put_question(&win, &rows, view.clone(), spared)?;
        let mut orders = self.read_orders(&reply);
        let verbs: Vec<&str> = orders.iter().map(|one| &*one.verb).collect();
        self.trace(
            "answer",
            [
                ("turn", self.turns.into()),
                ("verb", verbs.join(" ").into()),
            ],
        );
        let first = verbs.iter().find(|verb| !["now", "odd"].contains(verb));
        if spared && first == Some(&"look") {
            self.show_it(&win); // the list was not enough: here the picture goes along from now on
            self.seen_less();
            self.answer = None;
            return Ok(None);
        }
        for one in orders.iter().filter(|one| one.verb == "odd") {
            let verb = TRIES
                .matches(&one.text)
                .map_or("words".into(), |m| m[1].low());
            self.trace("odd", [("verb", verb.into())]);
        }
        let broken = orders
            .iter()
            .position(|one| one.verb == "odd" && TRIES.starts(&one.text));
        let stop = broken.map_or(String::new(), |n| orders[n].text.clone());
        let odd = orders.iter().find(|one| one.verb == "odd").cloned();
        orders.truncate(broken.unwrap_or(orders.len()));
        orders.retain(|one| one.verb != "odd");
        if orders.iter().all(|one| one.verb == "now") {
            self.answer = None;
            let line = match odd {
                Some(odd) => format!(
                    "“{}” cannot be done. Use only the lines from the list, or write stuck",
                    odd.text.head(80)
                ),
                None => "Your answer had no usable line".into(),
            };
            self.tell(line, false);
            return self.over_when_stuck("I could not find a way to do that.");
        }
        if let Some(over) = self.goes_round(seen, &orders, &rows, scene)? {
            return Ok(over);
        }
        let result = self.carry(orders.clone(), &win, &rows, view)?;
        self.answer = None; // it is used up
        self.progress();
        if self.good > 0 && !round {
            self.trouble = 0;
        }
        if !stop.is_empty() && result.is_none() {
            let line = format!(
                "“{}” cannot be done, so nothing behind it was done either. Use only the lines from the list. open NAME starts an app, open taskbar shows Start",
                stop.head(80)
            );
            self.tell(line, false);
        }
        let Some(out) = result else {
            if let Some(over) = self.repeats(&orders)? {
                return Ok(Some(over));
            }
            return self.over_when_stuck("Nothing I tried there worked.");
        };
        if out.is("done") && !out.more.contains_key("none") && !out.more.contains_key("more") {
            return match self.proved(out)? {
                Some(out) => Ok(Some(out)),
                None => self.over_when_stuck("Nothing I tried there worked."),
            };
        }
        Ok(Some(out))
    }

    /// This look does not count as one more of the same screen.
    pub(crate) fn seen_less(&mut self) {
        *self.places.entry(self.spot).or_default() -= 1;
    }

    fn over_when_stuck(&mut self, why: &str) -> Done<Option<Outcome>> {
        if self.trouble >= 6 {
            return self.give_up(why).map(Some);
        }
        Ok(None)
    }

    /// The same answer to the same screen, or going in circles. `Some(None)`: nothing of this answer is done.
    #[allow(clippy::option_option)]
    fn goes_round(
        &mut self,
        seen: &mut Again,
        orders: &[Order],
        rows: &[Row],
        scene: Option<usize>,
    ) -> Done<Option<Option<Outcome>>> {
        let does: Vec<&Order> = orders
            .iter()
            .filter(|one| DOES.contains(&&*one.verb))
            .collect();
        // What a button did shows in the list, also beside a film
        let named = !does.is_empty()
            && does.iter().all(|one| {
                !one.name.is_empty()
                    && one.at.is_none()
                    && ["click", "double", "right", "hover"].contains(&&*one.verb)
            });
        let said: Vec<_> = orders
            .iter()
            .filter(|one| one.verb != "now")
            .map(|one| (&one.verb, one.n, &one.name, &one.text, one.at))
            .collect();
        let key = format!("{said:?}\n{scene:?}\n{}", written(&unclocked(rows)));
        if std::mem::take(&mut self.asked_again) {
            seen.remove(&key);
        }
        let times = {
            let times = seen.entry(key).or_default();
            *times += 1;
            *times
        };
        let last = orders.last().map_or("", |one| &*one.verb);
        if times > 1 && !["wait", "watch"].contains(&last) && (!self.restless || named || times > 8)
        {
            // The same answer to the same screen. What it hears about a button is worth one more try
            self.trouble += if named { 1 } else { 2 };
            let most = if self.restless && !named { 12 } else { 3 };
            if self.trouble >= 6 && times > 2 || times > most {
                return self
                    .give_up("The same steps led to the same screen again and again.")
                    .map(|out| Some(Some(out)));
            }
            if named {
                let lines: Vec<String> = does.iter().take(3).map(|one| line(one)).collect();
                let kept = if times > 2 {
                    "So it was not done again. "
                } else {
                    ""
                };
                self.story.push(format!(
                    "You wrote “{}” before, on this same screen, and it led nowhere. {kept}Take another way. When the words of the user do not fit to anything here, they may have been heard wrongly: then ask",
                    lines.join("; ")
                ));
                if times > 2 {
                    self.answer = None;
                    return Ok(Some(None));
                }
            }
        }
        let turns = self.circles(orders, &does, rows);
        if turns > 0 {
            self.trouble += 1;
            if turns > 2 || self.trouble >= 6 {
                return self
                    .give_up("I went in circles between the same places.")
                    .map(|out| Some(Some(out)));
            }
            self.answer = None;
            return Ok(Some(None));
        }
        Ok(None)
    }

    /// Going from A to B, to A and to B again, while nothing on them gets another one. A single line cannot show that, and numbers that run on such
    /// pages hide it. How often this circle was gone, 0 when it is none. The model hears it the first time, and what it wanted next is not done.
    fn circles(&mut self, orders: &[Order], does: &[&Order], rows: &[Row]) -> usize {
        let takes = |one: &Order| ["read", "keep", "keeplink", "ask", "done"].contains(&&*one.verb);
        let placed = |one: &&Order| one.at.is_some() || one.name.is_empty() && one.text.is_empty();
        if orders.iter().any(takes) || does.iter().any(placed) {
            // It takes something along, or works in a picture
            self.trail.clear();
            self.ring = None;
            return 0;
        }
        if does.is_empty() {
            return 0;
        }
        let lines: Vec<String> = does.iter().map(|one| line(one)).collect();
        let shown = rows
            .iter()
            .map(|r| (r.kind, re!(r"\d+").sub("", &r.title)))
            .collect();
        self.trail.push((lines.join("; "), shown));
        let over = self.trail.len().saturating_sub(16);
        self.trail.drain(..over);
        let alike = |a: &Trail, b: &Trail| {
            let both = a.1.intersection(&b.1).count() as f64;
            both >= 0.8 * a.1.len().max(b.1.len()).max(1) as f64
        };
        if let Some((ring, times)) = &mut self.ring {
            // It has been told. One line of the circle may still be the way to where it reads
            let here = &self.trail[self.trail.len() - 1];
            if ring.iter().any(|one| one.0 == here.0) && ring.iter().any(|one| alike(here, one)) {
                *times += 1;
                return if *times > 1 { 3 } else { 0 };
            }
            self.ring = None;
        }
        let long = self.trail.len();
        for size in 2..=4 {
            if long < size {
                break;
            }
            let now = &self.trail[long - size..];
            if now.iter().all(|one| one.0 == now[0].0) {
                continue;
            }
            let mut times = 1;
            while long >= size * (times + 1) {
                let from = long - size * (times + 1);
                let before = &self.trail[from..from + size];
                if !before
                    .iter()
                    .zip(now)
                    .all(|(a, b)| a.0 == b.0 && alike(a, b))
                {
                    break;
                }
                times += 1;
            }
            if times > 1 {
                let ways: Vec<String> = now.iter().map(|one| format!("“{}”", one.0)).collect();
                self.story.push(format!(
                    "You go in circles: {}, again and again, and it brings nothing new. The last line was not done. What you look for may stand on a part that the list does not show: take read on this page. If you know enough, write done. If it is not there, write stuck or ask",
                    ways.join(", then ")
                ));
                self.ring = Some((now.to_vec(), 0));
                return times;
            }
        }
        0
    }

    /// Nearly the same lines were drawn again. Then the hand did something else than was thought, and a third time changes nothing. A result when it
    /// has to end.
    fn repeats(&mut self, orders: &[Order]) -> Done<Option<Outcome>> {
        let now: Vec<(Point, Point)> = orders
            .iter()
            .filter(|one| one.verb == "drag")
            .filter_map(|one| Some((one.at?, one.to.as_ref()?.at?)))
            .collect();
        if now.is_empty() {
            return Ok(None);
        }
        let near = |p: Point, q: Point| (p.0 - q.0).abs().max((p.1 - q.1).abs()) < 45.0;
        let same = now.len() == self.strokes.len()
            && now
                .iter()
                .zip(&self.strokes)
                .all(|(&(a, b), &(c, d))| near(a, c) && near(b, d) || near(a, d) && near(b, c));
        self.alike = if same { self.alike + 1 } else { 0 };
        self.strokes = now;
        let plays = re!(r"\b(?:play\w*|game|yourself|autonom\w*|keep|until)\b", "i");
        if self.alike >= 5 && !plays.has(&self.task) {
            // Swiping in a game is always the same
            let why = "I drew that several times, and it does not come out right.";
            return self.give_up(why).map(Some);
        }
        if self.alike > 0 {
            self.trouble = self.trouble.max(2); // now it pays to think longer
            self.story.push(
                "You have drawn nearly the same again. Look at the picture: what did these drags really do? Take them back with ctrl+z, and then do it in another way: the tool clicked again before each shape, a ready shape, or the pencil along a path"
                    .into(),
            );
        }
        Ok(None)
    }

    /// What was seen when the user began to speak, when all of that is still so.
    fn prepared(&mut self) -> Option<Look> {
        let ready = self.ahead.ready.take();
        let (mut how, now) = if TOOLBAR.has(&self.task) {
            ("tools", None)
        } else {
            crate::ready::holds(&*self.world(), ready.as_ref())
        };
        let mut new = vec![];
        if how == "moves"
            && let Some(ready) = &ready
        {
            // It moves all the time, as a film does. There is no use in waiting until it stands still
            new = self.read(&ready.win);
            let keys = xenode_lines::proof::pressable;
            if keys(&new) != keys(&ready.rows) {
                how = "others";
            }
        }
        self.trace("prepared", [("code", how.into())]);
        let ready = ready.filter(|_| ["used", "moves"].contains(&how))?;
        self.loading = ready.loading;
        self.bare.clear();
        self.restless = how == "moves";
        if self.restless {
            self.shot = now;
            self.size = None;
            return Some((ready.win, new, None));
        }
        self.shot = ready.shot;
        self.size = ready.view.as_ref().map(|one| one.size);
        Some((ready.win, ready.rows, ready.view))
    }

    pub(crate) fn progress(&self) {
        let links: Vec<Value> = self
            .links
            .iter()
            .map(|(n, name, url)| json!([n, name, url]))
            .collect();
        self.emit(
            "progress",
            [
                ("now", (&*self.saying).into()),
                ("story", json!(brief(&self.past(), 20, 20))),
                ("facts", json!(self.facts)),
                ("found", (&*self.found_out).into()),
                ("silent", json!(self.unsure)),
                ("links", json!(links)),
            ],
        );
    }

    /// “Done” was written on a fresh screen, or the screen proved it. Only when a form or a text was handed in without any sign, somebody who did
    /// not do it looks as well. None: there is more to do.
    fn proved(&mut self, out: Outcome) -> Done<Option<Outcome>> {
        if !self.weighty || self.unsure.is_empty() {
            return Ok(Some(out)); // everything had an effect that could be seen
        }
        let Some(why) = self.doubt(&out.summary)? else {
            if self.count > 0 && !self.sought {
                self.sought = true;
                self.story.push(
                    "All of that is carried out, but this screen does not prove it. Go where the result shows, read it there and write done. Change nothing"
                        .into(),
                );
                return Ok(None);
            }
            let summary = out.summary.rstrip(".");
            return Ok(Some(Outcome::new(
                "unverified",
                format!("{summary}. I could not check that on the screen."),
            )));
        };
        if why.is_empty() {
            return Ok(Some(out));
        }
        self.doubts += 1;
        self.found.clone_from(&why);
        let why = why.rstrip(".");
        if self.doubts > 2 {
            return Ok(Some(Outcome::new(
                "unverified",
                format!("I tried that, but I could not confirm it: {why}."),
            )));
        }
        let line = format!(
            "Somebody checked your work and says: {why}. Look whether that is true. If it is, put it right, else write done again"
        );
        self.tell(line, false);
        self.worked = self
            .given
            .0
            .iter()
            .filter(|(given, n)| *n > 0 && !self.unsure.contains(&given.0))
            .map(|one| one.0.clone())
            .collect();
        self.trouble = 2; // now it pays to think longer
        self.sought = false;
        Ok(None)
    }

    /// A question about cookies lies over the page: it is answered with no, once for each window. Nobody has to be asked for that.
    fn refuses(&mut self, win: &Window, rows: &[Row]) -> Done<bool> {
        if !BROWSERS.contains(&&*win.exe)
            || re!(r"\b(?:cookies?|consent|banner|privacy)\b", "i").has(&self.task)
        {
            return Ok(false);
        }
        let Some(no) = consent::refusal(rows) else {
            return Ok(false);
        };
        if !self
            .warned
            .insert(format!("cookies {} {}", win.hwnd, no.title))
            || !self.press_on(win, no, "click")?
        {
            return Ok(false);
        }
        self.changed(&sign(win, rows), 1.2)?;
        self.story.push(format!(
            "A question about cookies lay over the page. It was answered with \"{}\"",
            no.title.head(40)
        ));
        Ok(true)
    }

    /// Once more, an end that is told by a line.
    pub(crate) fn asks(&self, words: impl Into<String>) -> crate::Step {
        end(Outcome::new("asked", words))
    }
}
