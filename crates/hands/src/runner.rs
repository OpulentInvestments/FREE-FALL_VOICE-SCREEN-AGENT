//! Commands for windows and tabs, for every app: minimise, close, scroll, the next tab. Windows does them itself, and each of them is looked at
//! afterwards: whether the window is gone, which tab is in front, how far the page is. No picture leaves the PC, and no model is asked.

use crate::{
    Body, Halt, Outcome, fault,
    input::{self, ALT, CTRL, LEFT, PAGE_DOWN, PAGE_UP, Pace, RIGHT, SHIFT},
    named::{self, Wish},
    windows::{Desktop, Meant, is_browser},
    world::{Show, Tab},
};
use std::collections::HashSet;
use xenode_mind::{
    names::Hit,
    router::Plan,
    rows::{BUTTON, COMBO, EDIT, Rect, Row, TAB, TEXT},
    window::Window,
    window_actions::{
        self as rules, ANSWERS, CAPTION, Item, LEAVE, LEAVES, NO_WINDOW, Op, SHUTS_ONE, norm,
        page_names, similarity, title_parts, whole,
    },
};
use xenode_py::{Re, Str, re, unique};
use xenode_screen::{Unseen, glance::differs, windows::SHELLS};

/// Why a command was broken off.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Trouble {
    Halt(Halt),
    /// The app has a question of its own. The text is what the user hears.
    Asks(String),
    /// It is not as it should be. The text is for the user.
    Broken(String),
}

impl Trouble {
    /// In words. "" for a stop.
    pub fn told(self) -> String {
        match self {
            Trouble::Asks(text) | Trouble::Broken(text) => text,
            Trouble::Halt(Halt::Unexpected { why, .. } | Halt::Fault(why)) => why,
            Trouble::Halt(_) => String::new(),
        }
    }
}

impl From<Halt> for Trouble {
    fn from(halt: Halt) -> Trouble {
        Trouble::Halt(halt)
    }
}

impl From<Unseen> for Trouble {
    fn from(why: Unseen) -> Trouble {
        Trouble::Halt(why.into())
    }
}

type Ran<T> = Result<T, Trouble>;
/// (whether it is done, what to say about it)
type Said = (bool, String);

fn good(text: impl Into<String>) -> Ran<Said> {
    Ok((true, text.into()))
}

fn bad(text: impl Into<String>) -> Ran<Said> {
    Ok((false, text.into()))
}

const NO_TABS: &str = "I couldn't read the browser's tabs. Nothing closed.";
const UNSURE: &str = "I couldn't verify the tab closed. I didn't press the shortcut again.";
const NOT_ACTIVE: &str = "I couldn't tell which tab is active. Nothing closed.";
const TABS: &[&str] = &[
    "close_tab",
    "close_others",
    "new_tab",
    "next_tab",
    "prev_tab",
    "reopen_tab",
    "back",
    "forward",
];
const LETTER_T: u16 = b'T' as u16;
const LETTER_W: u16 = b'W' as u16;

/// Why nothing is done in this window, and how to leave it. For the user, not for a log.
pub fn barrier(reason: Option<&str>) -> String {
    const OUT: &str = " Say “switch to” and an app, or “show the desktop”.";
    let reason = reason.unwrap_or("");
    if reason.contains("administrator") {
        format!("This window runs as administrator. My clicks don't arrive there.{OUT}")
    } else if reason.contains("shell") {
        format!("This is a window for typing commands to the computer. I don't work in there.{OUT}")
    } else if !reason.is_empty() {
        format!(
            "This window guards passwords or the safety of this PC. I don't work in there.{OUT}"
        )
    } else {
        "This looks like a page for signing in. That part has to stay with you. Say “go back”, or “switch to” and an app."
            .into()
    }
}

/// Which window a command is for, before it is carried out.
enum Aim {
    /// It finds it itself, or it is found when its turn comes.
    Later,
    Found(Box<Window>),
}

pub struct Runner {
    pub body: Body,
    pub desk: Desktop,
}

impl Runner {
    pub fn new(body: &Body, focus: isize) -> Runner {
        Runner {
            body: body.clone(),
            desk: Desktop {
                body: body.clone(),
                focus,
                last: 0,
            },
        }
    }

    // ---- before anything is done

    fn check(&self) -> Ran<()> {
        if self.body.line.stopped() {
            return Err(Halt::Stopped.into());
        }
        if self.body.world.shut_out() {
            return Err(Trouble::Broken(
                "Windows is showing a secure screen (UAC or lock); Freefall does not act there."
                    .into(),
            ));
        }
        Ok(())
    }

    fn name(&self, w: &Window) -> String {
        self.body.name_of(w)
    }

    fn refuse(&self, w: &Window, kind: &str) -> Option<String> {
        if kind == "minimize" {
            return None; // out of the way: nothing is done in it
        }
        let reason = self.body.world.protected(Some(w));
        if SHELLS.contains(&&*w.exe) {
            return match kind {
                "close" => Some(format!(
                    "{} is a command shell; close it yourself so no running work is lost.",
                    self.name(w)
                )),
                "scroll" | "back" | "forward" => Some(barrier(reason.as_deref())),
                _ => None,
            };
        }
        reason.map(|why| barrier(Some(&why)))
    }

    fn to_front(&self, w: &Window) -> Ran<bool> {
        self.check()?;
        Ok(self.body.focus(w.hwnd, 1.5)?)
    }

    /// A shortcut into exactly this window, when it is in front and nobody holds a key that would change it.
    ///
    /// A real key press stops the task. So a key that is still down after two quiet seconds hangs, and is let go.
    fn keys_to(&self, w: &Window, codes: &[u16]) -> Ran<()> {
        let (body, world) = (&self.body, &self.body.world);
        let held = || {
            [0x10, 0x11, 0x12, 0x5B, 0x5C]
                .iter()
                .any(|code| world.held(*code))
        };
        let end = body.now() + 2.0;
        self.check()?;
        while held() {
            if body.now() >= end {
                body.let_go();
                if held() {
                    return Err(Trouble::Broken(
                        "A key on the keyboard is stuck, so I pressed nothing.".into(),
                    ));
                }
                break;
            }
            body.sleep(0.1);
            self.check()?;
        }
        if world.front() != w.hwnd {
            return Err(Trouble::Broken(format!(
                "{} is no longer in front; nothing was pressed.",
                self.name(w)
            )));
        }
        body.send(&input::shortcut(codes))?;
        Ok(())
    }

    /// Wait until something is so. A stop ends that at once.
    fn wait(&self, seconds: f64, step: f64, mut is_so: impl FnMut() -> bool) -> Ran<bool> {
        self.body.world.wait_or(seconds, step, || {
            if self.body.line.stopped() {
                return Err(Halt::Stopped.into());
            }
            Ok(is_so())
        })
    }

    // ---- which window

    fn resolve(&self, op: &Op, instead: &str) -> Meant {
        let world = &*self.body.world;
        let browser = TABS.contains(&op.kind) && !["back", "forward"].contains(&op.kind);
        if ["back", "forward"].contains(&op.kind) {
            return match self.desk.current() {
                Some(win) => Meant::this(win, "current", 1.0),
                None => Meant::none("no current window"),
            };
        }
        let mut phrase = if instead.is_empty() {
            &*op.target
        } else {
            instead
        };
        let current = self.desk.current().filter(is_browser);
        if browser && ["browser", "this browser", "the browser", ""].contains(&&*norm(phrase)) {
            if let Some(win) = current {
                return Meant::this(win, "current", 1.0);
            }
            let mut all = self.desk.windows();
            all.retain(is_browser);
            if ["close_tab", "close_others"].contains(&op.kind) && !op.arg.is_empty() {
                // “close the Gmail tab”, “close all tabs but Gmail”: the window that shows that page
                let shows =
                    |w: &&Window| page_names(w).iter().any(|n| similarity(&op.arg, n) >= 0.85);
                let hits: Vec<&Window> = all.iter().filter(shows).collect();
                if let [one] = hits[..] {
                    return Meant::this(one.clone(), "page", 1.0);
                }
            }
            if all.len() > 1 && op.kind == "close_tab" {
                return Meant {
                    ask: "Which window do you mean? Please name the browser and page.".into(),
                    ..Meant::default()
                };
            }
            return match world.last_used(&all) {
                Some(win) => Meant::this(win, "named", 1.0),
                None => Meant::none("no browser is open"),
            };
        }
        if op.kind == "minimize" && norm(phrase) == "this browser" {
            if let Some(win) = current {
                return Meant::this(win, "current", 1.0);
            }
            phrase = "browser";
        }
        self.desk.resolve(phrase, browser, op.kind == "close")
    }

    /// The window, or what is told instead of doing anything.
    fn settle(&self, op: &Op, meant: Meant) -> Result<Window, Outcome> {
        let own = self
            .body
            .world
            .foreground()
            .is_some_and(|w| w.pid == self.body.own);
        match meant.win {
            Some(win) if op.kind == "close" && meant.how == "current" && own => Err(Outcome::new(
                "blocked",
                format!(
                    "My own window is in front, so I closed nothing. To close the one behind it, say “close {}”.",
                    self.name(&win)
                ),
            )),
            Some(win) => Ok(win),
            None if !meant.ask.is_empty() => Err(Outcome::new("asked", meant.ask)),
            None if !meant.why.is_empty() => Err(Outcome::failed(format!(
                "{} Nothing changed.",
                crate::sentence(&meant.why)
            ))),
            None => Err(Outcome::failed(
                "I couldn't find that window. Nothing changed.",
            )),
        }
    }

    // ---- all of it

    /// Carry out a chain of commands. `instead`: the window that the user has named after a question. `route`: carries out what is no command
    /// for a window, such as opening an app.
    pub fn run(
        &mut self,
        items: &[Item],
        instead: &str,
        route: &dyn Fn(&Plan) -> crate::Done<Outcome>,
    ) -> Outcome {
        let began = self.body.now();
        let out = fault::caught(|| self.chain(items, instead, route))
            .unwrap_or_else(|place| Err(Trouble::Halt(Halt::Fault(place))))
            .unwrap_or_else(|trouble| match trouble {
                Trouble::Halt(Halt::Stopped) => {
                    self.body.let_go();
                    Outcome::new("stopped", "stopped by you")
                }
                Trouble::Halt(halt) => self.body.broken(halt),
                other => Outcome::failed(other.told()),
            });
        let took = ((self.body.now() - began) * 1000.0).round_ties_even() as i64;
        out.with("ms", took)
    }

    fn chain(
        &mut self,
        items: &[Item],
        instead: &str,
        route: &dyn Fn(&Plan) -> crate::Done<Outcome>,
    ) -> Ran<Outcome> {
        // Windows that are named are found before anything happens, so a question comes before any action. “It” and “this” are found when
        // their turn comes
        let (mut aims, mut instead, mut routed) = (vec![], instead, false);
        for item in items {
            let Item::Op(op) = item else {
                routed = true;
                aims.push((Aim::Later, ""));
                continue;
            };
            let itself = NO_WINDOW.contains(&op.kind) || ["back", "forward"].contains(&op.kind);
            if itself || !rules::is_name(&op.target) {
                aims.push((Aim::Later, ""));
                continue;
            }
            let use_ = std::mem::take(&mut instead);
            let meant = self.resolve(op, use_);
            if meant.win.is_none() && routed {
                aims.push((Aim::Later, use_)); // a step before it may open it
                continue;
            }
            match self.settle(op, meant) {
                Ok(win) => aims.push((Aim::Found(Box::new(win)), "")),
                Err(out) => return Ok(out),
            }
        }
        let mut done: Vec<String> = vec![];
        for (item, (aim, use_)) in items.iter().zip(aims) {
            self.check()?;
            let start = self.body.now();
            let op = match item {
                Item::Op(op) => op,
                Item::Plan(plan) => {
                    let out = route(plan)?;
                    let front = self.body.world.foreground();
                    if out.is("done")
                        && let Some(front) = front.filter(|w| w.pid != self.body.own)
                    {
                        self.desk.last = front.hwnd; // “open Edge and maximize it”: “it” is what was opened
                    }
                    let status = if out.is("unverified") {
                        "unverified"
                    } else {
                        "failed"
                    };
                    let good = out.is("done");
                    done.push(out.summary);
                    if !good {
                        return Ok(Outcome::new(status, done.join(" ")));
                    }
                    continue;
                }
            };
            let win = match aim {
                Aim::Found(win) => Some(*win),
                Aim::Later if NO_WINDOW.contains(&op.kind) => None,
                Aim::Later => match self.settle(op, self.resolve(op, use_)) {
                    Ok(win) => Some(win),
                    Err(mut out) => {
                        done.push(out.summary);
                        out.summary = done.join(" ");
                        return Ok(out);
                    }
                },
            };
            let (ok, said) = match self.one(op, win.as_ref()) {
                Err(Trouble::Asks(question)) => {
                    done.push(question);
                    return Ok(Outcome::new("asked", done.join(" ")));
                }
                Err(Trouble::Broken(why)) => (false, why),
                other => other?,
            };
            let took = ((self.body.now() - start) * 1000.0).round_ties_even() as i64;
            self.body.emit(
                "action",
                [
                    ("line", op.label().into()),
                    ("status", if ok { "ok" } else { "unverified" }.into()),
                    ("ms", took.into()),
                    ("method", "window control".into()),
                ],
            );
            done.push(said);
            if !ok {
                return Ok(Outcome::new("unverified", done.join(" ")));
            }
        }
        Ok(Outcome::done(done.join(" ")))
    }

    fn one(&mut self, op: &Op, win: Option<&Window>) -> Ran<Said> {
        let world = self.body.world.clone();
        match op.kind {
            "minimize_all" => return self.minimize_all(),
            "answer" => return self.answer(&op.target, &op.arg),
            _ => {}
        }
        let Some(w) = win else {
            return bad("I couldn't find that window.");
        };
        let same = |now: &Window| (now.pid, &now.exe, &now.title) == (w.pid, &w.exe, &w.title);
        if !world.info(w.hwnd).as_ref().is_some_and(same) {
            return bad("The target window changed. Please try again.");
        }
        self.check()?;
        if let Some(why) = self.refuse(w, op.kind) {
            return bad(why);
        }
        let name = self.name(w);
        self.desk.last = w.hwnd;
        if op.kind != "minimize" && world.hangs(w.hwnd) {
            return bad(format!(
                "{name} does not answer at the moment, so I did nothing there. Wait a little, then ask me again."
            ));
        }
        let state = || world.state(w.hwnd);
        match op.kind {
            "minimize" => {
                if state().minimised {
                    return good(format!("{name} is already minimized."));
                }
                self.check()?;
                world.show(w.hwnd, Show::Minimized);
                if self.wait(1.5, 0.05, || crate::body::gone(state()))? {
                    good(format!("Minimized {name} (verified)."))
                } else {
                    bad(format!(
                        "Asked Windows to minimize {name}, but it is still showing."
                    ))
                }
            }
            "maximize" => {
                let large = || state().maximised && !state().minimised;
                if large() {
                    self.to_front(w)?;
                    return good(format!("{name} is already maximized."));
                }
                self.check()?;
                world.show(w.hwnd, Show::Maximized);
                if !self.wait(1.5, 0.05, large)? {
                    return bad(format!("{name} did not maximize."));
                }
                self.to_front(w)?;
                good(format!("Maximized {name} (verified)."))
            }
            "restore" => {
                let small = state().minimised;
                if !small && !state().maximised {
                    self.to_front(w)?;
                    return good(format!("{name} is already in a normal window."));
                }
                self.check()?;
                world.show(w.hwnd, Show::Restored);
                let normal = || !state().minimised && (small || !state().maximised);
                if !self.wait(1.5, 0.05, normal)? {
                    return bad(format!("{name} did not restore."));
                }
                self.to_front(w)?;
                good(format!("Restored {name} (verified)."))
            }
            "close" => {
                let words = if op.text.is_empty() {
                    format!("close {}", op.target)
                } else {
                    op.text.clone()
                };
                if !whole(&words, w) {
                    let Some(tabs) = self.tabs_of(w) else {
                        return bad(format!(
                            "I couldn't read the tabs of {name}, so nothing was closed."
                        ));
                    };
                    if tabs.len() > 1 || !tabs.is_empty() && is_browser(w) {
                        return self.close_one(w);
                    }
                }
                self.close_window(w)
            }
            "scroll" => self.scroll(w, &op.arg, op.amount),
            "back" | "forward" if !is_browser(w) => self.other_place(w, op.kind == "back"),
            _ => self.browser(op, w),
        }
    }

    // ---- windows

    fn minimize_all(&self) -> Ran<Said> {
        let world = &*self.body.world;
        let mut wins = self.desk.windows();
        wins.retain(|w| !world.state(w.hwnd).minimised);
        for w in &wins {
            self.check()?;
            world.show(w.hwnd, Show::Minimized);
        }
        let there = |w: &&Window| {
            let now = world.state(w.hwnd);
            now.exists && !now.minimised
        };
        let ok = self.wait(2.0, 0.05, || !wins.iter().any(|w| there(&w)))?;
        let left: Vec<String> = wins.iter().filter(there).map(|w| self.name(w)).collect();
        let locked = |w: &&Window| left.contains(&self.name(w)) && world.elevated(w.pid);
        if let Some(locked) = wins.iter().find(locked) {
            return bad(format!(
                "{} runs as administrator, so I can't move it away. The other windows are minimized. Say “switch to” and an app.",
                self.name(locked)
            ));
        }
        if ok {
            let many = if wins.len() == 1 { "" } else { "s" };
            return good(format!("Minimized {} window{many} (verified).", wins.len()));
        }
        bad(format!(
            "Some windows stayed open: {}.",
            left[..left.len().min(4)].join(", ")
        ))
    }

    /// To the folder before, or to the next one, in an app that says where it is.
    fn other_place(&self, w: &Window, back: bool) -> Ran<Said> {
        let world = &*self.body.world;
        let places = || {
            world
                .rows(w, true)
                .map(|rows| locations(&rows))
                .unwrap_or_default()
        };
        let before = places();
        if before.is_empty() || !self.to_front(w)? {
            return bad("I could not verify a location in the current window.");
        }
        self.keys_to(w, &[ALT, if back { LEFT } else { RIGHT }])?;
        let changed = world.wait_or(2.0, 0.05, || {
            self.check()?;
            let now = places();
            Ok::<_, Trouble>(world.front() == w.hwnd && !now.is_empty() && now != before)
        })?;
        if changed {
            good("Verified a location change.")
        } else {
            bad("I could not verify a location change.")
        }
    }

    fn rows(&self, w: &Window) -> Vec<Row> {
        named::visible(&*self.body.world, w, &[]).unwrap_or_default()
    }

    /// The tabs of a window that can be closed one by one: a browser has them, an editor, the file manager. None when that cannot be told.
    pub fn tabs_of(&self, w: &Window) -> Option<Vec<Tab>> {
        if is_browser(w) {
            return self.body.world.tabs(w).ok();
        }
        let rows = self.rows(w);
        let shuts: Vec<Rect> = rows
            .iter()
            .filter(|r| r.kind == BUTTON && SHUTS_ONE.starts(&r.title))
            .map(|r| r.rect)
            .collect();
        let on = |[x, y, w, h]: Rect, t: Rect| {
            let (x, y) = (x as f64 + w as f64 / 2.0, y as f64 + h as f64 / 2.0);
            let within =
                |v: f64, from: i32, long: i32| from as f64 <= v && v <= (from + long) as f64;
            within(x, t[0], t[2]) && within(y, t[1], t[3])
        };
        let tabs = rows
            .into_iter()
            .filter(|r| r.kind == TAB && shuts.iter().any(|b| on(*b, r.rect)))
            .map(|r| Tab {
                title: r.title,
                rect: r.rect,
                active: r.selected,
                host: String::new(),
            });
        Some(tabs.collect())
    }

    /// The tab in front. The window itself stays.
    pub fn close_one(&self, w: &Window) -> Ran<Said> {
        let name = self.name(w);
        if is_browser(w) {
            if !self.to_front(w)? {
                return bad(format!("{name} would not come to the front."));
            }
            return self.close_tab(w, "");
        }
        let count = self.tabs_of(w).map_or(0, |tabs| tabs.len());
        if !self.to_front(w)? {
            return bad(format!("{name} would not come to the front."));
        }
        let known: HashSet<String> = self
            .rows(w)
            .iter()
            .map(|r| rules::plain(&r.title))
            .collect();
        self.check()?;
        self.keys_to(w, &[CTRL, LETTER_W])?;
        let world = &*self.body.world;
        let closed = || {
            !world.state(w.hwnd).exists
                || self
                    .tabs_of(w)
                    .is_some_and(|now| !now.is_empty() && now.len() < count)
        };
        if self.wait(2.0, 0.1, closed)? {
            return good(format!("Closed the tab in {name} (verified)."));
        }
        let mut rows = self.rows(w);
        rows.retain(|r| !known.contains(&rules::plain(&r.title)));
        let (text, buttons) = asks(&rows, Some(&*ANSWERS));
        if (2..=5).contains(&buttons.len()) {
            return Err(Trouble::Asks(rules::question(&name, &text, &buttons)));
        }
        bad("I couldn't verify that the tab closed. I didn't press the shortcut again.")
    }

    fn close_window(&self, w: &Window) -> Ran<Said> {
        let world = &*self.body.world;
        let name = self.name(w);
        let before: HashSet<isize> = world.top_windows().iter().map(|x| x.hwnd).collect();
        // Browsers ask in a second window, and their pages are long
        let inside = !is_browser(w);
        let known: HashSet<String> = if inside {
            self.rows(w)
                .iter()
                .map(|r| rules::plain(&r.title))
                .collect()
        } else {
            HashSet::new()
        };
        self.check()?;
        world.close(w.hwnd);
        let gone = self.wait(3.0, 0.05, || !world.state(w.hwnd).there())?;
        // Still there: did the app ask something, such as about a text that is not saved? That is for the user to decide
        let mut asking = world.top_windows();
        asking.retain(|x| !before.contains(&x.hwnd) && x.pid == w.pid);
        let owned = world.asks_in(w.hwnd);
        let asked = owned != 0 && owned != w.hwnd;
        if asked && !asking.iter().any(|x| x.hwnd == owned) {
            asking.extend(world.info(owned));
        }
        for x in &asking {
            let (text, buttons) = asks(&self.rows(x), None);
            if (1..=5).contains(&buttons.len()) {
                return Err(Trouble::Asks(rules::question(&name, &text, &buttons)));
            }
        }
        if !asking.is_empty() || asked {
            return bad(format!(
                "{name} is asking a question before it closes (maybe about unsaved work). I left that choice to you."
            ));
        }
        if gone {
            return good(format!("Closed {name} (verified window disappearance)."));
        }
        // The new Notepad asks inside of its own window
        let mut rows = if inside { self.rows(w) } else { vec![] };
        rows.retain(|r| !known.contains(&rules::plain(&r.title)));
        let (text, buttons) = asks(&rows, Some(&*ANSWERS));
        if (2..=5).contains(&buttons.len()) {
            return Err(Trouble::Asks(rules::question(&name, &text, &buttons)));
        }
        bad(format!(
            "Asked {name} to close, but its window is still open."
        ))
    }

    /// Press the button that the user has named in the question of an app.
    fn answer(&self, app: &str, button: &str) -> Ran<Said> {
        let world = &*self.body.world;
        let want = rules::plain(button);
        let pick = |rows: &[Row]| {
            let at = rows
                .iter()
                .position(|r| r.kind == BUTTON && r.enabled && rules::plain(&r.title) == want)?;
            Some(Hit {
                row: rows[at].clone(),
                at,
                fit: 4.0,
                holder: None,
                rank: None,
            })
        };
        let mut behind = false;
        let mut wins = self.desk.windows();
        wins.retain(|w| self.name(w) == app);
        for w in wins {
            let mut all = world.popups(&w);
            all.push(w.clone());
            for x in all {
                if self.refuse(&x, "answer").is_some() || pick(&self.rows(&x)).is_none() {
                    continue;
                }
                self.check()?;
                if !self.body.focus(x.hwnd, 1.5)? {
                    behind = true; // it waits for its own question, which is another window
                    continue;
                }
                let named = HashSet::from([w.exe.clone()]);
                let wish = Wish {
                    pick: Some(&|rows, _| pick(rows)),
                    agreed: true,
                    ..Wish::new(button, &named)
                };
                let pressed = named::click(&self.body, &wish)?;
                self.check()?;
                let gone = self.wait(3.0, 0.05, || {
                    !world.state(x.hwnd).there() || pick(&self.rows(&x)).is_none()
                })?;
                if pressed.is_none() || !gone {
                    return bad(format!("I could not press “{button}” in {app}."));
                }
                return good(if want == "cancel" {
                    format!("{app} stays open.")
                } else {
                    format!("Pressed “{button}” in {app}.")
                });
            }
        }
        bad(if behind {
            format!("{app} would not come to the front, so I pressed nothing.")
        } else {
            format!("The question of {app} is gone. I pressed nothing.")
        })
    }

    // ---- scrolling

    fn scroll(&self, w: &Window, way: &str, amount: &str) -> Ran<Said> {
        let (body, world) = (&self.body, &*self.body.world);
        let name = self.name(w);
        let amount = if amount.is_empty() { "page" } else { amount };
        if !self.to_front(w)? {
            return bad(format!("{name} would not come to the front to scroll."));
        }
        let look = || {
            self.check()?;
            if world.foreground().as_ref() != Some(w) {
                return Err(Trouble::Broken("The scrolling target changed.".into()));
            }
            Ok(())
        };
        let mut trouble = None;
        let (moved, said) = world.scroll(w, way, amount, &mut || match look() {
            Ok(()) => true,
            Err(why) => {
                trouble = Some(why);
                false
            }
        });
        if let Some(why) = trouble {
            return Err(why);
        }
        match moved {
            Some(false) => return bad(said),
            Some(true) => return good(said.replacen("Scrolled", &format!("Scrolled {name}"), 1)),
            None => {}
        }
        // Only the wheel moves it: then the picture has to be another one
        let area = world.info(w.hwnd).map_or(w.rect, |now| now.rect);
        let [l, t, r, b] = area;
        let point = ((l + r).div_euclid(2), (t + b).div_euclid(2) + 30);
        let uncovered = || {
            world
                .window_at(point.0, point.1)
                .is_some_and(|x| x.hwnd == w.hwnd)
        };
        if !uncovered() {
            return bad(format!("Something covers {name}; nothing was scrolled."));
        }
        look()?;
        let rows = world.rows(w, true).ok();
        let shot = world.glance(area);
        self.check()?;
        if !body.go(point, Pace::CALM)? {
            return Err(Halt::Stopped.into());
        }
        let notches = match amount {
            "bit" => 2,
            "lot" => 12,
            "top" => -60,
            "bottom" => 60,
            _ => 5,
        };
        let ends = ["top", "bottom"].contains(&amount);
        let notches = if ends || way == "down" {
            notches
        } else {
            -notches
        };
        if world.front() != w.hwnd {
            return bad(format!("{name} lost focus; nothing was scrolled."));
        }
        look()?;
        if !uncovered() {
            return bad("The scrolling target is covered.");
        }
        body.wheel(notches, false)?;
        body.sleep(0.35);
        look()?;
        if differs(shot.as_ref(), world.glance(area).as_ref(), &[]) {
            let to = if ends {
                format!("to the {amount}")
            } else {
                way.to_owned()
            };
            return good(format!("Scrolled {name} {to}."));
        }
        let now = world.rows(w, true).ok();
        if rows.is_none() || rows != now {
            return bad("I could not verify scrolling in the intended pane.");
        }
        let end = if way == "down" { "bottom" } else { "top" };
        bad(format!(
            "{name} did not move; it may already be at the {end}."
        ))
    }

    // ---- the browser. Its own shortcuts do it, and its tabs tell what came of it

    pub fn browser(&self, op: &Op, w: &Window) -> Ran<Said> {
        let world = &*self.body.world;
        let name = self.name(w);
        if !self.to_front(w)? {
            return bad(format!("{name} would not come to the front."));
        }
        let strip = || world.tabs(w).ok();
        match op.kind {
            "close_tab" => return self.close_tab(w, &op.arg),
            "close_others" => return self.close_others(w, &op.arg),
            _ => {}
        }
        let before = strip();
        let front = |tabs: &Option<Vec<Tab>>| -> Vec<Tab> {
            let all = tabs.iter().flatten().filter(|t| t.active);
            all.cloned().collect()
        };
        let count = |tabs: &Option<Vec<Tab>>| tabs.as_ref().map(Vec::len);
        let more = || {
            let now = count(&strip());
            now.is_some() && now == count(&before).map(|n| n + 1)
        };
        let title = || world.info(w.hwnd).map_or(String::new(), |now| now.title);
        match op.kind {
            "new_tab" => {
                let old = title().low();
                self.keys_to(w, &[CTRL, LETTER_T])?;
                let opened = || {
                    more() || {
                        let now = title().low();
                        now.contains("new tab") && now != old
                    }
                };
                if self.wait(2.0, 0.1, opened)? {
                    good("Opened a new tab (verified).")
                } else {
                    bad("Pressed Ctrl+T, but no new tab showed up.")
                }
            }
            "next_tab" | "prev_tab" => {
                if before.as_ref().is_none_or(|tabs| tabs.len() < 2) {
                    return bad("There is only one tab.");
                }
                let key = if op.kind == "next_tab" {
                    PAGE_DOWN
                } else {
                    PAGE_UP
                };
                let old = front(&before);
                self.keys_to(w, &[CTRL, key])?;
                if !self.wait(1.5, 0.1, || {
                    strip().is_some_and(|now| front(&Some(now)) != old)
                })? {
                    return bad("The active tab did not change.");
                }
                let now = front(&strip());
                let label = now.first().map_or("the tab", |t| t.label());
                good(format!("Switched to {label} (verified)."))
            }
            "reopen_tab" => {
                self.keys_to(w, &[CTRL, SHIFT, LETTER_T])?;
                if self.wait(2.0, 0.1, more)? {
                    good("Reopened the last closed tab (verified).")
                } else {
                    bad("No closed tab came back.")
                }
            }
            "back" | "forward" => {
                let (old, from) = (title(), world.address(w, false));
                let key = if op.kind == "back" { LEFT } else { RIGHT };
                self.keys_to(w, &[ALT, key])?;
                let changed = || {
                    title() != old
                        || from.is_some()
                            && world.address(w, false).is_some_and(|now| Some(now) != from)
                };
                let k = op.kind;
                if self.wait(2.5, 0.15, changed)? {
                    good(format!("Went {k} a page (verified)."))
                } else {
                    bad(format!(
                        "The page didn't change; there may be nothing to go {k} to."
                    ))
                }
            }
            _ => bad("Unknown browser action."),
        }
    }

    /// This window is still in front.
    fn guard(&self, w: &Window) -> Ran<()> {
        self.check()?;
        if self.body.world.front() != w.hwnd {
            return Err(Trouble::Broken(format!(
                "{} is no longer in front; stopped.",
                self.name(w)
            )));
        }
        Ok(())
    }

    /// Bring a tab to the front by itself.
    fn select_tab(&self, w: &Window, tab: &Tab) -> Ran<bool> {
        let world = &*self.body.world;
        let mut trouble = None;
        let chosen = world.choose_tab(w, tab, false, &mut || match self.guard(w) {
            Ok(()) => true,
            Err(why) => {
                trouble = Some(why);
                false
            }
        });
        if let Some(why) = trouble {
            return Err(why);
        }
        if !chosen.unwrap_or(false) {
            return Ok(false);
        }
        self.wait(1.2, 0.08, || {
            let now = world.tabs(w).unwrap_or_default();
            now.iter().any(|t| t.active && t.label() == tab.label())
        })
    }

    /// How well a tab fits to a name, by its whole title or a part of it.
    fn fits(name: &str, tab: &Tab) -> f64 {
        let parts = title_parts(tab.label());
        parts
            .iter()
            .map(|part| similarity(name, part))
            .fold(similarity(name, tab.label()), f64::max)
    }

    /// Only one tab stays: the one that is named, else the one in front. The others are closed by their own buttons, all in a tenth of a second.
    fn close_others(&self, w: &Window, name: &str) -> Ran<Said> {
        let world = &*self.body.world;
        let strip = || world.tabs(w).unwrap_or_default();
        let mut tabs = strip();
        if tabs.is_empty() {
            return bad(NO_TABS);
        }
        let first = |tabs: &[Tab]| tabs.iter().find(|t| t.active).cloned();
        let nth = match name {
            "first" => 1,
            "second" => 2,
            "third" => 3,
            "fourth" => 4,
            "fifth" => 5,
            "last" => tabs.len(),
            _ => 0,
        };
        let short = |tabs: &[Tab]| -> String {
            let names = tabs.iter().take(6).map(|t| t.label().head(30));
            names.collect::<Vec<_>>().join(", ")
        };
        let mut keep = if (1..=tabs.len()).contains(&nth) {
            Some(tabs[nth - 1].clone())
        } else if name.is_empty() {
            first(&tabs)
        } else {
            let mut scored: Vec<(f64, &Tab)> =
                tabs.iter().map(|t| (Runner::fits(name, t), t)).collect();
            scored.sort_by(|a, b| b.0.total_cmp(&a.0).then(b.1.active.cmp(&a.1.active)));
            if scored[0].0 < 0.6 {
                return bad(format!(
                    "No tab here matches \"{name}\", so I closed nothing. Open tabs: {}.",
                    short(&tabs)
                ));
            }
            Some(scored[0].1.clone())
        };
        let Some(one) = &keep else {
            return bad(NOT_ACTIVE);
        };
        if tabs.len() == 1 {
            return good(format!(
                "“{}” is the only tab already.",
                one.label().head(50)
            ));
        }
        if !one.active {
            if !self.select_tab(w, one)? {
                return bad("The tab that should stay could not be selected. Nothing closed.");
            }
            tabs = strip();
            keep = first(&tabs);
        }
        let Some(keep) = keep else {
            return bad(NOT_ACTIVE);
        };
        let mut kept = false;
        let mut goes = |title: &str| {
            let title = re!(" - Memory usage", "i").split(title)[0];
            if !kept && title == keep.label() {
                kept = true; // of two with the same name one stays
                return false;
            }
            true
        };
        self.guard(w)?;
        let mut trouble = None;
        let told = world.close_tabs(w, &mut goes, &mut || match self.guard(w) {
            Ok(()) => true,
            Err(why) => {
                trouble = Some(why);
                false
            }
        });
        if let Some(why) = trouble {
            return Err(why);
        }
        if told.is_err() {
            return bad("The browser did not let me press the buttons of its tabs.");
        }
        let now = || Some(strip()).filter(|now| !now.is_empty());
        let end = self.body.now() + 8.0;
        while self.body.now() < end && now().map_or(tabs.len(), |now| now.len()) > 1 {
            self.check()?;
            // “Leave site?”: they want all of them closed
            let asks = world.foreground().filter(|front| {
                front.hwnd != w.hwnd && front.pid == w.pid && LEAVE.has(&front.title)
            });
            if let Some(front) = asks {
                let rows = world.rows(&front, false).unwrap_or_default();
                let leaves = rows
                    .iter()
                    .find(|r| r.kind == BUTTON && LEAVES.starts(r.title.bare()));
                let pressed = leaves.map(|r| world.press(&front, r.kind, &r.title, r.rect));
                if !matches!(pressed, Some(Ok(_))) {
                    break;
                }
            }
            self.body.sleep(0.12);
        }
        let now = now().unwrap_or_else(|| tabs.clone());
        if now.len() > 1 {
            return bad(format!(
                "{} tabs are closed, and {} are still open: {}.",
                tabs.len() as i64 - now.len() as i64,
                now.len(),
                short(&now)
            ));
        }
        let gone = tabs.len() - 1;
        good(format!(
            "Closed {gone} tab{}. Only “{}” is open now (verified).",
            if gone > 1 { "s" } else { "" },
            now[0].label().head(50)
        ))
    }

    /// The tab in front, or the one with this name: then it is brought to the front first, and looked at once more.
    fn close_tab(&self, w: &Window, name: &str) -> Ran<Said> {
        let world = &*self.body.world;
        let mut tabs = world.tabs(w).unwrap_or_default();
        if tabs.is_empty() {
            return bad(NO_TABS);
        }
        if !name.is_empty() {
            let mut scored: Vec<(f64, &Tab)> =
                tabs.iter().map(|t| (Runner::fits(name, t), t)).collect();
            scored.sort_by(|a, b| b.0.total_cmp(&a.0));
            let (fit, best) = (scored[0].0, scored[0].1.clone());
            let rival = scored
                .get(1)
                .is_some_and(|next| next.0 >= fit - 0.05 && next.1.label() != best.label());
            if fit < 0.6 || rival {
                return bad(format!("No single tab matches \"{name}\". Nothing closed."));
            }
            if !best.active {
                if !self.select_tab(w, &best)? {
                    return bad("The requested tab could not be selected. Nothing closed.");
                }
                let Ok(now) = world.tabs(w) else {
                    return bad(NO_TABS);
                };
                tabs = now;
            }
            let front: Vec<&Tab> = tabs.iter().filter(|t| t.active).collect();
            if !matches!(front[..], [one] if one.label() == best.label()) {
                return bad("The active tab doesn't match the requested tab. Nothing closed.");
            }
        }
        let active: Vec<&Tab> = tabs.iter().filter(|t| t.active).collect();
        let [active] = active[..] else {
            return bad(NOT_ACTIVE);
        };
        let label = active.label();
        if tabs.len() < 2 {
            return self.last_tab(w, label);
        }
        self.guard(w)?;
        self.keys_to(w, &[CTRL, LETTER_W])?;
        let named = |tabs: &[Tab]| tabs.iter().filter(|t| t.label() == label).count();
        let closed = || {
            world
                .tabs(w)
                .is_ok_and(|now| now.len() == tabs.len() - 1 && named(&now) < named(&tabs))
        };
        if self.wait(2.0, 0.08, closed)? {
            good(format!("Closed the \"{}\" tab (verified).", label.head(50)))
        } else {
            bad(UNSURE)
        }
    }

    /// With its last tab the whole browser would be gone, and nobody asked for that. So there is an empty tab first.
    fn last_tab(&self, w: &Window, label: &str) -> Ran<Said> {
        if re!(
            r"(?:new tab|neuer tab|nouvel onglet|nueva pestaña|nova guia)\b",
            "i"
        )
        .starts(label)
        {
            return good("Only an empty tab is left.");
        }
        let tabs = || self.body.world.tabs(w).unwrap_or_default();
        self.guard(w)?;
        self.keys_to(w, &[CTRL, LETTER_T])?;
        if !self.wait(2.5, 0.08, || tabs().len() == 2)? {
            return bad("I couldn't open an empty tab first, so nothing was closed.");
        }
        self.guard(w)?;
        self.keys_to(w, &[CTRL, b'1' as u16])?;
        if !self.wait(1.5, 0.08, || {
            tabs().iter().any(|t| t.active && t.label() == label)
        })? {
            return bad("I couldn't go back to that tab, so nothing was closed.");
        }
        self.guard(w)?;
        self.keys_to(w, &[CTRL, LETTER_W])?;
        let closed = || {
            let now = tabs();
            now.len() == 1 && now[0].label() != label
        };
        if self.wait(2.0, 0.08, closed)? {
            good(format!(
                "Closed the \"{}\" tab. The browser stays open with an empty one (verified).",
                label.head(50)
            ))
        } else {
            bad(UNSURE)
        }
    }
}

/// The words and the buttons of a question.
fn asks(rows: &[Row], known: Option<&Re>) -> (String, Vec<String>) {
    let title = |r: &Row| r.title.bare().to_owned();
    let answers = rows.iter().filter(|r| {
        let plain = rules::plain(&r.title);
        r.kind == BUTTON
            && r.enabled
            && !plain.is_empty()
            && !CAPTION.contains(&&*plain)
            && known.is_none_or(|known| known.is(&plain))
    });
    let buttons = unique(answers.map(title));
    let said = rows
        .iter()
        .filter(|r| r.kind == TEXT && r.title.bare().size() > 3)
        .map(title)
        .filter(|one| !buttons.contains(one));
    let said = unique(said).join(" ");
    (said.head(200).bare().to_owned(), buttons)
}

/// Where an app says that it is: the path of a folder.
fn locations(rows: &[Row]) -> Vec<String> {
    const TOOLBAR: i32 = 50021;
    const PANE: i32 = 50033;
    let place = |r: &Row| {
        if [TOOLBAR, EDIT, COMBO, PANE].contains(&r.kind)
            && let Some(m) =
                re!(r"(?:address|location|path)(?: bar)?\s*:\s*(.+)", "i").full(&r.title)
        {
            return Some(m[1].to_owned());
        }
        let bar = re!("(?:address(?: and search)? bar|address|location|path)", "i");
        (r.kind == EDIT && bar.is(&r.title)).then(|| r.value().to_owned())
    };
    let mut all: Vec<String> = rows
        .iter()
        .filter_map(place)
        .filter(|one| !one.is_empty())
        .map(|one| one.bare().casefold())
        .collect();
    all.sort();
    all.dedup();
    all
}
