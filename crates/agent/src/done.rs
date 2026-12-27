//! “Done” is only accepted when it is so. A model that sees a list once is quick to say that something is there, was sent, or costs so much.

use crate::{
    Eyes, Next, Step, Tabs, end,
    look::tabs_of,
    words::{
        ADMITS, ALARM, ASKS, CLAIMS, CUTS, INKS, LEFT, OPENS, PLAIN_WORDS, PLAYS, REFUSED, SEEKS,
        STAYS, THIS, WALL,
    },
};
use std::{
    collections::{BTreeSet, HashSet},
    sync::PoisonError,
};
use xenode_hands::Outcome;
use xenode_lines::{
    listed::{BROWSERS, CLOCK, FIELDS, Order, numbers, public, written},
    proof::proof_of,
};
use xenode_mind::{
    privacy::{masked, safe_context},
    rows::BUTTON,
    window::Window,
};
use xenode_py::{Str, re, unique};

/// What stands in `claim` and nowhere in `known`.
fn strange(claim: &str, known: &str) -> BTreeSet<String> {
    let known: HashSet<String> = numbers(known).into_iter().collect();
    let all = numbers(claim).into_iter();
    all.filter(|one| !known.contains(one)).collect()
}

/// Words that say which page is meant.
fn telling(text: &str) -> HashSet<String> {
    re!(r"[^\W_]{3,}")
        .all(&text.casefold())
        .into_iter()
        .filter(|word| !PLAIN_WORDS.contains(word))
        .map(str::to_owned)
        .collect()
}

/// What is in `all` more often than in `less`.
fn missing(all: &[String], less: &[String]) -> Vec<String> {
    let times = |of: &[String], one: &String| of.iter().filter(|other| *other == one).count();
    unique(all.iter().cloned())
        .into_iter()
        .flat_map(|one| {
            let left = times(all, &one).saturating_sub(times(less, &one));
            vec![one; left]
        })
        .collect()
}

fn quoted(titles: &[String]) -> String {
    let some = titles.iter().take(12);
    some.map(|title| format!("\"{}\"", masked(title.head(50), false)))
        .collect::<Vec<_>>()
        .join(", ")
}

impl Eyes {
    /// What the user said last.
    pub(crate) fn words(&self) -> String {
        let last = match self.lately.last() {
            Some(last) => last.clone(),
            None => re!(r#"(?m)^(?:Then the user said|The user answered): *"?(.+?)"?$"#)
                .iter(&self.task)
                .last()
                .map_or(self.task.partition("\n").0.to_owned(), |m| m[1].to_owned()),
        };
        last.squash().head(200).to_owned()
    }

    /// The address of the page in this window, "" when it shows none.
    pub(crate) fn page_address(&self, win: &Window) -> String {
        if !BROWSERS.contains(&&*win.exe) {
            return String::new();
        }
        self.world().address(win, false).unwrap_or_default()
    }

    /// An answer with times or numbers after something was looked up, that no page was read for. It is sent back once: such a page has the same
    /// thing for many teams, days and countries, and a glance at its list mixes them up.
    fn unread(&mut self, claim: &str) -> bool {
        if self.checked
            || self.t.moved
            || !self.t.agreed.is_empty()
            || !self.entered.is_empty()
            || !self.looked_up
            || claim.is_empty()
        {
            return false;
        }
        let rows = self
            .t
            .rows
            .iter()
            .map(|r| format!("{} {}", r.title, r.value()));
        let known: Vec<String> = [&self.task, &self.context]
            .into_iter()
            .chain(&self.facts)
            .chain(&self.story)
            .cloned()
            .chain(rows)
            .collect();
        let strange: Vec<String> = strange(claim, &known.join(" ")).into_iter().collect();
        if strange.is_empty() && (!self.found_out.is_empty() || !CLOCK.has(claim)) {
            return false;
        }
        self.checked = true;
        self.asked_again = true;
        let nowhere = if strange.is_empty() {
            String::new()
        } else {
            let some = strange[..strange.len().min(6)].join(", ");
            format!("{some} stands nowhere in what you have seen. ")
        };
        self.story.push(format!(
            "Not told yet: “{}”. {nowhere}Take read on this page now, with the day, the time, its time zone and what it belongs to, and compare. Then write done with what the page really says",
            claim.head(300)
        ));
        true
    }

    /// Whether something was filled in here that has a day, a time or several values, so that a mistake in it would be kept.
    fn form(&self) -> bool {
        let rows = &self.t.rows;
        let there = |name: &str| !name.is_empty() && rows.iter().any(|r| r.title == name);
        if rows.iter().any(|r| r.sealed) || !self.entered.iter().any(|one| there(&one.0)) {
            return false; // signing in, or that form is no longer there
        }
        self.entered.len() > 1
            || rows.iter().any(|r| {
                r.is(FIELDS) && re!(r"\d").has(r.value()) && !SEEKS.has(&r.title)
                    || r.kind == BUTTON && CLOCK.has(&r.title)
            })
    }

    /// Before a form is saved, somebody who did not fill it in compares it with the words of the user and with what was read. None: it is right.
    pub(crate) fn proof(&mut self, doing: &str) -> xenode_hands::Done<Option<Next>> {
        if self.t.moved {
            (self.t.win, self.t.rows) = self.look()?; // the lines before this one have changed the form
        }
        if !self.form() {
            return Ok(None);
        }
        let shown = written(&public(&self.t.rows));
        if !self.proofs.contains_key(&shown) {
            self.asks += 1;
            let kept = if self.facts.is_empty() {
                String::new()
            } else {
                format!("Kept: {}", self.facts.join("; "))
            };
            let from = self.story.len().saturating_sub(24);
            let story: Vec<String> = self.story[from..]
                .iter()
                .map(|line| format!("- {line}"))
                .collect();
            let parts = [
                self.context.clone(),
                format!("The user said: {}", self.task),
                kept,
                format!("What was done and read:\n{}", story.join("\n")),
                format!(
                    "The form is in {}, window \"{}\". It is about to be saved: {doing}\n{shown}",
                    self.name(&self.t.win),
                    self.t.win.title.head(100)
                ),
            ];
            let parts: Vec<String> = parts.into_iter().filter(|one| !one.is_empty()).collect();
            let said = self.inquire(&safe_context(&parts.join("\n")), "proof", "brief")?;
            self.check()?;
            let wrong = re!(r"(?m)^\W*wrong\b\W*(.*)", "i")
                .search(&said)
                .map(|m| m[1].squash().head(400).to_owned());
            let code = if wrong.is_some() { "wrong" } else { "ok" };
            let wrong = wrong.map_or(String::new(), |why| {
                if why.is_empty() {
                    "something in it".into()
                } else {
                    why
                }
            });
            self.proofs.insert(shown.clone(), wrong);
            self.trace("proof", [("code", code.into())]);
        }
        let wrong = self.proofs[&shown].clone();
        if wrong.is_empty() {
            return Ok(None);
        }
        self.refuted += 1;
        if self.refuted > 3 {
            return self
                .asks(format!(
                    "I have not saved it yet, because I am not sure: {wrong} Shall I save it like this?"
                ))
                .map(Some);
        }
        self.trouble = self.trouble.max(1);
        self.asked_again = true;
        self.refuse(format!(
            "{doing}: not done yet. The form was compared with what is known, and this is wrong: {wrong}. Put it right first, then save"
        ))
        .map(Some)
    }

    /// “Done” although the last thing did not work, or about a deed when nothing was done. It is doubted once: the model may see that it is so all
    /// the same.
    fn unfounded(&mut self, claim: &str) -> bool {
        if self.questioned || self.t.moved || self.sought || !self.t.agreed.is_empty() {
            return false;
        }
        let words = self.words();
        let line = if !self.failed.is_empty() && !ADMITS.has(claim) {
            format!(
                "Not accepted yet. The last thing you tried did not work: {}. Nothing was done after it. Compare the list with the words of the user: “{words}”. When it is really so there, write done once more. If not, do it another way",
                self.failed.head(160)
            )
        } else if self.count == self.acted_by
            && self.deeds == 0
            && CLAIMS.starts(claim)
            && !ASKS.starts(&words)
            && !self
                .story
                .join("\n")
                .contains("while the user was still speaking")
        {
            format!(
                "Not accepted yet. You write that something was done, but nothing was done since the user said “{words}”. Do it. If it was so before, write done and say that it was so already"
            )
        } else {
            return false;
        };
        self.questioned = true; // the same answer to the same screen is allowed now
        self.asked_again = true;
        self.story.push(line);
        true
    }

    pub(crate) fn on_done(&mut self, order: &Order) -> Step {
        let claim = &*order.text;
        if self.unfounded(claim) || self.unread(claim) {
            return Ok(Next::Again);
        }
        // “I told Asha that you can't come”: what was sent says nothing about what is left to do
        let sent = !self.t.agreed.is_empty();
        let Next::End(mut out) = self.is_done(if sent { "" } else { claim })? else {
            return Ok(Next::Again);
        };
        if sent {
            out.summary = if claim.is_empty() { "Done." } else { claim }.into();
        }
        if !self.t.moved && self.t.orders.iter().any(|one| INKS.contains(&&*one.verb)) {
            // It is to be seen on the screen, so nobody has to say it as well
            out.more.insert("drawn".into(), true.into());
        }
        let (shut, wrong) = if self.shutting {
            self.shut_by_it()
        } else {
            Default::default()
        };
        if !wrong.is_empty() {
            // Whatever the model says about it
            self.refused_done += 1;
            if self.refused_done > 2 {
                return end(Outcome::new(
                    "unverified",
                    format!(
                        "Something went wrong: {wrong} is closed, although it was to stay open. ctrl+shift+t opens a closed tab again."
                    ),
                ));
            }
            self.trouble = self.trouble.max(2);
            self.story.push(format!(
                "Not done. {shut}{wrong} was to stay open, and it is closed. Put that right: press ctrl+shift+t opens the tab again that was closed last"
            ));
            return Ok(Next::Again);
        }
        if !self.t.moved || shut.is_empty() && (self.t.sure || self.shown(claim)?) {
            if shut.is_empty() {
                return Ok(Next::End(out));
            }
            self.story.push(format!(
                "{shut}Compare that with the words of the user, and write done again when it is right"
            ));
            return Ok(Next::Again);
        }
        let asked = self.words();
        let mut same = "";
        if !self.was_at.is_empty() && OPENS.has(&asked) {
            let win = self.window()?;
            if self.page_address(&win) == self.was_at {
                same = "The address of the page is still the same, so no other page was opened: maybe only a picture, a menu or a small window on top of it. ";
            }
        }
        self.story.push(format!(
            "That is carried out. {shut}{same}This is the screen after it. Compare it with the words of the user: “{asked}”. Is it exactly that, and not only a part of it, or something else of that kind? Then write done, and say how it is now. If not, put it right"
        ));
        Ok(Next::Again)
    }

    /// What every “done” has to stand.
    fn is_done(&mut self, claim: &str) -> Step {
        let last = self.story.iter().rev().find(|line| CUTS.has(line));
        if last.is_some_and(|line| re!(r"cut|ctrl\+x", "i").has(line))
            && re!(r"(?:move|put|sort)\b", "i").starts(&self.task)
            && self.warned.insert("cut".into())
        {
            self.story.push(
                "Not done: it was cut, but never pasted, so nothing is moved yet. Go to the place where it belongs and press ctrl+v"
                    .into(),
            );
            return Ok(Next::Again);
        }
        if self.t.moved && LEFT.has(claim) {
            self.story
                .push("You wrote done although something is left. Go on with the rest".into());
            return Ok(Next::Again);
        }
        if self.t.moved {
            let rows = self
                .t
                .rows
                .iter()
                .map(|r| format!("{} {}", r.title, r.value()));
            let orders = self.t.orders.iter().filter(|one| one.verb != "done");
            let known: Vec<String> = std::iter::once(&self.task)
                .chain(&self.facts)
                .cloned()
                .chain(rows)
                .chain(orders.map(|one| one.text.clone()))
                .collect();
            if !strange(claim, &known.join(" ")).is_empty() {
                self.story.push(
                    "All of that is carried out. Now read the result from this list and give it with done"
                        .into(),
                );
                return Ok(Next::Again);
            }
        }
        if self.t.still {
            return Ok(Next::Again);
        }
        end(Outcome::done(if claim.is_empty() {
            "Done."
        } else {
            claim
        }))
    }

    /// What the model cannot see when tabs were closed: (which there were and which are left, "" when that was told already; what should have stayed
    /// and is gone).
    fn shut_by_it(&mut self) -> (String, String) {
        let world = self.world();
        let known: Vec<(isize, Tabs)> = self
            .first
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone();
        let (mut lines, mut front) = (String::new(), String::new());
        let (mut gone, mut left): (Vec<String>, Vec<String>) = (vec![], vec![]);
        for (hwnd, before) in known.iter().filter(|one| !one.1.is_empty()) {
            let win = world.top_windows().into_iter().find(|w| w.hwnd == *hwnd);
            let now = win.as_ref().map_or(vec![], |win| tabs_of(&*world, win));
            if win.is_some() && now.is_empty() || now.len() >= before.len() {
                continue; // they cannot be read, or none is missing
            }
            let names: Vec<String> = now.into_iter().map(|one| one.0).collect();
            let titles: Vec<String> = before.iter().map(|one| one.0.clone()).collect();
            let missing = missing(&titles, &names);
            if front.is_empty() {
                front = before
                    .iter()
                    .find(|one| one.1)
                    .map_or(String::new(), |one| one.0.clone());
            }
            let open = if names.is_empty() {
                "none".into()
            } else {
                quoted(&names)
            };
            lines += &format!(
                "These tabs are gone: {}. Still open: {open}. ",
                quoted(&missing)
            );
            gone.extend(missing);
            left.extend(names);
        }
        if gone.is_empty() {
            return Default::default();
        }
        let asked = match self.lately.last() {
            Some(last) => last.clone(),
            None => self
                .task
                .splitlines()
                .last()
                .map_or(String::new(), |one| (*one).to_owned()),
        };
        let stays = STAYS.search(&asked).map_or("", |m| m.g(1)).to_owned();
        let keeps = telling(if THIS.has(&stays) { &front } else { &stays });
        let fits = |title: &String| !keeps.is_disjoint(&telling(title));
        let wrong = if left.iter().any(fits) {
            None
        } else {
            gone.iter().find(|title| fits(title))
        };
        let wrong = wrong.map_or(String::new(), |title| {
            format!("\"{}\"", masked(title.head(50), false))
        });
        if missing(&gone, &self.compared).is_empty() {
            lines.clear();
        }
        self.compared = gone;
        (lines, wrong)
    }

    /// Whether the screen proves what was written ahead: everything in this answer had an effect, none of that speaks of a problem, and the claim
    /// names what came of it. For music and films the players of Windows know it.
    fn shown(&self, claim: &str) -> xenode_hands::Done<bool> {
        let mut did = self.t.did.clone();
        if did.is_empty() || did.iter().any(String::is_empty) {
            return Ok(false);
        }
        for text in &self.t.typed {
            // “I can't come” in a message is no problem of the app
            for what in &mut did {
                *what = what.replace(text.head(70), "").replace(text.head(40), "");
            }
        }
        if did.iter().any(|what| ALARM.has(what)) {
            return Ok(false);
        }
        if !self.t.agreed.is_empty() {
            return Ok(true); // it was sent: the text has left its field, and the app shows something new
        }
        if re!(r"\b(?:paused|stopped)\b", "i").has(claim) {
            return Ok(!self.playing().contains("is playing"));
        }
        if PLAYS.has(claim) {
            const COMMON: &[&str] = &["playing", "plays", "play", "now", "the", "video", "song"];
            let claim = claim.casefold();
            let mut said = re!(r"[^\W_]{3,}").all(&claim);
            said.retain(|word| !COMMON.contains(word));
            let until = self.now() + 1.5;
            while !said.is_empty() && self.now() < until {
                self.check()?;
                let now = self.playing().casefold();
                let heard = now
                    .split("; ")
                    .filter(|one| one.ends_with("is playing"))
                    .any(|one| {
                        let there = re!(r"[^\W_]{3,}").all(one);
                        said.iter().any(|word| there.contains(word))
                    });
                if heard {
                    return Ok(true);
                }
                self.sleep(0.1);
            }
            return Ok(false);
        }
        let state = re!(r#"(?:now: |, )([^,;"]{3,40}?) (?:selected|on|off)\b"#);
        let folded = claim.casefold();
        let named = did
            .iter()
            .any(|what| state.iter(what).any(|m| folded.contains(&m[1].casefold())));
        Ok(named || proof_of(claim, &[], &self.t.did.join("\n"), ""))
    }

    // ---- other ends

    pub(crate) fn on_ask(&mut self, order: &Order) -> Step {
        self.asks(if order.text.is_empty() {
            "What should I do there?"
        } else {
            &order.text
        })
    }

    pub(crate) fn on_stuck(&mut self, order: &Order) -> Step {
        let why = &*order.text;
        // The last one: it said so before, and did nothing since
        if self.level() > 0 || REFUSED.has(why) || WALL.has(why) || self.stuck == Some(self.count) {
            return self.gives_up(if why.is_empty() {
                "I could not do that there."
            } else {
                why
            });
        }
        self.stuck = Some(self.count);
        self.tell(format!("You wrote stuck: {why}"), false);
        self.trouble = self.trouble.max(2);
        Ok(Next::Again)
    }

    /// These words were not for us. What was being done goes on.
    pub(crate) fn on_none(&mut self) -> Step {
        if let Some((task, at)) = self.back_to.take() {
            self.task = task;
            let late = self.story.split_off(at.min(self.story.len()));
            let kept = late
                .into_iter()
                .filter(|line| !line.starts_with("The user said:"));
            self.story.extend(kept);
            self.emit("heeded", [("ok", false.into()), ("code", "unmeant".into())]);
            return Ok(Next::Again);
        }
        if self.count > 0 {
            return self
                .refuse("none: you are in the middle of the task. Go on with it, or write done");
        }
        end(Outcome::done("").with("none", true))
    }

    /// They stopped in the middle of a sentence.
    pub(crate) fn on_more(&mut self) -> Step {
        if self.count == 0 && self.back_to.is_none() {
            return end(Outcome::done("").with("more", true));
        }
        let until = self.now() + 8.0;
        while self.now() < until {
            self.check()?; // the rest of it leads away from here
            self.desk.wait(0.1);
        }
        self.story.push("The user did not go on speaking".into());
        Ok(Next::Again)
    }
}
