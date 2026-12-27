//! Looking: the window in front, its controls once they hold still, and a picture of it.

use crate::{
    Eyes, Page, Sign,
    desk::Photo,
    words::{ADDRESS, BARS, FRAME, FRAMED, HIDDEN_ICONS, PEN, SEALS, SEEN, TELLS, TOOLBAR, TRAYS},
};
use std::{
    collections::BTreeSet,
    sync::{Arc, PoisonError},
};
use xenode_hands::{
    Done, Halt,
    input::{ENTER, ESCAPE, WIN},
    named, unexpected,
    windows::{app_windows, under_small},
    world::World,
};
use xenode_lines::{
    listed::{BROWSERS, FIELDS, PRESS, private, public, shortlist, together, written},
    proof::{pressable, told_of},
};
use xenode_mind::{
    privacy::{self, Shown, without_codes},
    rows::{BUTTON, DOC, Row, TAB, TEXT, middle, role},
    window::Window,
};
use xenode_py::{Str, re};
use xenode_screen::{
    capture::meet,
    glance::{differs, empty},
    picture::Filter,
    windows::{SHELLS, asks_to_sign_in},
};

/// How good the picture for the model is: half the size, and it is there a tenth of a second or two sooner.
const QUALITY: u8 = 50;
/// Its longer side has so many dots at most.
const EDGE: f64 = 1280.0;

pub fn nothing() -> Window {
    Window::default()
}

/// A window as far as it counts here: a game or a paint program is the same one, whatever number stands in its title.
pub fn sight_of(win: &Window) -> String {
    let title = re!("[^a-z]").sub("", &win.title.casefold());
    format!("{}|{}", win.exe, title.head(60))
}

/// The desktop and the taskbar.
fn is_desktop(win: &Window) -> bool {
    ["Progman", "WorkerW", "Shell_TrayWnd"].contains(&&*win.cls)
}

pub fn of_shell(win: &Window) -> bool {
    BARS.contains(&&*win.cls) || TRAYS.contains(&&*win.cls)
}

impl Eyes {
    // ---- the taskbar and the tray

    /// The taskbar or the hidden icons, while a task works there. None as soon as something else is in front.
    pub(crate) fn shell(&self) -> Done<Option<Window>> {
        if self.bar == 0 {
            return Ok(None);
        }
        let world = self.world();
        for kind in TRAYS {
            let tray = world
                .shell(kind)
                .filter(|w| world.state(w.hwnd).visible && w.rect[2] - w.rect[0] > 30);
            if let Some(win) = tray {
                let there = world.foreground().is_some_and(|w| w.hwnd == win.hwnd)
                    || self.body().focus(win.hwnd, 0.6)?;
                return Ok(there.then_some(win));
            }
        }
        Ok(world.foreground().filter(|w| BARS.contains(&&*w.cls)))
    }

    /// Bring it up as a person does: the pointer goes to its edge of the screen, and it slides out. For the tray to its right end.
    /// Gives what came of it, and whether that is sure.
    pub(crate) fn taskbar(&mut self, tray: bool) -> Done<(String, bool)> {
        let none = || Ok((String::new(), false));
        let world = self.world();
        let (bar, edge, hides) = world.taskbar();
        let front = world.foreground();
        let Some(bar) = bar else { return none() };
        let [l, t, r, b] = world.screen_of(bar.hwnd);
        if world.shell_over() {
            self.body().key(ESCAPE)?; // the task view or Start lies over it
            self.body().sleep(0.15);
        }
        // Only a line of it is left on the screen
        let away = |w: &Window| {
            w.rect[1] > b - 12 || w.rect[3] < t + 12 || w.rect[0] > r - 12 || w.rect[2] < l + 12
        };
        let half = |a: i32, b: i32| (a + b).div_euclid(2);
        let across = edge == 1 || edge == 3;
        let along = match (across, tray) {
            (true, true) => r - 150,
            (true, false) => half(l, r),
            (false, true) => b - 150,
            (false, false) => half(t, b),
        };
        let point = match edge {
            0 => (l, along),
            1 => (along, t),
            2 => (r - 1, along),
            _ => (along, b - 1),
        };
        let mut up = false;
        if hides && !tray {
            // The key of Windows for its first button brings it up at once, without a way over the whole screen
            self.hands.chord(WIN, b'T' as u16)?;
            let end = self.now() + 0.6;
            loop {
                up = world.info(bar.hwnd).is_some_and(|now| !away(&now))
                    && world.foreground().is_some_and(|w| BARS.contains(&&*w.cls));
                if up || self.now() >= end {
                    break;
                }
                self.check()?;
                self.body().sleep(0.02);
            }
        }
        if !up && !self.held(|eyes| eyes.hand(point, "hover"))? {
            return none();
        }
        let end = self.now() + 1.6;
        while world.info(bar.hwnd).is_some_and(|now| away(&now)) && self.now() < end {
            self.check()?;
            self.body().sleep(0.03);
        }
        // It stays while it has the keyboard, wherever the pointer goes
        if !self.body().focus(bar.hwnd, 1.2)? {
            return none();
        }
        let other = front.filter(|w| !of_shell(w));
        if self.bar == 0 || other.is_some() {
            self.bar = other.map_or(-1, |w| w.hwnd);
        }
        let (mut last, end) = (None, self.now() + 0.8);
        let mut now = world.info(bar.hwnd);
        while let Some(w) = &now
            && (away(w) || Some(w.rect) != last)
            && self.now() < end
        {
            last = Some(w.rect);
            self.body().sleep(0.05);
            now = world.info(bar.hwnd);
        }
        if !tray {
            return Ok(("the taskbar is in front".into(), true));
        }
        let now = now.unwrap_or(bar);
        let rows = self.read(&now);
        if let Some(one) = rows.iter().find(|row| HIDDEN_ICONS.has(&row.title)) {
            let at = middle(one.rect);
            self.held(|eyes| Ok(eyes.tap(&now, at, "click", None)?.ok))?;
        } else {
            // In a language that is not known here: the key of Windows for its first icon, then Enter
            self.hands.chord(WIN, b'B' as u16)?;
            self.body().sleep(0.15);
            self.body().key(ENTER)?;
        }
        let end = self.now() + 1.5;
        while self.now() < end {
            self.check()?;
            if self.shell()?.is_some_and(|w| TRAYS.contains(&&*w.cls)) {
                self.body().sleep(0.15);
                return Ok(("the hidden icons of the tray are in front".into(), true));
            }
            self.body().sleep(0.05);
        }
        let words = "the taskbar is in front, with the icons of the tray at its right end";
        Ok((words.into(), true))
    }

    /// The task is over: the taskbar goes, and the window from before is in front again.
    pub(crate) fn leave(&mut self) -> Done<()> {
        if self.body().line.stopped() {
            self.bar = 0;
            return Ok(());
        }
        let world = self.world();
        if let Some(shell) = self.shell()? {
            if TRAYS.contains(&&*shell.cls) {
                self.body().key(ESCAPE)?;
            }
            let back = if self.bar > 0 && world.state(self.bar).exists {
                self.bar
            } else {
                app_windows(&*world, self.body().own)
                    .iter()
                    .find(|w| !world.state(w.hwnd).minimised)
                    .map_or(0, |w| w.hwnd)
            };
            if back != 0 {
                self.body().focus(back, 0.8)?;
            }
        }
        self.bar = 0;
        Ok(())
    }

    /// The name of a window for the model and the user.
    pub(crate) fn name(&self, win: &Window) -> String {
        if BARS.contains(&&*win.cls) {
            "the taskbar of Windows".into()
        } else if TRAYS.contains(&&*win.cls) {
            "the hidden icons of the tray".into()
        } else if win.hwnd == 0 {
            "nothing".into()
        } else {
            self.body().name_of(win)
        }
    }

    // ---- the window in front

    pub(crate) fn window(&mut self) -> Done<Window> {
        self.window_in(5)
    }

    /// The window to work in. `tries`: how often a moment without one may pass.
    fn window_in(&mut self, tries: u32) -> Done<Window> {
        if let Some(win) = self.shell()? {
            return Ok(win);
        }
        self.bar = 0;
        let world = self.world();
        let own = self.body().own;
        let mut tries = tries;
        if tries == 5 {
            under_small(self.body())?;
            // A list of the taskbar that is gone holds the keyboard
            let over = world.foreground().filter(|w| {
                world.state(w.hwnd).cloaked && (world.shell_over() || w.exe == "explorer.exe")
            });
            if over.is_some()
                && let Some(back) = self.body().open_windows().before(1)
            {
                self.body().focus(back.hwnd, 0.8)?;
            }
            if world
                .foreground()
                .is_some_and(|w| w.pid != own && is_desktop(&w))
            {
                tries = u32::from(self.count > 0); // it stays like that: no use in waiting long
            }
        }
        let ours = |w: &Option<Window>| w.as_ref().is_none_or(|w| w.pid == own);
        let mut win = world.foreground();
        if win.is_none() && tries > 0 {
            self.body().sleep(0.25); // between two windows there is none for a moment, and then comes one that asks something
            return self.window_in(tries - 1);
        }
        let home = self.been.last().map_or(self.hands.focus, |one| one.1); // after a question our own window is in front
        if home != 0 && ours(&win) {
            self.body().focus(home, 1.0)?;
            win = world.foreground();
        }
        if ours(&win) {
            // The app that was used last
            if let Some(last) = app_windows(&*world, own).first()
                && self.body().focus(last.hwnd, 1.0)?
            {
                win = world.foreground();
            }
        }
        let usable =
            |w: &Window| world.folder(w) || named::usable(self.body(), w, &self.hands.named, true);
        let Some(win) = win.clone().filter(usable) else {
            let why = world.protected(win.as_ref());
            if tries > 0 && why.is_none() {
                self.body().sleep(0.25);
                return self.window_in(tries - 1);
            }
            let sign_in = why.is_none() && win.is_some_and(|w| asks_to_sign_in(&w.title));
            return Err(Halt::Unexpected {
                why: why.unwrap_or_else(|| "no window is in front that I can use".into()),
                sign_in,
            });
        };
        self.awake(&win)?;
        if tries > 0 && world.foreground().is_none_or(|now| now.hwnd != win.hwnd) {
            self.body().sleep(0.1); // a dialog that is just closing
            return self.window_in(tries - 1);
        }
        self.hands.guard(win.hwnd)?;
        Ok(win)
    }

    /// An app that is busy shows nothing new, takes no click and keeps every question waiting. So it is waited for.
    pub(crate) fn awake(&mut self, win: &Window) -> Done<()> {
        if win.hwnd == 0 {
            return Ok(());
        }
        let (world, line) = (self.world(), self.body().line.clone());
        let name = self.name(win);
        let told = &mut || {
            self.hung = true;
            self.saying = format!("Waiting for {name}, it does not answer");
            self.progress();
        };
        if !world.wait_for_app(win.hwnd, &|| line.halted(), told) {
            self.check()?;
            return unexpected(format!(
                "{name} does not answer. I can wait, or you can say “close it”"
            ));
        }
        Ok(())
    }

    /// Whether the app in front paints its controls by itself: Blender, a game, a CAD program, a remote screen. The list has only the frame of the
    /// window. There the part under the pointer gets the keys, and only real keys are read.
    pub(crate) fn painted(&self) -> bool {
        self.paints(&self.t.win, &self.t.rows)
    }

    fn paints(&self, win: &Window, rows: &[Row]) -> bool {
        win.hwnd != 0
            && !of_shell(win)
            && large(win)
            && rows.iter().filter(|row| row.is(PRESS)).count() <= FRAME
            && told_of(rows, win.rect) < FRAMED
    }

    /// Whether the picture goes along at once. It costs time and half of the price, and mostly the list with its names, kinds and states is
    /// enough. When it is not, the model asks for the picture. So this only saves that question where it would be asked for sure.
    pub(crate) fn must_see(&self, win: &Window, rows: &[Row]) -> bool {
        if self.ways.sight == "none" {
            return false;
        }
        if self.ways.always
            || self.trouble != 0
            || self.watched != 0
            || self.pictured
            || self.sights.contains(&sight_of(win))
        {
            return true;
        }
        if of_shell(win) || rows.iter().any(|one| one.console) {
            return false; // what stands in a terminal is in the list
        }
        if large(win) && told_of(rows, win.rect) < TELLS {
            return true;
        }
        SEEN.has(&self.task) && (self.ink.is_empty() || PEN.has(&self.task))
    }

    // ---- its controls

    /// The password fields of this window, as lines of the list. Asked only where something is filled in or signed in to.
    fn sealed(&mut self, win: &Window, rows: &[Row]) -> Vec<Row> {
        if !(rows.iter().any(|r| r.is(FIELDS))
            || SEALS.has(&win.title)
            || rows.iter().any(|r| SEALS.has(&r.title)))
        {
            return vec![];
        }
        let titles: Vec<String> = rows.iter().map(|r| r.title.clone()).collect();
        let clock = self.now();
        if let Some((hwnd, known, at, found)) = &self.seals
            && *hwnd == win.hwnd
            && *known == titles
            && clock - at <= 1.0
        {
            return found.clone();
        }
        let mut found = self.world().sealed(win).unwrap_or_default();
        for one in &mut found {
            if one.title.is_empty() {
                one.title = "password".into();
            }
            one.above = Some(String::new());
            one.more = Some(vec![]);
        }
        self.seals = Some((win.hwnd, titles, clock, found.clone()));
        found
    }

    /// The list with its password fields, each where it stands. What is in the other fields of such a page is nobody's business either.
    fn with_seals(&mut self, win: &Window, mut rows: Vec<Row>) -> Vec<Row> {
        let found = self.sealed(win, &rows);
        if found.is_empty() {
            return rows;
        }
        for row in &mut rows {
            row.locked = true;
        }
        let line = |r: &Row| (r.rect[1].div_euclid(8), r.rect[0]);
        for one in found {
            let place = rows
                .iter()
                .position(|r| r.kind != TAB && !r.small && line(r) > line(&one));
            rows.insert(place.unwrap_or(rows.len()), one);
        }
        rows
    }

    /// The controls of a window. Of a browser also whether its page is still coming: then its button to refresh is one to stop.
    pub(crate) fn read(&mut self, win: &Window) -> Vec<Row> {
        let world = self.world();
        let whole = self.level() > 0 || TOOLBAR.has(&self.task);
        self.loading = false;
        let browser = BROWSERS.contains(&&*win.exe);
        let mut small = world.popups(win);
        small.retain(|w| !BARS.contains(&&*w.cls)); // the taskbar belongs to the same program as the tray
        self.strip = None;
        let mut above: Vec<Row> = vec![];
        for one in small {
            let found = self.controls(&one, false, whole);
            let leads = |r: &Row| r.kind == TEXT && ADDRESS.is(&r.title);
            if browser && !found.is_empty() && found.iter().all(leads) {
                // Where the link under the pointer leads. That comes and goes with the pointer, and says nothing about the page
                self.strip = Some(one.rect);
            } else {
                above.extend(found);
            }
        }
        let mut rows = together(self.controls(win, browser, whole), &above);
        if SHELLS.contains(&&*win.exe) || win.cls == "ConsoleWindowClass" {
            rows = self.with_console(win, rows);
        }
        self.small = if of_shell(win) {
            vec![]
        } else {
            let mut floats = world.floats(win, self.body().own);
            floats.retain(|w| world.protected(Some(w)).is_none());
            floats.truncate(3);
            floats
        };
        for one in &self.small {
            // Its buttons can be used without looking for them
            let some = shortlist_of(&*world, one).into_iter();
            rows.extend(some.filter(|r| !r.title.is_empty()).take(12).map(|r| Row {
                small: true,
                holder: one.hwnd,
                ..r
            }));
        }
        self.with_seals(win, rows)
    }

    fn controls(&mut self, win: &Window, browser: bool, whole: bool) -> Vec<Row> {
        for _ in 0..2 {
            // A list or menu that is just closing may leave the first question without an answer
            let Ok(found) = self.world().rows(win, true) else {
                continue;
            };
            if browser {
                self.loading = found.iter().take(60).any(|e| {
                    e.kind == BUTTON && e.id.starts_with("view_") && re!(r"Stop\b").starts(&e.title)
                });
                let size = |r: &[i32; 4]| r[2] as i64 * r[3] as i64;
                let mut pages: Vec<[i32; 4]> = found
                    .iter()
                    .filter(|e| e.kind == DOC)
                    .map(|e| e.rect)
                    .collect();
                pages.sort_by_key(|r| std::cmp::Reverse(size(r)));
                self.sheet = pages.first().copied();
            }
            return shortlist(&found, win.rect, browser, whole);
        }
        vec![]
    }

    /// A terminal: the place for the commands is in the list, with what stands there now. That is no name of a control, so nobody would see it else.
    fn with_console(&self, win: &Window, mut rows: Vec<Row>) -> Vec<Row> {
        let Ok(Some((rect, said))) = self.world().console(win) else {
            return rows;
        };
        let lines: Vec<String> = xenode_lines::research::safe(&said)
            .splitlines()
            .into_iter()
            .map(str::to_owned)
            .collect();
        let lines: Vec<String> = without_codes(&lines)
            .iter()
            .map(|line| line.rbare().to_owned())
            .collect();
        let mut text = lines.join("\n").strip("\n").to_owned();
        if text.size() > 850 {
            text = format!("…\n{}", text.tail(-850).partition("\n").2);
        }
        rows.retain(|r| r.rect != rect);
        rows.push(Row {
            title: "command line".into(),
            kind: DOC,
            rect,
            enabled: true,
            value: Some(text),
            above: Some(String::new()),
            more: Some(vec![]),
            console: true,
            ..Row::default()
        });
        rows
    }

    // ---- one look

    /// (window, its controls). Reading them takes a tenth of a second. When the picture stood still meanwhile, they belong to it.
    pub(crate) fn look(&mut self) -> Done<(Window, Vec<Row>)> {
        let world = self.world();
        if let Some((at, win, rows)) = self.kept.take()
            && !self.patient
            && self.now() - at < 0.15
        {
            if self.shot.is_none() {
                self.shot = world.glance(win.rect);
            }
            return Ok((win, rows)); // it was just seen holding still
        }
        // A page that was just opened gets more time
        let built = !std::mem::take(&mut self.patient);
        let began = self.now();
        // The user has had the first screen before them for a while
        let wait = if self.turns > 0 { 0.4 } else { 0.15 };
        let end = began + if built { 1.2 } else { 4.0 };
        let (mut last, mut since) = (None, 0.0);
        let (mut core, mut held) = (None, 0.0);
        let looked = loop {
            self.check()?;
            let win = match self.window() {
                Ok(win) => win,
                Err(problem) => break Err(problem),
            };
            let old = world.glance(win.rect);
            let rows = self.read(&win);
            let new = world.glance(win.rect);
            let (now, clock) = (sign(&win, &rows), self.now());
            let keys = pressable(&rows);
            if core.as_ref() != Some(&keys) {
                (core, held) = (Some(keys), clock);
            }
            // A film moves all the time, and its clock runs
            let calm =
                self.following || !differs(old.as_ref(), new.as_ref(), &[]) || clock - held > wait;
            if last.as_ref() != Some(&now) {
                (last, since) = (Some(now), clock);
            }
            let things = rows.iter().filter(|r| r.kind != TAB && r.is(PRESS)).count();
            let ready = if built {
                things >= 3 || clock - since > 0.25
            } else {
                new.as_ref().is_none_or(|new| !empty(new))
                    && (things >= 3 && (!self.loading || things > 12) || clock - since > 1.5)
            };
            if calm && ready || clock > end {
                break Ok((win, rows, new));
            }
            self.body().sleep(0.03);
        };
        match looked {
            Ok((win, rows, new)) => {
                (self.bare, self.shot, self.following) = (String::new(), new, false);
                Ok((win, rows))
            }
            Err(Halt::Unexpected { why, sign_in }) => {
                if self.count > 0 && (sign_in || why.contains("does not answer")) {
                    // The way led to a page to sign in, or the app hangs: the user has to know
                    return Err(Halt::Unexpected { why, sign_in });
                }
                self.bare = if sign_in {
                    "it is a sign-in page, and that is for the user alone".into()
                } else {
                    self.reason(why)
                };
                self.shot = None;
                Ok((nothing(), vec![]))
            }
            Err(other) => Err(other),
        }
    }

    fn reason(&self, problem: String) -> String {
        let world = self.world();
        let win = world.foreground();
        if !world.liftable(win.as_ref()).is_empty()
            && let Some(win) = &win
        {
            return format!(
                "{} is closed to you until the user allows it. When the task needs it, write allow",
                self.name(win)
            );
        }
        if win.is_none_or(|w| is_desktop(&w)) {
            return "there is only the desktop".into();
        }
        problem
    }

    /// Whether the picture moves by itself, seen from what was looked at a moment ago.
    pub(crate) fn still(&mut self, win: &Window) {
        let new = (win.hwnd != 0)
            .then(|| self.world().glance(win.rect))
            .flatten();
        self.restless = differs(self.shot.as_ref(), new.as_ref(), &[]);
        self.shot = new;
    }

    /// The number of this picture among those of the task. None when it moves by itself.
    pub(crate) fn scene(&mut self) -> Option<usize> {
        let shot = self.shot.clone().filter(|_| !self.restless)?;
        let known = self
            .scenes
            .iter()
            .find(|(_, one)| !differs(Some(one), Some(&shot), &[]));
        if let Some((n, _)) = known {
            return Some(*n);
        }
        let n = self.scenes.last().map_or(0, |one| one.0 + 1);
        self.scenes.push((n, shot));
        if self.scenes.len() > 60 {
            self.scenes.remove(0);
        }
        Some(n)
    }

    /// The window as a picture, with secrets, password fields and other apps painted over. None when that cannot be made sure: when a password
    /// stood somewhere else before the picture than after it, or when the window itself has moved.
    pub(crate) fn picture(&mut self, win: &Window, rows: &[Row]) -> Option<Arc<Photo>> {
        if self.ways.sight == "none" {
            return None;
        }
        self.size = None;
        let photo = self.photo(win, rows)?;
        self.size = Some(photo.size);
        Some(Arc::new(photo))
    }

    fn photo(&self, win: &Window, rows: &[Row]) -> Option<Photo> {
        let world = self.world();
        let before = world.masks(win).unwrap_or_default();
        let shot = world.shot(win.rect, self.body().own, true).ok()?;
        if world.info(win.hwnd)?.rect != win.rect
            || before.iter().any(|one| !shot.covered.contains(one))
        {
            return None;
        }
        let entries: Vec<Shown> = rows
            .iter()
            .map(|r| Shown {
                title: format!("{} {}", r.title, r.value()).bare().to_owned(),
                rect: Some(r.rect),
                role: role(r.kind).unwrap_or("AXGroup").into(),
                ..Shown::default()
            })
            .collect();
        let mut covers = Vec::new();
        for rect in privacy::hidden(&entries, false) {
            covers.push(rect?);
        }
        covers.extend(privacy::codes(&entries));
        let secret = |r: &&Row| r.is(FIELDS) && !r.value().is_empty() && (r.locked || private(r));
        covers.extend(rows.iter().filter(secret).map(|r| r.rect));
        let tops = world.top_windows();
        let above = tops.iter().take_while(|w| w.hwnd != win.hwnd); // the one in front first
        for other in above {
            if other.pid != self.body().own
                && !world.part_of(Some(other), win)
                && meet(other.rect, win.rect)
            {
                let [l, t, r, b] = other.rect;
                covers.push([l, t, r - l, b - t]);
            }
        }
        let mut image = shot.picture;
        let [left, top, ..] = win.rect;
        for [x, y, w, h] in covers {
            let part = [x - left - 2, y - top - 2, x - left + w + 2, y - top + h + 2];
            image.fill(part, [0; 3]);
        }
        let scale = (EDGE / image.wide.max(image.high) as f64).min(1.0);
        if scale < 1.0 {
            let side = |n: usize| (n as f64 * scale).round_ties_even() as usize;
            image = image.resize(side(image.wide), side(image.high), Filter::Bicubic);
        }
        let jpeg =
            xenode_cloud::sight::jpeg(image.dots.as_flattened(), image.wide, image.high, QUALITY)?;
        Some(Photo {
            jpeg,
            scale,
            size: (image.wide as i32, image.high as i32),
            grey: image.grey(),
        })
    }

    // ---- what this window is

    /// Whatever is in front is looked at. That it came by itself is told, so that nobody takes it for a result.
    pub(crate) fn belongs(&mut self, win: &Window) {
        if win.hwnd == 0 || of_shell(win) {
            return;
        }
        let name = self.name(win);
        if self.front != 0 && win.hwnd != self.front && self.count == self.counted {
            let title = if win.title.is_empty() {
                &*name
            } else {
                win.title.head(60)
            };
            self.story
                .push(format!("\"{title}\" came to the front by itself"));
        }
        (self.front, self.counted) = (win.hwnd, self.count);
        self.been.retain(|one| one.0 != name);
        self.been.push((name, win.hwnd)); // the last one is the one that is worked in
        if BROWSERS.contains(&&*win.exe) {
            let first = self.first.clone();
            let known = |all: &Vec<(isize, crate::Tabs)>| all.iter().any(|one| one.0 == win.hwnd);
            {
                let mut all = first.lock().unwrap_or_else(PoisonError::into_inner);
                if known(&all) {
                    return;
                }
                all.push((win.hwnd, vec![]));
            }
            // They are read while the model thinks
            let (world, win) = (self.world(), win.clone());
            (self.beside)(Box::new(move || {
                let tabs = tabs_of(&*world, &win);
                let mut all = first.lock().unwrap_or_else(PoisonError::into_inner);
                if let Some(one) = all.iter_mut().find(|one| one.0 == win.hwnd) {
                    one.1 = tabs;
                }
            }));
        }
    }

    /// Keep what the page before said: a small model writes down too little before it leaves.
    pub(crate) fn turned(&mut self, win: &Window, rows: &[Row]) {
        let list = written(&public(rows));
        let lines: Vec<String> = list
            .splitlines()
            .iter()
            .map(|line| re!(r" #\d+(?= |$)").sub("", line))
            .collect();
        let text = lines.join("\n").head(2500).to_owned();
        let page: Page = (win.hwnd, win.title.clone(), self.name(win), text);
        let same = |one: &Page| (one.0, &one.1) == (page.0, &page.1);
        if let Some(old) = self.here_now.take().filter(|old| !same(old)) {
            self.left = Some((old.2, old.3));
        }
        self.pages.retain(|one| !same(one)); // the page seen last is the last one
        self.pages.push(page.clone());
        self.here_now = Some(page);
    }

    /// The state of a screen in one number: the program, what is on it without its numbers, and how it looks.
    pub(crate) fn spot_of(&self, win: &Window, rows: &[Row], scene: Option<usize>) -> u64 {
        use std::hash::{DefaultHasher, Hash, Hasher};
        let all: BTreeSet<_> = rows
            .iter()
            .map(|r| (r.kind, re!(r"\d+").sub("", &r.title), r.selected, r.toggle))
            .collect();
        let mut hasher = DefaultHasher::new();
        (&win.exe, all, scene).hash(&mut hasher);
        hasher.finish()
    }

    /// [(title, whether it is the one in front)]
    pub(crate) fn tabs(&self, win: &Window) -> crate::Tabs {
        tabs_of(&*self.world(), win)
    }
}

/// The controls of a small window that lies on top.
pub fn shortlist_of(world: &dyn World, win: &Window) -> Vec<Row> {
    let found = world.rows(win, true).unwrap_or_default();
    shortlist(&found, win.rect, false, false)
}

fn large(win: &Window) -> bool {
    let [l, t, r, b] = win.rect;
    (r - l) as i64 * (b - t) as i64 > 350_000
}

pub fn tabs_of(world: &dyn World, win: &Window) -> crate::Tabs {
    let tabs = world.tabs(win).unwrap_or_default();
    tabs.iter()
        .map(|tab| (tab.label().to_owned(), tab.active))
        .collect()
}

pub fn sign(win: &Window, rows: &[Row]) -> Sign {
    let one = |r: &Row| {
        (
            r.title.clone(),
            r.kind,
            r.selected,
            r.toggle,
            r.value.clone(),
            r.expanded,
            r.rect,
        )
    };
    Sign {
        hwnd: win.hwnd,
        title: win.title.clone(),
        rows: rows.iter().map(one).collect(),
    }
}
