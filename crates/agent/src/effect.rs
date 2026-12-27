//! What an action did to the screen. The app itself tells it by its controls, and where it has none, a small picture does.

use crate::{
    Eyes, Next, Sign, Step, end, for_the_user,
    look::sign,
    words::{LEADS, MOVED, SEND, SHOWS},
};
use std::collections::HashMap;
use xenode_hands::{Done, Halt, Outcome};
use xenode_lines::listed::{news, only_a_clock, public};
use xenode_mind::{
    privacy::safe_context,
    rows::{Rect, Row},
    window::Window,
};
use xenode_py::{Str, re};
use xenode_screen::glance::{SMALL, differs};

/// A part of the window, with a little around it, in the small pictures.
fn in_small(win: &Window, [x, y, w, h]: Rect) -> [i32; 4] {
    let [l, t, r, b] = win.rect;
    let (wide, high) = ((r - l).max(1) as f64, (b - t).max(1) as f64);
    let across = |at: i32| ((at - l) as f64 * SMALL.0 as f64 / wide) as i32;
    let down = |at: i32| ((at - t) as f64 * SMALL.1 as f64 / high) as i32;
    [
        across(x - 8),
        down(y - 8),
        across(x + w + 8),
        down(y + h + 8),
    ]
}

/// The names on a screen without their numbers, and how often each is there.
fn names(of: &Sign) -> HashMap<(String, i32), usize> {
    let mut all = HashMap::new();
    for one in &of.rows {
        let name = re!(r"\d+").sub("", &one.0);
        *all.entry((name, one.1)).or_default() += 1;
    }
    all
}

/// After a link: whether another page is there, and not only a line that lights up under the pointer. Pages that load the next one by themselves
/// leave the old one standing for a moment, and whoever takes that for the answer presses the link once more.
fn arrived(before: &Sign, now: Option<&Sign>) -> bool {
    let Some(now) = now else { return true };
    let plain = |title: &str| re!(r"\d+").sub("", title);
    now.hwnd != before.hwnd
        || plain(&now.title) != plain(&before.title)
        || names(now) != names(before)
}

impl Eyes {
    /// Remember how the window looks, right before something is done in it.
    pub(crate) fn before_it(&mut self, win: &Window, rect: Option<Rect>) {
        self.shot0 = self.world().glance(win.rect);
        let [l, t, r, b] = win.rect;
        let all = (r - l).max(1) as f64 * (b - t).max(1) as f64;
        // A button lights up under the pointer. That says nothing
        self.under = rect
            .filter(|one| one[2] as f64 * (one[3] as f64) < 0.04 * all)
            .map(|one| in_small(win, one));
    }

    /// Whether this address is another page than the one that is open.
    pub(crate) fn elsewhere(&self, win: &Window, url: &str) -> bool {
        let bare = |text: &str| {
            let text = re!(r"^(?:https?://)?(?:www\.)?", "i").sub("", text);
            text.partition("#").0.rstrip("/").casefold()
        };
        bare(url) != bare(&self.page_address(win))
    }

    /// True once the window shows something else than `before`, and stands still. What only the picture tells counts too.
    pub(crate) fn changed(&mut self, before: &Sign, timeout: f64) -> Done<bool> {
        let began = self.now();
        let (mut last, mut since, mut until) = (None, 0.0, began + timeout);
        // What cannot be taken back needs a better proof than a picture that moved
        let old = if self.restless || !self.t.agreed.is_empty() {
            None
        } else {
            self.shot0.clone()
        };
        self.pictured = false;
        let world = self.world();
        loop {
            self.check()?;
            let looked = self.window().map(|win| {
                let first = world.glance(win.rect);
                let rows = self.read(&win);
                let now = sign(&win, &rows);
                let new = world.glance(win.rect);
                (win, rows, now, first, new)
            });
            let looked = match looked {
                Ok(all) => Some(all),
                Err(Halt::Fault(_)) => None,
                Err(why) if for_the_user(&why) => return Err(why),
                Err(Halt::Unexpected { .. }) => {
                    self.kept = None;
                    return Ok(true); // it is gone, and no other window is in front
                }
                Err(other) => return Err(other),
            };
            let clock = self.now();
            let now = looked.as_ref().map(|one| &one.2);
            // A link was followed: only another page counts
            let coming_up = self.led && clock - began < LEADS - 0.5;
            let told = now != Some(before) && !(coming_up && !arrived(before, now));
            let seen = !told
                && !coming_up
                && old.is_some()
                && looked.as_ref().is_some_and(|(win, _, _, _, new)| {
                    let strip = self
                        .strip
                        .map(|[l, t, r, b]| in_small(win, [l, t, r - l, b - t]));
                    let skip: Vec<[i32; 4]> = self.under.into_iter().chain(strip).collect();
                    new.is_some()
                        && win.hwnd == before.hwnd
                        && differs(old.as_ref(), new.as_ref(), &skip)
                });
            if told || seen {
                since = if since == 0.0 { clock } else { since };
            } else if self.loading {
                // The page is on its way: that is no “nothing happened”
                until = (began + 8.0).min(until.max(clock + 0.4));
            }
            let calm = looked.as_ref().is_some_and(|(_, _, now, first, new)| {
                !differs(first.as_ref(), new.as_ref(), &[]) || last.as_ref() == Some(now)
            });
            let coming = self.loading && since != 0.0 && clock - since < 1.5;
            // The names of a page may come a moment after its picture. A game has none
            if told && calm && !coming
                || seen && calm && (self.quick || clock - since > 0.25)
                || clock > until + if told || seen { 0.8 } else { 0.0 }
            {
                if calm
                    && let Some((win, rows, _, _, new)) = looked
                    && !rows.is_empty()
                {
                    self.kept = Some((clock, win, rows));
                    self.shot = new;
                }
                self.pictured = seen;
                return Ok(told || seen);
            }
            last = looked.map(|one| one.2);
            self.sleep(0.02);
        }
    }

    /// What the last click or key did to the screen, "" when nothing. `takes`: a form or chat may have taken the texts that are gone now.
    pub(crate) fn effect(
        &mut self,
        before: &(Window, Vec<Row>),
        timeout: f64,
        takes: bool,
    ) -> Done<String> {
        if self.hurry {
            // The next place is of the same picture, and it is compared with that before it is touched
            self.loose = "";
            self.sleep(0.03);
            self.good += 1;
            self.t.did.push("done".into());
            return Ok("done, and the next one right after it".into());
        }
        let loose = std::mem::take(&mut self.loose);
        self.quick = loose == "key";
        let timeout = if self.led {
            LEADS
        } else if !loose.is_empty() && self.restless {
            0.3
        } else if self.quick {
            0.7
        } else {
            timeout
        };
        let mut what = self.outcome(before, timeout, takes)?;
        self.led = false;
        if !self.bare.is_empty() {
            what = "it is gone, and nothing else is in front".into();
        } else if what == MOVED && self.pictured {
            what = "the picture changed".into();
        } else if what.is_empty() && !loose.is_empty() && self.restless {
            what = "the picture moves all the time, so look there whether it helped".into();
        }
        self.expect = self.world().foreground().map_or(0, |w| w.hwnd);
        self.quick = false;
        self.good += usize::from(!what.is_empty());
        self.t.did.push(what.clone());
        Ok(what)
    }

    fn outcome(
        &mut self,
        before: &(Window, Vec<Row>),
        mut timeout: f64,
        takes: bool,
    ) -> Done<String> {
        let since = self.now();
        self.hung = false;
        self.awake(&before.0)?;
        self.slow = self.now() - since > 1.0;
        if self.slow {
            timeout = timeout.max(6.0); // it was silent: what the click did shows only now
        }
        let mut before = before.clone();
        let mut looked = None;
        for _ in 0..3 {
            if !self.changed(&sign(&before.0, &before.1), timeout)? {
                if self.hung && !self.slow {
                    // It still answered right after the click, and only then fell silent
                    (self.slow, timeout) = (true, 6.0);
                    continue;
                }
                return Ok(String::new());
            }
            let now = self.look()?;
            self.slow = self.slow || self.hung;
            if now.0.hwnd != before.0.hwnd
                || now.0.title != before.0.title
                || !only_a_clock(&before.1, &now.1)
            {
                looked = Some(now);
                break;
            }
            before = now; // only the time went on
        }
        let Some((mut win, mut rows)) = looked else {
            return Ok(String::new());
        };
        self.kept = Some((self.now(), win.clone(), rows.clone()));
        let told = |win: &Window, rows: &[Row]| {
            if win.hwnd != before.0.hwnd {
                return format!("the window \"{}\" is in front now", win.title.head(60));
            }
            let new = safe_context(&news(&public(&before.1), &public(rows)));
            if new.is_empty() { MOVED.into() } else { new }
        };
        let mut what = told(&win, &rows);
        if self.slow {
            // It woke up. What it shows first may still be the picture that Windows made of it
            self.sleep(0.8);
            for _ in 0..2 {
                self.kept = None;
                (win, rows) = self.look()?;
                self.kept = Some((self.now(), win.clone(), rows.clone()));
                what = told(&win, &rows);
                if SHOWS.starts(&what) || !self.changed(&sign(&win, &rows), 5.0)? {
                    break;
                }
            }
        }
        // Windows shows a picture of a silent app under its old title
        if SHOWS.starts(&what)
            || win.hwnd != before.0.hwnd && !win.title.starts_with(&before.0.title)
        {
            self.slow = false;
        }
        self.saw.push(what.clone());
        let over = self.saw.len().saturating_sub(12);
        self.saw.drain(..over);
        let there = |name: &str, text: &str| {
            rows.iter()
                .any(|r| r.title == name && r.value().contains(text))
        };
        let (stay, gone) = std::mem::take(&mut self.typed)
            .into_iter()
            .partition(|(name, text)| there(name, text));
        self.typed = stay;
        if takes {
            let gone: Vec<(String, String)> = gone;
            self.taken.extend(gone);
        }
        Ok(what)
    }

    /// After something that cannot be taken back. When nothing shows that it worked, it is not done a second time: the person looks.
    pub(crate) fn settled(
        &mut self,
        doing: &str,
        before: &(Window, Vec<Row>),
        what: String,
    ) -> Step {
        let what = if what.is_empty() {
            self.effect(before, 5.0, true)?
        } else {
            what
        };
        if self
            .story
            .last()
            .is_some_and(|line| line.starts_with(doing))
        {
            self.story.pop(); // the line that was written before, in case the task ends in between
        }
        let sure = !what.is_empty();
        let told = if sure {
            &what
        } else {
            "nothing on the screen changed, so it is not sure whether it worked"
        };
        self.tell(format!("{doing}: {told}"), sure);
        self.progress();
        if sure {
            return Ok(Next::On);
        }
        let sent = SEND.has(doing) || doing.starts_with("press") && doing.contains(" in \"");
        let head = if sent {
            "I'm not sure it went out."
        } else {
            "I'm not sure that worked."
        };
        end(Outcome::new(
            "unverified",
            format!("{head} Please look before I try again."),
        ))
    }

    /// The name of the file in Notepad when nothing in it is unsaved: Windows puts a * before the name of one that has changes.
    pub(crate) fn saved(&mut self) -> Done<String> {
        for _ in 0..8 {
            let (win, _) = self.look()?;
            if win.exe != "notepad.exe" || !win.title.contains(" - ") {
                break;
            }
            if !win.title.starts_with('*') {
                return Ok(win.title.rpartition(" - ").0.to_owned());
            }
            self.sleep(0.15);
        }
        Ok(String::new())
    }
}
