//! Reaching what has no name: numbers on everything that can be pressed, a grid, dragging, scrolling on, held keys.
//!
//! All of it works without an AI and without internet. What is shown is never taken into a picture, lets the mouse through and never takes the
//! keyboard. A held key is only remembered here, so that none stays down after “stop” or a crash.

mod targets;
mod words;

use crate::{Desk, plan::REQUEST};
use serde_json::{Map, Value, json};
use targets::{Look, Under, asks, called, front, look, under};
pub use targets::{Target, in_order, redundant, targets};
pub use words::digits;
use words::{
    BACK, BETWEEN, BIN, CLICK, DRAG, DROP, DROPS, GRID, HIDE, HOLDING, HOW, MORE, PLACED, PRESS,
    RELEASE, ROLL, SCREEN, SHOW, TURN, named, pace, place,
};
use xenode_float::badges::{Board, PAGE, cell};
use xenode_hands::named::usable;
use xenode_mind::{
    mind::{AGAIN, MODIFIERS, Step, bare, keys, tidy},
    names,
    window::{Area, Window},
    window_actions,
};
use xenode_py::{Str, re};

/// Seconds until a window that does not list its controls is given up.
const PATIENCE: f64 = 4.0;
/// Seconds after its last use until a held key is forgotten.
const HELD: f64 = 60.0;
/// Seconds in which a number still belongs to a window that has changed.
const GONE: f64 = 10.0;
/// The steps that are begun here.
const MINE: [&str; 3] = ["point", "drag", "roll"];

/// Something that “again” does once more.
#[derive(Clone)]
enum Last {
    Point(Target, &'static str, String),
    Drag(Target, Target, String),
    Roll(String),
}

/// The grid: the screen that it lies on, how many pixels one step is there, and the digits so far.
#[derive(Clone, Default)]
pub struct Grid {
    pub area: Area,
    pub scale: f64,
    pub path: String,
}

impl Grid {
    /// The part of the screen that is divided now.
    pub fn field(&self) -> Area {
        cell(self.area, &self.path)
    }

    fn middle(&self) -> (i32, i32) {
        middle(self.field())
    }
}

pub struct Reach {
    /// Everything that got a number, and the first one that is shown now.
    found: Vec<Target>,
    page: usize,
    pub grid: Option<Grid>,
    /// What a number does: "click", "double", "right", "move" or "mark".
    how: &'static str,
    /// Where something is dragged from.
    mark: Option<Target>,
    last: Option<Last>,
    pub held: Vec<&'static str>,
    /// Counts what was asked. What comes back for something older is dropped.
    turn: u64,
    /// The windows are being asked.
    pub looking: bool,
    /// When numbers went away because their window has changed.
    gone: Option<f64>,
    /// The window that they belong to, where it was, and its menus.
    watched: (isize, Option<Area>, Vec<isize>),
}

impl Default for Reach {
    fn default() -> Reach {
        Reach {
            found: vec![],
            page: 0,
            grid: None,
            how: "click",
            mark: None,
            last: None,
            held: vec![],
            turn: 0,
            looking: false,
            gone: None,
            watched: (0, None, vec![]),
        }
    }
}

impl Reach {
    /// The controls with the numbers 1, 2, 3 …
    pub fn shown(&self) -> &[Target] {
        let from = self.page.min(self.found.len());
        &self.found[from..self.found.len().min(from + PAGE)]
    }

    /// “Control and Shift”
    fn spelled(&self) -> String {
        let names = self.held.iter().map(|key| match *key {
            "ctrl" => "Control",
            "win" => "the Windows key",
            "alt" => "Alt",
            _ => "Shift",
        });
        names.collect::<Vec<_>>().join(" and ")
    }
}

fn middle([l, t, r, b]: Area) -> (i32, i32) {
    ((l + r).div_euclid(2), (t + b).div_euclid(2))
}

fn within((x, y): (i32, i32), area: Area) -> bool {
    area[0] <= x && x < area[2] && area[1] <= y && y < area[3]
}

/// How it is said: “double click”.
fn told(how: &str) -> &str {
    match how {
        "double" => "double click",
        "right" => "right click",
        how => how,
    }
}

/// What the task process has to know about one end of a movement. It looks once more whether that is still there.
fn end_of(one: &Target) -> Map<String, Value> {
    let mut out = Map::new();
    out.insert("x".into(), one.x.into());
    out.insert("y".into(), one.y.into());
    out.insert("hwnd".into(), one.hwnd.into());
    if let Some(rect) = one.rect {
        out.insert("title".into(), one.title.as_str().into());
        out.insert("role".into(), one.kind.into());
        out.insert("rect".into(), json!(rect));
    }
    out
}

/// A control that the task process has told, with its place.
fn read(row: &Value, win: isize) -> Option<Target> {
    let rect: [i32; 4] = serde_json::from_value(row["rect"].clone()).ok()?;
    let number = |name: &str, otherwise: i32| row[name].as_i64().map_or(otherwise, |n| n as i32);
    let text = |name: &str| row[name].as_str().unwrap_or("").to_owned();
    Some(Target {
        title: text("title"),
        kind: number("kind", 0),
        rect: Some(rect),
        hwnd: row["hwnd"]
            .as_i64()
            .filter(|n| *n != 0)
            .map_or(win, |n| n as isize),
        x: number("x", rect[0] + rect[2].div_euclid(2)),
        y: number("y", rect[1] + rect[3].div_euclid(2)),
        request: text("request"),
        ..Target::default()
    })
}

impl Desk {
    /// A number or a field is expected, or it scrolls.
    pub fn reach_on(&self) -> bool {
        !self.float.boards().is_empty() || self.rolls()
    }

    fn rolls(&self) -> bool {
        self.plan.active().is_some_and(|step| step.kind() == "roll")
    }

    /// “Stop”: everything is hidden, forgotten and released.
    pub(crate) fn reach_stop(&mut self) {
        self.reach.turn += 1;
        self.reach.looking = false;
        self.reach.mark = None;
        self.reach_hide(true);
        self.hold_keys(vec![]);
    }

    // ---- hearing

    /// Whether this phrase was for numbers, the grid, scrolling or a held key.
    pub(crate) fn reach_hear(&mut self, text: &str) -> bool {
        let key = bare(&text.replace('-', " "));
        let key = re!(r"\b(show|hide|open|mouse)(grid|numbers)\b").sub(r"\1 \2", &key);
        let key = key.as_str();
        if self.rolls() && self.reach_pace(key, text) {
            return true;
        }
        if let Some(found) = HOLDING.full(key) {
            if self.reach_may() {
                self.reach_take(&found[1]);
            }
            return true;
        }
        if let Some(found) = RELEASE.full(key)
            && (!self.reach.held.is_empty()
                || !["it", "them", "all", "key", "keys"].contains(&&found[1]))
        {
            self.reach_release(&found[1]);
            return true;
        }
        if !self.reach.held.is_empty()
            && let Some(found) = PRESS.full(&tidy(text))
            && let Some(wanted) = keys(&found[1], true)
        {
            self.reach_press(&wanted, text);
            return true;
        }
        if let Some(found) = SHOW.full(key) {
            if self.reach_may() && self.reach_free(text) {
                self.reach_numbers(found.name("bar").is_some());
            }
            return true;
        }
        if let Some(found) = GRID.full(key)
            && let Some((which, path)) = where_to(found.n("rest").bare())
        {
            if self.reach_may() && self.reach_free(text) {
                self.reach_grid(&which, &path);
            }
            return true;
        }
        if let Some(found) = ROLL.full(key) {
            if self.reach_may() && self.reach_free(text) {
                self.reach_roll(found.name("way").unwrap_or("down"));
            }
            return true;
        }
        let mine = |desk: &Desk| {
            let last = desk.plan.steps.last();
            last.is_some_and(|step| MINE.contains(&step.kind())) && !desk.plan.busy()
        };
        if AGAIN.contains(&key)
            && let Some(last) = self.reach.last.clone()
            && mine(self)
        {
            match last {
                Last::Point(one, how, label) => self.reach_point(one, how, label),
                Last::Drag(start, end, label) => self.reach_drag(start, end, label),
                Last::Roll(way) => self.reach_roll(&way),
            }
            return true;
        }
        let there = !self.float.boards().is_empty();
        if there && self.reach_choose(key) {
            return true;
        }
        let hides = re!(
            r"(?:hide|close|turn off)(?: the| all| these| those)*(?: mouse)?(?: numbers?| grid)"
        );
        if !there && hides.is(key) {
            self.show("There are no numbers on the screen.", 300);
            return true;
        }
        let lately = self.reach.gone.is_some_and(|then| self.now - then < GONE);
        if !there && lately && !digits(key).is_empty() {
            self.show("The window has changed. Say “show numbers” again.", 300);
            return true;
        }
        if DROPS.contains(&key) && self.reach.mark.is_some() {
            self.show("Say “show grid” and go to the second place first.", 300);
            return true;
        }
        self.reach_by_name(text)
    }

    fn reach_may(&mut self) -> bool {
        if self.mode() == "drive" {
            return true;
        }
        self.show("I am in view mode. Say “drive mode” first.", 300);
        false
    }

    /// One thing after the other. What was started here is over in a moment, then the phrase is heard once more.
    fn reach_free(&mut self, text: &str) -> bool {
        let (turn, text) = (self.reach.turn, text.to_owned());
        let active = self.plan.active().map(|step| MINE.contains(&step.kind()));
        if active == Some(true) {
            if self.rolls() {
                self.reach_send("stop");
            }
            self.after(0.15, move |desk| {
                if desk.reach.turn == turn {
                    desk.reach_hear(&text);
                }
            });
        } else if self.let_go() {
            self.reach_after(text, turn);
        } else if active.is_some() || self.plan.next_todo().is_some() && self.plan.hold.is_empty() {
            self.show(
                "I am still working. Say “stop” first, or wait a moment.",
                300,
            );
        } else {
            return true;
        }
        false
    }

    /// Hear it once more as soon as the task that only watched something is gone.
    fn reach_after(&mut self, text: String, turn: u64) {
        if turn != self.reach.turn {
            return;
        }
        if self.tasks.job.is_some() {
            self.after(0.05, move |desk| desk.reach_after(text, turn));
        } else {
            self.reach_hear(&text);
        }
    }

    /// A word for the numbers or the grid on the screen.
    fn reach_choose(&mut self, key: &str) -> bool {
        let grid = self.reach.grid.is_some();
        let answers = key == "no" && (self.asked() || self.pending.is_some());
        if HIDE.is(key) && !answers {
            self.reach.mark = None;
            self.reach_hide(true);
            return true;
        }
        if !grid && MORE.contains(&key) {
            self.reach.page += PAGE;
            if self.reach.page >= self.reach.found.len() {
                self.reach.page = 0;
            }
            self.reach_draw();
            return true;
        }
        if let Some(now) = &mut self.reach.grid
            && BACK.contains(&key)
        {
            now.path.pop();
            self.reach_draw();
            return true;
        }
        if let Some(found) = DROP.full(key) {
            let n = digits(&found[1]);
            if !found.has(1) || !n.is_empty() {
                self.reach_drag_here(&n);
                return true;
            }
        }
        if !grid && let Some(found) = BETWEEN.full(key) {
            let (one, two) = (digits(&found[1]), digits(&found[2]));
            if !one.is_empty() && !two.is_empty() {
                let ends = (self.reach_numbered(&one), self.reach_numbered(&two));
                if let (Some(one), Some(two)) = ends {
                    self.reach_drag(one, two, "drag".into());
                }
                return true;
            }
        }
        let said = re!(r" (?:there|here|it|that|this)$").sub("", key);
        let found = HOW.full(&said);
        let words = found.as_ref().map_or("", |one| one.n("n"));
        let n = digits(words);
        if !grid
            && n.is_empty()
            && let Some(one) = self.reach_placed(key)
        {
            self.reach_act(one, self.reach.how, key.to_owned());
            return true;
        }
        let Some(found) = found else { return false };
        let verb = found.n("how");
        if !words.is_empty() && n.is_empty() || n.is_empty() && verb.is_empty() {
            return false;
        }
        let how = match verb.head(5) {
            "right" => "right",
            "doubl" => "double",
            "move" | "move " => "move",
            "mark" => "mark",
            _ if ["click", "tap"].contains(&verb) => "click",
            _ => "",
        };
        if grid {
            if !n.is_empty() && !self.reach_deeper(&n) || how.is_empty() {
                return true;
            }
            if let Some(grid) = &self.reach.grid {
                self.reach_at(grid.middle(), how);
            }
        } else if n.is_empty() {
            if how.is_empty() {
                return false;
            }
            self.reach.how = how;
            self.show("Which number?", 300);
        } else if let Some(one) = self.reach_numbered(&n) {
            let how = if how.is_empty() { self.reach.how } else { how };
            self.reach_act(one, how, format!("{} {n}", told(how)));
        }
        true
    }

    /// “The second one”, “play number two”, “the last”: one of these numbers, said as people say it.
    fn reach_placed(&self, key: &str) -> Option<Target> {
        let (found, shown) = (PLACED.full(key)?, self.reach.shown());
        let n = place(found.n("place")).or_else(|| digits(found.n("n")).parse().ok())?;
        let at = if n < 0 {
            shown.len().checked_sub(n.unsigned_abs() as usize)?
        } else {
            (n as usize).checked_sub(1)?
        };
        shown.get(at).cloned()
    }

    fn reach_numbered(&mut self, n: &str) -> Option<Target> {
        let at = n.parse::<usize>().ok().and_then(|n| n.checked_sub(1));
        let found = at.and_then(|at| self.reach.shown().get(at)).cloned();
        if found.is_none() {
            self.show("There is no such number.", 300);
        }
        found
    }

    fn reach_act(&mut self, one: Target, how: &'static str, label: String) {
        if how == "mark" {
            self.reach.mark = Some(one);
            self.reach_draw();
            self.show("Marked. Now show me the second place.", 300);
        } else {
            self.reach_point(one, how, label);
        }
    }

    // ---- numbers

    /// Ask the windows beside the desk. One that hangs must not make the desk hang. `late`: when nothing has come after some seconds.
    fn reach_read<T: Send + 'static>(
        &mut self,
        work: impl FnOnce() -> T + Send + 'static,
        then: impl FnOnce(&mut Desk, T) + Send + 'static,
        late: impl FnOnce(&mut Desk) + 'static,
    ) {
        self.reach.turn += 1;
        self.reach.looking = true;
        let turn = self.reach.turn;
        let waits = move |desk: &mut Desk| {
            desk.reach.turn == turn && std::mem::take(&mut desk.reach.looking)
        };
        self.aside(Box::new(work), move |desk, found| {
            if waits(desk) {
                then(desk, found);
            }
        });
        self.after(PATIENCE, move |desk| {
            if waits(desk) {
                late(desk);
            }
        });
    }

    fn reach_numbers(&mut self, bar: bool) {
        let body = self.body();
        self.reach_hide(true);
        let then = |desk: &mut Desk, Look { found, why, .. }: Look| {
            if !why.is_empty() {
                return desk.show(&why, 300);
            }
            if found.is_empty() {
                return desk.show("I can't see any controls here. Try “show grid”.", 300);
            }
            let many = found.len() > PAGE;
            desk.reach_put(found);
            if !desk.float.boards().is_empty() {
                let told = if many {
                    "There are more. Say a number, or “more numbers”."
                } else {
                    "Say a number."
                };
                desk.show(told, 300);
            }
        };
        self.reach_read(
            move || look(&body, bar),
            then,
            |desk| {
                desk.show("This window does not answer. Try “show grid”.", 300);
            },
        );
    }

    /// Several things have the same name: they get numbers on the screen, for the user to choose.
    pub(crate) fn reach_show(&mut self, rows: &Value) {
        let win = front(&self.body()).map_or(0, |win| win.hwnd);
        let rows = rows.as_array().into_iter().flatten();
        let found = rows.filter_map(|row| read(row, win)).collect();
        self.reach_put(found);
    }

    /// Numbers on just these controls.
    fn reach_put(&mut self, found: Vec<Target>) {
        let win = front(&self.body());
        self.reach_hide(true);
        (self.reach.found, self.reach.page) = (found, 0);
        self.reach_watch(win);
        self.reach_draw();
    }

    /// What must stay as it is for the numbers to be true.
    fn reach_watch(&mut self, win: Option<Window>) {
        let hwnd = win.map_or(0, |win| win.hwnd);
        let mut menus: Vec<isize> = self.reach.found.iter().map(|one| one.hwnd).collect();
        menus.sort_unstable();
        menus.dedup();
        menus.retain(|one| *one != hwnd);
        self.reach.watched = (hwnd, self.place_of(hwnd), menus);
    }

    fn place_of(&self, hwnd: isize) -> Option<Area> {
        self.world.screen().info(hwnd).map(|win| win.rect)
    }

    /// The numbers go with the window they belong to, and when something else is done.
    fn reach_check(&mut self) {
        if self.float.boards().is_empty() {
            return self.reach_away(); // the screens are others now
        }
        let mine = self
            .plan
            .active()
            .is_some_and(|step| MINE.contains(&step.kind()));
        let busy = self.tasks.job.is_some() && !mine;
        let (hwnd, rect, menus) = &self.reach.watched;
        let screen = self.world.screen();
        let moved = self.reach.grid.is_none() && *hwnd != 0 && {
            let elsewhere = screen.foreground().is_some_and(|now| {
                now.pid != std::process::id() && now.hwnd != *hwnd && !menus.contains(&now.hwnd)
            });
            elsewhere
                || self.place_of(*hwnd) != *rect
                || !menus.iter().all(|one| screen.state(*one).there())
        };
        if busy || moved {
            self.reach_away();
        }
    }

    /// They went away by themselves.
    fn reach_away(&mut self) {
        self.reach.gone = self.reach.grid.is_none().then_some(self.now);
        self.reach_hide(false);
    }

    pub(crate) fn reach_hide(&mut self, forget: bool) {
        self.float.cover(vec![]);
        let reach = &mut self.reach;
        reach.found.clear();
        (reach.grid, reach.how) = (None, "click");
        if forget {
            reach.gone = None;
        }
        self.calm("reach");
    }

    /// The screens from left to right: which one the stage calls it, where it is in pixels, and how many of them one step is.
    fn reach_screens(&self) -> Vec<(usize, Area, f64)> {
        let mut all: Vec<(usize, Area, f64)> = self
            .float
            .stage
            .monitors()
            .iter()
            .enumerate()
            .map(|(n, one)| {
                let (g, k) = (one.area, one.ratio);
                let far = |from: i32, long: i32| from + (long as f64 * k).round_ties_even() as i32;
                (n, [g.x, g.y, far(g.x, g.w), far(g.y, g.h)], k)
            })
            .collect();
        all.sort_by_key(|one| (one.1[0], one.1[1]));
        all
    }

    /// Put it on the screens: the numbers of this page, or the grid.
    fn reach_draw(&mut self) {
        let reach = &self.reach;
        let mark = reach.mark.as_ref().map(|one| (one.x, one.y));
        let mut boards = vec![];
        for (screen, area, k) in self.reach_screens() {
            let grid = reach.grid.as_ref().filter(|grid| grid.area == area);
            let mark = mark.filter(|at| within(*at, area));
            let (mut numbers, mut rects) = (vec![], vec![]);
            if reach.grid.is_none() {
                for (n, one) in reach.shown().iter().enumerate() {
                    if within((one.x, one.y), area) {
                        numbers.push(n + 1);
                        rects.push(one.shown());
                    }
                }
            }
            if numbers.is_empty() && mark.is_none() && grid.is_none() {
                continue;
            }
            let mut board = Board::new(screen, area, k);
            match grid {
                Some(grid) => board.grid(grid.field()),
                None => board.number(&rects, &numbers),
            }
            board.mark = mark;
            boards.push(board);
        }
        if !self.float.cover(boards) {
            self.reach_hide(true);
            return self.show("Windows does not let me show that here.", 300);
        }
        self.reach.gone = None;
        if self.float.boards().is_empty() {
            self.calm("reach");
        } else {
            self.every("reach", 0.2, Desk::reach_check);
        }
    }

    // ---- the grid

    fn reach_grid(&mut self, which: &Which, path: &str) {
        let screens = self.reach_screens();
        let world = self.world.screen();
        let at = front(&self.body()).map_or_else(|| world.cursor(), |win| middle(win.rect));
        let on = |area: Area| match &self.reach.grid {
            Some(grid) => grid.area == area,
            None => within(at, area),
        };
        let mut used = screens.iter().position(|one| on(one.1)).unwrap_or(0);
        match which {
            Which::This => {}
            Which::Next => used = (used + 1) % screens.len().max(1),
            Which::Number(n) => {
                let many = screens.len() as i64;
                if !(-1..=many).contains(n) {
                    let are = if many == 1 {
                        "is only one screen".to_owned()
                    } else {
                        format!("are {many} screens")
                    };
                    return self.show(&format!("There {are}."), 300);
                }
                let from_the_left = if *n > 0 { *n } else { many };
                used = from_the_left as usize - 1;
            }
        }
        let Some((_, area, scale)) = screens.get(used).copied() else {
            return;
        };
        self.reach_hide(true);
        self.reach.grid = Some(Grid {
            area,
            scale,
            path: String::new(),
        });
        if path.is_empty() || self.reach_deeper(path) {
            self.reach_draw();
        }
    }

    fn reach_deeper(&mut self, path: &str) -> bool {
        if path.contains('0') {
            self.show("There is no such field.", 300);
            self.reach_draw();
            return false;
        }
        let Some(mut grid) = self.reach.grid.clone() else {
            return false;
        };
        for digit in path.chars() {
            let [l, t, r, b] = cell(grid.field(), &digit.to_string());
            if ((r - l).min(b - t) as f64) < 8.0 * grid.scale {
                self.show("It does not get smaller. Say “click”.", 300);
                break;
            }
            grid.path.push(digit);
        }
        self.reach.grid = Some(grid);
        self.reach_draw();
        true
    }

    // ---- clicking and dragging

    /// A place without a name. What lies there is looked up, because it may be a “Pay” button.
    fn reach_at(&mut self, at: (i32, i32), how: &'static str) {
        let Some(spot) = self.reach_spot(at) else {
            return;
        };
        if how == "mark" {
            if let Some(grid) = &mut self.reach.grid {
                grid.path.clear();
            }
            return self.reach_act(spot, how, String::new());
        }
        let act = if ["right", "move"].contains(&how) {
            ""
        } else {
            "ask"
        };
        let label = format!("{} in the grid", told(how));
        let (plain, other) = (spot.clone(), label.clone());
        let anyway = move |desk: &mut Desk, why: &str, spot: Target, label: String| {
            let what = format!("I can't tell {why}what lies there. Click it anyway");
            desk.reach_ask(&what, act, move |desk, yes| {
                if yes {
                    desk.reach_act(spot, how, label);
                } else {
                    desk.show("Okay, I left it.", 300);
                }
            });
        };
        let (world, (x, y)) = (self.world.screen(), at);
        self.reach_read(
            move || under(&*world, x, y),
            move |desk, found| match found {
                Err(_) | Ok(Under::Unlisted) => anyway(desk, "", spot, label),
                Ok(Under::Nothing) => desk.reach_act(spot, how, label),
                Ok(Under::This(one)) => {
                    let under = Some(one);
                    desk.reach_act(Target { under, ..spot }, how, label);
                }
            },
            move |desk| anyway(desk, "in time ", plain, other),
        );
    }

    fn reach_spot(&mut self, (x, y): (i32, i32)) -> Option<Target> {
        let win = self.world.screen().window_at(x, y);
        if win.is_none() {
            self.show("There is nothing at this place.", 300);
        }
        win.map(|win| Target {
            x,
            y,
            hwnd: win.hwnd,
            ..Target::default()
        })
    }

    fn reach_point(&mut self, one: Target, how: &'static str, label: String) {
        self.reach_hide(true);
        if how == "click" && !one.request.is_empty() {
            // A song is played and checked, not only clicked
            let step = Step::new("run", one.request.as_str());
            return self.extend(vec![step], &one.request, true);
        }
        let named = one.named();
        let act = asks(named, how);
        // What was asked about must still be there
        let mut order = end_of(if act.is_empty() { &one } else { named });
        order.insert("x".into(), one.x.into());
        order.insert("y".into(), one.y.into());
        let title = named.title.squash();
        let what = format!("Click “{}”", title.head(60));
        self.reach_ask(&what, act, move |desk, yes| {
            if !yes {
                return desk.show("Okay, I left it.", 300);
            }
            desk.reach.last = Some(Last::Point(one, how, label.clone()));
            order.insert("how".into(), how.into());
            order.insert("hold".into(), json!(desk.reach.held));
            desk.reach_do("point", &label, order);
        });
    }

    /// `act`: what the answer has to name, "ask" when any yes will do, "" when nothing has to be asked.
    fn reach_ask(&mut self, what: &str, act: &str, go: impl FnOnce(&mut Desk, bool) + 'static) {
        if act.is_empty() {
            return go(self, true);
        }
        let act = if ["ask", "deaf"].contains(&act) {
            ""
        } else {
            act
        };
        self.question(&format!("{what}. Shall I?"), act, go);
    }

    /// From the marked place to this one.
    fn reach_drag_here(&mut self, n: &str) {
        let Some(start) = self.reach.mark.clone() else {
            return self.show(
                "Say “mark” at the first place, then go to the second one and say “drag”.",
                300,
            );
        };
        if self.reach.grid.is_none() {
            if n.is_empty() {
                self.show("Say “drag to” and a number.", 300);
            } else if let Some(one) = self.reach_numbered(n) {
                self.reach_drag(start, one, "drag".into());
            }
            return;
        }
        if !n.is_empty() && !self.reach_deeper(n) {
            return;
        }
        let at = self.reach.grid.as_ref().map(Grid::middle);
        let Some(spot) = at.and_then(|at| self.reach_spot(at)) else {
            return;
        };
        let (world, x, y) = (self.world.screen(), spot.x, spot.y);
        let (first, plain) = (start.clone(), spot.clone());
        self.reach_read(
            move || under(&*world, x, y),
            move |desk, found| {
                let under = match found {
                    Ok(Under::This(one)) => Some(one),
                    _ => None,
                };
                desk.reach_drag(start, Target { under, ..spot }, "drag".into());
            },
            move |desk| desk.reach_drag(first, plain, "drag".into()),
        );
    }

    fn reach_drag(&mut self, start: Target, end: Target, label: String) {
        if !self.reach.held.is_empty() {
            let told = format!(
                "I can't hold {} while I drag. Say “release everything” first.",
                self.reach.spelled()
            );
            return self.show(&told, 300);
        }
        self.reach_hide(true);
        let act = if BIN.has(&end.named().title) {
            "ask"
        } else {
            ""
        };
        self.reach_ask("This goes into the Recycle Bin", act, move |desk, yes| {
            if !yes {
                return desk.show("Okay, I left it.", 300);
            }
            let mut order = Map::new();
            order.insert("start".into(), end_of(&start).into());
            order.insert("end".into(), end_of(&end).into());
            desk.reach.mark = None;
            desk.reach.last = Some(Last::Drag(start, end, label.clone()));
            desk.reach_do("drag", &label, order);
        });
    }

    fn reach_do(&mut self, kind: &str, label: &str, order: Map<String, Value>) {
        let paused = self.plan.hold.clone();
        if !self.reach_may() {
            return;
        }
        self.keys_used();
        let over = move |desk: &mut Desk, outcome: &Value| {
            if !paused.is_empty() && desk.plan.next_todo().is_some() {
                desk.plan.hold = paused; // a paused task waits for “continue”, not for a click in between
            }
            if outcome["status"] != "done" && outcome["say"] != true {
                let why = outcome["summary"].as_str().unwrap_or("");
                desk.show(
                    if why.is_empty() {
                        "That did not work."
                    } else {
                        why
                    },
                    300,
                );
            }
        };
        self.local(kind, label, order, true, Some(Box::new(over)));
    }

    /// “Right click voice test”, “drag it to Documents”, and “click Save” when it is somewhere else than in the window itself. A plain click on
    /// one thing goes the way it always goes, and so does what is not found: the AI sees which of several is meant.
    fn reach_by_name(&mut self, text: &str) -> bool {
        let said = tidy(text);
        let (click, drag) = (CLICK.full(&said), DRAG.full(&said));
        if click.is_none() && drag.is_none() || self.mode() != "drive" || !self.enabled() {
            return false;
        }
        let plan = &self.plan;
        if plan.active().is_some()
            || plan.next_todo().is_some()
            || !plan.unplanned.is_empty()
            || !plan.asked.is_empty()
            || plan.more.is_some()
            || self.pending.is_some()
        {
            return false; // it belongs to what is being done
        }
        let wish = |name: &str| names::request(&format!("click {name}"));
        let mut how = "click";
        let wanted = if let Some(found) = &drag {
            let apps = self.world.screen().apps(true);
            if window_actions::plan(text, Some(&apps)).is_some() {
                return false; // a window, not something in it
            }
            [wish(&found[1]), wish(&found[2])].into_iter().collect()
        } else {
            let found = click.as_ref();
            how = match found.map_or("", |one| one.g(1)).to_lowercase().as_str() {
                "right" => "right",
                "double" => "double",
                _ => "click",
            };
            Some(vec![wish(found.map_or("", |one| one.g(2)))])
                .and_then(|one: Vec<Option<_>>| one.into_iter().collect())
        };
        let Some(wanted): Option<Vec<(String, &'static str)>> = wanted else {
            return false;
        };
        let (body, drags) = (self.body(), drag.is_some());
        let (words, later, said) = (text.to_owned(), text.to_owned(), said.clone());
        self.reach_hide(true);
        let work = {
            let body = body.clone();
            move || look(&body, false)
        };
        let then = move |desk: &mut Desk, Look { win, found, .. }: Look| {
            let mut hits: Vec<Vec<Target>> = wanted
                .iter()
                .map(|(name, what)| called(&found, name, what))
                .collect();
            if drags {
                return match (hits.pop().as_deref(), hits.pop().as_deref()) {
                    (Some([end]), Some([start])) => {
                        desk.reach_drag(start.clone(), end.clone(), said);
                    }
                    _ => desk.hear(&words, true), // the AI sees where these things are
                };
            }
            let one = hits.pop().and_then(|all| all.into_iter().next());
            let (Some(one), Some(win)) = (one, win) else {
                return desk.hear(&words, true);
            };
            if how != "click"
                || !desk.reach.held.is_empty()
                || one.hwnd != win.hwnd
                || !usable(&body, &win, &Default::default(), false)
            {
                return desk.reach_point(one, how, said);
            }
            desk.hear(&words, true); // one thing with that name: the plan clicks it and checks what happened
        };
        self.reach_read(work, then, move |desk| desk.hear(&later, true));
        true
    }

    // ---- scrolling on

    fn reach_roll(&mut self, way: &str) {
        let at = match &self.reach.grid {
            Some(grid) => grid.middle(),
            None => match front(&self.body()) {
                Some(win) => middle(win.rect),
                None => return self.show("There is no open window.", 300),
            },
        };
        if let Some(spot) = self.reach_spot(at) {
            self.reach_hide(true);
            self.reach.last = Some(Last::Roll(way.to_owned()));
            let mut order = end_of(&spot);
            order.insert("way".into(), way.into());
            self.reach_do("roll", &format!("scroll {way}"), order);
        }
    }

    /// A word for the scrolling. Another command ends it, talk in the room does not.
    fn reach_pace(&mut self, key: &str, text: &str) -> bool {
        let mut word = pace(key).map(str::to_owned);
        let rolls = ROLL.full(key);
        if let Some(found) = rolls.clone().or_else(|| TURN.full(key)) {
            let way = found.name("way").map(str::to_owned);
            word = way
                .or(word)
                .or_else(|| rolls.is_some().then(|| "down".into()));
        }
        if let Some(word) = &word {
            self.reach_send(word);
        } else if REQUEST.has(text) {
            self.reach_send("stop");
        }
        word.is_some()
    }

    fn reach_send(&mut self, word: &str) {
        self.send_task(json!({"cmd": "reply", "id": "pace", "text": word}));
    }

    // ---- held keys

    fn reach_take(&mut self, words: &str) {
        let wanted = named(words);
        let held = MODIFIERS
            .iter()
            .copied()
            .filter(|key| wanted.contains(key) || self.reach.held.contains(key))
            .collect();
        self.hold_keys(held);
        let are = if self.reach.held.len() == 1 {
            "is"
        } else {
            "are"
        };
        self.show(&format!("{} {are} held.", self.reach.spelled()), 300);
    }

    fn reach_release(&mut self, words: &str) {
        let (gone, had) = (named(words), self.reach.held.clone());
        let left = had
            .iter()
            .copied()
            .filter(|key| !gone.is_empty() && !gone.contains(key))
            .collect();
        self.hold_keys(left);
        self.show(
            if had.is_empty() {
                "No key is held."
            } else {
                "Released."
            },
            300,
        );
    }

    /// `wanted`: the keys that are pressed together with those that are held.
    fn reach_press(&mut self, wanted: &str, text: &str) {
        let combo = keys(&format!("{}+{wanted}", self.reach.held.join("+")), true);
        let Some(combo) = combo else {
            return self.show("I must not press that.", 300);
        };
        let text = text.to_owned();
        if !re!(r"shift\+delete(?: x\d+)?").is(&combo) {
            return self.reach_combine(&combo, &text);
        }
        self.question(
            "Shift is held, so this would delete it for good. Shall I?",
            "delete",
            move |desk, yes| {
                if yes {
                    desk.reach_combine(&combo, &text);
                } else {
                    desk.show("Okay, I left it.", 300);
                }
            },
        );
    }

    fn reach_combine(&mut self, combo: &str, text: &str) {
        self.keys_used();
        self.extend(vec![Step::said("press", combo, text)], text, false);
    }

    fn hold_keys(&mut self, held: Vec<&'static str>) {
        self.reach.held = held;
        let (keys, now) = (self.reach.spelled(), self.now);
        self.float.sign(&keys, now);
        self.keys_used();
    }

    fn keys_used(&mut self) {
        if self.reach.held.is_empty() {
            self.calm("reach.held");
        } else {
            self.alarm("reach.held", HELD, |desk| {
                let gone = desk.reach.spelled();
                desk.hold_keys(vec![]);
                desk.show(&format!("I released {gone}."), 300);
            });
        }
    }
}

/// Which screen the grid is for.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Which {
    /// The one in use.
    This,
    Next,
    /// From the left. -1: the last one.
    Number(i64),
}

/// The screen and the digits, from what follows “grid”. None: it was about something else.
pub fn where_to(rest: &str) -> Option<(Which, String)> {
    let n = digits(rest);
    if rest.is_empty() || !n.is_empty() {
        return Some((Which::This, n));
    }
    let found = SCREEN.full(rest)?;
    let n = digits(found.n("n"));
    if found.name("n").is_some() && n.is_empty() {
        return None;
    }
    let word = found.name("a").unwrap_or(found.n("b"));
    let which = match word {
        "other" | "next" => Which::Next,
        "this" => Which::This,
        word => Which::Number(place(word).or_else(|| digits(word).parse().ok())?),
    };
    Some((which, n))
}
