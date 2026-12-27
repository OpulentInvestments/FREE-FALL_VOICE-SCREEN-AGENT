//! The mouse for steps that the user points at: click a place, drag from one to another, scroll until told to stop.
//!
//! Nothing here asks a model, no picture leaves the PC, and the names of controls go into no log.

use crate::{
    Body, Done, Halt, Outcome,
    input::{self, Event, How, Pace, Which},
    named::near,
    unexpected,
};
use serde_json::Value;
use xenode_mind::{
    names::question,
    rows::{Rect, Row},
    window::Window,
};
use xenode_screen::picture::Grey;

/// Seconds between two notches of the wheel: slow, normal, fast.
const PACES: [f64; 3] = [0.8, 0.4, 0.15];
const TICK: f64 = 0.04;
/// Seconds after a click in which a question may come up.
const ASKS: f64 = 0.7;
/// Seconds. Somebody who fell asleep does not want to be at the end of the internet.
const LIMIT: f64 = 120.0;
const MOVED: &str = "it moved. Say “show numbers” again";

/// A place that somebody has pointed at. A control with a number also has a name, a kind and a rectangle.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Place {
    pub x: i32,
    pub y: i32,
    pub hwnd: isize,
    pub title: String,
    pub role: i32,
    pub rect: Option<Rect>,
}

impl Place {
    pub fn from(value: &Value) -> Option<Place> {
        let number = |name: &str| value.get(name).and_then(Value::as_i64);
        let rect = value.get("rect").and_then(Value::as_array).and_then(|all| {
            let all: Vec<i32> = all
                .iter()
                .filter_map(|n| Some(n.as_i64()? as i32))
                .collect();
            Rect::try_from(all).ok()
        });
        Some(Place {
            x: number("x")? as i32,
            y: number("y")? as i32,
            hwnd: number("hwnd")? as isize,
            title: value
                .get("title")
                .and_then(Value::as_str)
                .unwrap_or("")
                .to_owned(),
            role: number("role").unwrap_or(0) as i32,
            rect,
        })
    }

    /// Only the place, whatever lies there.
    fn bare(&self) -> Place {
        Place {
            rect: None,
            ..self.clone()
        }
    }

    fn at(&self) -> (i32, i32) {
        (self.x, self.y)
    }
}

/// Nothing but a blinking cursor is different.
fn same(before: &Grey, after: &Grey) -> bool {
    (before.wide, before.high) == (after.wide, after.high)
        && before.difference(after).above(13) as f64
            <= 0.0002 * after.wide as f64 * after.high as f64
}

pub struct Pointer<'a> {
    pub body: &'a Body,
}

impl Pointer<'_> {
    /// The window that is meant, when a click would really arrive there. Else nothing is done.
    fn reach(&self, place: &Place) -> Done<Window> {
        self.body.check()?;
        let world = &self.body.world;
        let win = world.window_at(place.x, place.y);
        if world.shut_out() {
            return unexpected("Windows shows a screen that no app may touch");
        }
        let Some(win) = win.filter(|w| w.hwnd == place.hwnd && w.pid != self.body.own) else {
            return unexpected(if place.rect.is_some() {
                MOVED
            } else {
                "something else is there now, so I did nothing. Please look again"
            });
        };
        if world.protected(Some(&win)).is_some() {
            return unexpected("that window is protected, and I must not work there");
        }
        if place.rect.is_some() && !self.there(&win, place) {
            return unexpected(MOVED);
        }
        Ok(win)
    }

    /// The control is still where it was.
    fn there(&self, win: &Window, place: &Place) -> bool {
        let Some(rect) = place.rect else { return false };
        self.shown(Some(win))
            .iter()
            .any(|row| row.title == place.title && row.kind == place.role && near(row.rect, rect))
    }

    fn shown(&self, win: Option<&Window>) -> Vec<Row> {
        win.and_then(|win| self.body.world.rows(win, false).ok())
            .unwrap_or_default()
    }

    fn go(&self, at: (i32, i32)) -> Done<()> {
        if !self.body.go(at, Pace::QUICK)? {
            self.body.check()?;
            return unexpected("the pointer did not get there");
        }
        Ok(())
    }

    /// Click a place. `hold`: “ctrl”, “alt” or “shift”.
    pub fn point(&self, place: &Place, how: How, hold: &[String]) -> Done<Outcome> {
        let (body, world) = (self.body, &self.body.world);
        self.reach(&place.bare())?;
        body.step(how.name());
        self.go(place.at())?;
        let before = if how == How::Click && hold.is_empty() {
            self.shown(world.foreground().as_ref())
        } else {
            vec![]
        };
        self.reach(place)?; // last of all, right before the click: is it still the same?
        body.check()?;
        let buttons = match how {
            How::Move => vec![],
            How::Right => pressed(Which::Right).to_vec(),
            How::Click => pressed(Which::Left).to_vec(),
            How::Double => [pressed(Which::Left), pressed(Which::Left)].concat(),
        };
        let held: Vec<u16> = hold
            .iter()
            .filter(|key| ["ctrl", "alt", "shift"].contains(&&***key) && how != How::Move)
            .filter_map(|key| input::code_of(key))
            .collect();
        if held.is_empty() {
            for one in buttons {
                body.send(&[one])?;
                body.sleep(0.04); // some programs miss a click that takes no time
            }
        } else {
            // All of it in one go: if this process ends now, no key stays down
            let down = held.iter().map(|code| input::key(*code, false));
            let up = held.iter().rev().map(|code| input::key(*code, true));
            body.send(&down.chain(buttons).chain(up).collect::<Vec<_>>())?;
        }
        let did = match how {
            How::Click => "Clicked.",
            How::Double => "Double clicked.",
            How::Right => "Right clicked.",
            How::Move => "The pointer is there.",
        };
        if !before.is_empty() {
            let end = body.now() + ASKS;
            while body.now() < end {
                body.sleep(TICK * 3.0);
                body.check()?;
                let asks = question(&before, &self.shown(world.foreground().as_ref()));
                if !asks.is_empty() {
                    return Ok(Outcome::done(format!("{did}{asks}")).with("say", true));
                }
            }
        }
        Ok(Outcome::done(did))
    }

    pub fn drag(&self, start: &Place, end: &Place) -> Done<Outcome> {
        let body = self.body;
        let (a, b) = (start.at(), end.at());
        self.reach(end)?;
        self.go(a)?;
        let win = self.reach(start)?;
        body.step("drag");
        body.send(&[input::button(Which::Left, false)])?;
        let moved = (|| {
            body.sleep(0.12);
            let near = crate::body::nudge(a, b);
            let mut good = false;
            if body.go(near, Pace::CALM)? && body.go(b, Pace::LOADED)? {
                body.sleep(0.15); // a list needs a moment to show where it would drop
                self.reach(&end.bare())?;
                good = true;
            }
            body.check()?;
            Ok::<_, Halt>(good)
        })();
        if moved != Ok(true) {
            // Escape first, or it would be dropped wherever the pointer is now. After a stop nothing but this goes through
            body.world.send(&input::chord(&[input::ESCAPE]));
        }
        body.send(&[input::button(Which::Left, true)])?;
        if !moved? {
            return unexpected("the pointer did not get there, so I dropped nothing");
        }
        body.sleep(0.3);
        if self.there(&win, start) {
            return Ok(Outcome::done(
                "I dragged it, but it is still where it was. Please have a look.",
            )
            .with("say", true));
        }
        Ok(Outcome::done("Dragged."))
    }

    /// Scroll on and on until the user says stop, or until nothing moves any more.
    pub fn roll(&self, way: &str, place: &Place) -> Done<Outcome> {
        let (body, world) = (self.body, &self.body.world);
        self.reach(place)?;
        self.go(place.at())?;
        body.step(&format!("scroll {way}"));
        let picture = |win: &Window| Ok::<_, Halt>(world.shot(win.rect, 0, false)?.picture.grey());
        let (mut down, mut pace, mut rests) = (way == "down", 1, 0);
        let (mut on, mut moved, end) = (true, false, body.now() + LIMIT);
        let mut before = picture(&self.reach(place)?)?;
        while body.now() < end {
            let (x, y) = world.cursor();
            let win = self.reach(&Place {
                x,
                y,
                hwnd: place.hwnd,
                ..Place::default()
            })?;
            body.wheel(if down { 1 } else { -1 }, false)?;
            let began = body.now();
            while body.now() < end.min(began + PACES[pace]) || !on && body.now() < end {
                body.check()?;
                match &*body.line.word("pace") {
                    "stop" => return Ok(Outcome::done("I stopped scrolling.")),
                    "faster" => pace = (pace + 1).min(PACES.len() - 1),
                    "slower" => pace = pace.saturating_sub(1),
                    "hold" => on = false,
                    "go" => on = true,
                    word @ ("up" | "down") => (down, rests) = (word == "down", 0),
                    _ => {}
                }
                body.sleep(TICK);
            }
            let now = picture(&win)?;
            rests = if same(&before, &now) { rests + 1 } else { 0 };
            moved = moved || rests == 0;
            before = now;
            if rests >= 3 {
                let said = if moved {
                    "This is the end."
                } else {
                    "Nothing moves here. Maybe this is the end already."
                };
                return Ok(Outcome::done(said).with("say", true));
            }
        }
        Ok(
            Outcome::done("I stopped scrolling after two minutes. Say “start scrolling” to go on.")
                .with("say", true),
        )
    }
}

fn pressed(which: Which) -> [Event; 2] {
    [false, true].map(|up| input::button(which, up))
}
