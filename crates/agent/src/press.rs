//! The pointer and the keys. Right before each click it is looked once more: the window in front, what lies under the pointer, and whether the
//! screen is still the one that the model has seen.

use crate::{
    Eyes,
    look::shortlist_of,
    quick::{Fingers, No},
    words::PLAIN,
};
use xenode_hands::{
    Done,
    ground::Click,
    input::{self, ALT, CTRL, How, Pace, SHIFT},
};
use xenode_lines::{
    listed::{BROWSERS, PRESS, again},
    proof::{COMMIT, looks},
};
use xenode_mind::{
    rows::{COMBO, LINK, OPTION, Row, middle},
    window::{Area, Window},
};
use xenode_py::{Str, re};
use xenode_screen::glance::differs;

/// How the pointer goes to where the model wants it.
const SWIFT: Pace = Pace {
    speed: 11000.0,
    least: 0.05,
    most: 0.12,
};

/// They lie over each other somewhere.
fn over(a: Area, b: Area) -> bool {
    a[2].min(b[2]) > a[0].max(b[0]) && a[3].min(b[3]) > a[1].max(b[1])
}

fn half(a: i32, b: i32) -> i32 {
    (a + b).div_euclid(2)
}

fn done() -> Option<Click> {
    Some(Click {
        ok: true,
        ..Click::default()
    })
}

impl Eyes {
    fn halted(&self) -> bool {
        self.body().line.halted()
    }

    /// A click that is on its way ends when the user begins to speak. When no words come of that it is done after all, and checked anew from the
    /// start.
    pub(crate) fn held(&mut self, mut act: impl FnMut(&mut Eyes) -> Done<bool>) -> Done<bool> {
        loop {
            self.line.begin();
            let good = act(self);
            let broke = self.line.end();
            if good? {
                return Ok(true);
            }
            if !broke {
                return Ok(false);
            }
            self.check()?;
        }
    }

    /// The pointer of Windows goes there. Until the task is over it looks like the agent's own, and it sets out from where that one was.
    pub(crate) fn hand(&mut self, (x, y): (i32, i32), how: &str) -> Done<bool> {
        let world = self.world();
        let was = world.cursor();
        self.emit(
            "target",
            [
                ("x", x.into()),
                ("y", y.into()),
                ("verb", how.into()),
                ("from_x", was.0.into()),
                ("from_y", was.1.into()),
            ],
        );
        let far = |a: (i32, i32), b: (i32, i32)| (a.0 - b.0).abs().max((a.1 - b.1).abs());
        if let Some(mine) = self.mine
            && far(was, mine) > 8
        {
            let to = input::to(mine.0 as f64, mine.1 as f64, world.room());
            self.body().send(&[to])?;
            world.wait(0.03, 0.002, || far(world.cursor(), mine) <= 3);
        }
        self.mine = Some((x, y));
        self.body().go((x, y), SWIFT)
    }

    // ---- small windows that lie on top

    /// A place inside of a control where nothing lies over it. When a small window covers all of it, that one is moved away first.
    pub(crate) fn free_spot(&mut self, area: Area) -> (i32, i32) {
        let [l, t, r, b] = area;
        let middle = (half(l, r), half(t, b));
        // Of a whole page, what is at its side is something else
        let steps: [(i32, i32); 8] = if r - l > 400 && b - t > 300 {
            [
                (3, 4),
                (5, 4),
                (4, 3),
                (4, 5),
                (3, 3),
                (5, 5),
                (3, 5),
                (5, 3),
            ]
        } else {
            [
                (1, 4),
                (7, 4),
                (4, 1),
                (4, 7),
                (1, 1),
                (7, 7),
                (7, 1),
                (1, 7),
            ]
        };
        let world = self.world();
        let covered = |(x, y): (i32, i32)| {
            world
                .window_at(x, y)
                .is_some_and(|under| self.small.iter().any(|one| one.hwnd == under.hwnd))
        };
        if self.small.is_empty() || !covered(middle) {
            return middle;
        }
        let part = |from: i32, to: i32, n: i32| from + ((to - from) * n).div_euclid(8);
        let free = steps
            .into_iter()
            .map(|(i, k)| (part(l, r, i), part(t, b, k)))
            .find(|spot| !covered(*spot));
        if let Some(spot) = free {
            return spot;
        }
        self.clear_way(area);
        middle
    }

    /// Small windows that lie over this place go into the nearest corner where they are not in the way.
    pub(crate) fn clear_way(&mut self, area: Area) {
        let world = self.world();
        for one in self.small.clone() {
            let Some(now) = world.info(one.hwnd).filter(|now| over(now.rect, area)) else {
                continue;
            };
            let [l, t, r, b] = now.rect;
            let corner = self
                .corners(&now)
                .into_iter()
                .map(|one| one.1)
                .filter(|&(x, y)| !over([x, y, x + r - l, y + b - t], area))
                .min_by_key(|&(x, y)| (x - l).abs() + (y - t).abs());
            if let Some((x, y)) = corner
                && self.move_small(&now, x, y)
            {
                self.story.push(format!(
                    "the small window \"{}\" lay over that place and was moved aside",
                    now.title.head(40)
                ));
            }
        }
    }

    /// Where a small window would lie in each corner of the screen.
    pub(crate) fn corners(&self, win: &Window) -> [(&'static str, (i32, i32)); 4] {
        let [l, t, r, b] = self.world().screen_of(win.hwnd);
        let (wide, high) = (win.rect[2] - win.rect[0], win.rect[3] - win.rect[1]);
        let (right, low) = (r - wide - 16, b - high - 64);
        [
            ("top left", (l + 16, t + 96)),
            ("top right", (right, t + 96)),
            ("bottom left", (l + 16, low)),
            ("bottom right", (right, low)),
        ]
    }

    pub(crate) fn move_small(&self, win: &Window, x: i32, y: i32) -> bool {
        let world = self.world();
        world.place(win.hwnd, x, y, None);
        let there = || {
            world
                .info(win.hwnd)
                .map(|now| (now.rect[0] - x).abs().max((now.rect[1] - y).abs()) <= 4)
        };
        let until = self.now() + 0.5;
        while there() == Some(false) && self.now() < until {
            self.sleep(0.02);
        }
        there() == Some(true)
    }

    /// A button of a small window. Afterwards the large one has the keyboard again.
    fn press_small(&mut self, win: &Window, row: &Row, how: &str) -> Done<bool> {
        let world = self.world();
        let Some(now) = world.info(row.holder) else {
            return Ok(false);
        };
        let same = |r: &Row| r.title == row.title && r.kind == row.kind;
        let fresh = shortlist_of(&*world, &now).into_iter().find(same);
        let spot = middle(fresh.as_ref().unwrap_or(row).rect);
        self.before_it(win, None);
        let good = self.held(|eyes| {
            if !eyes.hand(spot, how)? {
                return Ok(false);
            }
            eyes.sleep(0.12); // its buttons show only while the pointer is on it
            let under = world.window_at(spot.0, spot.1);
            if eyes.halted() || under.is_none_or(|w| w.hwnd != now.hwnd) {
                return Ok(false);
            }
            let button = if how == "right" {
                How::Right
            } else {
                How::Click
            };
            eyes.body().tap(button)?;
            eyes.body().step(&format!("{how} at {} {}", spot.0, spot.1));
            Ok(true)
        })?;
        self.clicked = Some(Click {
            ok: good,
            ..Click::default()
        });
        self.sleep(0.1);
        xenode_hands::windows::under_small(self.body())?;
        Ok(good)
    }

    // ---- a control of the list

    pub(crate) fn press_on(&mut self, win: &Window, row: &Row, how: &str) -> Done<bool> {
        self.press_it(win, row, how, false)
    }

    /// `beyond`: it was read a moment ago, and the list does not have it.
    pub(crate) fn press_it(
        &mut self,
        win: &Window,
        row: &Row,
        how: &str,
        beyond: bool,
    ) -> Done<bool> {
        if row.holder != 0 {
            return self.press_small(win, row, how);
        }
        self.before_it(win, Some(row.rect));
        self.held(|eyes| eyes.press_once(win, row, how, beyond))
    }

    fn press_once(&mut self, win: &Window, row: &Row, how: &str, mut beyond: bool) -> Done<bool> {
        let plain = how == "click" && self.holding.is_empty();
        if plain && let Some(url) = self.leads(win, row) {
            self.led = self.elsewhere(win, &url);
            if self.follow(win, row)? {
                return Ok(true);
            }
        }
        let (mut now, mut front, mut scrolled) = (row.clone(), win.clone(), false);
        for _ in 0..4 {
            let edge = self.edges_of(&front, &now);
            let [x, y, w, h] = now.rect;
            let area = [
                x.max(edge[0]),
                y.max(edge[1]),
                (x + w).min(edge[2]),
                (y + h).min(edge[3]),
            ];
            if area[2] - area[0] < 2 || area[3] - area[1] < 2 {
                return Ok(false);
            }
            let spot = self.free_spot(area);
            if self.hidden(&front, &now, spot) {
                if !scrolled {
                    // It stands at the edge of a list, or below something: first it has to be seen
                    scrolled = true;
                    if self.bring(&front, &now) {
                        let (win, rows) = self.look()?;
                        if win.hwnd != front.hwnd {
                            return Ok(false);
                        }
                        front = win;
                        self.before_it(&front, Some(now.rect));
                        if let Some(n) = again(&now, &rows) {
                            (now, beyond) = (rows[n].clone(), false);
                        }
                        continue;
                    }
                }
                if plain && self.press_itself(&front, &now) {
                    return Ok(true);
                }
            }
            let there = if beyond { None } else { Some(&now) };
            let clicked = self.tap(&front, spot, how, there)?;
            let (ok, stale) = (clicked.ok, clicked.stale);
            self.clicked = Some(clicked);
            self.check()?;
            if !ok && !stale && plain && now.is(&[COMBO, OPTION]) {
                self.hands.guard(front.hwnd)?;
                return Ok(self.press_itself(&front, &now));
            }
            if ok || !stale {
                return Ok(ok);
            }
            let (win, rows) = self.look()?; // nothing was clicked. It moved: find it again
            if win.hwnd != front.hwnd {
                return Ok(false);
            }
            front = win;
            let Some(n) = again(&now, &rows) else {
                return Ok(false);
            };
            (now, beyond) = (rows[n].clone(), false);
        }
        Ok(false)
    }

    /// The edges within which this control can be seen: those of its window, or of the menu that it is in. That one may hang over the edge of the
    /// window.
    fn edges_of(&self, win: &Window, row: &Row) -> Area {
        let [x, y, w, h] = row.rect;
        let holds = |one: Area, air: i32| {
            x >= one[0] - air && y >= one[1] - air && x + w <= one[2] + air && y + h <= one[3] + air
        };
        if holds(win.rect, 0) {
            return win.rect;
        }
        self.world()
            .popups(win)
            .into_iter()
            .map(|one| one.rect)
            .filter(|one| holds(*one, 4))
            .min_by_key(|one| (one[2] - one[0]) as i64 * (one[3] - one[1]) as i64)
            .unwrap_or(win.rect)
    }

    /// Whether something else lies at this place of a page: the control is at the edge of a list that scrolls, or under a banner. A click would go
    /// to that.
    fn hidden(&self, win: &Window, row: &Row, (px, py): (i32, i32)) -> bool {
        if win.cls != "Chrome_WidgetWin_1" {
            return false;
        }
        let Ok(Some(found)) = self.world().at(win, px, py) else {
            return false; // nobody can tell
        };
        let ([x, y, w, h], [a, b, c, d]) = (row.rect, found.rect);
        let (name, there) = (
            row.title.squash().casefold(),
            found.title.squash().casefold(),
        );
        let inside = a >= x - 4 && b >= y - 4 && a + c <= x + w + 4 && b + d <= y + h + 4;
        let named = !name.is_empty()
            && (name == there
                || !there.is_empty()
                    && found.is(PRESS)
                    && (there.contains(&name) || name.contains(&there)));
        !inside && !named
    }

    /// Scroll until this control can be seen. False when the page cannot do that.
    fn bring(&mut self, win: &Window, row: &Row) -> bool {
        let title = row.title.squash();
        let good = self.world().bring(win, row.kind, &title, row.rect);
        if good != Ok(true) {
            return false;
        }
        self.kept = None;
        self.sleep(0.12); // many pages glide
        true
    }

    /// What cannot be reached with the pointer is pressed as with the Enter key.
    fn press_itself(&mut self, win: &Window, row: &Row) -> bool {
        let title = row.title.squash();
        if self.world().press(win, row.kind, &title, row.rect) != Ok(true) {
            return false;
        }
        self.clicked = done();
        self.body().step("press a control itself");
        true
    }

    /// The address that this control only leads to. None when it is no such link or does something as well.
    pub(crate) fn leads(&self, win: &Window, row: &Row) -> Option<String> {
        (row.kind == LINK
            && BROWSERS.contains(&&*win.exe)
            && re!(r"https?://\S+$").starts(row.value())
            && looks(row)
            && !COMMIT.starts(&row.title))
        .then(|| row.value().to_owned())
    }

    /// A link is followed itself, and not some place on it: the middle of a card may be a picture that opens something else, and pages move while
    /// they load.
    fn follow(&mut self, win: &Window, row: &Row) -> Done<bool> {
        let world = self.world();
        let front = world.foreground().filter(|w| w.hwnd == win.hwnd);
        if world.shut_out() || front.is_none_or(|w| world.protected(Some(&w)).is_some()) {
            return Ok(false); // the click tells why
        }
        let (x, y) = middle(row.rect);
        let [l, t, r, b] = win.rect;
        // The user sees where it goes
        self.hand((x.max(l + 1).min(r - 1), y.max(t + 1).min(b - 1)), "click")?;
        self.check()?;
        if world.front() != win.hwnd || world.press(win, LINK, &row.title, row.rect) != Ok(true) {
            return Ok(false);
        }
        self.clicked = done();
        self.body().step("follow a link");
        Ok(true)
    }

    // ---- a place in the picture

    pub(crate) fn press_at(&mut self, win: &Window, point: (i32, i32), how: &str) -> Done<bool> {
        if (self.hurry || self.serial) && how == "click" && self.holding.is_empty() {
            return self.quick_tap(win, point);
        }
        self.before_it(win, None);
        self.loose = "place";
        let (x, y) = point;
        self.free_spot([x - 3, y - 3, x + 3, y + 3]);
        self.held(|eyes| {
            let clicked = eyes.tap(win, point, how, None)?;
            let ok = clicked.ok;
            eyes.clicked = Some(clicked);
            eyes.check()?;
            Ok(ok)
        })
    }

    /// One of several clicks that were planned from one picture. The place was compared with it just now.
    fn quick_tap(&mut self, win: &Window, (x, y): (i32, i32)) -> Done<bool> {
        if !self.hurry {
            // The last one: what came of them all is looked at
            self.before_it(win, None);
            self.loose = "place";
        }
        self.check()?;
        let mut at = None;
        let body = self.body().clone();
        let mut shown = |x: i32, y: i32| {
            at = Some((x, y));
            shows(&body, x, y, "click");
        };
        let mut fingers = Fingers::new(&body, win);
        fingers.shown = Some(&mut shown);
        let clicked = fingers.click((x - win.rect[0]) as f64, (y - win.rect[1]) as f64);
        drop(fingers);
        self.mine = at.or(self.mine);
        match clicked {
            Err(No::Halt(halt)) => return Err(halt),
            Err(No::Over(why) | No::Wrong(why)) => {
                self.clicked = Some(Click::no(why));
                return Ok(false);
            }
            Ok(()) => {}
        }
        self.clicked = done();
        self.body().step(&format!("click at {x} {y}"));
        Ok(true)
    }

    /// One click, and right before it the checks that count. `there`: asks the app itself where its control is, when the screen has moved since.
    pub(crate) fn tap(
        &mut self,
        win: &Window,
        (x, y): (i32, i32),
        how: &str,
        there: Option<&Row>,
    ) -> Done<Click> {
        let world = self.world();
        let own = self.body().own;
        let front = world
            .foreground()
            .filter(|w| world.protected(Some(w)).is_none());
        let Some(front) = front.filter(|_| !world.shut_out()) else {
            return Ok(Click::no("this window is closed to me"));
        };
        if front.hwnd != win.hwnd {
            return Ok(Click::stale("the window in front changed"));
        }
        let mine = |w: &Option<Window>| own != 0 && w.as_ref().is_some_and(|w| w.pid == own);
        let mut under = world.window_at(x, y);
        if mine(&under) {
            self.emit("aside", []); // the own bar lies there: it steps aside
            let until = self.now() + 0.8;
            while mine(&under) && self.now() < until {
                self.sleep(0.01);
                under = world.window_at(x, y);
            }
        }
        if !world.part_of(under.as_ref(), &front) || mine(&under) {
            return Ok(Click {
                over: under.map_or(String::new(), |w| w.app().to_owned()),
                ..Click::no("another window lies there")
            });
        }
        if !self.hand((x, y), how)? {
            return Ok(Click::no("stopped"));
        }
        if let Some(row) = there {
            let new = world.glance(win.rect);
            let skip: Vec<[i32; 4]> = self.under.into_iter().collect();
            if (self.restless || differs(self.shot.as_ref(), new.as_ref(), &skip))
                && !self.stands_still(win, row)
            {
                return Ok(Click::stale("it moved"));
            }
        }
        if self.halted() {
            return Ok(Click::no("stopped"));
        }
        if world.front() != win.hwnd || !world.part_of(world.window_at(x, y).as_ref(), &front) {
            return Ok(Click::stale("the window in front changed"));
        }
        let keys: Vec<u16> = self
            .holding
            .iter()
            .map(|key| match *key {
                "ctrl" => CTRL,
                "shift" => SHIFT,
                _ => ALT,
            })
            .collect();
        let down: Vec<_> = keys.iter().map(|key| input::key(*key, false)).collect();
        let held = self.body().hold(&down)?;
        self.body().tap(match how {
            "right" => How::Right,
            "double" => How::Double,
            _ => How::Click,
        })?;
        held.up();
        self.body().step(&format!("{how} at {x} {y}"));
        Ok(Click {
            ok: true,
            ..Click::default()
        })
    }

    /// The control is still where it was.
    fn stands_still(&mut self, win: &Window, row: &Row) -> bool {
        let rows = self.read(win);
        again(row, &rows).is_some_and(|n| xenode_hands::named::near(rows[n].rect, row.rect))
    }

    // ---- the rest of the hands

    /// Before something is drawn or dragged: nothing small may lie over the way.
    pub(crate) fn make_room(&mut self, points: &[(i32, i32)]) {
        let world = self.world();
        let covers = |&(x, y): &(i32, i32)| {
            world
                .window_at(x, y)
                .is_some_and(|under| self.small.iter().any(|one| one.hwnd == under.hwnd))
        };
        if self.small.is_empty() || !points.iter().any(covers) {
            return;
        }
        let xs = || points.iter().map(|one| one.0);
        let ys = || points.iter().map(|one| one.1);
        if let (Some(l), Some(t), Some(r), Some(b)) =
            (xs().min(), ys().min(), xs().max(), ys().max())
        {
            self.clear_way([l, t, r + 1, b + 1]);
        }
    }

    pub(crate) fn pull(&mut self, win: &Window, start: (i32, i32), goal: (i32, i32)) -> Done<bool> {
        let step = |a: i32, b: i32, n: i32| {
            (a as f64 + (b - a) as f64 * n as f64 / 8.0).round_ties_even() as i32
        };
        let way: Vec<(i32, i32)> = (0..9)
            .map(|n| (step(start.0, goal.0, n), step(start.1, goal.1, n)))
            .collect();
        self.make_room(&way);
        self.before_it(win, None);
        let world = self.world();
        let was = world.cursor();
        self.emit(
            "target",
            [
                ("x", goal.0.into()),
                ("y", goal.1.into()),
                ("verb", "drag".into()),
                ("from_x", was.0.into()),
                ("from_y", was.1.into()),
            ],
        );
        self.mine = Some(goal);
        self.hands.guard(win.hwnd)?;
        let inside = |(x, y): (i32, i32)| world.part_of(world.window_at(x, y).as_ref(), win);
        if !inside(start) || !inside(goal) {
            return Ok(false);
        }
        self.body().step("drag");
        self.body().drag(start, goal)
    }

    pub(crate) fn roll(&mut self, win: &Window, row: Option<&Row>, way: &str) -> Done<()> {
        self.before_it(win, None);
        let area = row.map_or(win.rect, |row| {
            let [x, y, w, h] = row.rect;
            [x, y, x + w, y + h]
        });
        let (point, notches) = self.wheel.unwrap_or((None, 5));
        let spot = match point {
            Some(point) => point,
            None => self.free_spot(area),
        };
        if self.hand(spot, "scroll")? {
            self.body().step(&format!("scroll {way}"));
            let on = ["down", "right"].contains(&way);
            let sideways = ["left", "right"].contains(&way);
            self.body()
                .wheel(if on { notches } else { -notches }, sideways)?;
        }
        Ok(())
    }

    pub(crate) fn hit(&mut self, combo: &str) -> Done<()> {
        let win = self
            .world()
            .foreground()
            .unwrap_or_else(|| self.t.win.clone());
        self.before_it(&win, None);
        self.loose = if PLAIN.is(combo) { "key" } else { "" };
        self.hands.press(combo)?;
        Ok(())
    }

    pub(crate) fn put(&mut self, win: &Window, text: &str, newline: &[u16]) -> Done<()> {
        self.typing = true;
        self.hands.put(win, text, newline)?;
        self.typing = false;
        Ok(())
    }
}

/// The pointer on the glass follows a quick hand.
pub fn shows(body: &xenode_hands::Body, x: i32, y: i32, verb: &str) {
    body.emit(
        "target",
        [
            ("x", x.into()),
            ("y", y.into()),
            ("verb", verb.into()),
            ("from_x", x.into()),
            ("from_y", y.into()),
        ],
    );
}
