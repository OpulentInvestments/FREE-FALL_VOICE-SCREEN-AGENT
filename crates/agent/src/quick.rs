//! Quick hands: the mouse for one window and nothing else, without the pointer gliding there. Before each click it is looked whether that window is
//! still in front, where it was, and under the pointer. Also the parts of a picture that such a hand compares.

use std::collections::HashSet;
use xenode_hands::{
    Body, Halt,
    input::{self, Event, Which},
};
use xenode_mind::window::Window;
use xenode_py::{Kind, Str, number::round};
use xenode_screen::picture::Picture;

/// Seconds between two clicks. Pages take them one by one, and a person sees them.
const PACE: f64 = 0.012;
/// And between two of them that the pointer on the glass follows.
const SHOWN: f64 = 0.06;
/// So far has a colour to be from another one to count as different: of 255.
pub const APART: u8 = 14;

/// Why a quick hand did not do it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum No {
    /// Something is not as it was at the start.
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

pub struct Fingers<'a> {
    body: &'a Body,
    win: &'a Window,
    /// The pointer on the glass follows.
    pub shown: Option<&'a mut dyn FnMut(i32, i32)>,
    /// The own bar gets out of the way. False when it was not that.
    pub aside: Option<&'a mut dyn FnMut(i32, i32) -> bool>,
    /// Why this place is not for a program, or "".
    pub careful: Option<&'a dyn Fn(i32, i32) -> String>,
    pub clicks: usize,
    last: f64,
    told: f64,
    sure: HashSet<(i32, i32)>,
    /// Where it was last.
    pub at: Option<(i32, i32)>,
    name: String,
}

/// The title of a window without what counts or runs in it.
fn letters(title: &str) -> String {
    title.casefold().chars().filter(|c| c.is_alpha()).collect()
}

impl<'a> Fingers<'a> {
    pub fn new(body: &'a Body, win: &'a Window) -> Fingers<'a> {
        Fingers {
            body,
            win,
            shown: None,
            aside: None,
            careful: None,
            clicks: 0,
            last: 0.0,
            told: 0.0,
            sure: HashSet::new(),
            at: None,
            name: letters(&win.title),
        }
    }

    /// The window is as it was at the start.
    pub fn guard(&self) -> Result<(), No> {
        let (world, win) = (&self.body.world, self.win);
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
        let (world, win) = (&self.body.world, self.win);
        let [l, t, r, b] = win.rect;
        let (x, y) = (l + round(x) as i32, t + round(y) as i32);
        if !(l <= x && x < r && t <= y && y < b) {
            let why = format!("{},{} is outside the window", x - l, y - t);
            return Err(No::Wrong(why));
        }
        if r - 60 < x && x <= r && y < t + 44 {
            let why = "there is the X that closes the window";
            return Err(No::Wrong(why.into()));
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
        if let Some(careful) = self.careful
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
        let (x, y) = self.place(x, y)?;
        self.pace();
        self.body.send(&[
            self.to(x as f64, y as f64),
            input::button(Which::Left, false),
            input::button(Which::Left, true),
        ])?;
        self.last = self.body.now();
        self.clicks += 1;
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
            return Err(No::Wrong("a drag needs two places".into()));
        };
        self.pace();
        let body = self.body;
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
}

/// Where two pictures of the same size differ.
pub fn between(old: &Picture, new: &Picture, apart: u8) -> Vec<bool> {
    let far = |a: &[u8; 3], b: &[u8; 3]| (0..3).any(|n| a[n].abs_diff(b[n]) > apart);
    old.dots
        .iter()
        .zip(&new.dots)
        .map(|(a, b)| far(a, b))
        .collect()
}

/// The largest part that hangs together is at least so many dots wide and high. Gaps of up to four dots do not part it.
pub fn holds(mask: &[bool], wide: usize, least: i32) -> bool {
    !blobs(mask, wide, least, 2).is_empty()
}

/// Things on one picture that are looked at.
const MOST: usize = 400;

/// (left, top, right, bottom) of the parts that hang together, the largest first. Gaps of up to 2 * `join` dots do not part them.
pub fn blobs(mask: &[bool], wide: usize, least: i32, join: i32) -> Vec<[i32; 4]> {
    let high = mask.len().checked_div(wide).unwrap_or(0);
    let fat = grown(mask, wide, high, join as usize);
    // [left, top, right, bottom, dots], in the order in which they are met line by line
    let mut parts: Vec<([i32; 4], usize)> = vec![];
    let mut seen = vec![false; mask.len()];
    let mut open = vec![];
    for from in 0..fat.len() {
        if !fat[from] || seen[from] {
            continue;
        }
        seen[from] = true;
        open.push(from);
        let (mut edge, mut dots) = ([i32::MAX, i32::MAX, 0, 0], 0);
        while let Some(at) = open.pop() {
            let (x, y) = (at % wide, at / wide);
            dots += 1;
            edge = [
                edge[0].min(x as i32),
                edge[1].min(y as i32),
                edge[2].max(x as i32 + 1),
                edge[3].max(y as i32 + 1),
            ];
            for b in y.saturating_sub(1)..(y + 2).min(high) {
                for a in x.saturating_sub(1)..(x + 2).min(wide) {
                    let next = b * wide + a;
                    if fat[next] && !seen[next] {
                        seen[next] = true;
                        open.push(next);
                    }
                }
            }
        }
        parts.push((edge, dots));
    }
    if parts.len() > MOST {
        parts.sort_by_key(|one| std::cmp::Reverse(one.1));
        parts.truncate(MOST);
    }
    let mut out: Vec<[i32; 4]> = parts
        .into_iter()
        .map(|([l, t, r, b], _)| {
            [
                if l > 0 { l + join } else { 0 },
                if t > 0 { t + join } else { 0 },
                if r < wide as i32 { r - join } else { r },
                if b < high as i32 { b - join } else { b },
            ]
        })
        .filter(|[l, t, r, b]| r - l >= least && b - t >= least)
        .collect();
    out.sort_by_key(|[l, t, r, b]| std::cmp::Reverse((r - l) as i64 * (b - t) as i64));
    out
}

/// Every dot with everything around it, `by` dots far.
fn grown(mask: &[bool], wide: usize, high: usize, by: usize) -> Vec<bool> {
    if by == 0 {
        return mask.to_vec();
    }
    let mut lines = vec![false; mask.len()];
    for y in 0..high {
        for x in 0..wide {
            if mask[y * wide + x] {
                let to = (x + by + 1).min(wide);
                lines[y * wide + x.saturating_sub(by)..y * wide + to].fill(true);
            }
        }
    }
    let mut out = vec![false; mask.len()];
    for y in 0..high {
        for b in y.saturating_sub(by)..(y + by + 1).min(high) {
            for x in 0..wide {
                out[y * wide + x] |= lines[b * wide + x];
            }
        }
    }
    out
}
