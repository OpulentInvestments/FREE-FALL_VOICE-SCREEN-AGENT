//! What lights up in a box and goes out again, in its order. How it looks at rest nobody has to say. The first time that shows in the end: it is how
//! it looks again and again. After that it is known, and every light counts as soon as it goes out.

use crate::{
    Stop,
    colour::Color,
    dots::{Dots, View, between, ground, smaller, variety},
    parts::blobs,
    senses::Reflex,
    spot::{Found, Spot},
};
use std::{collections::HashMap, rc::Rc};
use xenode_py::number::round;
use xenode_screen::picture::Box4;

/// So much of a box may differ from how it looked at rest, a number or a word, and it is still the same one.
const NEARLY: f64 = 0.03;
/// So long may something stay lit until it counts as how it looks at rest.
const LIT: f64 = 3.0;
/// A light that comes back at the same place so soon was never out.
const TURNS: f64 = 0.045;
/// What lights up under a click so soon after it is only the answer to that click.
const OWN: f64 = 0.3;
/// Pictures that are kept. When there are more, every second one of the older ones goes.
const SHOTS: usize = 900;
/// A small copy of so many dots is enough.
const DOTS: f64 = 90000.0;

/// A small picture with a number of its own.
type Small = (u64, Rc<Dots>);

/// When it was taken, and how many looks there had been by then.
struct Shot {
    at: f64,
    small: Small,
    look: usize,
}

/// A picture that stood still for a moment, and how often it did.
struct State {
    small: Small,
    times: usize,
}

/// Something that looks different from how it is at rest.
#[derive(Clone)]
struct Light {
    edge: Box4,
    /// The first picture on which it was to be seen, and when that was taken.
    first: usize,
    at: f64,
    /// How it looked.
    shot: Rc<Dots>,
    /// When it was gone, and the look of then.
    over: f64,
    look: usize,
}

impl Light {
    /// Whether it was gone for too short a time to be out. When the PC is busy some pictures are missing: then one without it says nothing either.
    fn pauses(&self, at: f64, look: usize) -> bool {
        at - self.over < TURNS
            || look as i64 - (self.look as i64) < 2 && at - self.over < 3.0 * TURNS
    }
}

fn large([l, t, r, b]: Box4) -> i64 {
    (r - l) as i64 * (b - t) as i64
}

fn meet(a: Box4, b: Box4) -> bool {
    let along = |low: usize, high: usize| {
        let both = a[high].min(b[high]) - a[low].max(b[low]);
        both as f64 > 0.5 * (a[high] - a[low]).min(b[high] - b[low]) as f64
    };
    along(0, 2) && along(1, 3)
}

fn alike(a: &Dots, b: &Dots) -> bool {
    blobs(&between(a.view(), b.view(), 10), 3.0, 1).is_empty()
}

/// What is watched, and what was seen of it.
struct Watch {
    part: Box4,
    /// Turns dots of the box into those of its small copy.
    k: f64,
    shots: Vec<Shot>,
    states: Vec<State>,
    /// What was different in a picture, for each picture and each rest.
    marks: HashMap<(u64, u64), Rc<Vec<Box4>>>,
}

impl Watch {
    /// At rest it looks as it does again and again between the lights. How long something stays says nothing: a light may be on for longer than it is
    /// off. When that does not tell it, what is more even does: a field without a light has fewer colours than one with some.
    fn rests(&self, state: usize) -> bool {
        let now = &self.states[state];
        let others = || {
            let other = |(n, one)| (n != state).then_some(one);
            self.states.iter().enumerate().filter_map(other)
        };
        let most = others().map(|one: &State| one.times).max().unwrap_or(0);
        if now.times != most {
            return now.times > most;
        }
        let px = now.small.1.view();
        let much = 0.35 * px.wide as f64 * px.high as f64;
        let least = others()
            .filter(|one| (between(one.small.1.view(), px, 20).count() as f64) < much)
            .map(|one| variety(one.small.1.view()))
            .reduce(f64::min);
        least.is_some_and(|least| variety(px) < least - 0.01)
    }

    /// Whether a place in dots of the window lies there, up to so many dots.
    fn holds(&self, [l, t, r, b]: Box4, x: f64, y: f64) -> bool {
        let (x, y) = (x - self.part[0] as f64, y - self.part[1] as f64);
        let within = |low: i32, at: f64, high: i32| {
            low as f64 / self.k - 12.0 <= at && at <= high as f64 / self.k + 12.0
        };
        within(l, x, r) && within(t, y, b)
    }
}

impl Reflex {
    /// Watches what lights up in a box and goes out again. It ends after `count` of them, or when it was quiet for a while after the last one.
    pub fn flashes(
        &mut self,
        part: Box4,
        count: usize,
        quiet: f64,
        seconds: f64,
    ) -> Result<Vec<Rc<Spot>>, Stop> {
        let [l, t, r, b] = part;
        let (wide, high) = ((r - l) as f64, (b - t) as f64);
        let k = (DOTS / (wide * high).max(1.0)).sqrt().min(1.0);
        let size = [wide, high].map(|one| round(one * k).max(1) as usize);
        let mut watch = Watch {
            part,
            k,
            shots: vec![],
            states: vec![],
            marks: HashMap::new(),
        };
        // How it looked at rest the last time, and the picture of now that looks like that: a number beside it may be another one
        let known = self.calm.get(&part).cloned();
        let mut rest: Option<Small> = None;
        let mut state: Option<usize> = None;
        let mut out = vec![];
        let mut last = self.clock();
        // Something else in the box never stands still
        let end = last + seconds + (count as f64).max(30.0);
        // For so many pictures not one dot was different: a light that fades has a long and very weak end
        let mut held = 0;
        let mut before: Option<Small> = None;
        let mut number = 0;
        let small = loop {
            let shot = self.frame(None, true)?;
            let now = shot.at;
            number += 1;
            let px = shot.frame.view().cut(part);
            let small = if k < 1.0 {
                smaller(px, size[0], size[1])
            } else {
                px.own()
            };
            let small: Small = (number, Rc::new(small));
            let stays = |old: &Small| between(old.1.view(), small.1.view(), 1).count() < 9;
            held = match &before {
                Some(old) if stays(old) => held + 1,
                _ => 0,
            };
            before = Some(small.clone());
            let moved = watch
                .shots
                .last()
                .is_none_or(|last| !alike(&last.small.1, &small.1));
            if moved {
                watch.shots.push(Shot {
                    at: now,
                    small: small.clone(),
                    look: self.looks,
                });
                (state, last) = (None, now);
                if watch.shots.len() > SHOTS {
                    let mut n = 0;
                    watch.shots.retain(|_| {
                        n += 1;
                        !((1..400).contains(&(n - 1)) && n % 2 == 0)
                    });
                }
                if let Some(rest) = rest.as_ref().filter(|_| count > 0) {
                    out = self.lit(&mut watch, rest, px);
                    if out.len() >= count {
                        break small;
                    }
                }
                if now > end {
                    break small;
                }
                continue;
            }
            if let Some(rest) = &rest {
                if count > 0 && self.burning {
                    out = self.lit(&mut watch, rest, px);
                    if out.len() >= count {
                        break small;
                    }
                }
                if now - last > quiet {
                    out = self.lit(&mut watch, rest, px);
                    if !out.is_empty() && !self.burning || now - last > seconds {
                        break small;
                    }
                }
                continue;
            }
            if let Some(known) = &known
                && held > 1
                && (known.wide, known.high) == (small.1.wide, small.1.high)
                && self.as_calm(&watch, known, &small.1)
            {
                (rest, self.burning) = (Some(small), true);
                continue;
            }
            let still = match state {
                Some(still) => still,
                None => {
                    // It stands still
                    let old = watch
                        .states
                        .iter()
                        .position(|one| alike(&one.small.1, &small.1));
                    let still = old.unwrap_or_else(|| {
                        watch.states.push(State {
                            small: small.clone(),
                            times: 0,
                        });
                        watch.states.len() - 1
                    });
                    watch.states[still].times += 1;
                    self.burning = true;
                    state = Some(still);
                    still
                }
            };
            if count > 0 && self.burning && watch.rests(still) {
                let calm = watch.states[still].small.clone();
                out = self.lit(&mut watch, &calm, px);
                if out.len() >= count {
                    break small;
                }
            }
            let long = if watch.rests(still) {
                quiet
            } else {
                quiet.max(LIT)
            };
            if now - last > long {
                out = self.lit(&mut watch, &small, px);
                if !out.is_empty() || now - last > seconds {
                    break small;
                }
            }
        };
        self.has_seen();
        if !out.is_empty() {
            let calm = rest.unwrap_or(small).1;
            self.calm.insert(part, calm);
        }
        if count > 0 {
            out.truncate(count);
        }
        Ok(out)
    }

    /// Whether a box looks as it did at rest, up to a number or a word beside it, and the last glow of a light. What still shines under a click of the
    /// program is no rest.
    fn as_calm(&self, watch: &Watch, known: &Dots, small: &Dots) -> bool {
        let dots = (small.wide * small.high) as f64;
        let clear = between(known.view(), small.view(), 24);
        if clear.count() as f64 >= NEARLY * dots
            || between(known.view(), small.view(), 12).count() as f64 >= 3.0 * NEARLY * dots
        {
            return false;
        }
        let now = self.clock();
        !blobs(&clear, 3.0, 1).into_iter().any(|one| {
            self.pressed
                .iter()
                .any(|(when, x, y)| now - when < 1.5 && watch.holds(one, *x, *y))
        })
    }

    /// What was different from how it is now, for a while: since then it has gone out. What was so from the beginning did not light up. A tile that
    /// turns over is as thin as a line for a moment, and has not gone out therefore. `px`: the box as it is now.
    fn lit(&mut self, watch: &mut Watch, calm: &Small, px: View) -> Vec<Rc<Spot>> {
        let now = self.clock();
        let mut live: Vec<Light> = vec![];
        let mut gone: Vec<Light> = vec![];
        for (n, shot) in watch.shots.iter().enumerate() {
            // Each picture is compared with that rest once
            let marks = watch
                .marks
                .entry((calm.0, shot.small.0))
                .or_insert_with(|| {
                    let gap = between(calm.1.view(), shot.small.1.view(), 20);
                    Rc::new(blobs(&gap, 4.0, 1))
                })
                .clone();
            let mut going: Vec<Light> = vec![];
            let (mut on_live, mut on_gone) = (vec![false; live.len()], vec![false; gone.len()]);
            for edge in marks.iter().copied() {
                let mut old: Option<&Light> = None;
                let mut before = |one, on: &mut bool| {
                    let one: &Light = one;
                    if meet(one.edge, edge) {
                        *on = true;
                        if old.is_none_or(|old| one.first < old.first) {
                            old = Some(one);
                        }
                    }
                };
                for (one, on) in live.iter().zip(&mut on_live) {
                    before(one, on);
                }
                for (one, on) in gone.iter().zip(&mut on_gone) {
                    if one.pauses(shot.at, shot.look) {
                        before(one, on);
                    }
                }
                going.push(match old {
                    // It goes on. What comes out of a larger light, such as an applause of the whole field, was under it all the time
                    Some(old) => {
                        let keeps =
                            large(edge) <= large(old.edge) && large(old.edge) < 3 * large(edge);
                        Light {
                            edge: if keeps { old.edge } else { edge },
                            shot: if keeps {
                                old.shot.clone()
                            } else {
                                shot.small.1.clone()
                            },
                            ..old.clone()
                        }
                    }
                    None => Light {
                        edge,
                        first: n,
                        at: shot.at,
                        shot: shot.small.1.clone(),
                        over: 0.0,
                        look: 0,
                    },
                });
            }
            let mut n = 0;
            gone.retain(|_| {
                n += 1;
                !on_gone[n - 1]
            });
            for (n, one) in live.into_iter().enumerate() {
                if !on_live[n] {
                    gone.push(Light {
                        over: shot.at,
                        look: shot.look,
                        ..one
                    });
                }
            }
            live = going;
        }
        gone.retain(|one| one.first > 0);
        let (fresh, mut out): (Vec<Light>, Vec<Light>) = gone
            .into_iter()
            .partition(|one| one.pauses(now, self.looks));
        // What began before one that is out already, and is still there, is no light: the number of the level is another one now
        let last = out.iter().map(|one| one.at).fold(0.0, f64::max);
        self.burning = !fresh.is_empty()
            || live
                .iter()
                .any(|one| one.first > 0 && one.at >= last && now - one.at < LIT);
        // A tile lights up under the click of the program itself. That says nothing. And when all of the box lights up, that is an applause and no
        // place
        let whole = 0.6 * (calm.1.wide * calm.1.high) as f64;
        out.retain(|one| {
            let own = self.pressed.iter().any(|(when, x, y)| {
                let since = one.at - when;
                (-0.02..OWN).contains(&since) && watch.holds(one.edge, *x, *y)
            });
            !own && (large(one.edge) as f64) < whole
        });
        out.sort_by_key(|one| (one.first, one.edge[1].div_euclid(12), one.edge[0]));
        if out.is_empty() {
            return vec![];
        }
        let edge = |at: i32| round(at as f64 / watch.k) as i32;
        let boxes: Vec<Box4> = out.iter().map(|one| one.edge.map(edge)).collect();
        let found = Found::new(
            px.own(),
            (watch.part[0], watch.part[1]),
            self.scale,
            boxes.clone(),
            self.reader.clone(),
        );
        out.iter()
            .zip(boxes)
            .enumerate()
            .map(|(n, (one, place))| {
                let shade = Color::of(ground(one.shot.view().cut(one.edge)));
                Spot::new(&found, n, place, Some(shade), None, one.at - self.began)
            })
            .collect()
    }
}
