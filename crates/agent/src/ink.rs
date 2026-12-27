//! The pen: words and drawings over the apps. The model says where in the pixels of its picture, and the desk paints it on the glass.

use crate::{Eyes, Next, Photo, Step};
use serde::{Deserialize, Serialize};
use xenode_hands::Done;
use xenode_lines::listed::{Look, Order, Point, again};
use xenode_mind::{rows::Rect, window::Window};
use xenode_py::{Str, number::round, re};

/// Something that is drawn, in pixels of the screen.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Drawing {
    pub name: String,
    /// "text", "line", "arrow", "circle" or "box"
    pub kind: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub text: Option<String>,
    /// Of its middle.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub x: Option<i64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub y: Option<i64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub points: Option<Vec<(i64, i64)>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub size: Option<i64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub width: Option<i64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub radius: Option<i64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub w: Option<i64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub h: Option<i64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub color: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub filled: Option<bool>,
    /// On a dark ground of its own.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub capsule: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub bold: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub italic: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub font: Option<String>,
    /// Its colour was found here, and nobody has asked for it.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub chosen: Option<bool>,
}

impl Drawing {
    fn at(&self) -> (i64, i64) {
        (self.x.unwrap_or(0), self.y.unwrap_or(0))
    }

    /// Two corners of what it takes up, or all of its points.
    fn edges(&self) -> Vec<(f64, f64)> {
        if let Some(points) = self.points.as_ref().filter(|all| !all.is_empty()) {
            return points.iter().map(|p| (p.0 as f64, p.1 as f64)).collect();
        }
        let twice = 2 * self.radius.unwrap_or(0);
        let some = |one: Option<i64>| one.filter(|n| *n != 0).unwrap_or(twice) as f64;
        let (x, y) = (self.at().0 as f64, self.at().1 as f64);
        let (w, h) = (some(self.w) / 2.0, some(self.h) / 2.0);
        vec![(x - w, y - h), (x + w, y + h)]
    }

    /// Take over what the model has said about how it looks.
    fn styled(&mut self, look: &Look, words: bool) {
        let some = |new: Option<bool>, old: &mut Option<bool>| *old = new.or(*old);
        some(look.bold, &mut self.bold);
        some(look.italic, &mut self.italic);
        if look.font.is_some() {
            self.font.clone_from(&look.font);
        }
        if !words {
            some(look.filled, &mut self.filled);
            some(look.capsule, &mut self.capsule);
        }
    }
}

/// How far the longest line of a text goes, and how many lines it has.
fn measured(text: &str) -> (f64, f64) {
    let lines: Vec<&str> = text.split('\n').collect();
    let long = lines.iter().map(|line| line.size()).max().unwrap_or(0);
    (long as f64, lines.len() as f64)
}

impl Eyes {
    /// The rectangle of the monitor that is worked on.
    fn ground(&self, win: &Window) -> [i32; 4] {
        let world = self.world();
        let hwnd = if win.hwnd == 0 {
            world.foreground().map_or(0, |w| w.hwnd)
        } else {
            win.hwnd
        };
        world.screen_of(hwnd)
    }

    /// How far the places for the pen go. Sets `board`.
    pub(crate) fn room(&mut self, win: &Window, view: Option<&Photo>) -> String {
        let [l, t, r, b] = self.ground(win);
        let Some(view) = view else {
            let k = 1280.0 / (r - l).max(b - t).max(1) as f64;
            self.board = (l as f64, t as f64, k);
            return format!(
                "For write and draw the screen is {} x {} pixels.",
                round((r - l) as f64 * k),
                round((b - t) as f64 * k)
            );
        };
        let k = view.scale;
        let [x, y, ..] = win.rect;
        self.board = (x as f64, y as f64, k);
        let edges = [l - x, t - y, r - x, b - y].map(|v| round(v as f64 * k));
        let (wide, high) = (view.size.0 as i64, view.size.1 as i64);
        if edges[0].abs() < 16
            && edges[1].abs() < 16
            && edges[2] - wide < 16
            && edges[3] - high < 16
        {
            return String::new();
        }
        format!(
            "For write and draw the whole screen goes from {},{} to {},{} in these pixels, also beside the window.",
            edges[0], edges[1], edges[2], edges[3]
        )
    }

    /// A place of the picture on the screen.
    fn out(&self, at: Point) -> (i64, i64) {
        let (x, y, k) = self.board;
        (round(x + at.0 / k), round(y + at.1 / k))
    }

    /// What is drawn, in words, with places as in the picture.
    pub(crate) fn drawn(&mut self, win: &Window, view: Option<&Photo>) -> Vec<String> {
        self.room(win, view);
        let (x, y, k) = self.board;
        let back = |at: (f64, f64)| format!("{},{}", round((at.0 - x) * k), round((at.1 - y) * k));
        let mut groups: Vec<(String, Vec<&Drawing>)> = vec![];
        for one in &self.ink {
            let name = if one.kind == "text" {
                one.name.clone()
            } else {
                re!(r"-\d+$").sub("", &one.name)
            };
            match groups.iter_mut().find(|group| group.0 == name) {
                Some(group) => group.1.push(one),
                None => groups.push((name, vec![one])),
            }
        }
        let from = groups.len().saturating_sub(24);
        let mut out = vec![];
        for (name, some) in &groups[from..] {
            let one = some[0];
            let color = one.color.as_deref().unwrap_or("");
            if one.kind == "text" {
                let words = one.text.as_deref().unwrap_or("").replace('\n', "\\n");
                let at = back((one.at().0 as f64, one.at().1 as f64));
                let size = round(one.size.unwrap_or(0) as f64 * k);
                let mut line = format!(
                    "{name}: \"{}\" at {at}, size {size}, {color}",
                    words.head(120)
                );
                if one.bold == Some(true) {
                    line += ", bold";
                }
                if one.italic == Some(true) {
                    line += ", italic";
                }
                if let Some(font) = one.font.as_ref().filter(|font| !font.is_empty()) {
                    line += &format!(", font {font}");
                }
                if one.capsule == Some(true) {
                    line += ", on a dark capsule";
                }
                out.push(line);
                continue;
            }
            let points: Vec<(f64, f64)> = some.iter().flat_map(|one| one.edges()).collect();
            let (low, high) = bounds(&points);
            let what = if some.len() == 1 {
                one.kind.clone()
            } else {
                format!("{} lines", some.len())
            };
            out.push(format!(
                "{name}: {what} within {} to {}, {color}",
                back(low),
                back(high)
            ));
        }
        out
    }

    /// Black or white: what can be read on this part of the screen.
    fn contrast(&self, x: f64, y: f64, wide: f64, high: f64) -> String {
        let edge = |at: f64| round(at) as i32;
        let part = [
            edge(x - wide / 2.0),
            edge(y - high / 2.0),
            edge(x + wide / 2.0),
            edge(y + high / 2.0),
        ];
        let light = self
            .world()
            .shot(part, 0, false)
            .map(|shot| shot.picture.grey().mean());
        if light.is_ok_and(|light| light > 118.0) {
            "black".into()
        } else {
            "white".into()
        }
    }

    /// Hand it to the pen, and remember it.
    pub(crate) fn draws(&mut self, spec: Drawing) {
        self.good += 1;
        let last = spec.points.as_ref().and_then(|all| all.last().copied());
        let place = last.unwrap_or(spec.at());
        self.mine = Some((place.0 as i32, place.1 as i32));
        self.inked(&spec);
        match self.ink.iter_mut().find(|one| one.name == spec.name) {
            Some(one) => *one = spec,
            None => self.ink.push(spec),
        }
    }

    /// The name of something drawn. Without one it gets a new one. A box and the words beside it often get the same name: then both stay, and
    /// “erase NAME” takes both.
    fn named_ink(&self, order: &Order, kind: &str) -> String {
        let find = |wanted: &str| {
            let folded = wanted.casefold();
            self.ink.iter().find(|one| one.name.casefold() == folded)
        };
        if order.name.is_empty() {
            let free = |n: &usize| {
                let name = format!("{kind}-{n}");
                !self.ink.iter().any(|one| one.name == name)
            };
            let n = (1..999).find(free).unwrap_or(999);
            return format!("{kind}-{n}");
        }
        let there = |wanted: &str| find(wanted).map_or(wanted.to_owned(), |one| one.name.clone());
        if let Some(one) = find(&order.name)
            && (one.kind == "text") != (kind == "words")
        {
            let end = if kind == "words" { "-words" } else { "-shape" };
            return there(&format!("{}{end}", order.name));
        }
        there(&order.name)
    }

    /// Where the control with this number is on the screen now. None when there is none.
    fn numbered(&mut self, order: &Order) -> Done<Option<Rect>> {
        let mut row = order
            .n
            .checked_sub(1)
            .and_then(|n| self.t.listing.get(n).cloned());
        if let Some(old) = &row
            && self.t.moved
        {
            (self.t.win, self.t.rows) = self.look()?;
            row = again(old, &self.t.rows).map(|n| self.t.rows[n].clone());
        }
        if row.is_none() {
            let line = format!(
                "{} {}: there is no #{} in the list now",
                order.verb, order.name, order.n
            );
            self.tell(line, false);
        }
        Ok(row.map(|row| row.rect))
    }

    /// A frame, a ring, an arrow or a line that fits exactly to a control.
    fn on_control(&mut self, name: String, order: &Order, rect: Rect) {
        use std::f64::consts::PI;
        let [l, t, r, b] = self.ground(&self.t.win);
        let look = order.look.clone().unwrap_or_default();
        let [x, y, w, h] = rect;
        let high = (b - t) as f64;
        let air = round(high * 0.005).max(5) as i32;
        let kind = look.kind.as_deref().unwrap_or("arrow");
        let half = |one: i32| one.div_euclid(2);
        let mut spec = Drawing {
            name,
            ..Drawing::default()
        };
        let mut points: Option<Vec<(f64, f64)>> = None;
        let whole = |x: i32, y: i32| (x as f64, y as f64);
        match kind {
            "circle" => {
                let shape = w as f64 / h.max(1) as f64;
                let (w, h, air) = (w as f64, h as f64, air as f64);
                if 0.5 < shape && shape < 2.0 {
                    spec.kind = "circle".into();
                    spec.x = Some((x + half(rect[2])) as i64);
                    spec.y = Some((y + half(rect[3])) as i64);
                    spec.radius = Some(round((w * w + h * h).sqrt() / 2.0 + air));
                } else {
                    // Around a long one it is an oval
                    let on = |n: i32| {
                        let turn = 2.0 * PI * n as f64 / 36.0 - 2.0;
                        (
                            x as f64 + w / 2.0 + (w / 2.0 + 3.0 * air) * turn.cos(),
                            y as f64 + h / 2.0 + (h / 2.0 + 2.0 * air) * turn.sin(),
                        )
                    };
                    points = Some((0..38).map(on).collect());
                }
            }
            "box" => {
                let (left, top) = ((l + 2).max(x - air), (t + 2).max(y - air));
                let (right, bottom) = ((r - 2).min(x + w + air), (b - 2).min(y + h + air));
                spec.kind = "box".into();
                spec.x = Some(half(left + right) as i64);
                spec.y = Some(half(top + bottom) as i64);
                spec.w = Some((right - left) as i64);
                spec.h = Some((bottom - top) as i64);
            }
            "line" => {
                let low = y + h + half(air);
                points = Some(vec![whole(x, low), whole(x + w, low)]);
            }
            _ => {
                let far = round(high * 0.11) as i32;
                let (mx, my) = (x + half(w), y + half(h));
                let ways = [
                    ((x + w + air + far, my - half(far)), (x + w + air, my)),
                    ((x - air - far, my - half(far)), (x - air, my)),
                    ((mx + half(far), y + h + air + far), (mx, y + h + air)),
                    ((mx + half(far), y - air - far), (mx, y - air)),
                ];
                let fits = |(x, y): (i32, i32)| l + 8 < x && x < r - 8 && t + 8 < y && y < b - 8;
                let mut way = ways
                    .iter()
                    .find(|way| fits(way.0))
                    .unwrap_or(&ways[0])
                    .to_owned();
                if let Some(from) = order.points.as_ref().and_then(|all| all.first()) {
                    let start = self.out(*from);
                    let far = |tip: (i32, i32)| {
                        let (a, b) = (tip.0 as i64 - start.0, tip.1 as i64 - start.1);
                        a * a + b * b
                    };
                    let tip = ways
                        .iter()
                        .map(|way| way.1)
                        .min_by_key(|tip| far(*tip))
                        .unwrap_or(way.1);
                    way = ((start.0 as i32, start.1 as i32), tip);
                }
                points = Some(vec![whole(way.0.0, way.0.1), whole(way.1.0, way.1.1)]);
            }
        }
        if let Some(points) = points {
            spec.kind = if kind == "arrow" { "arrow" } else { "line" }.into();
            spec.points = Some(points.iter().map(|p| (round(p.0), round(p.1))).collect());
        }
        let wide = round(look.width.unwrap_or(0.0) / self.board.2);
        let wide = if wide == 0 {
            round(high * 0.0032)
        } else {
            wide
        };
        spec.width = Some(wide.max(3));
        spec.filled = Some(look.filled.unwrap_or(false));
        spec.color = look.color.filter(|one| !one.is_empty()).or_else(|| {
            let (w, h) = (w as f64, h as f64);
            let (mx, my) = (x as f64 + w / 2.0, y as f64 + h / 2.0);
            Some(self.contrast(mx, my, w.max(12.0), h.max(12.0)))
        });
        self.draws(spec);
    }

    /// The middle of some words that stand beside a control, where there is room for them, and not on an arrow that points at it.
    fn beside_it(&self, rect: Rect, wide: f64, high: f64, base: &str) -> (i64, i64) {
        let [l, t, r, b] = self.ground(&self.t.win).map(f64::from);
        let [x, y, w, h] = rect.map(f64::from);
        let gap = (round((b - t) * 0.014) as f64).max(10.0);
        let folded = base.casefold();
        let base = folded.without_end("-words");
        let arrow = self
            .ink
            .iter()
            .find(|one| one.kind == "arrow" && one.name.casefold().without_end("-shape") == base);
        let ends = arrow.and_then(|one| {
            let points = one.points.as_ref()?;
            Some((*points.first()?, *points.last()?))
        });
        let spots = match ends {
            // At the end of the arrow, away from its tip
            Some(((a, c), (p, q))) => {
                let side = |from: i64, to: i64| if from >= to { 1.0 } else { -1.0 };
                vec![
                    (a as f64 + (wide / 2.0 + gap) * side(a, p), c as f64),
                    (a as f64, c as f64 + (high / 2.0 + gap) * side(c, q)),
                ]
            }
            None => vec![
                (x + w + gap + wide / 2.0, y + h / 2.0),
                (x + wide / 2.0, y - gap - high / 2.0),
                (x + wide / 2.0, y + h + gap + high / 2.0),
                (x - gap - wide / 2.0, y + h / 2.0),
            ],
        };
        let fits = |&&(p, q): &&(f64, f64)| {
            l + wide / 2.0 + 6.0 <= p
                && p <= r - wide / 2.0 - 6.0
                && t + high / 2.0 + 6.0 <= q
                && q <= b - high / 2.0 - 6.0
        };
        let (p, q) = *spots.iter().find(fits).unwrap_or(&spots[0]);
        (round(p), round(q))
    }

    pub(crate) fn on_write(&mut self, order: &Order) -> Step {
        let rect = if order.n > 0 {
            let Some(rect) = self.numbered(order)? else {
                return Ok(Next::Again);
            };
            Some(rect)
        } else {
            None
        };
        let name = self.named_ink(order, "words");
        let look = order.look.clone().unwrap_or_default();
        let old = self
            .ink
            .iter()
            .find(|one| one.name == name && one.kind == "text")
            .cloned();
        let [l, t, r, b] = self.ground(&self.t.win);
        let (k, high) = (self.board.2, (b - t) as f64);
        let words = crate::first(order.text.bare(), 4000);
        let long = words.size() > 110 || words.matches('\n').count() > 2;
        let known = old.is_some();
        let mut spec = old.unwrap_or_else(|| {
            let share = if !long {
                0.029
            } else if words.size() < 700 {
                0.0205
            } else {
                0.0175
            };
            Drawing {
                kind: "text".into(),
                size: Some(round(high * share)),
                capsule: Some(long),
                ..Drawing::default()
            }
        });
        spec.name.clone_from(&name);
        let (wide, lines) = measured(&words);
        spec.text = Some(words);
        if let Some(at) = order.at {
            let (x, y) = self.out(at);
            (spec.x, spec.y) = (Some(x), Some(y));
        } else if let Some(rect) = rect {
            // Over an app it has to be read on whatever lies below it
            spec.capsule = Some(look.capsule.unwrap_or(true));
            let size = spec.size.unwrap_or(0) as f64;
            let (x, y) = self.beside_it(
                rect,
                wide * size * 0.52 + size * 1.5,
                lines * size * 1.4 + size * 0.7,
                &name,
            );
            (spec.x, spec.y) = (Some(x), Some(y));
        } else if spec.x.is_none() {
            spec.x = Some((l + r).div_euclid(2) as i64);
            spec.y = Some(t as i64 + round(high * 0.24));
        }
        if let Some(size) = look.size {
            spec.size = Some(round((size / k).min(high * 0.2).max(high * 0.012)));
        }
        spec.capsule = Some(look.capsule.or(spec.capsule).unwrap_or(false));
        spec.styled(&look, true);
        if look.color.is_some() {
            spec.color.clone_from(&look.color);
        } else if !known || order.at.is_some() && spec.chosen == Some(true) {
            let size = spec.size.unwrap_or(0) as f64;
            let (x, y) = spec.at();
            spec.color = Some(if spec.capsule == Some(true) {
                "#ffffff".into()
            } else {
                self.contrast(
                    x as f64,
                    y as f64,
                    wide * size * 0.5 + 8.0,
                    lines * size * 1.3,
                )
            });
            spec.chosen = Some(true);
        }
        self.draws(spec);
        Ok(Next::On)
    }

    pub(crate) fn on_draw(&mut self, order: &Order) -> Step {
        let look = order.look.clone().unwrap_or_default();
        let kind = look.kind.clone().unwrap_or_default();
        if order.n > 0 {
            let Some(rect) = self.numbered(order)? else {
                return Ok(Next::Again);
            };
            let name = self.named_ink(order, &kind);
            self.on_control(name, order, rect);
            return Ok(Next::On);
        }
        if ["box", "circle", "arrow"].contains(&&*kind)
            && self.t.view.is_none()
            && self.t.win.hwnd != 0
            && self.ways.sight != "none"
            && self.bare.is_empty()
        {
            let win = self.t.win.clone();
            self.show_it(&win); // without a picture nobody knows where things are
            let mark = if order.name.is_empty() {
                "mark"
            } else {
                &order.name
            };
            return self.refuse(format!(
                "draw {}: not done, you had no picture, so these places are only guessed. For something in the list write its number, such as “draw {mark} box: #12”. For anything else take the places of the picture that you get now",
                order.name
            ));
        }
        let k = self.board.2;
        let wide = look.width.filter(|n| *n != 0.0).unwrap_or(3.0);
        let mut spec = Drawing {
            name: self.named_ink(order, &kind),
            kind,
            width: Some(round(wide / k).max(1)),
            filled: Some(look.filled.unwrap_or(false)),
            ..Drawing::default()
        };
        let place = if let Some(points) = order.points.as_ref().filter(|all| !all.is_empty()) {
            let points: Vec<(i64, i64)> = points.iter().map(|at| self.out(*at)).collect();
            let all: Vec<(f64, f64)> = points.iter().map(|p| (p.0 as f64, p.1 as f64)).collect();
            let (low, high) = bounds(&all);
            spec.points = Some(points);
            [
                (low.0 + high.0) / 2.0,
                (low.1 + high.1) / 2.0,
                (high.0 - low.0).max(12.0),
                (high.1 - low.1).max(12.0),
            ]
        } else {
            let (x, y) = self.out(order.at.unwrap_or_default());
            (spec.x, spec.y) = (Some(x), Some(y));
            let size = |one: Option<f64>| one.map(|v| round(v / k));
            (spec.radius, spec.w, spec.h) = (size(look.radius), size(look.w), size(look.h));
            let round_ = 2 * spec.radius.unwrap_or(20);
            let side = |one: Option<i64>| one.filter(|n| *n != 0).unwrap_or(round_) as f64;
            [x as f64, y as f64, side(spec.w), side(spec.h)]
        };
        let color = look.color.filter(|one| !one.is_empty());
        let [x, y, w, h] = place;
        spec.color = Some(color.unwrap_or_else(|| self.contrast(x, y, w, h)));
        self.draws(spec);
        Ok(Next::On)
    }

    /// Another look, or another place, for one thing or for all lines of a sketch.
    pub(crate) fn on_change(&mut self, order: &Order) -> Step {
        let wanted = order.name.casefold();
        let part = format!("{wanted}-");
        let mut some: Vec<Drawing> = self
            .ink
            .iter()
            .filter(|one| {
                let name = one.name.casefold();
                name == wanted || name.starts_with(&part)
            })
            .cloned()
            .collect();
        if some.is_empty() && ["it", "that", "last"].contains(&&*wanted) {
            some.extend(self.ink.last().cloned());
        }
        if some.is_empty() {
            let names: Vec<&str> = self.ink.iter().map(|one| &*one.name).collect();
            let there = if names.is_empty() {
                "nothing".into()
            } else {
                names.join(", ")
            };
            return self.refuse(format!(
                "change {}: nothing with that name is drawn. There is: {there}",
                order.name
            ));
        }
        let (k, look) = (self.board.2, order.look.clone().unwrap_or_default());
        let points: Vec<(f64, f64)> = some
            .iter()
            .flat_map(|one| match &one.points {
                Some(points) if !points.is_empty() => points.clone(),
                _ => vec![one.at()],
            })
            .map(|p| (p.0 as f64, p.1 as f64))
            .collect();
        let (low, high) = bounds(&points);
        let middle = ((low.0 + high.0) / 2.0, (low.1 + high.1) / 2.0);
        let (dx, dy) = order.at.map_or((0.0, 0.0), |at| {
            let to = self.out(at);
            (to.0 as f64 - middle.0, to.1 as f64 - middle.1)
        });
        for mut spec in some {
            if look.color.is_some() {
                spec.color.clone_from(&look.color);
                spec.chosen = None;
            }
            spec.styled(&look, false);
            let size = |new: Option<f64>, old: &mut Option<i64>| {
                if let Some(new) = new {
                    *old = Some(round(new / k));
                }
            };
            size(look.size, &mut spec.size);
            size(look.width, &mut spec.width);
            size(look.radius, &mut spec.radius);
            let moved = |p: (i64, i64)| (round(p.0 as f64 + dx), round(p.1 as f64 + dy));
            if let Some(points) = &mut spec.points {
                points.iter_mut().for_each(|p| *p = moved(*p));
            } else {
                let (x, y) = moved(spec.at());
                (spec.x, spec.y) = (Some(x), Some(y));
            }
            self.draws(spec);
        }
        Ok(Next::On)
    }

    pub(crate) fn on_erase(&mut self, order: &Order) -> Step {
        let wanted = order.name.casefold();
        let part = format!("{wanted}-");
        let before = self.ink.len();
        self.ink.retain(|one| {
            let name = one.name.casefold();
            !(["all", "everything", &name].contains(&&*wanted) || name.starts_with(&part))
        });
        self.good += usize::from(self.ink.len() < before);
        let name = if wanted == "everything" {
            "all"
        } else {
            &order.name
        };
        self.emit("ink", [("do", "erase".into()), ("name", name.into())]);
        Ok(Next::On)
    }
}

/// The corners of the box around some points.
fn bounds(points: &[(f64, f64)]) -> ((f64, f64), (f64, f64)) {
    let mut low = (f64::INFINITY, f64::INFINITY);
    let mut high = (f64::NEG_INFINITY, f64::NEG_INFINITY);
    for (x, y) in points {
        low = (low.0.min(*x), low.1.min(*y));
        high = (high.0.max(*x), high.1.max(*y));
    }
    (low, high)
}
