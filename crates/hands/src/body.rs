//! The moves themselves: the pointer, the buttons, the keys, and a window that comes to the front.

use crate::{
    Done, Halt, Line, Outcome,
    input::{self, ALT, ESCAPE, Event, How, Pace, Which},
    said, unexpected,
    world::{Show, State, World},
};
use serde_json::Value;
use std::sync::Arc;
use xenode_mind::window::Window;
use xenode_screen::windows::asks_to_sign_in;

/// Nobody waits longer than this without a look whether the user has said stop.
const SLICE: f64 = 0.05;
/// A key without a meaning.
const NOTHING: u16 = 0xE8;

/// What every part of the hands needs.
#[derive(Clone)]
pub struct Body {
    pub world: Arc<dyn World>,
    pub line: Arc<dyn Line>,
    /// The process of the desk. Nothing is ever done in its windows.
    pub own: u32,
}

impl Body {
    pub fn check(&self) -> Done<()> {
        self.line.check()
    }

    pub fn emit<const N: usize>(&self, event: &str, more: [(&str, Value); N]) {
        self.line.emit(event, said(more));
    }

    /// One line of what is done, for the log.
    pub fn step(&self, what: &str) {
        self.emit("action", [("line", what.into()), ("status", "ok".into())]);
    }

    pub fn now(&self) -> f64 {
        self.world.now()
    }

    /// A stop ends that as well, after a moment.
    pub fn sleep(&self, seconds: f64) {
        let mut left = seconds;
        loop {
            self.world.sleep(left.min(SLICE));
            left -= SLICE;
            if left <= 0.0 || self.line.stopped() {
                break;
            }
        }
    }

    /// Nothing is done any more after a stop. Only keys and buttons are still let go then.
    pub fn send(&self, events: &[Event]) -> Done<bool> {
        if self.line.stopped() && !events.iter().all(|one| one.lets_go()) {
            return Err(Halt::Stopped);
        }
        Ok(self.world.send(events))
    }

    // ---- the pointer

    /// Move the pointer to this place in one go, for everybody to see. False when it was broken off, or when it did not get there.
    pub fn glide(&self, x: f64, y: f64, pace: Pace) -> Done<bool> {
        let from = self.world.cursor();
        let room = self.world.room();
        let to = |x: f64, y: f64| input::to(x, y, room);
        if (x - from.0 as f64).hypot(y - from.1 as f64) < 2.0 {
            return Ok(self.send(&[to(x, y)])? && self.arrived(x, y));
        }
        let began = self.now();
        for ((a, b), after) in input::way(from, (x, y), pace) {
            if self.line.halted() || !self.send(&[to(a, b)])? {
                return Ok(false);
            }
            let left = began + after - self.now();
            if left > 0.0 {
                self.sleep(left);
            }
        }
        Ok(self.arrived(x, y))
    }

    /// Windows takes a moment to bring the pointer to the last place.
    fn arrived(&self, x: f64, y: f64) -> bool {
        self.world.wait(0.1, 0.005, || {
            let at = self.world.cursor();
            (at.0 as f64 - x).hypot(at.1 as f64 - y) <= 3.0
        })
    }

    pub fn go(&self, (x, y): (i32, i32), pace: Pace) -> Done<bool> {
        self.glide(x as f64, y as f64, pace)
    }

    fn button(&self, which: Which, up: bool) -> Done<bool> {
        self.send(&[input::button(which, up)])
    }

    /// Press a button where the pointer is.
    pub fn tap_button(&self, which: Which) -> Done<bool> {
        let down = self.button(which, false)?;
        self.sleep(0.04);
        Ok(self.button(which, true)? && down)
    }

    pub fn tap(&self, how: How) -> Done<()> {
        match how {
            How::Right => _ = self.tap_button(Which::Right)?,
            How::Move => {}
            How::Click | How::Double => {
                self.tap_button(Which::Left)?;
                if how == How::Double {
                    self.sleep(0.06);
                    self.tap_button(Which::Left)?;
                }
            }
        }
        Ok(())
    }

    /// Do something with the left button down. It is let go whatever happens.
    fn holding<T>(&self, rest: f64, act: impl FnOnce() -> Done<T>) -> Done<T> {
        self.button(Which::Left, false)?;
        let out = act();
        if rest > 0.0 {
            self.sleep(rest);
        }
        self.button(Which::Left, true)?;
        out
    }

    /// Press at one place, move to another, let go.
    pub fn drag(&self, from: (i32, i32), to: (i32, i32)) -> Done<bool> {
        if !self.go(from, Pace::CALM)? {
            return Ok(false);
        }
        self.holding(0.0, || {
            self.sleep(0.12);
            let moved = self.go(nudge(from, to), Pace::CALM)? && self.go(to, Pace::LOADED)?;
            self.sleep(0.15); // a list needs a moment to show where it would drop
            Ok(moved)
        })
    }

    /// Press at the first place, follow the path, let go at the last one: a line in a paint program.
    pub fn trace(&self, path: &[(i32, i32)]) -> Done<bool> {
        let [first, rest @ ..] = path else {
            return Ok(false);
        };
        if !self.go(*first, Pace::CALM)? {
            return Ok(false);
        }
        self.holding(0.05, || {
            self.sleep(0.06);
            for point in rest {
                if !self.go(*point, Pace::DRAWING)? {
                    return Ok(false);
                }
            }
            Ok(true)
        })
    }

    /// Positive: down, or to the right.
    pub fn wheel(&self, notches: i32, sideways: bool) -> Done<bool> {
        self.send(&[Event::Wheel { notches, sideways }])
    }

    // ---- the keys

    pub fn key(&self, code: u16) -> Done<bool> {
        self.send(&input::chord(&[code]))
    }

    /// Let go of every key and button that is down: the last tidying up.
    pub fn let_go(&self) {
        const KEYS: [u16; 11] = [
            0x10, 0x11, 0x12, 0xA0, 0xA1, 0xA2, 0xA3, 0xA4, 0xA5, 0x5B, 0x5C,
        ];
        for code in KEYS {
            if self.world.held(code) {
                self.world.send(&[input::key(code, true)]);
            }
        }
        for (code, which) in [
            (0x01, Which::Left),
            (0x02, Which::Right),
            (0x04, Which::Middle),
        ] {
            if self.world.held(code) {
                self.world.send(&[input::button(which, true)]);
            }
        }
    }

    // ---- windows

    /// Bring a window to the front, from the taskbar as well, and see whether it is there.
    pub fn focus(&self, hwnd: isize, seconds: f64) -> Done<bool> {
        let world = &self.world;
        if self.line.stopped() {
            return Ok(false);
        }
        if world.shell_over() {
            self.key(ESCAPE)?; // nothing comes forward as long as that is there
            world.wait(0.4, 0.02, || !world.shell_over());
        }
        let small = || world.state(hwnd).minimised;
        if small() {
            world.show(hwnd, Show::Restored);
            world.wait(0.15, 0.01, || !small());
        }
        let there = || world.is_front(hwnd) && !small();
        let end = self.now() + seconds;
        let mut tried = 0;
        while self.now() < end {
            if self.line.stopped() {
                return Ok(false);
            }
            if there() {
                return Ok(true);
            }
            // Alt gives this process the right to bring a window to the front. The key without a meaning in between keeps Alt from opening the
            // menu of the window that is left: it would take the next text that is typed there
            self.send(&[
                input::key(ALT, false),
                input::key(NOTHING, false),
                input::key(NOTHING, true),
                input::key(ALT, true),
            ])?;
            world.raise(hwnd, tried);
            tried += 1;
            world.wait(0.1, 0.01, there);
        }
        Ok(world.is_front(hwnd))
    }

    /// Minimise a window, and see whether it is gone.
    pub fn put_away(&self, hwnd: isize) -> bool {
        if self.line.stopped() {
            return false;
        }
        self.world.show(hwnd, Show::Minimized);
        self.world.wait(1.5, 0.02, || gone(self.world.state(hwnd)))
    }

    pub fn open(&self, target: &str, args: &str) -> bool {
        !self.line.stopped() && self.world.open(target, args)
    }

    /// This window is still the one in front, and something may be done in it. `sees`: these are the own words of the user, so a page for
    /// signing in is open to them.
    pub fn guard(&self, hwnd: isize, sees: bool) -> Done<()> {
        if self.world.shut_out() {
            return unexpected("secure desktop");
        }
        let Some(front) = self.world.foreground().filter(|w| w.hwnd == hwnd) else {
            return unexpected("the window in front changed, so I stopped");
        };
        if let Some(why) = self.world.protected(Some(&front)) {
            return unexpected(why);
        }
        if asks_to_sign_in(&front.title) && !sees {
            return unexpected("credential page");
        }
        Ok(())
    }

    /// The windows that somebody works in, with the name of their app.
    pub fn name_of(&self, w: &Window) -> String {
        crate::windows::display_name(&*self.world, w)
    }

    /// Carry out a step, and tell what came of it. Whatever happens, no key stays down.
    pub fn run(&self, step: impl FnOnce() -> Done<Outcome>) -> Outcome {
        let began = self.now();
        let out = self.check().and_then(|()| {
            if self.world.shut_out() {
                return Ok(Outcome::failed("The desktop is protected."));
            }
            let out = step()?;
            self.check()?;
            Ok(out)
        });
        let out = out.unwrap_or_else(|halt| {
            self.let_go();
            Outcome::broken(halt)
        });
        let took = ((self.now() - began) * 1000.0).round_ties_even() as i64;
        out.with("ms", took)
    }
}

/// It is not to be seen any more.
pub fn gone(now: State) -> bool {
    now.minimised || !now.visible
}

/// A few pixels towards the other end: only then does a thing come along.
pub fn nudge(from: (i32, i32), to: (i32, i32)) -> (i32, i32) {
    let by = |a: i32, b: i32| a + if b >= a { 8 } else { -8 };
    (by(from.0, to.0), by(from.1, to.1))
}
