//! What a program does with the mouse and the keyboard. Places are in dots of the window here.

use crate::{
    Stop,
    dots::{Dots, between},
    senses::Reflex,
};
use xenode_hands::{input::Which, strokes};

/// So many clicks at one place that change nothing are enough.
const VAIN: usize = 4;

impl Reflex {
    pub fn click(
        &mut self,
        (x, y): (f64, f64),
        which: Which,
        times: usize,
        hold: f64,
    ) -> Result<(), Stop> {
        self.alive()?;
        self.in_vain(x, y)?;
        if self.pressed.len() > 40 {
            self.pressed.drain(..self.pressed.len() - 40);
        }
        self.pressed.push((self.clock(), x, y));
        self.hands.press_button(x, y, which, times, hold)?;
        self.stale = true;
        Ok(())
    }

    /// The same place again and again, and nothing on the screen changes: the game is over, and the program has not noticed it.
    fn in_vain(&mut self, x: f64, y: f64) -> Result<(), Stop> {
        let look = self.sparse();
        let old = self.clicked.take();
        let same = |old: &Dots, new: &Dots| between(old.view(), new.view(), 14).count() < 6;
        let vain = match (&old, &look) {
            (Some((a, b, Some(old))), Some(look)) => {
                (x - a).abs().max((y - b).abs()) < 12.0 && same(old, look)
            }
            _ => false,
        };
        self.clicked = Some((x, y, look));
        self.vain = if vain { self.vain + 1 } else { 0 };
        if self.vain >= VAIN {
            return Err(Stop::Over(format!(
                "{VAIN} clicks at the same place changed nothing"
            )));
        }
        Ok(())
    }

    pub fn go(&mut self, (x, y): (f64, f64)) -> Result<(), Stop> {
        self.hands.go(x, y)?;
        self.stale = true;
        Ok(())
    }

    /// Down at the first place, along the others, and up at the last one.
    pub fn drag(&mut self, way: &[(f64, f64)], seconds: f64) -> Result<(), Stop> {
        self.alive()?;
        self.hands.drag(way, seconds)?;
        self.stale = true;
        Ok(())
    }

    /// One line of the pen or brush of the program in front, as quickly as a paint program can take it. In dots of the picture that the AI has seen.
    pub fn follow(&mut self, line: &[(f64, f64)]) -> Result<(), Stop> {
        let (across, down) = self.scale;
        let way: Vec<(f64, f64)> = line.iter().map(|(x, y)| (x / across, y / down)).collect();
        self.drag(&way, strokes::seconds(line))
    }

    pub fn press(&mut self, name: &str) -> Result<(), Stop> {
        self.alive()?;
        self.hands.press(name)?;
        self.stale = true;
        Ok(())
    }

    /// Hold a key down, or let it go.
    pub fn key(&mut self, name: &str, down: bool) -> Result<(), Stop> {
        self.hands.key(name, down)?;
        self.stale = true;
        Ok(())
    }

    /// Keys that are held down for a while, one or several at once.
    pub fn hold(&mut self, names: &[String], seconds: f64) -> Result<(), Stop> {
        for name in names {
            self.hands.key(name, true)?;
        }
        let out = self.wait(seconds);
        let mut wrong = Ok(());
        for name in names.iter().rev() {
            // All of them, whatever happens to one
            wrong = self.hands.key(name, false).and(wrong);
        }
        out?;
        Ok(wrong?)
    }

    pub fn write(&mut self, text: &str) -> Result<(), Stop> {
        self.alive()?;
        self.hands.write(text)?;
        self.stale = true;
        Ok(())
    }

    pub fn scroll(&mut self, notches: i32) -> Result<(), Stop> {
        self.hands.scroll(notches)?;
        self.stale = true;
        Ok(())
    }
}
