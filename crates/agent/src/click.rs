//! Clicks, drags and keys as the model writes them: which control is meant, whether it may be pressed, and what came of it. A place in the picture is
//! checked against the picture.

use crate::{
    Eyes, Given, Next, Photo, Step,
    ask::on_screen,
    at_words, end, first,
    look::sign,
    on_if,
    press::shows,
    quick::{APART, Fingers, No, between, holds},
    words::{ADDS, BARS, BIN, KEEPS, KEYS, NUMBER, OPENS, PROMPT, SEEKS},
};
use xenode_hands::{Done, Outcome, input};
use xenode_lines::{
    listed::{
        BROWSERS, FIELDS, Order, PRESS, Point, again, meant, only_a_clock, rivals, shortlist,
    },
    proof::{COMMIT, looks},
};
use xenode_mind::{
    rows::{BUTTON, CELL, MENU, OPTION, ROW, Rect, Row, SPLIT, TREE, middle},
    window::Window,
};
use xenode_py::{Str, number::round, re};
use xenode_screen::{
    picture::{Filter, Picture},
    windows::SHELLS,
};

/// How far around a place it is compared with the picture, and how much may be different there.
const REACH: f64 = 20.0;
const ALIKE: f64 = 45.0;

fn search_button(name: &str) -> bool {
    re!(r"(?:search(?: icon)?|find results|show results)", "i").is(name.bare())
}

/// What a line of the model means.
#[derive(Clone, Debug, Default)]
pub struct Goal {
    pub row: Option<Row>,
    pub point: Option<(i32, i32)>,
    /// The list does not have it: it was read just now.
    pub beyond: bool,
}

impl Goal {
    fn none(&self) -> bool {
        self.row.is_none() && self.point.is_none()
    }

    fn on(row: Row) -> Goal {
        Goal {
            row: Some(row),
            ..Goal::default()
        }
    }
}

fn holds_point([l, t, w, h]: Rect, (x, y): (i32, i32)) -> bool {
    l <= x && x < l + w && t <= y && y < t + h
}

impl Eyes {
    // ---- which control is meant

    /// A control that the list does not show, because it leaves out the bars of a browser and the rest of a long window. The model knows that
    /// there is one.
    fn beyond(&self, win: &Window, order: &Order) -> Option<Row> {
        let plain = |text: &str| re!(r"[\W_]+").sub("", &text.casefold());
        let wanted = plain(&order.name);
        let found = self.world().rows(win, true).ok()?;
        shortlist(&found, win.rect, false, true)
            .into_iter()
            .find(|r| r.is(PRESS) && r.enabled && wanted.size() > 2 && plain(&r.title) == wanted)
    }

    /// The control that an answer means, or a place in the picture. Nothing when there is none, and the story says why.
    fn target(&mut self, order: &Order) -> Done<Goal> {
        let verb = &*order.verb;
        if order.at.is_none()
            && !order.name.is_empty()
            && self.t.win.hwnd != 0
            && ["click", "double", "right", "hover"].contains(&verb)
            && meant(order, &self.t.listing).is_none()
        {
            let win = self.window()?;
            if win.hwnd == self.t.win.hwnd
                && let Some(row) = self.beyond(&win, order)
            {
                return Ok(Goal {
                    beyond: true,
                    ..Goal::on(row)
                });
            }
        }
        if let Some(at) = order.at {
            let win = self.t.win.clone();
            let Some(view) = self.t.view.clone() else {
                self.show_it(&win);
                let line = format!(
                    "{verb} at {}: you had no picture. Reply look first",
                    at_words(at)
                );
                self.tell(line, false);
                return Ok(Goal::default());
            };
            let (wide, high) = (view.size.0 as f64, view.size.1 as f64);
            if !(0.0 <= at.0 && at.0 < wide && 0.0 <= at.1 && at.1 < high) {
                let line = format!(
                    "{verb} at {}: that is outside the picture, it is {wide} x {high}",
                    at_words(at)
                );
                self.tell(line, false);
                return Ok(Goal::default());
            }
            // It moves there all the time, such as a banner
            let before = self
                .differed
                .iter()
                .any(|one| (one.0 - at.0).abs() < 30.0 && (one.1 - at.1).abs() < 30.0);
            if !self.restless && !before && !self.same_there(&view, at) {
                self.differs_at(verb, at);
                return Ok(Goal::default());
            }
            let point = on_screen(&win, &view, at);
            let [l, t, r, b] = win.rect;
            let all = (r - l) as f64 * (b - t) as f64;
            let size = |r: &Row| r.rect[2] as f64 * r.rect[3] as f64;
            let under = self
                .t
                .listing
                .iter()
                .filter(|r| r.is(PRESS) && holds_point(r.rect, point) && size(r) < 0.2 * all)
                .min_by(|a, b| size(a).total_cmp(&size(b)))
                .cloned();
            let Some(row) = under else {
                return Ok(Goal {
                    point: Some(point),
                    ..Goal::default()
                });
            };
            return self.still_there(order, row);
        }
        let Some(n) = meant(order, &self.t.listing) else {
            let named = if order.name.is_empty() {
                order.n.to_string()
            } else {
                first(&order.name, 60)
            };
            let there = order.n.checked_sub(1).and_then(|n| self.t.listing.get(n));
            let there = there
                .filter(|r| !r.title.is_empty())
                .map_or(String::new(), |r| {
                    format!(". #{} is \"{}\"", order.n, r.title.head(40))
                });
            let line = format!("{verb} {named}: nothing in the list has that name{there}");
            self.tell(line, false);
            return Ok(Goal::default());
        };
        let row = self.t.listing[n].clone();
        self.still_there(order, row)
    }

    /// Only a control counts here. None when there is none, and the story says why.
    pub(crate) fn goal(&mut self, order: &Order) -> Done<Option<Row>> {
        Ok(self.target(order)?.row)
    }

    /// The same control as it is now, when something was done since the list was made.
    fn still_there(&mut self, order: &Order, row: Row) -> Done<Goal> {
        if !self.t.moved {
            return Ok(Goal::on(row));
        }
        let old = self.t.win.hwnd;
        (self.t.win, self.t.rows) = self.look()?;
        if self.t.win.hwnd != old {
            self.story.push(format!(
                "{} {}: not done, another window had come up",
                order.verb,
                order.name.head(60)
            ));
            return Ok(Goal::default());
        }
        let Some(n) = again(&row, &self.t.rows) else {
            let line = format!(
                "{} {}: that control is not there any more",
                order.verb,
                row.title.head(60)
            );
            self.tell(line, false);
            return Ok(Goal::default());
        };
        Ok(Goal::on(self.t.rows[n].clone()))
    }

    fn differs_at(&mut self, verb: &str, at: Point) {
        self.differed.push(at);
        let line = format!(
            "{verb} at {}: not done, it looks different there now",
            at_words(at)
        );
        self.tell(line, false);
    }

    /// Whether this place still looks as in the picture that the answer is about.
    fn same_there(&self, view: &Photo, at: Point) -> bool {
        let Some(part) = around(view, at) else {
            return false;
        };
        let old = view.grey.crop(part);
        let [l, t, ..] = self.t.win.rect;
        let on = |edge: i32, dots: i32| round(edge as f64 + dots as f64 / view.scale) as i32;
        let place = [
            on(l, part[0]),
            on(t, part[1]),
            on(l, part[2]),
            on(t, part[3]),
        ];
        let Ok(now) = self.world().shot(place, 0, false) else {
            return false;
        };
        let now = now
            .picture
            .grey()
            .resize(old.wide, old.high, Filter::Bicubic);
        old.difference(&now).mean() < ALIKE
    }

    /// The same, in a picture of the whole window that was taken for that.
    fn as_seen(&self, now: &Picture, view: &Photo, at: Point) -> bool {
        let Some(part) = around(view, (at.0.trunc(), at.1.trunc())) else {
            return false;
        };
        let on = |dots: i32| round(dots as f64 / view.scale) as i32;
        let place = [
            on(part[0]),
            on(part[1]),
            on(part[2]).max(on(part[0]) + 1),
            on(part[3]).max(on(part[1]) + 1),
        ];
        if place[0] >= now.wide as i32 || place[1] >= now.high as i32 {
            return false;
        }
        let place = [
            place[0],
            place[1],
            place[2].min(now.wide as i32),
            place[3].min(now.high as i32),
        ];
        let old = view.grey.crop(part);
        let now = now
            .crop(place)
            .grey()
            .resize(old.wide, old.high, Filter::Box);
        old.difference(&now).mean() < ALIKE
    }

    /// Whether this is the X in the corner of the window: it closes all of its tabs.
    pub(crate) fn shuts(&self, order: &Order) -> bool {
        let row = if order.at.is_none() {
            meant(order, &self.t.listing).map(|n| &self.t.listing[n])
        } else {
            None
        };
        let [l, t, r, _] = self.t.win.rect.map(f64::from);
        let (x, y) = match (order.at, &self.t.view, row) {
            (Some(at), Some(view), _) => (l + at.0 / view.scale, t + at.1 / view.scale),
            (_, _, Some(row)) if row.kind == BUTTON => {
                let [x, y, w, h] = row.rect.map(f64::from);
                (x + w / 2.0, y + h / 2.0)
            }
            _ => return false,
        };
        let name = row.map_or(&order.name, |row| &row.title);
        let name = if name.is_empty() { "x" } else { name };
        r - 60.0 < x
            && x <= r
            && t <= y
            && y < t + 44.0
            && re!(r"(?:the )?(?:x\b|clos|schlie|ferm|cerr)", "i").starts(name)
    }

    // ---- a click

    pub(crate) fn on_click(&mut self, order: &Order) -> Step {
        let plain = order.verb == "click";
        if plain && self.start_windows.contains(&self.t.win.hwnd) && self.shuts(order) {
            return self.on_close();
        }
        if plain && let Some(went) = self.past_the_taskbar(order)? {
            return Ok(went);
        }
        let filled = plain && !self.entered.is_empty();
        let button = if filled {
            meant(order, &self.t.listing).map(|n| self.t.listing[n].clone())
        } else {
            None
        };
        let name = button
            .as_ref()
            .map(|row| row.title.clone())
            .filter(|title| !title.is_empty())
            .unwrap_or_else(|| order.name.clone());
        let keeps = filled && KEEPS.starts(&name);
        if keeps
            && button.is_none_or(|row| row.is(&[BUTTON, SPLIT]))
            && let Some(why) = self.proof(&format!("click \"{}\"", name.head(40)))?
        {
            return Ok(why);
        }
        self.t.agreed.clear();
        self.clicked = None;
        self.led = false;
        self.was_at = if order.verb != "right" && OPENS.has(&self.words()) {
            self.page_address(&self.t.win)
        } else {
            String::new()
        };
        let held: Vec<&str> = order.text.split('+').collect();
        self.holding = ["ctrl", "shift", "alt"]
            .into_iter()
            .filter(|key| held.contains(key))
            .collect();
        let result = self.click_it(order);
        self.holding.clear();
        let mut result = result?;
        let ok = self.clicked.as_ref().map(|one| one.ok);
        if keeps && self.t.moved && !self.t.still && ok == Some(true) {
            self.entered.clear(); // the next form begins anew
            self.refuted = 0;
        }
        if plain
            && order.text.is_empty()
            && order.at.is_none()
            && self.t.still
            && !matches!(result, Next::End(_))
            && self.opens_the_link(order)?
        {
            result = Next::Again;
        }
        // The reason shows the way around it
        if ok == Some(false)
            && let Some(line) = self.story.last_mut()
            && line.ends_with(": that did not work")
            && let Some(clicked) = &self.clicked
        {
            if !clicked.over.is_empty() {
                *line += &format!(
                    ", another window lies over that place: {}. Move that one away, close it if it came up by itself, or take another way",
                    clicked.over
                );
            } else if clicked.stale {
                *line += ", it moved just then. Look where it is now";
            }
        }
        Ok(result)
    }

    /// The page did nothing with a click on a link, but the link says where it leads.
    fn opens_the_link(&mut self, order: &Order) -> Done<bool> {
        let Some(n) = meant(order, &self.t.listing) else {
            return Ok(false);
        };
        let row = self.t.listing[n].clone();
        let still = self
            .story
            .last()
            .is_some_and(|line| line.ends_with("nothing on the screen changed"));
        let Some(url) = self.leads(&self.t.win, &row).filter(|_| still) else {
            return Ok(false);
        };
        let came = self.visit(&url)?.0;
        if came.is_empty() {
            return Ok(false);
        }
        self.did();
        self.patient = true;
        self.good += 1;
        self.kept = None;
        self.t.still = false;
        self.trouble = (self.trouble - 1).max(0);
        self.story.pop();
        self.story.push(format!(
            "click \"{}\": the page did not react, so the address of the link was opened: {came}",
            row.title.head(60)
        ));
        Ok(true)
    }

    fn click_it(&mut self, order: &Order) -> Step {
        let verb = &*order.verb;
        let goal = self.target(order)?;
        if goal.none() {
            return Ok(Next::Again);
        }
        let row = goal.row.as_ref();
        if let Some(row) = row
            && self.typed.iter().all(|(field, _)| SEEKS.has(field))
        {
            let several = rivals(&self.task, row, &self.t.rows);
            let asked: Vec<&str> = re!(r"Do you mean (.*?)\?").all(&self.task);
            if let [some @ .., last] = &several[..]
                && !asked.join(" ").contains(&several[0])
            {
                let some = some[..some.len().min(4)].join(", ");
                return self.asks(format!("Do you mean {some} or {last}?"));
            }
        }
        let name = match row {
            Some(row) if row.title.is_empty() => "the field without a name".to_owned(),
            Some(row) => row.title.clone(),
            None if order.name.is_empty() => "that place".to_owned(),
            None => order.name.clone(),
        };
        let short = first(&name, 60);
        let before = self.before();
        let key = (verb.to_owned(), name.clone(), goal.point, self.spot);
        let doing = format!("{verb} \"{short}\"");
        // “Add an item” can be the field, not the button. A click into it sends nothing
        let field = match (row, goal.point) {
            (Some(row), _) => row.is(FIELDS),
            (None, Some(point)) => {
                let holds = |r: &Row| r.is(FIELDS) && holds_point(r.rect, point);
                self.t.rows.iter().any(holds)
            }
            _ => false,
        };
        let commits = !field && COMMIT.starts(&name);
        let risky = verb != "right"
            && (self.risky(&name, row) || order.at.is_some() && self.risky(&order.name, None));
        if self.sought && (risky || commits || row.is_none_or(|row| !looks(row))) {
            return self.only_look(&doing);
        }
        let tried = self.dead.get(&key).copied().unwrap_or(0);
        if tried > 0 {
            let late = self.changed(&sign(&before.0, &before.1), 5.0)? && {
                let title = self.look()?.0.title;
                title != before.0.title || !only_a_clock(&before.1, &self.look()?.1)
            };
            if late || tried > 1 {
                let what = if late {
                    "the first one worked, only slowly"
                } else {
                    "refused, it did nothing twice. Take another way"
                };
                self.tell(format!("{doing}: {what}"), late);
                return Ok(Next::Again);
            }
        }
        let given: Given = (
            name.clone(),
            row.and_then(|row| row.above.clone()),
            self.texts(),
        );
        if self.unsure.contains(&name) && self.typed.is_empty() && self.given.get(&given) == 0 {
            // An earlier try did that, and nothing was filled in since
            self.given.set(given.clone(), 1);
            self.silent.set(given.clone(), 1);
        }
        if commits
            && ADDS.starts(&name)
            && verb != "right"
            && given.2.is_empty()
            && let Some(n) = self.worked_before(&given)
        {
            self.worked.remove(n); // the line above may tell another price or number by now
            self.asked_again = true; // the same answer to the same screen is what it was asked for
            return self.refuse(format!(
                "{doing}: refused once. It worked the first time, so it would be there twice. Put right what the check found wrong instead, or write done and say how it is now. Only when the task wants one more of it, write this again"
            ));
        }
        let twice = commits
            && self.given.get(&given) > 0
            && (!given.2.is_empty() || self.unsure.contains(&name));
        if twice && let Some(why) = self.once_more(&doing, &name, &given)? {
            return Ok(why);
        }
        if risky || twice {
            let often = twice || self.given.get(&given) > 0 || self.sent.contains(&short);
            let no = format!("Okay, I did not click {}.", name.head(40));
            if let Some(why) = self.decide(&doing, "Click", &name, row, often, &no)? {
                return Ok(why);
            }
        }
        let folder = if commits {
            self.world().dialog_folder(&self.t.win)
        } else {
            String::new()
        };
        let win = self.t.win.clone();
        let good = match (row, goal.point) {
            (Some(row), _) => self.press_it(&win, row, verb, goal.beyond)?,
            (None, Some(point)) => self.press_at(&win, point, verb)?,
            _ => false,
        };
        if !good {
            if risky || twice {
                self.story.pop();
            }
            return self.refuse(format!("{doing}: that did not work"));
        }
        self.did();
        self.led |= verb == "click"
            && BROWSERS.contains(&win.exe.as_str())
            && row.is_some_and(|row| row.is(&[BUTTON, SPLIT]) && search_button(&row.title));
        // Another chat in the list takes nothing
        let takes = row.is_none_or(|row| row.is(&[BUTTON, SPLIT, MENU]));
        let mut what = self.effect(&before, 1.2, takes)?;
        self.given.add(given.clone(), 1);
        if !folder.is_empty()
            && !what.is_empty()
            && self.world().dialog_folder(&self.t.win).is_empty()
        {
            what += &format!(". It is in the folder {folder} now"); // that dialog is closed now
            self.kept_in = folder;
        }
        if commits && (what.is_empty() || self.slow) {
            self.silent.set(given, 1);
            self.unsure.insert(name.clone());
        } else {
            self.unsure.remove(&name);
        }
        if risky || twice {
            return self.settled(&doing, &before, what);
        }
        self.t.still = what.is_empty();
        if what.is_empty() {
            *self.dead.entry(key).or_default() += 1;
            what = "nothing on the screen changed".into();
            if self.doubts > 0 && row.is_some_and(|row| row.is(&[ROW, CELL, TREE, OPTION])) {
                what += ". When the list itself already shows what you wanted to see, that is enough: write done";
            }
        }
        self.tell(format!("{doing}: {what}"), !self.t.still);
        Ok(Next::On)
    }

    /// This button worked before a check said that the result is not right.
    fn worked_before(&self, given: &Given) -> Option<usize> {
        let plain = |text: &Option<String>| NUMBER.sub("#", text.as_deref().unwrap_or(""));
        self.worked.iter().position(|one| {
            one.2.is_empty()
                && one.0 == given.0
                && (one.1 == given.1
                    || plain(&one.1) == plain(&given.1)
                        && !self.t.rows.iter().any(|r| Some(&r.title) == one.1.as_ref()))
        })
    }

    /// The same form a second time. None: it may be handed in once more.
    fn once_more(&mut self, doing: &str, name: &str, given: &Given) -> Done<Option<Next>> {
        let silent = self.silent.get(given);
        if !self.found.is_empty() && silent == 0 && self.warned.insert(format!("again {name}")) {
            return self
                .refuse(format!(
                    "{doing}: not done once more. It was done already, and the check did not find it, so this place does not seem to keep it. Look once more, press f5 if that helps. If it is still not there, write stuck and say what was not kept"
                ))
                .map(Some);
        }
        if silent == 1 && BROWSERS.contains(&&*self.t.win.exe) {
            self.silent.add(given.clone(), 1);
            for combo in ["alt+d", "alt+enter"] {
                self.hit(combo)?; // the form stays as it is in its own tab
            }
            self.did();
            return self
                .refuse(format!(
                    "{doing}: not done a second time. It may have been saved without a sign, so here is the same page in a new tab. Look there whether it is listed. If it is, write done. If it is not, go back to the tab with the form and press it again"
                ))
                .map(Some);
        }
        if silent == 1 || silent == 2 && self.count == self.hinted {
            self.hinted = self.count;
            let what = if silent == 1 {
                "It may have been saved without a sign. First look where it would be listed: scroll, close this form or press f5. Press it again only when it is not there"
            } else {
                "You have not looked yet. Write \"press f5\" now, then see whether it is listed"
            };
            self.tell(
                format!("{doing}: not done a second time yet. {what}"),
                false,
            );
            self.silent.add(given.clone(), 1);
            return Ok(Some(Next::Again));
        }
        Ok(None)
    }

    /// Only the pointer goes there: a menu opens, or a hint.
    pub(crate) fn on_hover(&mut self, order: &Order) -> Step {
        if let Some(went) = self.past_the_taskbar(order)? {
            return Ok(went);
        }
        let goal = self.target(order)?;
        if goal.none() {
            return Ok(Next::Again);
        }
        let (win, before) = (self.t.win.clone(), self.before());
        let rect = goal.row.as_ref().map(|row| row.rect);
        let point = match (rect, goal.point) {
            (Some(rect), _) => middle(rect),
            (None, point) => point.unwrap_or_default(),
        };
        let name = goal.row.map_or_else(
            || {
                if order.name.is_empty() {
                    "that place".into()
                } else {
                    order.name.clone()
                }
            },
            |row| row.title,
        );
        let short = first(&name, 60);
        self.before_it(&win, rect);
        if !self.held(|eyes| eyes.hand(point, "hover"))? {
            return self.refuse(format!("hover \"{short}\": that did not work"));
        }
        self.did();
        if self
            .behind()
            .is_some_and(|after| KEYS.contains(&&*after.verb))
        {
            // The pointer only says where the next keys go
            self.good += 1;
            self.story
                .push(format!("hover \"{short}\": the pointer is there"));
            self.sleep(0.04);
            return Ok(Next::On);
        }
        let what = self.effect(&before, 0.9, false)?;
        let good = !what.is_empty();
        let what = if good { what } else { "nothing opened".into() };
        self.tell(format!("hover \"{short}\": {what}"), good);
        Ok(Next::Again)
    }

    // ---- a drag

    /// In a drawing program the line that was just drawn stays selected, and a drag that begins at its end bends it instead of drawing the next
    /// one. So the next line begins at its other end. It looks the same.
    fn far_end(&self, order: &mut Order) -> Option<(Point, Point)> {
        self.t.view.as_ref()?;
        let start = order.at?;
        let to = order.to.as_mut()?;
        let last = to.at?;
        let there = |q: Point| {
            self.stroke.is_some_and(|(a, b)| {
                [a, b]
                    .iter()
                    .any(|one| (q.0 - one.0).abs().max((q.1 - one.1).abs()) < 10.0)
            })
        };
        if there(start) && !there(last) {
            order.at = Some(last);
            to.at = Some(start);
            if let Some(points) = &mut order.points {
                points.reverse();
            }
        }
        Some((start, last))
    }

    pub(crate) fn on_drag(&mut self, order: &mut Order) -> Step {
        let ends = self.far_end(order);
        let Some(points) = order.points.clone() else {
            let view = self.t.view.clone();
            let placed = order.at.is_some() && order.to.as_ref().is_some_and(|to| to.at.is_some());
            let said = match view.filter(|_| placed) {
                Some(view) => self.swift(order, &view)?,
                None => self.drag_it(order)?,
            };
            self.stroke = ends;
            return Ok(said);
        };
        // Along a path: a line in a paint program
        if self.sought {
            return self.only_look("drag");
        }
        let win = self.t.win.clone();
        let path: Vec<(i32, i32)> = match &self.t.view {
            Some(view) => points.iter().map(|at| on_screen(&win, view, *at)).collect(),
            None => vec![],
        };
        self.make_room(&path);
        self.hands.guard(win.hwnd)?;
        let world = self.world();
        let inside = |n: usize| {
            path.get(n)
                .is_some_and(|&(x, y)| world.part_of(world.window_at(x, y).as_ref(), &win))
        };
        let (Some(from), Some(to)) = (path.first().copied(), path.last().copied()) else {
            return self.refuse("drag: refused, that path leaves the window");
        };
        if ![0, path.len() / 2, path.len() - 1].into_iter().all(inside) {
            return self.refuse("drag: refused, that path leaves the window");
        }
        let before = sign(&win, &self.t.rows);
        self.before_it(&win, None);
        self.body().step("drag");
        self.hand(from, "drag")?;
        self.mine = Some(to);
        let drawn = self.body().trace(&path)?;
        self.did();
        let good = self.changed(&before, 1.2)? && drawn;
        self.good += usize::from(good);
        self.stroke = ends;
        let name = if order.name.is_empty() {
            String::new()
        } else {
            format!(" ({})", order.name.head(40))
        };
        let tail = if good {
            ""
        } else {
            ": nothing on the screen changed"
        };
        self.tell(
            format!("drag along {} points{name}{tail}", path.len()),
            good,
        );
        on_if(good)
    }

    /// From one control to another, or with a question to the user.
    fn drag_it(&mut self, order: &Order) -> Step {
        if self.sought {
            return self.only_look("drag");
        }
        let Some(to) = order.to.clone() else {
            return Ok(Next::Again);
        };
        let (mut ends, mut names) = (vec![], vec![]);
        for one in [order, &to] {
            let goal = self.target(one)?;
            let place = goal.row.as_ref().map(|row| middle(row.rect));
            let Some(place) = goal.point.or(place) else {
                return Ok(Next::Again);
            };
            names.push(goal.row.map_or(String::new(), |row| row.title));
            ends.push(place);
        }
        let wanted = if to.name.is_empty() {
            &order.name
        } else {
            &to.name
        };
        if BIN.has(&format!("{wanted} {}", names[1])) {
            let or = |a: &String, b: &String| if a.is_empty() { b.clone() } else { a.clone() };
            let what = format!(
                "Put \"{}\" into the {}",
                or(&names[0], &order.name).head(60),
                or(&names[1], wanted).head(40)
            );
            if !self.allowed(&what)? {
                return end(Outcome::new("blocked", "Okay, I left it.").with("kept", true));
            }
        }
        let win = self.t.win.clone();
        let before = sign(&win, &self.t.rows);
        let pulled = self.pull(&win, ends[0], ends[1])?;
        self.did();
        let good = self.changed(&before, 1.2)? && pulled;
        let tail = if good {
            ""
        } else {
            ": nothing on the screen changed"
        };
        self.tell(
            format!(
                "drag \"{}\" to \"{}\"{tail}",
                order.name.head(40),
                to.name.head(40)
            ),
            good,
        );
        on_if(good)
    }

    /// From one place of the picture to another. A quick one is enough mostly. When the thing did not come along, it goes slowly once more: lists
    /// and the desktop need a moment to take hold.
    fn swift(&mut self, order: &Order, view: &Photo) -> Step {
        if self.sought {
            return self.only_look("drag");
        }
        let win = self.t.win.clone();
        let (Some(from), Some(to)) = (order.at, order.to.as_ref().and_then(|to| to.at)) else {
            return Ok(Next::Again);
        };
        let (wide, high) = (view.size.0 as f64, view.size.1 as f64);
        let inside = |at: Point| 0.0 <= at.0 && at.0 < wide && 0.0 <= at.1 && at.1 < high;
        let ends = [on_screen(&win, view, from), on_screen(&win, view, to)];
        let bin = |r: &Row| BIN.has(&r.title) && ends.iter().any(|one| holds_point(r.rect, *one));
        if !inside(from) || !inside(to) || self.t.listing.iter().any(bin) {
            return self.drag_it(order); // with its question
        }
        self.check()?;
        self.make_room(&ends);
        self.hands.guard(win.hwnd)?;
        let world = self.world();
        let now = world.bare(win.rect)?;
        if !self.restless
            && let Some(other) = [from, to]
                .into_iter()
                .find(|at| !self.as_seen(&now, view, *at))
        {
            self.differs_at("drag", other);
            return Ok(Next::Again);
        }
        let before = sign(&win, &self.t.rows);
        let [l, t, ..] = win.rect;
        let near = |whole: &Picture, (x, y): (i32, i32)| {
            let (x, y) = (x - l, y - t);
            whole.crop([
                (x - 40).max(0),
                (y - 40).max(0),
                (x + 40).min(whole.wide as i32),
                (y + 40).min(whole.high as i32),
            ])
        };
        let was = ends.map(|one| near(&now, one));
        if !self.hurry {
            self.before_it(&win, None);
        }
        self.body().step("drag");
        let body = self.body().clone();
        let mut at = None;
        let mut shown = |x: i32, y: i32| {
            at = Some((x, y));
            shows(&body, x, y, "drag");
        };
        let mut fingers = Fingers::new(&body, &win);
        fingers.shown = Some(&mut shown);
        let way = ends.map(|(x, y)| ((x - l) as f64, (y - t) as f64));
        let dragged = fingers.drag(&way, 0.08);
        drop(fingers);
        self.mine = at.or(self.mine);
        match dragged {
            Err(No::Halt(halt)) => return Err(halt),
            Err(No::Over(why) | No::Wrong(why)) => {
                return self.refuse(format!("drag \"{}\": not done, {why}", order.name.head(40)));
            }
            Ok(()) => {}
        }
        self.did();
        let moved = || {
            let Ok(new) = world.bare(win.rect) else {
                return false;
            };
            was.iter().zip(ends).any(|(old, one)| {
                let new = near(&new, one);
                (new.wide, new.high) == (old.wide, old.high)
                    && holds(&between(old, &new, APART), old.wide, 6)
            })
        };
        let until = self.now() + 0.25;
        let mut good = moved();
        while !good && self.now() < until {
            self.check()?;
            good = moved(); // Windows gives out one picture for each that the monitor shows
        }
        if !good {
            good = self.pull(&win, ends[0], ends[1])? && moved();
        }
        if good && !self.hurry {
            good = self.changed(&before, 1.2)?;
        }
        self.good += usize::from(good);
        let named = |name: &str, head: &str, at: Point| {
            if name.is_empty() {
                format!("{head}{},{}", round(at.0), round(at.1))
            } else {
                first(name, 40)
            }
        };
        let goal = order.to.as_ref().map_or("", |to| &*to.name);
        let tail = if good {
            ""
        } else {
            ": nothing on the screen changed"
        };
        self.tell(
            format!(
                "drag \"{}\" to \"{}\"{tail}",
                named(&order.name, "from ", from),
                named(goal, "", to)
            ),
            good,
        );
        on_if(good)
    }

    // ---- keys

    pub(crate) fn on_press(&mut self, order: &Order) -> Step {
        let text = &*order.text;
        if order.name == "ask" {
            // It opens a command line, ends an app or locks the PC
            let what = if text == "win+l" {
                "I would lock the PC. After that I can't hear you until somebody unlocks it".into()
            } else {
                format!("I would press {text}")
            };
            if !self.permits(&what, "") {
                self.check()?;
                return end(Outcome::done("Okay, I left it."));
            }
            if text == "win+l" {
                self.world().lock();
                return end(Outcome::done("The PC is locked."));
            }
        }
        if ["win+tab", "ctrl+alt+tab"].contains(&text.partition(" x").0) {
            let open = self.body().open_windows().told(0).join(", ");
            self.story.push(format!(
                "press {text}: not needed. Open are: {open}. “open NAME” goes there, with several windows “open NAME 2”. When they only want to know them, write done and name them"
            ));
            return Ok(Next::Again);
        }
        if let Some(m) = re!(r"alt\+tab(?: x(\d+))?").full(text) {
            let steps = m.get(1).and_then(|n| n.parse().ok()).unwrap_or(1);
            if let Some(win) = self.body().open_windows().before(steps) {
                let (mut what, there) = self.body().reach(&win)?;
                self.did();
                self.good += usize::from(there);
                self.kept = None;
                if what.is_empty() {
                    what = format!("{} does not come to the front", self.name(&win));
                }
                self.tell(format!("press {text}: {what}"), there);
                return Ok(Next::Again);
            }
        }
        if self.strayed(&format!("press {text}")) {
            return Ok(Next::Again);
        }
        // Behind the title of an entry Enter saves, behind its day it only takes the day
        let entry = self
            .entered
            .iter()
            .find(|one| one.0 == self.cursor)
            .map_or("0", |one| &one.1);
        let keeps = ["ctrl+s", "ctrl+enter"].contains(&text)
            || text == "enter"
                && !re!(r"\d").has(entry)
                && self
                    .t
                    .rows
                    .iter()
                    .any(|r| r.is(&[BUTTON, SPLIT]) && KEEPS.starts(&r.title));
        if keeps
            && !self.entered.is_empty()
            && self.t.win.exe != "notepad.exe"
            && let Some(why) = self.proof(&format!("press {text}"))?
        {
            return Ok(why);
        }
        let console = self.t.rows.iter().any(|r| r.console);
        if text.starts_with("enter") && (console || SHELLS.contains(&&*self.t.win.exe)) {
            self.countdown("Run", None)?; // whoever speaks now stops it
            if console {
                return self.command(text);
            }
        }
        if self.painted()
            && self
                .behind()
                .is_some_and(|after| KEYS.contains(&&*after.verb))
        {
            // Such an app takes one key after the other from a queue. What came of them shows after the last one
            self.hit(text)?;
            self.did();
            self.good += 1;
            self.story.push(format!("press {text}: pressed"));
            self.sleep(0.05);
            return Ok(Next::On);
        }
        self.press_keys(text)
    }

    fn press_keys(&mut self, text: &str) -> Step {
        let combo = text.partition(" x").0;
        if self.t.moved && ["enter", "space", "ctrl+enter", "alt+s", "delete"].contains(&combo) {
            // A question may have come up that the last list does not show
            (self.t.win, self.t.rows) = self.look()?;
        }
        self.t.agreed.clear();
        if ["enter", "space", "ctrl+enter"].contains(&combo) {
            let texts = self.texts();
            let form = self.given.0.iter().find(|(key, n)| {
                *n > 0 && !key.2.is_empty() && self.unsure.contains(&key.0) && key.2 == texts
            });
            if let Some((form, _)) = form {
                let line = format!(
                    "press {text}: refused, that could send the same form a second time. \"{}\" may have worked without a sign. Look where it would be listed",
                    form.0.head(40)
                );
                return self.refuse(line);
            }
        }
        if let Some(why) = self.enter(combo)? {
            return Ok(why);
        }
        let (before, agreed) = (self.before(), self.t.agreed.clone());
        // The yes was for one time
        self.hit(if agreed.is_empty() { text } else { combo })?;
        self.did();
        self.led |= text == "enter"
            && agreed.is_empty()
            && BROWSERS.contains(&before.0.exe.as_str())
            && before
                .1
                .iter()
                .any(|row| row.focused && row.is(FIELDS) && SEEKS.has(&row.title));
        let mut what = self.effect(&before, 1.2, true)?;
        if text == "ctrl+s" {
            let name = self.saved()?;
            if !name.is_empty() {
                let more = if what.is_empty() {
                    String::new()
                } else {
                    format!("; {what}")
                };
                what = format!("\"{name}\" is saved, nothing in it is unsaved{more}");
                self.saw.push(what.clone());
            }
        }
        if !agreed.is_empty() {
            return self.settled(&agreed, &before, what);
        }
        self.t.still = what.is_empty() && !["ctrl+s", "ctrl+c", "ctrl+a", "tab"].contains(&text);
        if what.is_empty() {
            what = "nothing on the screen changed".into();
        }
        self.tell(format!("press {text}: {what}"), !self.t.still);
        Ok(Next::On)
    }

    /// Enter in a terminal: the command runs. What comes of it stands in the list, so it is waited for as long as that does not take long.
    fn command(&mut self, text: &str) -> Step {
        self.hit(text)?;
        self.did();
        let over = self.run_out(5.0, 4.0)?;
        self.kept = None;
        self.good += 1;
        let did = if over {
            "the command has run"
        } else {
            "the command runs"
        };
        self.t.did.push(did.into());
        let what = if over {
            "the command is finished. What came out stands in “command line”"
        } else {
            "the command is still running, or it asks something: see the end of “command line”. “wait” waits until it is finished"
        };
        self.story.push(format!("press {text}: {what}"));
        Ok(Next::Again)
    }

    /// Wait until the command in this terminal is finished: it stands there ready for the next one. False when it goes on, or when nothing more
    /// comes for a while: then it may ask something.
    pub(crate) fn run_out(&mut self, seconds: f64, quiet: f64) -> Done<bool> {
        let until = self.now() + seconds;
        let (mut last, mut since) = (None, self.now());
        while self.now() < until {
            self.check()?;
            let Ok(pane) = self.world().console(&self.t.win) else {
                return Ok(false);
            };
            let text = pane.map_or(String::new(), |one| one.1.rbare().to_owned());
            let ready = PROMPT.has(&text);
            if last.as_ref() != Some(&text) {
                (last, since) = (Some(text), self.now());
            } else if self.now() - since > if ready { 0.45 } else { quiet } {
                return Ok(ready);
            }
            self.sleep(0.08);
        }
        Ok(false)
    }

    /// An open app in the taskbar, or the task view: the way over it is slow, and its little windows can neither be read nor used. So it goes to
    /// the window itself.
    fn past_the_taskbar(&mut self, order: &Order) -> Done<Option<Next>> {
        if !BARS.contains(&&*self.t.win.cls) || order.at.is_some() {
            return Ok(None);
        }
        let Some(n) = meant(order, &self.t.listing) else {
            return Ok(None);
        };
        let row = self.t.listing[n].clone();
        let body = self.body().clone();
        let open = body.open_windows();
        let view = re!(
            r"(?:task view|aktive anwendungen|vista de tareas|applications actives)",
            "i"
        );
        if row.id.casefold().contains("taskview") || view.starts(&row.title) {
            self.story.push(format!(
                "The task view is not needed. Open are: {}. “open NAME” goes there, with several windows “open NAME 2”",
                open.told(0).join(", ")
            ));
            return Ok(Some(Next::Again));
        }
        let Some(m) = re!(r"(.+?)\s+[-–]\s+(\d+)\s+\D+").full(&row.title) else {
            return Ok(None);
        };
        let group = open.groups().into_iter().find(|one| one.0 == m[1]);
        let some: Vec<Window> = match group {
            Some((_, some)) => some,
            None => {
                let found = open.find(&m[1]);
                if found.several.is_empty() {
                    found.win.into_iter().collect()
                } else {
                    found.several
                }
            }
        };
        if some.len() > 1 {
            let name = &m[1];
            self.story.push(format!(
                "{name} has {} windows: {}. “open {name} 2” goes to the second one",
                some.len(),
                open.numbered(name, &some, 0)
            ));
            return Ok(Some(Next::Again));
        }
        let Some(win) = some.first().filter(|_| order.verb == "click") else {
            return Ok(None);
        };
        let (what, there) = body.reach(win)?;
        if !there {
            return Ok(None);
        }
        self.did();
        self.patient = true;
        self.good += 1;
        self.kept = None;
        let line = format!("click \"{}\": {what}", row.title.head(60));
        self.tell(line, true);
        Ok(Some(Next::Again))
    }

    /// The calculator takes keys without a field.
    pub(crate) fn calculator(&self) -> bool {
        self.t.win.title == "Calculator" && self.t.win.exe == "applicationframehost.exe"
    }

    /// Nothing but a key.
    pub(crate) fn key(&self, code: u16) -> Done<()> {
        self.body().send(&input::chord(&[code]))?;
        Ok(())
    }
}

/// The part of the picture around a place that is compared.
fn around(view: &Photo, (x, y): Point) -> Option<[i32; 4]> {
    let part = [
        (x - REACH).max(0.0) as i32,
        (y - REACH).max(0.0) as i32,
        (x + REACH).min(view.size.0 as f64) as i32,
        (y + REACH).min(view.size.1 as f64) as i32,
    ];
    (part[2] - part[0] >= 2 && part[3] - part[1] >= 2).then_some(part)
}
