//! A song or a film on the page in front: which one is meant, pressed once, and proved by what Windows says is playing.

use crate::{
    Body, Done, Outcome,
    ground::{self, Aim},
    input::{How, Pace},
    named::usable,
    world::Playing,
};
use serde_json::json;
use std::{cell::RefCell, collections::HashSet, sync::LazyLock};
use xenode_mind::{
    consent::refusal,
    onpage::{self, Piece, Wish},
    rows::{BUTTON, DOC, LINK, Row},
    window::Window,
};
use xenode_py::{Re, Str, re};

/// Seconds for a page that was just opened to show something.
const PATIENCE: f64 = 6.0;
/// Seconds in which the music has to start.
const PROOF: f64 = 12.0;
/// And as long as this when an advertisement comes first.
const ADVERT: f64 = 90.0;
/// This is about what the page is told, not about its picture: a song lights up when the pointer comes.
const ANY: f64 = 256.0;

static AD: LazyLock<Re> = LazyLock::new(|| {
    Re::new(
        r"\b(?:sponsored|advertisement|my ad cent(?:er|re)|why this ad|visit advertiser|ad \d+ of \d+|ad ends? in)\b",
        "i",
    )
});
static SIGN_IN: LazyLock<Re> = LazyLock::new(|| {
    Re::new(
        r"\b(?:sign (?:in|up)|log ?in|free account|create an account|subscribe to|start (?:your )?free trial|get premium)\b",
        "i",
    )
});

/// What is on the page: what can be played, all controls, and the title and the address of the page itself.
#[derive(Default)]
struct Page {
    found: Vec<Piece>,
    rows: Vec<Row>,
    title: String,
    address: String,
}

/// The first one with the largest place.
fn largest<'a>(rows: impl DoubleEndedIterator<Item = &'a Row>) -> Option<&'a Row> {
    rows.rev().max_by_key(|e| e.rect[2] * e.rect[3])
}

/// A button that is no title: “Play”, “Skip”.
fn control(e: &Row) -> Piece {
    Piece {
        rect: e.rect,
        button: true,
        name: e.title.clone(),
        ..Piece::default()
    }
}

/// The button that starts the page's own player. It says only “Play”, and belongs to no name on the page.
fn player(page: &Page) -> Option<Piece> {
    let bare = page.rows.iter().filter(|e| {
        e.kind == BUTTON
            && e.enabled
            && !page.found.iter().any(|one| one.rect == e.rect)
            && re!(r"play(?: button| video| \([^)]{1,12}\))?", "i").is(e.title.bare())
    });
    largest(bare).map(control)
}

/// Whether that is what was pressed. The player may write the name a little differently.
fn fits(now: &Playing, one: &Piece) -> bool {
    !now.title.is_empty()
        && onpage::level(&now.title, &one.title, true)
            .max(onpage::level(&one.title, &now.title, true))
            >= 1.8
}

fn line(now: &Playing) -> String {
    let (who, title) = (now.artist.bare(), now.title.bare());
    let words = onpage::plain(title);
    if who.is_empty() || onpage::plain(who).iter().all(|word| words.contains(word)) {
        title.to_owned()
    } else {
        format!("{title} by {who}")
    }
}

/// Where that is now. The button of a player has no title, only a name of its own.
fn same(one: &Piece, page: &Page) -> Vec<Piece> {
    if one.title.is_empty() {
        let rows = page.rows.iter();
        rows.filter(|e| [BUTTON, LINK].contains(&e.kind) && e.title == one.name)
            .map(control)
            .collect()
    } else {
        let found = page.found.iter();
        found
            .filter(|e| (&e.title, &e.by) == (&one.title, &one.by))
            .cloned()
            .collect()
    }
}

struct Stage<'a> {
    body: &'a Body,
    named: &'a HashSet<String>,
}

/// Play what is meant on the page in front. None: it is not there, and nobody said that it is, or nothing there can be played at all.
/// `named`: chats with an AI that the user has named.
pub fn play(body: &Body, wish: &Wish, named: &HashSet<String>) -> Done<Option<Outcome>> {
    Stage { body, named }.play(wish)
}

impl Stage<'_> {
    fn over(&self) -> bool {
        self.body.line.stopped()
    }

    fn sessions(&self) -> Vec<Playing> {
        self.body.world.playing().unwrap_or_default()
    }

    fn look(&self, win: &Window) -> Page {
        let Ok(rows) = self.body.world.rows(win, true) else {
            return Page::default();
        };
        let document = largest(rows.iter().filter(|e| e.kind == DOC));
        let title = document.map_or("", |e| &e.title);
        Page {
            found: onpage::items(&rows, win.rect),
            title: if title.is_empty() { &win.title } else { title }.to_owned(),
            address: document.map_or("", |e| e.value()).to_owned(),
            rows,
        }
    }

    fn play(&self, wish: &Wish) -> Done<Option<Outcome>> {
        let (body, world) = (self.body, &self.body.world);
        let stopped = || Ok(Some(Outcome::new("stopped", "Stopped.")));
        let mut end = body.now() + if wish.here { PATIENCE } else { 0.6 };
        let (mut before, mut refused) = (None, false);
        let (win, page, chosen) = loop {
            let win = world.foreground();
            if self.over() {
                return stopped();
            }
            let Some(win) = win.filter(|win| usable(body, win, self.named, false)) else {
                return Ok(None);
            };
            let page = self.look(&win);
            let chosen = onpage::find(&page.found, wish, &page.title);
            if chosen.is_empty() && !refused && refusal(&page.rows).is_some() {
                // As long as that lies over the page, Windows may tell of nothing else
                (refused, before) = (true, None);
                if self.refuse(&win, &page.rows)? {
                    end = end.max(body.now() + 1.5);
                    continue;
                }
            }
            let whole = onpage::own(&page.found, &page.title).is_some();
            if wish.here
                && wish.title.is_empty()
                && wish.nth == 0
                && !onpage::many(&wish.kind)
                && !(wish.kind.is_empty() && whole)
                && let Some(own) = player(&page)
            {
                return self.start(&win, &own).map(Some);
            }
            let sign: Vec<_> = page
                .found
                .iter()
                .map(|e| (e.title.clone(), e.rect))
                .collect();
            // A place counts only on a page that has stopped growing. A name is clear at once
            let still = before.as_ref() == Some(&sign);
            if !chosen.is_empty() && (!wish.title.is_empty() && chosen.len() == 1 || still)
                || !page.found.is_empty() && still
                || !wish.here && page.rows.iter().any(|e| e.kind == DOC)
                || body.now() >= end
            {
                break (win, page, chosen);
            }
            before = Some(sign);
            body.sleep(0.25);
        };
        if page.found.is_empty() {
            return Ok(None);
        }
        if self.over() {
            return stopped();
        }
        if chosen.is_empty() {
            let few = format!(
                "I see only {} here. Which one shall I play?",
                page.found.len()
            );
            return Ok((wish.here && wish.nth != 0).then(|| Outcome::new("asked", few)));
        }
        if chosen.len() > 1 {
            // Several fit as well: the person chooses by the number on the screen
            let (question, rows) = onpage::several(&chosen, &page.found, &page.title);
            let rows: Vec<_> = rows
                .iter()
                .map(|e| json!({"title": e.title, "kind": e.kind, "rect": e.rect, "request": e.request}))
                .collect();
            return Ok(Some(Outcome::new("many", question).with("rows", rows)));
        }
        self.start(&win, &chosen[0]).map(Some)
    }

    /// Say no to a question about cookies. Whether it is gone then.
    fn refuse(&self, win: &Window, rows: &[Row]) -> Done<bool> {
        let Some(no) = refusal(rows) else {
            return Ok(false);
        };
        if !self.press(win, &control(no), false)?.is_empty() {
            return Ok(false);
        }
        let end = self.body.now() + 2.0;
        while self.body.now() < end && !self.over() {
            self.body.sleep(0.2);
            if refusal(&self.look(win).rows).is_none() {
                return Ok(true);
            }
        }
        Ok(false)
    }

    /// What lies over it, "" for nothing. A browser answers with a guess at first, and exactly some hundredths of a second later.
    fn over_it(&self, now: &Window, win: &Window, one: &Piece, (x, y): (i32, i32)) -> String {
        let mut name = String::new();
        for _ in 0..8 {
            let hit = if now.hwnd == win.hwnd {
                self.body.world.at(now, x, y).ok().flatten()
            } else {
                None
            };
            let free = hit.as_ref().is_some_and(|hit| {
                onpage::holds(one.rect, hit.rect)
                    // The line of a button that shows only under the pointer
                    || !one.title.is_empty()
                        && one.name.contains(&one.title)
                        && hit.title.contains(&one.name)
                        && onpage::around(hit.rect, one.rect)
            });
            if free {
                return String::new();
            }
            name = hit.map_or(String::new(), |hit| hit.title);
            if self.over() {
                break;
            }
            self.body.sleep(0.04);
        }
        if name.is_empty() {
            name = "something without a name".into();
        }
        name
    }

    /// Press it once. "" when it was pressed, else why not. It may move in the meantime, and nothing may lie over it.
    fn press(&self, win: &Window, one: &Piece, mut refuse: bool) -> Done<String> {
        let (body, mut one) = (self.body, one.clone());
        let [left, top, right, bottom] = win.rect;
        let half = |a: i32, b: i32| (a + b).div_euclid(2);
        let over = RefCell::new(String::new());
        for _ in 0..4 {
            let [x, y, w, h] = one.rect;
            let point = (
                half(x.max(left), (x + w).min(right)),
                half(y.max(top), (y + h).min(bottom)),
            );
            let still = |now: &Window| {
                let lies = self.over_it(now, win, &one, point);
                let free = lies.is_empty();
                over.replace(lies);
                let near = |e: &Piece| (0..4).all(|n| (e.rect[n] - one.rect[n]).abs() <= 3);
                free && same(&one, &self.look(now)).iter().any(near)
            };
            let target = if one.title.is_empty() {
                one.name.head(40)
            } else {
                "play"
            };
            let result = ground::click(
                body,
                &Aim {
                    target,
                    exe: &win.exe,
                    point,
                    how: How::Click,
                    limit: ANY,
                    still: &still,
                },
            )?;
            if result.ok {
                return Ok(String::new());
            }
            if self.over() || !result.stale {
                return Ok(result.why);
            }
            let covered = !over.borrow().is_empty();
            if covered && refuse {
                let rows = self.look(win).rows;
                if refusal(&rows).is_some() {
                    refuse = false;
                    if self.refuse(win, &rows)? {
                        continue;
                    }
                }
            }
            if covered && body.go((half(left, right), half(top, bottom)), Pace::CALM)? {
                body.wheel(if y > half(top, bottom) { 2 } else { -2 }, false)?; // out from under it
            }
            body.sleep(0.3);
            let again = same(&one, &self.look(win));
            let Some(next) = again.into_iter().min_by_key(|e| (e.rect[1] - y).abs()) else {
                break;
            };
            one = next;
        }
        let (title, over) = (one.title.head(60), over.into_inner());
        Ok(if over.is_empty() {
            format!("“{title}” moved away before I could press it.")
        } else {
            format!(
                "Something on the page lies over “{title}”: “{}”. It has to be closed first.",
                over.squash().head(80)
            )
        })
    }

    fn proven(&self, summary: String) -> Outcome {
        let how = "what Windows says is playing";
        self.body
            .emit("verify", [("method", how.into()), ("p", 1.0.into())]);
        Outcome::done(summary)
    }

    /// Press it, and say that it plays only when Windows says so.
    fn start(&self, win: &Window, one: &Piece) -> Done<Outcome> {
        let (body, world) = (self.body, &self.body.world);
        let name = one.title.head(80);
        let many = onpage::many(&one.kind) || one.button && one.kind.is_empty();
        let stopped = || Outcome::new("stopped", "Stopped.");
        let plays = |now: &&Playing| now.state == "Playing";
        if self
            .sessions()
            .iter()
            .any(|now| plays(&now) && fits(now, one))
        {
            return Ok(Outcome::done(format!("{name} is already playing.")));
        }
        let page = self.look(win);
        // One music at a time: what plays somewhere else than on this page is paused first
        let elsewhere = |now: &Playing| !now.title.is_empty() && !page.title.contains(&now.title);
        if self
            .sessions()
            .iter()
            .any(|now| plays(&now) && elsewhere(now))
        {
            _ = world.player("pause");
        }
        let known: HashSet<String> = page.rows.iter().map(|e| e.title.clone()).collect();
        let (before, place) = (self.sessions(), page.address);
        let why = self.press(win, one, true)?;
        if !why.is_empty() {
            return Ok(if self.over() {
                stopped()
            } else {
                Outcome::failed(why)
            });
        }
        let mut begun = body.now();
        let mut looked = begun;
        let (mut pushed, mut twice, mut free) = (false, false, String::new());
        let (mut other, mut since) = (String::new(), 0.0);
        // Since when there is an advertisement, and since when the page wants an account
        let (mut ad, mut wall) = (None, None);
        loop {
            let end = match ad {
                Some(ad) if free.is_empty() => ad + ADVERT / 3.0,
                Some(ad) => ad + ADVERT,
                None => begun + PROOF,
            };
            if self.over() || body.now() >= end {
                break;
            }
            body.sleep(0.15);
            let (now, state) = (body.now(), self.sessions());
            if let Some(hit) = state.iter().filter(plays).find(|now| fits(now, one)) {
                return Ok(self.proven(format!("Playing {}.", line(hit))));
            }
            let fresh = state
                .iter()
                .find(|one| plays(one) && !one.title.is_empty() && !before.contains(one));
            let title = fresh.map_or("", |one| &one.title);
            if title != other {
                (other, since) = (title.to_owned(), now);
            }
            let paused = |now: &Playing| now.state == "Paused" && fits(now, one);
            if !pushed && now > begun + 2.0 && state.iter().any(paused) {
                pushed = true;
                _ = world.player("play");
            }
            if now < looked + 0.5 {
                continue;
            }
            looked = now;
            let page = self.look(win);
            // It is named on the page: no advertisement
            let theirs = fresh.is_some_and(|now| {
                let plain = |text: &str| onpage::plain(text).join(" ");
                page.found.iter().any(|e| fits(now, e))
                    || plain(&page.title).contains(&plain(&other))
            });
            if fresh.is_some() && !theirs && page.rows.iter().any(|e| AD.has(&e.title)) {
                ad = ad.or(Some(now));
                if free.is_empty() && onpage::loaded(one, &place, &page.address) {
                    free = if name.is_empty() {
                        "An advertisement comes first.".into()
                    } else {
                        format!("An advertisement comes first, then “{name}”.")
                    };
                    body.emit("free", [("summary", free.as_str().into())]);
                }
                let skip = |e: &&Row| {
                    e.kind == BUTTON
                        && e.enabled
                        && re!(r"skip(?: (?:the )?(?:ads?|advertisement))?", "i").is(e.title.bare())
                };
                if let Some(skip) = page.rows.iter().find(skip) {
                    self.press(win, &control(skip), true)?;
                }
                continue;
            }
            if ad.take().is_some() {
                begun = now; // now it has to start
            }
            if let Some(fresh) = fresh {
                if many && (theirs || now > since + 1.0) {
                    let now = line(fresh);
                    return Ok(self.proven(if name.is_empty() {
                        format!("Playing {now}.")
                    } else {
                        format!("Playing {name}, now {now}.")
                    }));
                }
                continue;
            }
            let wants = |e: &Row| {
                !known.contains(&e.title) && SIGN_IN.has(&e.title) && e.title.size() < 120
            };
            if page.rows.iter().any(wants) {
                wall = wall.or(Some(now));
            }
            // Some offer that beside their player, and play all the same
            if wall.is_some_and(|wall: f64| now > wall.max(begun + 3.0)) {
                let what = if name.is_empty() {
                    "anything.".into()
                } else {
                    format!("“{name}”.")
                };
                return Ok(Outcome::new(
                    "unverified",
                    format!("This page wants you to sign in before it plays {what}"),
                ));
            }
            let words = onpage::plain(&one.title);
            let inside = |e: &&Piece| e.button && onpage::plain(&e.title) == words;
            if !one.button
                && !twice
                && now > begun + 1.0
                && let Some(inside) = page.found.iter().find(inside)
            {
                twice = true; // the link has opened the page of the song. That is where it is played
                if !self.press(win, inside, true)?.is_empty() {
                    break;
                }
                begun = now;
            }
        }
        if self.over() {
            return Ok(stopped());
        }
        if !free.is_empty() {
            return Ok(Outcome::done(free));
        }
        let how = "what Windows says is playing";
        body.emit("verify", [("method", how.into()), ("p", 0.0.into())]);
        let pressed = if name.is_empty() {
            "I pressed play".to_owned()
        } else {
            format!("I pressed play for “{name}”")
        };
        Ok(Outcome::new(
            "unverified",
            if ad.is_some() {
                format!(
                    "{pressed}. An advertisement is playing, so I can't tell yet whether it comes next."
                )
            } else if other.is_empty() {
                format!("{pressed} once, but nothing is playing yet.")
            } else {
                format!("{pressed}, but “{other}” is playing.")
            },
        ))
    }
}
