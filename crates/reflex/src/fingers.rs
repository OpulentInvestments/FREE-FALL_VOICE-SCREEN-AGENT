//! The mouse and the keyboard, for one window and nothing else, without the pointer gliding there. Before each click it is looked whether that
//! window is still in front, where it was, and under the pointer.

use std::collections::HashSet;
use xenode_hands::{
    Body, Halt,
    input::{self, ALT, CTRL, ENTER, Event, SHIFT, Which},
};
use xenode_mind::{mind::keys, window::Window};
use xenode_py::{Kind, Str, number::round};

/// Seconds between two clicks. Pages take them one by one, and a person sees them.
const PACE: f64 = 0.012;
/// And between two of them that the pointer on the glass follows.
const SHOWN: f64 = 0.06;
/// So many letters are sent at once.
const LETTERS: usize = 40;

/// Why a quick hand did not do it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum No {
    /// Something is not as it was at the start. That ends a program.
    Over(String),
    /// This cannot be done at all.
    Wrong(String),
    Halt(Halt),
}

impl From<Halt> for No {
    fn from(halt: Halt) -> No {
        No::Halt(halt)
    }
}

fn over<T>(why: impl Into<String>) -> Result<T, No> {
    Err(No::Over(why.into()))
}

fn wrong<T>(why: impl Into<String>) -> Result<T, No> {
    Err(No::Wrong(why.into()))
}

/// Is told where the pointer is.
pub type Shown = Box<dyn FnMut(i32, i32)>;
/// Says yes or no to a place.
pub type Aside = Box<dyn FnMut(i32, i32) -> bool>;
/// Says why a place is not for a program.
pub type Careful = Box<dyn Fn(i32, i32) -> String>;

pub struct Fingers {
    pub body: Body,
    win: Window,
    /// The pointer on the glass follows.
    pub shown: Option<Shown>,
    /// The own bar gets out of the way. False when it was not that.
    pub aside: Option<Aside>,
    /// Why this place is not for a program, or "".
    pub careful: Option<Careful>,
    /// Why nothing is typed here, or "".
    pub silent: String,
    /// It takes one key after the other, each time it paints.
    pub painted: bool,
    pub clicks: usize,
    pub keys: usize,
    last: f64,
    told: f64,
    /// Keys that are down.
    held: Vec<u16>,
    sure: HashSet<(i32, i32)>,
    /// Where it was last.
    pub at: Option<(i32, i32)>,
    name: String,
}

/// The title of a window without what counts or runs in it.
fn letters(title: &str) -> String {
    title.casefold().chars().filter(|c| c.is_alpha()).collect()
}

/// The keys of "space", "ctrl+shift+a" or "ArrowLeft".
pub fn codes(name: &str) -> Result<Vec<u16>, No> {
    let text = if name == " " { "space" } else { name.bare() };
    let small = text.low();
    let text = match small.starts_with("arrow") && small.size() > 5 {
        true => &text[5..],
        false => text,
    };
    match &*text.low() {
        "shift" => return Ok(vec![SHIFT]),
        "ctrl" | "control" => return Ok(vec![CTRL]),
        "alt" => return Ok(vec![ALT]),
        _ => {}
    }
    keys(text, false)
        .filter(|combo| !combo.contains(" x") && !combo.split('+').any(|part| part == "win"))
        .and_then(|combo| combo.split('+').map(input::code_of).collect())
        .ok_or_else(|| No::Wrong(format!("the key {name} cannot be pressed by a program")))
}

impl Fingers {
    pub fn new(body: &Body, win: &Window) -> Fingers {
        Fingers {
            body: body.clone(),
            win: win.clone(),
            shown: None,
            aside: None,
            careful: None,
            silent: String::new(),
            painted: false,
            clicks: 0,
            keys: 0,
            last: 0.0,
            told: 0.0,
            held: vec![],
            sure: HashSet::new(),
            at: None,
            name: letters(&win.title),
        }
    }

    /// The window is as it was at the start.
    pub fn guard(&self) -> Result<(), No> {
        let (world, win) = (&self.body.world, &self.win);
        if world.front() != win.hwnd {
            return over("another window came to the front");
        }
        let now = world.info(win.hwnd).unwrap_or_default();
        if now.rect != win.rect {
            return over("the window was moved or has another size");
        }
        if now.title != win.title && letters(&now.title) != self.name {
            // It was written for the page that was there
            return over(format!(
                "another page is in the window now: \"{}\"",
                now.title.head(80)
            ));
        }
        Ok(())
    }

    /// The place on the screen, once everything is as it was at the start.
    pub fn place(&mut self, x: f64, y: f64) -> Result<(i32, i32), No> {
        self.guard()?;
        if x.is_nan() || y.is_nan() {
            return wrong("cannot convert float NaN to integer");
        }
        if x.is_infinite() || y.is_infinite() {
            return wrong(crate::ENDLESS);
        }
        let (world, win) = (&self.body.world, &self.win);
        let [l, t, r, b] = win.rect;
        let (x, y) = (round(x), round(y));
        let (wide, high) = ((r - l) as i64, (b - t) as i64);
        if !(0..wide).contains(&x) || !(0..high).contains(&y) {
            return wrong(format!("{x},{y} is outside the window"));
        }
        let (x, y) = (l + x as i32, t + y as i32);
        if r - 60 < x && x <= r && y < t + 44 {
            return wrong("there is the X that closes the window");
        }
        if world.window_at(x, y).is_none_or(|w| w.hwnd != win.hwnd) {
            let until = self.body.now() + 0.8;
            while !world.part_of(world.window_at(x, y).as_ref(), win) {
                let aside = self.aside.as_mut().is_some_and(|aside| aside(x, y));
                if !aside || self.body.now() > until {
                    return over("another window lies over the place to click");
                }
                self.body.sleep(0.01);
            }
        }
        let field = (x.div_euclid(24), y.div_euclid(24));
        if let Some(careful) = &self.careful
            && !self.sure.contains(&field)
        {
            let why = careful(x, y);
            if !why.is_empty() {
                return over(why);
            }
            self.sure.insert(field);
        }
        Ok((x, y))
    }

    fn pace(&self) {
        loop {
            let left = self.last + PACE - self.body.now();
            if left <= 0.0 {
                break;
            }
            self.body.sleep(left);
        }
    }

    fn show(&mut self, x: i32, y: i32) {
        self.at = Some((x, y));
        let now = self.body.now();
        if let Some(shown) = &mut self.shown
            && now - self.told > SHOWN
        {
            self.told = now;
            shown(x, y);
        }
    }

    fn to(&self, x: f64, y: f64) -> Event {
        input::to(x, y, self.body.world.room())
    }

    pub fn click(&mut self, x: f64, y: f64) -> Result<(), No> {
        self.press_button(x, y, Which::Left, 1, 0.0)
    }

    /// `hold`: seconds for which the button stays down each time.
    pub fn press_button(
        &mut self,
        x: f64,
        y: f64,
        which: Which,
        times: usize,
        hold: f64,
    ) -> Result<(), No> {
        let (x, y) = self.place(x, y)?;
        self.pace();
        let mut events = vec![self.to(x as f64, y as f64)];
        let (down, up) = (input::button(which, false), input::button(which, true));
        if hold > 0.0 {
            for _ in 0..times {
                events.push(down);
                let held = self.body.hold(&std::mem::take(&mut events))?;
                self.body.sleep(hold.min(5.0));
                held.up();
            }
        } else {
            events.extend((0..times).flat_map(|_| [down, up]));
            self.body.send(&events)?;
        }
        self.last = self.body.now();
        self.clicks += 1;
        self.show(x, y);
        Ok(())
    }

    pub fn go(&mut self, x: f64, y: f64) -> Result<(), No> {
        let (x, y) = self.place(x, y)?;
        self.body.send(&[self.to(x as f64, y as f64)])?;
        self.show(x, y);
        Ok(())
    }

    /// Down, along the way with a step for every picture, and up.
    pub fn drag(&mut self, way: &[(f64, f64)], seconds: f64) -> Result<(), No> {
        let mut spots = vec![];
        for (x, y) in way {
            spots.push(self.place(*x, *y)?);
        }
        let [first, .., last] = spots[..] else {
            return wrong("a drag needs two places");
        };
        self.pace();
        let body = self.body.clone();
        let held = body.hold(&[
            self.to(first.0 as f64, first.1 as f64),
            input::button(Which::Left, false),
        ])?;
        self.show(first.0, first.1);
        let good = self.along(&spots, seconds);
        held.up();
        good?;
        self.last = self.body.now();
        self.clicks += 1;
        self.show(last.0, last.1);
        Ok(())
    }

    fn along(&self, spots: &[(i32, i32)], seconds: f64) -> Result<(), No> {
        self.body.sleep(0.012);
        let far = |a: (i32, i32), b: (i32, i32)| ((a.0 - b.0) as f64).hypot((a.1 - b.1) as f64);
        let parts = || spots.windows(2).map(|two| (two[0], two[1]));
        let long = parts().map(|(a, b)| far(a, b)).sum::<f64>();
        let long = if long == 0.0 { 1.0 } else { long };
        let least = if spots.len() == 2 { 3 } else { 1 };
        for (a, b) in parts() {
            let steps = round(seconds * far(a, b) / long / 0.008).max(least);
            for n in 1..=steps {
                let on = |a: i32, b: i32| a as f64 + (b - a) as f64 * n as f64 / steps as f64;
                self.body.send(&[self.to(on(a.0, b.0), on(a.1, b.1))])?;
                self.body.sleep(0.008);
            }
        }
        self.body.sleep(0.016);
        Ok(())
    }

    // ---- the keyboard

    /// Hold a key down, or let it go.
    pub fn key(&mut self, name: &str, down: bool) -> Result<(), No> {
        self.guard()?;
        let mut all = codes(name)?;
        if !down {
            all.reverse();
        }
        for code in all {
            self.body.send(&[input::key(code, !down)])?;
            if !down {
                self.held.retain(|one| *one != code);
            } else if !self.held.contains(&code) {
                self.held.push(code);
            }
        }
        self.keys += usize::from(down);
        Ok(())
    }

    pub fn press(&mut self, name: &str) -> Result<(), No> {
        self.guard()?;
        let down: Vec<Event> = codes(name)?
            .into_iter()
            .map(|code| input::key(code, false))
            .collect();
        let held = self.body.hold(&down)?;
        self.body.sleep(if self.painted { 0.017 } else { 0.004 });
        held.up();
        self.keys += 1;
        Ok(())
    }

    pub fn write(&mut self, text: &str) -> Result<(), No> {
        if !self.silent.is_empty() {
            return wrong(self.silent.clone());
        }
        self.guard()?;
        let (body, world) = (&self.body, &self.body.world);
        if self.painted {
            let caps = world.caps_lock();
            for one in text.chars() {
                let key = world.key_of(one, self.win.hwnd);
                body.send(&input::stroke(one, &[ENTER], key, caps))?;
                body.sleep(0.01);
            }
        } else {
            let all: Vec<char> = text.chars().collect();
            for some in all.chunks(LETTERS) {
                self.guard()?;
                let events: Vec<Event> = some
                    .iter()
                    .flat_map(|one| input::letter(*one, &[ENTER]))
                    .collect();
                body.send(&events)?;
                body.sleep(0.002);
            }
        }
        self.keys += text.size();
        Ok(())
    }

    /// The wheel. Positive: down.
    pub fn scroll(&mut self, notches: i32) -> Result<(), No> {
        self.guard()?;
        self.body.wheel(notches, false)?;
        Ok(())
    }

    /// Nothing stays pressed, whatever has happened.
    pub fn release(&mut self) {
        for code in std::mem::take(&mut self.held).into_iter().rev() {
            self.body.world.send(&[input::key(code, true)]);
        }
    }
}

impl Drop for Fingers {
    fn drop(&mut self) {
        self.release();
    }
}
