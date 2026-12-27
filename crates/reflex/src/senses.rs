//! What a program sees. The same question twice means that it waits for something: then it gets a new picture.

use crate::{
    Stop,
    colour::{Color, Wanted, only},
    dots::{APART, Dots, Mask, View, apart, between, ground, ground_of},
    fingers::Fingers,
    parts::{blobs, in_order, line_of, whole},
    spot::{Found, Spot},
};
use std::{
    collections::{HashMap, HashSet},
    rc::Rc,
    sync::Arc,
};
use xenode_py::{Str, difflib::Matcher, number::round};
use xenode_screen::{
    lens::{Frame, Lens},
    picture::Box4,
    reader::Reader,
};

/// Seconds that a picture counts as now. The next one comes after 17 thousandths.
const KEEP: f64 = 0.008;
/// So long a change under the own click alone is not taken for what the click has done.
const ANSWER: f64 = 0.12;
/// What was read is kept for so many boxes.
const PAGES: usize = 12;

/// A picture, and when it was taken.
#[derive(Clone)]
pub(crate) struct Shot {
    pub frame: Rc<Frame>,
    pub at: f64,
}

/// What was asked about the picture of now.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum Asked {
    Color(i32, i32),
    /// With the colour that is wanted, as a text.
    Spots(Box4, String),
    Texts(Box4),
}

/// What stood in a box, the picture of it, and each line with its place.
struct Page {
    key: (Box4, bool),
    px: Dots,
    lines: Vec<(String, Box4)>,
}

/// Whether the program may go on. Asked all the time.
pub type Alive = Box<dyn FnMut() -> Result<(), Stop>>;

/// The eyes and the hands of a program.
pub struct Reflex {
    lens: Box<dyn Lens>,
    pub hands: Fingers,
    pub(crate) reader: Option<Arc<dyn Reader>>,
    alive: Alive,
    /// Turns dots of the window into those of the picture that the AI has seen.
    pub scale: (f64, f64),
    /// The part of the window that counts when nothing else is said.
    pub page: Box4,
    pub wide: i32,
    pub high: i32,
    /// The last picture, and the last one that the program has looked at.
    now: Option<Shot>,
    seen: Option<Shot>,
    asked: HashSet<Asked>,
    /// Something was done, or some time has gone by: the picture is out of date.
    pub(crate) stale: bool,
    /// What it has printed.
    pub words: Vec<String>,
    pub began: f64,
    pub looks: usize,
    /// Where it has clicked last, and when: in dots of the window.
    pub(crate) pressed: Vec<(f64, f64, f64)>,
    /// The last click, with how it looked then, and how many of them in a row have changed nothing.
    pub(crate) clicked: Option<(f64, f64, Option<Dots>)>,
    pub(crate) vain: usize,
    /// How a box looked at rest the last time that something lit up in it.
    pub(crate) calm: HashMap<Box4, Rc<Dots>>,
    pages: Vec<Page>,
    /// Something is lit still.
    pub(crate) burning: bool,
}

impl Reflex {
    /// `size`: of the window, in dots.
    pub fn new(
        lens: Box<dyn Lens>,
        hands: Fingers,
        reader: Option<Arc<dyn Reader>>,
        (wide, high): (i32, i32),
        page: Option<Box4>,
        scale: (f64, f64),
        alive: Alive,
    ) -> Reflex {
        let began = hands.body.now();
        Reflex {
            lens,
            hands,
            reader,
            alive,
            scale,
            page: page.unwrap_or([0, 0, wide, high]),
            wide,
            high,
            now: None,
            seen: None,
            asked: HashSet::new(),
            stale: true,
            words: vec![],
            began,
            looks: 0,
            pressed: vec![],
            clicked: None,
            vain: 0,
            calm: HashMap::new(),
            pages: vec![],
            burning: false,
        }
    }

    pub(crate) fn clock(&self) -> f64 {
        self.hands.body.now()
    }

    /// Seconds since it began.
    pub fn time(&self) -> f64 {
        self.clock() - self.began
    }

    pub fn alive(&mut self) -> Result<(), Stop> {
        (self.alive)()
    }

    // ---- looking

    /// The screen as it is now.
    pub(crate) fn frame(&mut self, question: Option<Asked>, fresh: bool) -> Result<Shot, Stop> {
        let old = self.now.as_ref().filter(|old| {
            let again = question
                .as_ref()
                .is_some_and(|one| self.asked.contains(one));
            !(fresh || self.stale || again || self.clock() - old.at > KEEP)
        });
        let now = match old {
            Some(old) => old.clone(),
            None => {
                self.alive()?;
                let frame = self.lens.grab()?;
                let now = Shot {
                    frame,
                    at: self.clock(),
                };
                self.now = Some(now.clone());
                self.asked.clear();
                self.stale = false;
                self.looks += 1;
                now
            }
        };
        self.asked.extend(question);
        Ok(now)
    }

    /// A box as a program says it: left, top, right, bottom in dots of the picture that the AI has seen. Gives it in dots of the window.
    pub fn area(&self, said: [f64; 4]) -> Result<Box4, Stop> {
        let (across, down) = self.scale;
        let [l, t, r, b] = said;
        let (l, t, r, b) = (l / across, t / down, r / across, b / down);
        let edge = |at: f64| Stop::whole(at).map(|at| at as i64);
        // The first one stays when the other is no number at all
        let less = |a: f64, b: f64| if b < a { b } else { a };
        let more = |a: f64, b: f64| if b > a { b } else { a };
        let (l, t, r, b) = (
            edge(less(l, r).floor())?.max(0),
            edge(less(t, b).floor())?.max(0),
            edge(more(l, r).ceil())?.min(self.wide as i64),
            edge(more(t, b).ceil())?.min(self.high as i64),
        );
        if r - l < 1 || b - t < 1 {
            said.into_iter()
                .try_for_each(|one| Stop::whole(one).map(|_| ()))?;
            let told = said.map(|one| round(one).to_string()).join(", ");
            return Stop::value(format!(
                "the box ({told}) is outside the window. A box is (left, top, right, bottom)"
            ));
        }
        Ok([l, t, r, b].map(|one| one as i32))
    }

    /// The colour at a place, in dots of the window.
    pub fn color(&mut self, x: f64, y: f64) -> Result<Color, Stop> {
        Stop::whole(x)?;
        Stop::whole(y)?;
        let inside = |at: f64, most: i32| (at as i64).clamp(0, most as i64 - 1) as i32;
        let (x, y) = (inside(x, self.wide), inside(y, self.high));
        let shot = self.frame(Some(Asked::Color(x, y)), false)?;
        self.seen = Some(shot.clone());
        let part = shot.frame.view().cut([x - 1, y - 1, x + 2, y + 2]);
        let middle = |n: usize| {
            let mut all: Vec<u8> = part.lines().flatten().map(|dot| dot[n]).collect();
            all.sort_unstable();
            let many = all.len();
            ((all[(many - 1) / 2] as u16 + all[many / 2] as u16) / 2) as u8
        };
        Ok(Color([middle(2), middle(1), middle(0)]))
    }

    /// Everything that stands out from the ground of a box, in reading order. With a colour only the parts that have it. `told`: that colour as the
    /// program has written it. `least`: how wide and high a thing is, in dots of the picture that the AI has seen.
    pub fn spots(
        &mut self,
        part: Box4,
        colour: Option<&Wanted>,
        told: String,
        least: f64,
    ) -> Result<Vec<Rc<Spot>>, Stop> {
        let shot = self.frame(Some(Asked::Spots(part, told)), false)?;
        self.seen = Some(shot.clone());
        let px = shot.frame.view().cut(part);
        let mask = match colour {
            Some(colour) => only(px, colour).or_else(Stop::value)?,
            None => apart(px, ground(px), APART),
        };
        Ok(self.found(px, &mask, part, least, 0.0))
    }

    fn found(&self, px: View, mask: &Mask, part: Box4, least: f64, at: f64) -> Vec<Rc<Spot>> {
        let boxes = whole(&blobs(mask, (least / self.scale.0).max(2.0), 2), mask);
        let boxes = in_order(&boxes);
        let shades: Vec<Option<Color>> = boxes.iter().map(|one| shade(px, mask, *one)).collect();
        let found = Found::new(
            px.own(),
            (part[0], part[1]),
            self.scale,
            boxes.clone(),
            self.reader.clone(),
        );
        let spot = |(n, (one, shade))| Spot::new(&found, n, one, shade, None, at);
        boxes
            .into_iter()
            .zip(shades)
            .enumerate()
            .map(spot)
            .collect()
    }

    // ---- reading

    /// Every line of text in a box, in reading order.
    pub fn texts(&mut self, part: Box4, digits: bool) -> Result<Vec<Rc<Spot>>, Stop> {
        let shot = self.frame(Some(Asked::Texts(part)), false)?;
        self.seen = Some(shot.clone());
        let px = shot.frame.view().cut(part);
        let lines = self.lines(px, (part, digits))?;
        let boxes: Vec<Box4> = lines.iter().map(|one| one.1).collect();
        let found = Found::new(
            px.own(),
            (part[0], part[1]),
            self.scale,
            boxes,
            self.reader.clone(),
        );
        Ok(lines
            .into_iter()
            .enumerate()
            .map(|(n, (text, place))| Spot::new(&found, n, place, None, Some(text), 0.0))
            .collect())
    }

    fn asks(&self, px: View, digits: bool) -> Result<Vec<(String, Box4)>, Stop> {
        match &self.reader {
            Some(reader) => reader.texts(px, digits).map_err(unread),
            None => Ok(vec![]),
        }
    }

    /// What is written in a picture, and where. A page changes in one place mostly, a word here and a number there. The rest is known from the last
    /// time.
    fn lines(&mut self, px: View, key: (Box4, bool)) -> Result<Vec<(String, Box4)>, Stop> {
        let at = self.pages.iter().position(|one| one.key == key);
        if let Some(at) = at {
            let old = &self.pages[at];
            let new = blobs(&between(old.px.view(), px, 24), 2.0, 4);
            if new.is_empty() {
                return Ok(old.lines.clone());
            }
            if let Some(cut) = cuts(&new, &old.lines, px) {
                let mut now: Vec<(Box4, String)> = vec![];
                let meets = |one: &Box4| cut.iter().any(|cut| meet(*one, *cut));
                for (text, place) in &old.lines {
                    if !meets(place) {
                        now.push((*place, text.clone()));
                    }
                }
                for [l, t, r, b] in cut {
                    for (text, [x, y, u, d]) in self.asks(px.cut([l, t, r, b]), key.1)? {
                        let place = [x + l, y + t, u + l, d + t];
                        match now.iter_mut().find(|one| one.0 == place) {
                            Some(one) => one.1 = text,
                            None => now.push((place, text)),
                        }
                    }
                }
                let places: Vec<Box4> = now.iter().map(|one| one.0).collect();
                let lines: Vec<(String, Box4)> = in_order(&places)
                    .into_iter()
                    .filter_map(|place| {
                        let one = now.iter().find(|one| one.0 == place)?;
                        Some((one.1.clone(), place))
                    })
                    .collect();
                let page = &mut self.pages[at];
                (page.px, page.lines) = (px.own(), lines.clone());
                return Ok(lines);
            }
        }
        let lines = self.asks(px, key.1)?;
        let page = Page {
            key,
            px: px.own(),
            lines: lines.clone(),
        };
        let at = if self.pages.len() > PAGES {
            self.pages.remove(0);
            self.pages.iter().position(|one| one.key == key)
        } else {
            at
        };
        match at {
            Some(at) => self.pages[at] = page,
            None => self.pages.push(page),
        }
        Ok(lines)
    }

    /// What is written in a box, as one text.
    pub fn read(&mut self, part: Box4, digits: bool) -> Result<String, Stop> {
        let lines = self.texts(part, digits)?;
        if lines.is_empty() {
            // One sign alone may be too little for the one who looks for text
            let Some(line) = self
                .now
                .as_ref()
                .and_then(|now| line_of(now.frame.view().cut(part)))
            else {
                return Ok(String::new());
            };
            let Some(reader) = &self.reader else {
                return Ok(String::new());
            };
            let read = reader.lines(&[line.view()], digits).map_err(unread)?;
            return Ok(read.into_iter().next().unwrap_or_default());
        }
        let mut out = String::new();
        let mut last: Option<&Spot> = None;
        for one in &lines {
            if let Some(last) = last {
                let beside = one.top < last.y && last.y < one.bottom
                    || last.top < one.y && one.y < last.bottom;
                out.push(if beside { ' ' } else { '\n' });
            }
            out += &one.text().map_err(unread)?;
            last = Some(one);
        }
        Ok(out)
    }

    /// The place of a text in the window. The best one when several are like it.
    pub fn find(&mut self, text: &str, part: Box4) -> Result<Option<Rc<Spot>>, Stop> {
        let want = text.casefold().squash();
        let mut best: (f64, Option<Rc<Spot>>) = (0.0, None);
        for one in self.texts(part, false)? {
            let text = one.text().map_err(unread)?;
            let have = text.casefold().squash();
            let at = have.find(&want).filter(|_| !want.is_empty());
            let (long, more) = (want.size() as f64, have.size() as f64);
            let (score, spot) = match at {
                Some(at) => {
                    let at = have[..at].size();
                    let spot = if have.size() > want.size() + 2 {
                        // Only a part of this line
                        let [l, t, r, b] = one.inner;
                        let wide = (r - l) as f64;
                        let edge = |n: usize| round(l as f64 + wide * n as f64 / more) as i32;
                        let text = text.cut(at as isize, (at + want.size()) as isize);
                        let inner = [edge(at), t, edge(at + want.size()), b];
                        one.part(inner, text.to_owned())
                    } else {
                        one
                    };
                    (1.0 + long / more, spot)
                }
                None => (Matcher::exact(&want, &have).ratio(), one),
            };
            if score > best.0 {
                best = (score, Some(spot));
            }
        }
        Ok(best.1.filter(|_| best.0 >= 0.8))
    }

    // ---- waiting

    pub fn wait(&mut self, seconds: f64) -> Result<(), Stop> {
        let end = self.clock() + seconds.max(0.0);
        loop {
            let left = end - self.clock();
            if left <= 0.0 {
                break;
            }
            self.alive()?;
            self.hands.body.sleep(left.min(0.02));
        }
        self.stale = true;
        Ok(())
    }

    /// Waits until a box looks different from what the program has seen last, and gives what is new there. Nothing when nothing changes.
    pub fn change(&mut self, part: Box4, seconds: f64, least: f64) -> Result<Vec<Rc<Spot>>, Stop> {
        let end = self.clock() + seconds;
        let base = match &self.seen {
            Some(seen) => seen.clone(),
            None => self.frame(None, true)?,
        };
        let old = base.frame.view().cut(part);
        loop {
            let shot = self.frame(None, true)?;
            let px = shot.frame.view().cut(part);
            let mask = between(old, px, APART);
            if !mask.is_empty() {
                let found = self.found(px, &mask, part, least, shot.at - self.began);
                if !found.is_empty() {
                    // The button that was just pressed looks pressed. What the click has done comes a moment later, somewhere else mostly, and so
                    // does the button before it, when it springs back
                    let under = self.under(shot.at);
                    let other: Vec<Rc<Spot>> = found
                        .iter()
                        .filter(|one| !under.iter().any(|at| near(one, *at)))
                        .cloned()
                        .collect();
                    if !other.is_empty() || under.is_empty() {
                        self.seen = Some(shot);
                        return Ok(if other.is_empty() { found } else { other });
                    }
                }
            }
            if self.clock() > end {
                self.seen = Some(shot);
                return Ok(vec![]);
            }
        }
    }

    /// Where it has clicked just now, in dots of the picture that the AI has seen.
    fn under(&self, now: f64) -> Vec<(f64, f64)> {
        if !self
            .pressed
            .last()
            .is_some_and(|last| now - last.0 < ANSWER)
        {
            return vec![];
        }
        self.pressed
            .iter()
            .filter(|one| now - one.0 < 1.5)
            .map(|(_, x, y)| (x * self.scale.0, y * self.scale.1))
            .collect()
    }

    /// Waits until nothing moves in a box for a moment. False when it goes on moving.
    pub fn still(&mut self, part: Box4, quiet: f64, seconds: f64) -> Result<bool, Stop> {
        let end = self.clock() + seconds;
        let mut old = self.frame(None, true)?;
        let mut since = self.clock();
        loop {
            let shot = self.frame(None, true)?;
            let gap = between(
                old.frame.view().cut(part),
                shot.frame.view().cut(part),
                APART,
            );
            if !blobs(&gap, 4.0, 2).is_empty() {
                (old, since) = (shot.clone(), shot.at);
            }
            let at = shot.at;
            self.seen = Some(shot);
            if at - since >= quiet {
                return Ok(true);
            }
            if at > end {
                return Ok(false);
            }
        }
    }

    /// The picture of now is the one that the program has looked at last.
    pub(crate) fn has_seen(&mut self) {
        self.seen.clone_from(&self.now);
    }

    /// The picture of now with every fourth dot of every fourth line.
    pub(crate) fn sparse(&self) -> Option<Dots> {
        let view = self.now.as_ref()?.frame.view();
        let (wide, high) = (view.wide.div_ceil(4), view.high.div_ceil(4));
        let mut dots = Vec::with_capacity(wide * high);
        for line in view.lines().step_by(4) {
            dots.extend(line.iter().step_by(4));
        }
        Some(Dots { wide, high, dots })
    }
}

fn unread(why: String) -> Stop {
    Stop::Raise("RuntimeError", why)
}

fn near(one: &Spot, (x, y): (f64, f64)) -> bool {
    let within = |low: i64, at: f64, high: i64| low as f64 - 4.0 <= at && at <= high as f64 + 4.0;
    within(one.left, x, one.right) && within(one.top, y, one.bottom)
}

fn meet(a: Box4, b: Box4) -> bool {
    a[0] < b[2] && a[2] > b[0] && a[1] < b[3] && a[3] > b[1]
}

/// The colour of a thing: that of its own dots, without those between them.
fn shade(px: View, mask: &Mask, one: Box4) -> Option<Color> {
    let [l, t, r, b] = one.map(|at| at as usize);
    let inside = || {
        (t..b).flat_map(move |y| {
            (l..r)
                .filter(move |x| mask.has(*x, y))
                .map(move |x| px.at(x, y))
        })
    };
    let many = mask.count_in(one);
    (many > 0).then(|| Color::of(ground_of(inside().step_by((many / 4000).max(1)))))
}

/// The parts of a picture that have to be read anew: what is new there, with the whole of every line that it touches. None when that is too much,
/// and all of it is read.
fn cuts(new: &[Box4], known: &[(String, Box4)], px: View) -> Option<Vec<Box4>> {
    let (wide, high) = (px.wide as i32, px.high as i32);
    let mut cut: Vec<Option<Box4>> = vec![];
    for [l, t, r, b] in new {
        let mut one = [l - 24, t - 14, r + 24, b + 14];
        for (_, [x, y, u, d]) in known {
            if meet([*x, *y, *u, *d], one) {
                one = [
                    one[0].min(x - 8),
                    one[1].min(y - 8),
                    one[2].max(u + 8),
                    one[3].max(d + 8),
                ];
            }
        }
        cut.push(Some([
            one[0].max(0),
            one[1].max(0),
            one[2].min(wide),
            one[3].min(high),
        ]));
    }
    // Parts that overlap are one
    for n in 0..cut.len() {
        for k in n + 1..cut.len() {
            if let (Some(a), Some(c)) = (cut[n], cut[k])
                && meet(a, c)
            {
                cut[n] = None;
                cut[k] = Some([
                    a[0].min(c[0]),
                    a[1].min(c[1]),
                    a[2].max(c[2]),
                    a[3].max(c[3]),
                ]);
                break;
            }
        }
    }
    let cut: Vec<Box4> = cut.into_iter().flatten().collect();
    let much: i64 = cut
        .iter()
        .map(|[l, t, r, b]| (r - l) as i64 * (b - t) as i64)
        .sum();
    (cut.len() <= 6 && (much as f64) < 0.45 * high as f64 * wide as f64).then_some(cut)
}
