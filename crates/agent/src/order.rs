//! The smaller lines: keep, read, scroll, wait, note, volume, and what counts next time as well.

use crate::{Drawing, Eyes, Follow, Next, Step, look::sign, on_if};
use serde_json::json;
use xenode_hands::{Done, forms::code_in, steps::plain};
use xenode_lines::{
    listed::{BROWSERS, FIELDS, Order, meant, private},
    research,
};
use xenode_memory::Kind;
use xenode_mind::{
    privacy::{masked, without_codes},
    rows::{BUTTON, CELL, COMBO, LIST, OPTION, ROW, Rect, Row, TREE, inside, middle},
    styles,
    window::Window,
    withheld::{PROTECTED_TEXT, valued},
};
use xenode_py::{Str, re, re::number};
use xenode_screen::glance::differs;

const HIDDEN: &str = "[hidden]";

fn scroll_list<'a>(row: &'a Row, rows: &'a [Row]) -> &'a Row {
    if row.kind != COMBO || row.title.is_empty() || row.expanded == Some(0) {
        return row;
    }
    let [x, y, wide, tall] = row.rect;
    let mut lists = rows.iter().filter(|list| {
        let [l, t, w, h] = list.rect;
        list.kind == LIST
            && list.title == row.title
            && w > 0
            && h > 0
            && l < x + wide
            && x < l + w
            && (t - y - tall).abs().min((y - t - h).abs()) <= tall.max(24)
    });
    match (lists.next(), lists.next()) {
        (Some(list), None) => list,
        _ => row,
    }
}

impl Eyes {
    pub(crate) fn on_now(&mut self, order: &Order) -> Step {
        self.saying = crate::first(&order.text, 80);
        self.progress();
        Ok(Next::On)
    }

    pub(crate) fn on_say(&mut self, order: &Order) -> Step {
        self.emit("told", [("text", order.text.head(2000).into())]);
        Ok(Next::On)
    }

    /// A comparison needs many things.
    pub(crate) fn on_keep(&mut self, text: &str) -> Step {
        let text = crate::first(&text.squash(), 400);
        if !self.facts.contains(&text) {
            let kept = if text.contains("[link ") {
                text
            } else {
                masked(&text, false)
            };
            self.facts.push(kept);
            let over = self.facts.len().saturating_sub(60);
            self.facts.drain(..over);
        }
        Ok(Next::On)
    }

    // ---- pages, their links, notes

    /// The number of an address. The same address keeps its number.
    fn number(&mut self, name: &str, url: &str) -> usize {
        let url = research::address(url);
        if let Some(one) = self.links.iter().find(|one| one.2 == url) {
            return one.0;
        }
        let n = self.links.iter().map(|one| one.0).max().unwrap_or(0) + 1;
        self.links.push((n, crate::first(name, 160), url));
        n
    }

    /// [link 12] in a text becomes the address.
    pub(crate) fn with_links(&self, text: &str) -> String {
        re!(r"\[link (\d+)\]").sub_with(text, 0, |m| {
            let n = number(&m[1]).unwrap_or(0) as usize;
            let known = self.links.iter().find(|one| one.0 == n);
            known.map_or(String::new(), |one| one.2.clone())
        })
    }

    fn page_links(&self, win: &Window) -> Vec<(String, String)> {
        if !BROWSERS.contains(&&*win.exe) {
            return vec![];
        }
        self.world().links(win).unwrap_or_default()
    }

    /// All of the text of a page or document, without what looks like a password or a card number.
    fn page_text(&self, win: &Window) -> String {
        let Ok(text) = self.world().page_text(win, 400_000) else {
            return String::new();
        };
        let text = re!(r"[ \t\u00a0]+").sub(" ", &text);
        let mut lines: Vec<String> = text
            .splitlines()
            .into_iter()
            .filter(|line| !line.bare().is_empty())
            .map(|line| {
                if PROTECTED_TEXT.has(line) && valued(line) {
                    HIDDEN.to_owned()
                } else {
                    line.to_owned()
                }
            })
            .collect();
        // What stands in fields that belong to the user alone
        let theirs = |r: &&Row| r.is(FIELDS) && (r.locked || private(r));
        for row in self.t.rows.iter().filter(theirs) {
            let value = row.value().bare();
            if !value.is_empty() {
                for line in &mut lines {
                    *line = line.replace(value, HIDDEN);
                }
            }
        }
        without_codes(&lines).join("\n")
    }

    /// The whole page is read by somebody who sees nothing else, with the marks of its links. Many things come back at once.
    pub(crate) fn on_read(&mut self, order: &Order) -> Step {
        let title = std::mem::replace(&mut self.saying, "Reading the page".into());
        self.progress();
        self.saying = title;
        let win = self.t.win.clone();
        let text = self.page_text(&win);
        if text.bare().size() < 12 {
            return self.refuse("read: this window hands out no text. Use the picture");
        }
        let links: Vec<(usize, String)> = self
            .page_links(&win)
            .into_iter()
            .map(|(name, url)| (self.number(&name, &url), name))
            .collect();
        self.asks += 1;
        let seen: Vec<String> = self
            .t
            .rows
            .iter()
            .filter(|r| r.kind != BUTTON)
            .map(|r| r.title.clone())
            .collect();
        let page = research::marked(&text, &links, 400_000);
        let words = format!(
            "{}\nThe user asked: \"{}\"\nQuestion about this page: {}\nThe page: {}\n--- page ---\n{}\n--- end of the page ---",
            self.context.partition("\n").0,
            self.task.partition("\n").0.head(600),
            order.text,
            win.title.head(120),
            research::around(&page, &seen, research::ROOM)
        );
        let said = self.inquire(&words, "page", "low")?;
        let lines: Vec<String> = said
            .splitlines()
            .into_iter()
            .map(Str::squash)
            .filter(|line| !line.is_empty())
            .collect();
        let mark = re!(r"\[link (\d+)\]");
        let used: Vec<usize> = lines
            .iter()
            .chain(&self.facts)
            .flat_map(|line| mark.all(line))
            .filter_map(|n| number(n).map(|n| n as usize))
            .collect();
        self.links.retain(|one| used.contains(&one.0)); // the others are only ballast
        self.good += 1;
        for line in &mut self.story {
            // Only the last one is needed whole
            if line.starts_with("read ") && line.size() >= 1500 {
                *line = format!("{}…", line.head(1400));
            }
        }
        let found = lines.join(" | ");
        self.found_out = format!("{}: {}", win.title.head(80), found.head(1800));
        self.progress();
        let tail = if found.size() > 9000 {
            "… (there is more, read the rest)"
        } else {
            ". That was the whole page. When it answers the words of the user, go on with that now: what they did not ask for, such as a round or a place, is not needed"
        };
        self.story.push(format!(
            "read {}: {}{tail}",
            order.text.head(120),
            found.head(9000)
        ));
        self.go_on()
    }

    /// The address of a link, or of the page in front.
    pub(crate) fn on_keeplink(&mut self, order: &Order) -> Step {
        let win = self.t.win.clone();
        let (mut url, name);
        if order.n > 0 || !order.name.is_empty() {
            let row = meant(order, &self.t.listing).map(|n| self.t.listing[n].clone());
            url = row.as_ref().map_or("", |row| row.value()).to_owned();
            name = match &row {
                Some(row) if !row.title.is_empty() => row.title.clone(),
                _ => order.name.clone(),
            };
            if !url.starts_with("https://") {
                let there = row.and_then(|row| {
                    let links = self.page_links(&win);
                    links.into_iter().find(|one| one.0 == row.title)
                });
                url = there.map_or(String::new(), |one| one.1);
            }
        } else {
            url = self.world().address(&win, false).unwrap_or_default();
            if !url.is_empty() && !url.contains("://") {
                url = format!("https://{url}");
            }
            name = win.title;
        }
        if !url.starts_with("https://") {
            return self.refuse(format!(
                "keep link {}: this has no address. Open it, then use keep page",
                name.head(60)
            ));
        }
        self.good += 1;
        let more = if order.text.is_empty() {
            String::new()
        } else {
            format!(": {}", order.text)
        };
        let n = self.number(&name, &url);
        self.on_keep(&format!("[link {n}] {}{more}", name.head(120)))
    }

    pub(crate) fn on_note(&mut self, order: &Order) -> Step {
        let text = plain(&self.with_links(&order.text));
        let out = match self.streamed("note", &text) {
            Some((win, left, newline)) => {
                self.put(&win, &left, newline)?;
                let now = self.hands.settle(&win, &text, 2.5)?;
                self.hands
                    .written(&win, &text, &now, "The note is in Notepad.")
            }
            None => self.hands.note(&text)?,
        };
        self.noted_by(out, "note: ", "it is in Notepad, and was read back there")
    }

    /// At the end of the note that was written before.
    pub(crate) fn on_noteadd(&mut self, order: &Order) -> Step {
        let text = self.with_links(&order.text);
        let note = self.noted.clone().unwrap_or_default();
        let out = self.hands.add(&text, &note)?;
        self.noted_by(
            out,
            "note add: ",
            "it is in the note, and was read back there",
        )
    }

    fn noted_by(&mut self, out: xenode_hands::Outcome, head: &str, fine: &str) -> Step {
        self.did();
        let note = out
            .more
            .get("note")
            .and_then(xenode_hands::steps::Note::from);
        self.noted = note.or(self.noted.take());
        let good = out.is("done");
        self.good += usize::from(good);
        let what = if good { fine } else { &out.summary };
        self.tell(format!("{head}{what}"), good);
        self.then(good)
    }

    // ---- further down

    pub(crate) fn on_scroll(&mut self, order: &Order) -> Step {
        let win = self.t.win.clone();
        let look = order.look.clone().unwrap_or_default();
        let [l, t, r, b] = win.rect;
        let point = order
            .at
            .zip(self.t.view.as_deref())
            .filter(|&((x, y), view)| {
                0.0 <= x && x < view.size.0 as f64 && 0.0 <= y && y < view.size.1 as f64
            })
            .map(|(at, view)| crate::ask::on_screen(&win, view, at))
            .filter(|&(x, y)| l <= x && x < r && t <= y && y < b);
        if order.at.is_some() && point.is_none() && !order.name.is_empty() {
            self.show_it(&win);
            self.tell("scroll: use a point inside the current picture", false);
            return Ok(Next::Again);
        }
        let row = if order.at.is_none() && (!order.name.is_empty() || order.n > 0) {
            let Some(row) = self.goal(order)? else {
                return Ok(Next::Again);
            };
            Some(scroll_list(&row, &self.t.rows).clone())
        } else {
            None
        };
        let win = self.t.win.clone();
        if look.all == Some(true) {
            return self.all_the_way(order, &win, row.as_ref(), point);
        }
        self.wheel = Some((point, look.notches.unwrap_or(5) as i32));
        self.t.rolled.clear();
        let before = sign(&win, &self.t.rows);
        self.roll(&win, row.as_ref(), &order.text)?;
        self.did();
        let moved = self.changed(&before, 1.2)?;
        let tail = if moved {
            self.t.rolled = format!("Scrolled {}.", order.text);
            ""
        } else {
            ": this is the end of it"
        };
        self.tell(format!("scroll {}{tail}", order.text), moved);
        self.go_on()
    }

    /// To the top or to the end of a list or a page at once. What moves is looked at around the pointer.
    fn all_the_way(
        &mut self,
        order: &Order,
        win: &Window,
        row: Option<&Row>,
        point: Option<(i32, i32)>,
    ) -> Step {
        self.before_it(win, None);
        let area = row.map_or(win.rect, |row| {
            let [x, y, w, h] = row.rect;
            [x, y, x + w, y + h]
        });
        let spot = match point {
            Some(point) => point,
            None => self.free_spot(area),
        };
        let down = order.text == "down";
        let place = if down { "bottom" } else { "top" };
        if !self.hand(spot, "scroll")? {
            self.check()?;
            return Ok(Next::Again);
        }
        self.body().step(&format!("scroll to the {place}"));
        let [l, t, r, b] = win.rect;
        let part = [
            l.max(spot.0 - 220),
            t.max(spot.1 - 220),
            r.min(spot.0 + 220),
            b.min(spot.1 + 220),
        ];
        let world = self.world();
        let until = self.now() + 5.0;
        let (mut still, mut moved, mut last) = (0, false, world.glance(part));
        while still < 3 && self.now() < until {
            self.check()?;
            self.body().wheel(if down { 40 } else { -40 }, false)?;
            self.sleep(0.09);
            let now = world.glance(part);
            still = if differs(last.as_ref(), now.as_ref(), &[]) {
                0
            } else {
                still + 1
            };
            moved = moved || still == 0;
            last = now;
        }
        self.did();
        self.kept = None;
        self.good += usize::from(moved);
        let (rolled, what) = if moved {
            (format!("Scrolled to the {place}."), "it is there now")
        } else {
            (
                format!("It is at the {place} already."),
                "it was there already",
            )
        };
        self.t.rolled = rolled;
        self.tell(format!("scroll to the {place}: {what}"), true);
        self.go_on()
    }

    pub(crate) fn on_find(&mut self, order: &Order) -> Step {
        let mut found = self.reveal(&order.text);
        if found.is_empty() {
            found = self.hunt(&order.text)?;
        }
        self.did();
        let good = !found.is_empty();
        let what = if good {
            format!("\"{}\" is on the screen now", found.head(60))
        } else {
            "nothing on this page says that".into()
        };
        self.tell(format!("find \"{}\": {what}", order.text.head(60)), good);
        Ok(Next::Again)
    }

    /// Scroll to the control or text that says these words. Its name, or nothing.
    fn reveal(&self, words: &str) -> String {
        self.world().reveal(&self.t.win, words).unwrap_or_default()
    }

    /// Go down a long list that gets more lines only while it is scrolled, such as many chats.
    fn hunt(&mut self, words: &str) -> Done<String> {
        let lines = lines_of(&self.t.rows);
        let win = self.t.win.clone();
        let Some(middle) = lines.get(lines.len() / 2).copied() else {
            return Ok(String::new());
        };
        let until = self.now() + 40.0;
        let (mut still, mut down) = (0, 0);
        while lines.len() > 5 && still < 2 && self.now() < until {
            self.check()?;
            let rows = self.look()?.1;
            let before = sign(&win, &rows);
            self.saying = "Looking further down the list".into();
            self.progress();
            self.plunge(middle, 1)?;
            down += 1;
            still = if self.changed(&before, 1.2)? {
                0
            } else {
                still + 1
            };
            let found = self.reveal(words);
            if !found.is_empty() {
                return Ok(found);
            }
        }
        for _ in 0..down {
            self.check()?;
            self.plunge(middle, -1)?; // as it was before
        }
        Ok(String::new())
    }

    fn plunge(&self, rect: Rect, way: i32) -> Done<()> {
        if self
            .body()
            .go(middle(rect), xenode_hands::input::Pace::CALM)?
        {
            self.body().wheel(20 * way, false)?;
        }
        Ok(())
    }

    // ---- looking and waiting

    pub(crate) fn on_look(&mut self) -> Step {
        let win = self.t.win.clone();
        if self.t.view.is_some() {
            return self.refuse("You have the picture already");
        }
        if win.hwnd == 0 || self.sights.contains(&crate::look::sight_of(&win)) {
            return self.refuse("There is no picture of this window. Use the list");
        }
        self.show_it(&win);
        Ok(Next::Again)
    }

    /// The last line of the story is replaced when it says the same about a moment ago.
    fn again_so(&mut self, start: &str, line: String) {
        if self
            .story
            .last()
            .is_some_and(|last| last.starts_with(start))
        {
            self.story.pop();
        }
        self.story.push(line);
    }

    pub(crate) fn on_wait(&mut self) -> Step {
        self.waits += 1;
        self.shot0.clone_from(&self.shot);
        self.under = None;
        let seconds = (2 + self.waits).min(10) as f64;
        self.seen_less();
        let head = format!("waited {} times: ", self.waits);
        if self.t.rows.iter().any(|r| r.console) {
            let over = self.run_out(40.0, 12.0)?;
            self.kept = None;
            let what = if over {
                "the command is finished"
            } else {
                "the command is not finished yet, or it asks something"
            };
            self.again_so("waited", head + what);
            if self.waits > 20 {
                return self
                    .gives_up("The command was still not finished after more than ten minutes.");
            }
            return Ok(Next::Again);
        }
        let differs = if self.t.win.hwnd == 0 {
            self.sleep(1.0);
            false
        } else {
            let before = sign(&self.t.win, &self.t.rows);
            self.changed(&before, seconds)?
        };
        let what = if differs {
            "now something is different"
        } else {
            "nothing changed"
        };
        self.again_so("waited", head + what);
        if self.waits > 70 {
            return self.gives_up("It still was not ready after more than ten minutes.");
        }
        Ok(Next::Again)
    }

    /// Something goes on by itself. Look again as soon as the picture is another one.
    pub(crate) fn on_watch(&mut self, order: &Order) -> Step {
        self.watched += 1;
        self.seen_less();
        self.trouble = 0;
        let (began, still) = (self.now(), !self.restless);
        let world = self.world();
        while self.now() - began < if still { 12.0 } else { 0.12 } {
            self.check()?;
            if still && self.t.win.hwnd != 0 {
                let now = world.glance(self.t.win.rect);
                if differs(self.shot.as_ref(), now.as_ref(), &[]) {
                    break;
                }
            }
            self.sleep(0.04);
        }
        self.following = true;
        let what = if order.text.is_empty() {
            "what goes on"
        } else {
            &order.text
        };
        self.again_so("watching:", format!("watching: {what}"));
        Ok(Next::Again)
    }

    // ---- without the hands

    /// Volume and music. It needs no window, and tells itself whether it worked.
    pub(crate) fn at_once(&mut self, order: &Order) -> Step {
        let world = self.world();
        let (verb, text) = (&order.verb, &order.text);
        let said = if verb == "volume" {
            world.volume(text)
        } else {
            world.player(text)
        };
        let said = match said {
            Ok(said) => said,
            Err(problem) => return self.refuse(format!("{verb} {text}: {problem}")),
        };
        self.count += 1;
        self.good += 1;
        self.story.push(format!("{verb} {text}: {said}"));
        self.then(true)
    }

    /// Move, close or resize the small window that lies on top.
    pub(crate) fn on_small(&mut self, order: &Order) -> Step {
        let world = self.world();
        let Some(one) = self.small.iter().find_map(|w| world.info(w.hwnd)) else {
            return self.refuse("small window: there is none now");
        };
        let what = &*order.text;
        let [l, t, r, b] = one.rect;
        let good = if what == "close" {
            world.close(one.hwnd);
            let there = || world.state(one.hwnd).there();
            let until = self.now() + 1.5;
            while there() && self.now() < until {
                self.sleep(0.03);
            }
            !there()
        } else if ["bigger", "smaller"].contains(&what) {
            let by = if what == "bigger" { 1.4 } else { 0.72 };
            let room = world.screen_of(one.hwnd);
            let size = |a: i32, b: i32| ((b - a) as f64 * by).round_ties_even() as i32;
            let (wide, high) = (size(l, r), size(t, b));
            let x = room[0].max(l.min(room[2] - wide));
            let y = room[1].max(t.min(room[3] - high));
            world.place(one.hwnd, x, y, Some((wide, high)))
        } else {
            let corners = self.corners(&one);
            let here = corners
                .iter()
                .min_by_key(|(_, (x, y))| (x - l).abs() + (y - t).abs())
                .map_or("top left", |one| one.0);
            let (up, side) = here.split_once(' ').unwrap_or(("top", "left"));
            let said = what.words();
            let one_of = |some: [&'static str; 2], old| {
                some.into_iter()
                    .find(|word| said.contains(word))
                    .unwrap_or(old)
            };
            let mut goal = format!(
                "{} {}",
                one_of(["top", "bottom"], up),
                one_of(["left", "right"], side)
            );
            if goal == here {
                // “out of the way”
                let other = |now: &str, a: &'static str, b: &'static str| {
                    if now == a { b } else { a }
                };
                goal = format!(
                    "{} {}",
                    other(up, "top", "bottom"),
                    other(side, "left", "right")
                );
            }
            let (x, y) = corners
                .iter()
                .find(|one| one.0 == goal)
                .map_or((l, t), |one| one.1);
            self.move_small(&one, x, y)
        };
        self.did();
        self.good += usize::from(good);
        self.small = self
            .small
            .iter()
            .filter_map(|w| world.info(w.hwnd))
            .collect();
        let tail = if good { "" } else { ": that did not work" };
        self.tell(format!("small window: {what}{tail}"), good);
        self.then(good)
    }

    // ---- what counts next time as well

    /// Something about the user, kept for good. “learn” is the same without having been asked for it.
    pub(crate) fn on_remember(&mut self, order: &Order) -> Step {
        let (own, text) = (order.verb == "learn", order.text.bare());
        let kind = if own { Kind::Learned } else { Kind::Fact };
        let why = if own && !self.learns {
            "The user has switched that off".to_owned()
        } else {
            xenode_memory::add(kind, &[text])
        };
        if !why.is_empty() {
            self.story.push(format!("{}: not kept. {why}", order.verb));
            return on_if(own);
        }
        self.about_them.push(text.to_owned());
        self.good += 1;
        self.story
            .push(format!("{}: \"{}\" is kept", order.verb, text.head(160)));
        self.emit(
            "noted",
            [("text", text.head(160).into()), ("own", own.into())],
        );
        Ok(Next::On)
    }

    /// The language of the messages or of the answers, from now on. It is a setting: the desk keeps it.
    pub(crate) fn on_always(&mut self, order: &Order) -> Step {
        let (name, text) = (&*order.name, &*order.text);
        let Some(style) = styles::chosen(text) else {
            return self.refuse(format!(
                "always {name}: {text} is no language that you know. Nothing was changed"
            ));
        };
        if name == "answers" && self.context.contains(styles::TIRED) {
            if !self.t.whole {
                return Ok(Next::Later(Follow::Always));
            }
            let writes = ["type", "add", "here", "note"];
            if self.t.orders.iter().any(|one| writes.contains(&&*one.verb)) {
                return Ok(Next::On); // “type hi in English” is about that text, although they have named English before
            }
        }
        self.good += 1;
        self.story
            .push(format!("always {name}: {text} is set from now on"));
        let key = if name == "messages" {
            self.writes.clone_from(&style);
            "types_in"
        } else {
            "answers_in"
        };
        self.emit("style", [("key", key.into()), ("value", style.into())]);
        Ok(Next::On)
    }

    pub(crate) fn on_forget(&mut self, order: &Order) -> Step {
        let n = number(&order.text).unwrap_or(0) as usize;
        let known = n
            .checked_sub(1)
            .and_then(|n| self.about_them.get_mut(n))
            .filter(|one| !one.is_empty());
        let Some(known) = known else {
            return self.refuse(format!(
                "forget {n}: there is no such number in what you remember"
            ));
        };
        let text = std::mem::take(known); // the other numbers stay as they are
        let gone = xenode_memory::clear(&[(Kind::Fact, text)]).is_some_and(|gone| !gone.is_empty());
        self.good += usize::from(gone);
        let what = if gone {
            "done"
        } else {
            "that did not work, my memory is in use just now"
        };
        self.story.push(format!("forget {n}: {what}"));
        Ok(Next::On)
    }

    // ---- a code out of a message

    /// The code out of a message: a chat, a mail, a text message. It is kept here, and the model never sees it.
    pub(crate) fn on_takecode(&mut self) -> Step {
        let (win, world) = (self.t.win.clone(), self.world().clone());
        let code = || {
            let rows = world.rows(&win, false)?;
            let shown: Vec<&str> = rows
                .iter()
                .map(|row| &*row.title)
                .filter(|title| !title.is_empty())
                .collect();
            let code = code_in(&shown.join("\n"), true);
            if code.is_empty() {
                return Ok(code_in(&world.page_text(&win, 60000)?, true));
            }
            Ok::<_, xenode_screen::Unseen>(code)
        };
        self.code = code().unwrap_or_default();
        if self.code.is_empty() {
            return self.refuse("take code: no code stands here. Open the message that has it");
        }
        self.good += 1;
        self.desk.hide(&self.code);
        self.tell(
            format!(
                "take code: a code with {} digits is kept on this PC. Go to the page that wants it and write enter code",
                self.code.size()
            ),
            true,
        );
        Ok(Next::Again)
    }

    pub(crate) fn on_entercode(&mut self) -> Step {
        if self.code.is_empty() {
            return self.refuse(
                "enter code: no code was taken from a message yet. Take it there, or ask the user to say it",
            );
        }
        let code = crate::Secret {
            what: "code".into(),
            text: self.code.clone(),
            ..crate::Secret::default()
        };
        self.write_out(&code)?;
        Ok(Next::Again)
    }

    /// What is drawn over the apps, as it goes to the desk.
    pub(crate) fn inked(&self, one: &Drawing) {
        if let serde_json::Value::Object(all) = json!(one) {
            self.emit_all("ink", all);
        }
    }
}

/// The lines of the longest list, from top to bottom: where they are. The days of a calendar are none: it would go on for years.
fn lines_of(rows: &[Row]) -> Vec<Rect> {
    let found: Vec<&Row> = rows
        .iter()
        .filter(|r| r.is(&[ROW, CELL, TREE, OPTION]))
        .collect();
    let inner: Vec<Vec<usize>> = found
        .iter()
        .enumerate()
        .map(|(n, r)| {
            let within =
                |k: usize| k != n && found[k].rect[2] < r.rect[2] && inside(found[k].rect, r.rect);
            (0..found.len()).filter(|&k| within(k)).collect()
        })
        .collect();
    let week = |n: usize| {
        let wide = || inner[n].iter().map(|&k| found[k].rect[2]);
        inner[n].len() > 4
            && wide()
                .max()
                .zip(wide().min())
                .is_some_and(|(a, b)| a - b < 6)
    };
    let columns: Vec<usize> = inner
        .iter()
        .flatten()
        .copied()
        .chain((0..found.len()).filter(|&n| week(n)))
        .collect();
    let found: Vec<&Row> = found
        .iter()
        .enumerate()
        .filter(|(n, _)| !columns.contains(n))
        .map(|one| *one.1)
        .collect();
    // The first one of several that are equally long
    let mut lines: Vec<&Row> = vec![];
    for one in &found {
        let same: Vec<&Row> = found
            .iter()
            .filter(|r| (r.rect[0] - one.rect[0]).abs() < 6)
            .copied()
            .collect();
        if same.len() > lines.len() {
            lines = same;
        }
    }
    let beside = lines
        .iter()
        .filter(|r| {
            found.iter().any(|o| {
                !std::ptr::eq(*o, **r)
                    && (o.rect[1] - r.rect[1]).abs() < 6
                    && o.rect[0] != r.rect[0]
            })
        })
        .count();
    if beside * 2 >= lines.len() {
        return vec![];
    }
    lines.sort_by_key(|r| r.rect[1]);
    lines.into_iter().map(|r| r.rect).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn scrolls_inside_the_open_list_instead_of_over_its_trigger() {
        let trigger = Row {
            kind: COMBO,
            title: "Destination".into(),
            rect: [40, 80, 160, 30],
            expanded: Some(1),
            ..Row::default()
        };
        let list = Row {
            kind: LIST,
            rect: [40, 112, 160, 240],
            ..trigger.clone()
        };
        let unrelated = Row {
            rect: [400, 112, 160, 240],
            ..list.clone()
        };
        assert_eq!(
            scroll_list(&trigger, &[unrelated, list.clone()]).rect,
            list.rect
        );
        let closed = Row {
            expanded: Some(0),
            ..trigger
        };
        assert_eq!(scroll_list(&closed, &[list]).rect, closed.rect);
    }
}
