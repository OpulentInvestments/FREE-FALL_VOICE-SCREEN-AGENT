//! What is too quick to be asked about, and what is known by heart. The model writes a small program once, and this PC runs it with its own eyes and
//! hands. One that did all of a task is kept: when the same page looks the same again and the user wants the same, it runs at once.

use crate::{Eyes, Next, Step, look::sight_of, press::shows};
use serde_json::Value;
use xenode_hands::{Done, Halt, Line};
use xenode_lines::listed::{BROWSERS, FIELDS, Look, Order, PRESS, written};
use xenode_memory::habits::{self, Move, Size};
use xenode_mind::{rows::Row, window::Window};
use xenode_py::{Str, number::round};
use xenode_reflex::{
    fingers::Fingers,
    playing::{Played, SECONDS, Stage, play},
};

const NO_TYPING: &str = "there is a password field in this window, so a program does not type here";

/// A program that ran in this task.
#[derive(Clone, Debug)]
pub struct Moved {
    /// What it does.
    what: String,
    code: String,
    /// How long it may take. 0: nothing was said about that.
    seconds: f64,
    scale: (f64, f64),
    took: f64,
    /// The clicks that led to it, as lines of a program. None: something else was done before it.
    way: Option<String>,
    good: bool,
    /// It was known before.
    habit: Option<Value>,
    /// How much was done in the task then.
    count: usize,
    place: String,
    /// What came of it.
    how: String,
}

/// The first screen of a task: which place it is, how large the window, how it looked, and its title.
#[derive(Clone, Debug)]
pub struct Opening {
    place: String,
    size: Size,
    shot: Option<Vec<u8>>,
    title: String,
}

fn s(many: i64) -> &'static str {
    if many == 1 { "" } else { "s" }
}

/// A number as JSON has it: `3.1`, and `3` when it is whole there.
fn shown(value: &Value) -> String {
    match value.as_f64() {
        Some(x) if value.is_f64() => xenode_py::number::repr(x),
        _ => value.to_string(),
    }
}

/// Seconds and scale of a program that is known.
fn look_of(habit: &Value) -> Look {
    let side = |n: usize| habit["scale"][n].as_f64().unwrap_or(1.0);
    Look {
        closed: Some(true),
        seconds: Some(habit["seconds"].as_f64().unwrap_or(0.0) as i64),
        scale: Some((side(0), side(1))),
        ..Look::default()
    }
}

impl Eyes {
    /// Whether programs can run here at all.
    fn can_play(&self) -> bool {
        self.reflexes && self.world().reader().is_some()
    }

    /// The last three programs that are known for this place.
    fn moves_known(&self, win: &Window) -> Vec<Value> {
        if win.hwnd == 0 || !self.learns || !self.can_play() {
            return vec![];
        }
        let mut all = habits::known(&sight_of(win));
        all.truncate(3);
        all
    }

    /// What a question says about earlier programs.
    pub(crate) fn moves_told(&self, win: &Window) -> String {
        let mut out = String::new();
        if self.asks == 1 && self.moves.is_empty() && self.reflexes && self.learns && win.hwnd != 0
        {
            let tale = habits::tale(&sight_of(win));
            if !tale.is_empty() {
                out += &format!(
                    " The last time here it took several programs. Learn from them, and write one that does all of it:\n{tale}"
                );
            }
        }
        for (n, one) in (1..).zip(self.moves_known(win)) {
            let (runs, took) = (&one["runs"], shown(&one["took"]));
            out += &format!(
                " You have written a program for this place that worked: \"{}\", {runs} time{}, {took} seconds. When it fits, \"fast again {n}\" runs it.",
                one["what"].as_str().unwrap_or(""),
                s(runs.as_i64().unwrap_or(0)),
            );
        }
        out
    }

    /// The same page, the same wish, and it looks the same as when a program worked here: then it runs at once, without a question to the model.
    pub(crate) fn by_heart(&mut self, win: &Window, rows: &[Row]) -> Done<bool> {
        let [l, t, r, b] = win.rect;
        let opening = Opening {
            place: sight_of(win),
            size: (r - l, b - t),
            shot: self.shot.as_ref().map(|shot| shot.dots.clone()),
            title: win.title.clone(),
        };
        self.opening = Some(opening.clone());
        if win.hwnd == 0
            || self.count > 0
            || !self.story.is_empty()
            || self.ways.asks_first
            || self.moves_known(win).is_empty()
        {
            return Ok(false);
        }
        let shot = opening.shot.as_deref();
        let habit = match habits::at_once(&opening.place, &self.task, opening.size, shot) {
            Ok(habit) => habit,
            Err(why) => {
                self.trace("habit", [("code", why.into())]);
                return Ok(false);
            }
        };
        let order = Order {
            name: habit["what"].as_str().unwrap_or("").into(),
            text: habit["code"].as_str().unwrap_or("").into(),
            look: Some(look_of(&habit)),
            ..Order::new("fast")
        };
        self.turn_to(vec![order], win, rows, None, true);
        self.expect = win.hwnd;
        self.about = Some((win.hwnd, written(rows), None));
        let runs = habit["runs"].as_i64().unwrap_or(0);
        self.trace("habit", [("code", "used".into()), ("count", runs.into())]);
        self.habit = Some(habit);
        let done = self.one(0);
        self.habit = None;
        done.map(|_| true)
    }

    /// A program that did all of the task, from its first screen on, is kept for the next time. `good`: the task is done.
    pub(crate) fn learn_move(&mut self, good: bool) {
        let Some(last) = self.moves.last().filter(|_| self.learns) else {
            return;
        };
        // Whatever had to be done after it was missing in it
        let alone = good && self.count == last.count && self.moves.len() == 1;
        if let Some(habit) = &last.habit {
            return habits::went(habit, alone && last.good);
        }
        let Some(first) = self.opening.as_ref().filter(|_| good && last.good) else {
            return;
        };
        if let Some(way) = last.way.as_ref().filter(|_| alone) {
            habits::keep(&Move {
                place: &first.place,
                title: &first.title,
                words: self.task.partition("\n").0,
                what: &last.what,
                code: &format!("{way}{}", last.code),
                seconds: last.seconds,
                scale: last.scale,
                size: first.size,
                shot: first.shot.as_deref(),
                took: last.took,
            });
            self.trace("habit", [("code", "learned".into())]);
        } else if self.moves.len() > 1 && self.moves.iter().all(|one| one.place == first.place) {
            let all = self.moves.iter();
            let all: Vec<_> = all.map(|one| (one.code.clone(), one.how.clone())).collect();
            habits::remember(&first.place, &all);
            self.trace("habit", [("code", "noted".into())]);
        }
    }

    /// The part of a window that a program looks at when it does not say where: the page of a browser. On the screen.
    fn sheet_of(&self, win: &Window) -> [i32; 4] {
        let [l, t, r, b] = win.rect;
        match self.sheet {
            Some([x, y, w, h]) if BROWSERS.contains(&&*win.exe) => {
                [l.max(x), t.max(y), r.min(x + w), b.min(y + h)]
            }
            _ => win.rect,
        }
    }

    /// A program of the model, for what is too quick to be asked about: it sees the screen sixty times a second, and acts at once.
    pub(crate) fn on_fast(&mut self, order: &mut Order) -> Step {
        let win = self.t.win.clone();
        let (mut what, mut habit) = (order.name.clone(), self.habit.clone());
        if what.is_empty() {
            what = "the program".into();
        }
        let mut look = order.look.clone().unwrap_or_default();
        if let Some(again) = look.again.filter(|n| *n != 0) {
            let known = self.moves_known(&win);
            let place = usize::try_from(again - 1).ok();
            let Some(one) = place.and_then(|n| known.get(n)) else {
                return self
                    .refuse("fast again: there is no such program for this place. Write one");
            };
            what = one["what"].as_str().unwrap_or("").into();
            order.text = one["code"].as_str().unwrap_or("").into();
            look = Look {
                again: look.again,
                ..look_of(one)
            };
            order.look = Some(look.clone());
            habit = Some(one.clone());
        }
        if self.sought {
            return self.only_look("fast");
        }
        if !self.can_play() {
            return self.refuse("fast: this PC cannot do that. Use the other lines");
        }
        if self.strayed(&format!("fast {what}")) {
            return Ok(Next::Again);
        }
        self.hands.guard(win.hwnd)?;
        self.before_it(&win, None);
        self.body().step(&format!("fast {what}"));
        let sheet = self.sheet_of(&win);
        self.clear_way(sheet);
        let [x, y, r, b] = win.rect;
        let whole = (r - x, b - y);
        let seen = self.size.filter(|_| self.t.view.is_some()).map(|size| {
            let side = |a: i32, b: i32| f64::from(a) / f64::from(b);
            (side(size.0, whole.0), side(size.1, whole.1))
        });
        let scale = look.scale.or(seen).unwrap_or((1.0, 1.0));
        // The clicks that led here belong to it, when it was nothing else: “click Start”, and then the program
        let way = self.way.as_ref().map(|way| {
            let one = |&(px, py): &(i32, i32)| {
                let (px, py) = (f64::from(px - x) * scale.0, f64::from(py - y) * scale.1);
                format!(
                    "click({}, {})\nchange(seconds=2)\nstill(seconds=2)\n",
                    round(px),
                    round(py)
                )
            };
            way.iter().map(one).collect::<String>()
        });
        let seconds = look.seconds.unwrap_or(0) as f64;
        let most = if seconds == 0.0 { SECONDS } else { seconds };
        let done = self.played(&win, &order.text, sheet, scale, most)?;
        if done.clicks > 0 || done.keys > 0 {
            self.did();
            self.good += 1;
            self.mine = done.at.or(self.mine);
        }
        if let Some(halt) = done.broken {
            if halt == Halt::Heard {
                self.story.push(format!(
                    "fast {what}: broken off after {} clicks, because the user said something",
                    done.clicks
                ));
            }
            return Err(halt);
        }
        let code = match (&*done.fault, &*done.why) {
            ("", "") => "ended",
            ("", _) => "stopped",
            _ => "fault",
        };
        let ms = (done.seconds * 1000.0).round_ties_even() as i64;
        self.trace(
            "fast",
            [
                ("code", code.into()),
                ("ms", ms.into()),
                ("count", done.clicks.into()),
            ],
        );
        let mut did = format!("{} click{}", done.clicks, s(done.clicks as i64));
        if done.keys > 0 {
            did += &format!(" and {} keys", done.keys);
        }
        did += &format!(" in {:.1} seconds", done.seconds);
        let mut how = if !done.fault.is_empty() {
            format!("it broke off, {}. Before that {did}", done.fault)
        } else if ["", "stop"].contains(&&*done.why) {
            format!("{did}, then it ended")
        } else {
            format!("{did}, then it ended: {}", done.why)
        };
        let said: Vec<String> = done.said.iter().map(|one| one.squash()).collect();
        let said = said.join(" | ");
        let printed = |how: &str, most: isize| match &*said {
            "" => how.to_owned(),
            said => format!("{how}. It printed: {}", said.head(most)),
        };
        self.moves.push(Moved {
            what: what.clone(),
            code: order.text.clone(),
            seconds,
            scale,
            took: done.seconds,
            way,
            good: done.fault.is_empty() && done.why.is_empty() && done.clicks + done.keys > 0,
            habit: habit.clone(),
            count: self.count,
            place: sight_of(&win),
            how: printed(&how, 400),
        });
        if habit.is_some() {
            how =
                format!("you wrote this program here before, and it ran again from memory. {how}");
        }
        let line = format!("fast {what}: {}", printed(&how, 1500));
        self.tell(line, done.fault.is_empty());
        self.t.moved = true;
        self.kept = None;
        self.show_it(&win); // how it went is in the picture
        Ok(Next::Again)
    }

    /// Runs it with the eyes and hands of this window.
    fn played(
        &self,
        win: &Window,
        code: &str,
        sheet: [i32; 4],
        scale: (f64, f64),
        seconds: f64,
    ) -> Done<Played> {
        let [l, t, r, b] = win.rect;
        let rows = &self.t.rows;
        // What sends, pays or deletes is pressed by its name, with the checks for that
        let buttons: Vec<([i32; 4], String)> = rows
            .iter()
            .filter(|r| PRESS.contains(&r.kind) && !FIELDS.contains(&r.kind))
            .filter(|r| !self.wished(&r.title, Some(r)) && self.risky(&r.title, Some(r)))
            .map(|r| (r.rect, r.title.clone()))
            .collect();
        let (body, world) = (self.body().clone(), self.world());
        let mut hands = Fingers::new(&body, win);
        let glass = body.clone();
        hands.shown = Some(Box::new(move |x, y| shows(&glass, x, y, "fast")));
        let (under, line) = (body.clone(), body.line.clone());
        hands.aside = Some(Box::new(move |x, y| {
            // The bar of this app lies there: it steps aside
            let own = under
                .world
                .window_at(x, y)
                .is_some_and(|one| one.pid == under.own);
            if own {
                line.emit("aside", serde_json::Map::new());
            }
            own
        }));
        hands.painted = self.painted();
        if !buttons.is_empty() {
            hands.careful = Some(Box::new(move |x, y| {
                let holds =
                    |[l, t, w, h]: [i32; 4]| (l..l + w).contains(&x) && (t..t + h).contains(&y);
                let one = buttons.iter().find(|one| holds(one.0));
                one.map_or(String::new(), |one| {
                    format!(
                        "“{}” is not for a program. When the user wants that, press it with click",
                        one.1.head(40)
                    )
                })
            }));
        }
        if rows.iter().any(|r| r.sealed) {
            hands.silent = NO_TYPING.into();
        }
        let stage = Stage {
            lens: world.clone().lens(win.rect)?,
            hands,
            reader: world.reader(),
            size: (r - l, b - t),
            page: Some([sheet[0] - l, sheet[1] - t, sheet[2] - l, sheet[3] - t]),
            scale,
        };
        let line = self.line.clone();
        let stopped = move || {
            if line.stopped() {
                Err(Halt::Stopped)
            } else if line.desk.has_words() || line.desk.has_secrets() {
                // Only words end it. A cough or the sound of the game does not
                Err(Halt::Heard)
            } else {
                Ok(false)
            }
        };
        Ok(play(code, stage, seconds, stopped))
    }
}
