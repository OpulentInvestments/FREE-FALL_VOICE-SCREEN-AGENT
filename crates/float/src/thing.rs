//! Something that is drawn: words, a line, an arrow, a circle, a box. And the way of the pointer to it.

use crate::stage::Monitor;
use xenode_glass::{
    Colour, Path, Point, Rect, at, between,
    look::{self, PAPER, ease},
    paint::{Painter, reach, round},
    rect,
    text::{self, Font},
};
use xenode_py::{re, text::Str};

/// That many a second.
const LETTERS: f64 = 38.0;

/// The way of the pointer: a light arc.
#[derive(Clone, Copy, Debug)]
pub struct Flight {
    pub start: Point,
    pub end: Point,
    pub since: f64,
    pub long: f64,
    control: Point,
}

impl Flight {
    pub fn new(start: Point, end: Point, now: f64, speed: &str) -> Flight {
        let d = end - start;
        let far = d.length().max(0.001);
        let mut normal = at(-d.y / far, d.x / far);
        if d.x > 0.0 || d.x == 0.0 && d.y < 0.0 {
            normal = normal * -1.0;
        }
        Flight {
            start,
            end,
            since: now,
            long: look::flight_duration(far, speed),
            control: (start + end) * 0.5 + normal * look::arc_lift(far),
        }
    }

    pub fn at(&self, now: f64) -> Point {
        let e = ease((now - self.since) / self.long);
        self.start * (1.0 - e).powi(2) + self.control * (2.0 * e * (1.0 - e)) + self.end * e.powi(2)
    }
}

/// A text with its lines broken so that none is wider than that. The lines of one point stand below each other.
pub fn wrapped(text: &str, font: &Font, wide: f64) -> String {
    let mut out: Vec<String> = Vec::new();
    let blank = font.advance(" ").max(1.0);
    for line in text.split('\n') {
        if font.advance(line) <= wide {
            out.push(line.to_owned());
            continue;
        }
        // A point of a list
        let head = re!(r"\s*(?:[-•*–]|\d{1,3}[.)])\s+").matches(line);
        let (mut now, room, rest) = match &head {
            Some(head) => (
                head[0].rbare().to_owned(),
                " ".repeat((font.advance(&head[0]) / blank).round_ties_even() as usize),
                &line[head.end()..],
            ),
            None => (String::new(), String::new(), line),
        };
        for word in rest.words() {
            let mut longer = if now.bare().is_empty() {
                format!("{now}{word}")
            } else {
                format!("{now} {word}")
            };
            if !now.bare().is_empty() && font.advance(&longer) > wide {
                out.push(now);
                longer = format!("{room}{word}");
            }
            // An address without a single space
            while font.advance(&longer) > wide && longer.size() > 8 {
                let cut =
                    ((longer.size() as f64 * wide / font.advance(&longer)) as isize - 1).max(4);
                out.push(longer.head(cut).to_owned());
                longer = format!("{room}{}", longer.cut(cut, isize::MAX));
            }
            now = longer;
        }
        out.push(now);
    }
    out.join("\n")
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Text,
    Line,
    Arrow,
    Circle,
    Box,
}

impl Kind {
    pub fn named(name: &str) -> Kind {
        match name {
            "text" => Kind::Text,
            "line" => Kind::Line,
            "arrow" => Kind::Arrow,
            "circle" => Kind::Circle,
            _ => Kind::Box,
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            Kind::Text => "text",
            Kind::Line => "line",
            Kind::Arrow => "arrow",
            Kind::Circle => "circle",
            Kind::Box => "box",
        }
    }
}

#[derive(Clone, Debug)]
pub struct Thing {
    pub kind: Kind,
    pub name: String,
    pub at: Point,
    pub points: Vec<Point>,
    pub text: String,
    /// As it was given, before its lines were broken.
    pub whole: String,
    pub size: f64,
    pub ink: Colour,
    pub width: f64,
    pub filled: bool,
    pub capsule: bool,
    pub radius: f64,
    pub wide: f64,
    pub high: f64,
    pub bold: bool,
    pub italic: bool,
    pub font: String,
    /// When it was begun. 0: it is there already.
    pub since: f64,
    pub long: f64,
    /// What stood there before, and how many letters of it stay.
    pub old: Option<Box<Thing>>,
    pub kept: usize,
    /// Since when it fades away.
    pub gone: f64,
}

impl Thing {
    pub fn new(kind: Kind, name: &str) -> Thing {
        Thing {
            kind,
            name: name.to_owned(),
            at: Point::default(),
            points: Vec::new(),
            text: String::new(),
            whole: String::new(),
            size: 30.0,
            ink: PAPER,
            width: 3.0,
            filled: false,
            capsule: false,
            radius: 0.0,
            wide: 0.0,
            high: 0.0,
            bold: false,
            italic: false,
            font: String::new(),
            since: 0.0,
            long: 0.0,
            old: None,
            kept: 0,
            gone: 0.0,
        }
    }

    /// Break the lines of a long text. When it is too high it gets broader first, and then smaller, until all of it can be seen.
    /// `wide`, `high`: the room there is.
    pub fn fit(&mut self, wide: f64, high: f64) {
        loop {
            for letters in [34.0, 46.0, 62.0] {
                self.text = wrapped(
                    &self.whole,
                    &self.face(self.size),
                    (wide - 1.6 * self.size).min(letters * self.size),
                );
                if self.bounds(self.size).h <= high {
                    return;
                }
            }
            if self.size <= 12.0 {
                return;
            }
            self.size = (self.size * 0.93).max(12.0);
        }
    }

    /// All of it stays on the screen.
    pub fn keep_on(&mut self, screen: Monitor) {
        let g = screen.area.fine().grown(-6.0);
        self.fit(g.w * 0.94, g.h * 0.84);
        let r = self.bounds(self.size);
        self.at += at(
            (g.x - r.x).max(0.0) - (r.right() - g.right()).max(0.0),
            (g.y - r.y).max(0.0) - (r.bottom() - g.bottom()).max(0.0),
        );
    }

    fn face(&self, size: f64) -> Font {
        text::face(size, if self.bold { 700 } else { 430 }).styled(self.italic, &self.font)
    }

    // ---- words

    fn first_letters(&self, letters: usize) -> Vec<&str> {
        self.text.head(letters as isize).split('\n').collect()
    }

    /// (width, height, height of a line) of the words.
    fn block(&self, size: f64) -> (f64, f64, f64) {
        let font = self.face(size);
        let lines: Vec<&str> = self.text.split('\n').collect();
        let apart = size
            * if lines.len() == 1 || self.capsule {
                1.32
            } else {
                1.55
            };
        let wide = lines
            .iter()
            .map(|one| font.advance(one))
            .fold(0.0, f64::max);
        (wide, lines.len() as f64 * apart, apart)
    }

    /// What the finished words cover, with their capsule.
    pub fn bounds(&self, size: f64) -> Rect {
        let (wide, high, _) = self.block(size);
        let air = if self.capsule {
            (size * 0.74, size * 0.36)
        } else {
            (size * 0.1, 0.0)
        };
        rect(
            self.at.x - wide / 2.0 - air.0,
            self.at.y - high / 2.0 - air.1,
            wide + 2.0 * air.0,
            high + 2.0 * air.1,
        )
    }

    // ---- shapes

    pub fn path(&self) -> Path {
        match self.kind {
            Kind::Line | Kind::Arrow => look::smooth(&self.points),
            Kind::Circle => {
                let mut path = Path::new();
                path.move_to(at(self.at.x, self.at.y - self.radius)).arc_to(
                    Rect::around(self.at, self.radius, self.radius),
                    90.0,
                    -360.0,
                );
                path
            }
            _ => Path::rounded(Rect::around(self.at, self.wide / 2.0, self.high / 2.0), 3.0),
        }
    }

    /// Everything that may be painted for it.
    pub fn area(&self) -> Rect {
        if self.kind == Kind::Text {
            let mut r = self.bounds(self.size);
            let mut most = self.size;
            if let Some(old) = &self.old {
                r = r.united(old.bounds(old.size));
                most = most.max(old.size);
            }
            let grow = most * 0.9 + 34.0;
            return r.adjusted(-grow, -grow, grow + self.size, grow);
        }
        let wide = self.width
            + if self.kind == Kind::Arrow {
                self.width * 8.0
            } else {
                0.0
            };
        let r = reach(&self.path(), wide).grown(10.0);
        self.old.as_ref().map_or(r, |old| r.united(old.area()))
    }

    /// Where the pen begins.
    pub fn first(&self) -> Point {
        if self.kind == Kind::Text {
            let (wide, high, line) = self.block(self.size);
            let before = self.text.head(self.kept as isize);
            let last = before.rsplit('\n').next().unwrap_or("");
            let edge = self.face(self.size).advance(last);
            return at(
                self.at.x - wide / 2.0 + edge,
                self.at.y - high / 2.0 + line * (before.matches('\n').count() as f64 + 0.5),
            );
        }
        self.points.first().copied().unwrap_or_else(|| {
            let up = if self.radius != 0.0 {
                self.radius
            } else {
                self.high / 2.0
            };
            at(self.at.x, self.at.y - up)
        })
    }

    /// `haste`: many things at once are drawn faster.
    pub fn begin(&mut self, now: f64, haste: f64) {
        self.since = now;
        self.long = if self.kind == Kind::Text {
            match self.text.size() - self.kept {
                0 => 0.32,
                letters => (letters as f64 / LETTERS).clamp(0.12, 1.6) / haste,
            }
        } else {
            (self.path().length() / 1700.0).clamp(0.09, 0.8) / haste
        };
    }

    pub fn share(&self, now: f64) -> f64 {
        if self.since == 0.0 {
            1.0
        } else {
            ((now - self.since) / self.long.max(0.001)).clamp(0.0, 1.0)
        }
    }

    /// What changes without being written anew: another colour, size or place.
    pub fn same(&mut self, other: Thing) {
        self.kept = 0;
        if self.kind == Kind::Text && other.kind == Kind::Text {
            self.kept = self
                .text
                .chars()
                .zip(other.text.chars())
                .take_while(|(a, b)| a == b)
                .count();
        }
        self.old = Some(Box::new(other));
    }

    /// Draw it as far as it is. Where the pen is now, or None when it is done.
    pub fn draw(&self, p: &mut Painter, now: f64) -> Option<Point> {
        let u = self.share(now);
        p.save();
        if self.gone != 0.0 {
            p.set_opacity((1.0 - (now - self.gone) / 0.22).max(0.0));
        }
        let end = if self.kind == Kind::Text {
            self.words(p, u, now)
        } else {
            self.shape(p, u)
        };
        p.restore();
        end
    }

    fn words(&self, p: &mut Painter, u: f64, now: f64) -> Option<Point> {
        let old = self.old.as_deref().filter(|old| old.kind == Kind::Text);
        let change = if old.is_some() && self.since != 0.0 {
            ease(((now - self.since) / 0.34).min(1.0))
        } else {
            1.0
        };
        let (size, ink, place) = old.map_or((self.size, self.ink, self.at), |old| {
            (
                old.size + (self.size - old.size) * change,
                between(old.ink, self.ink, (change * 3.0).min(1.0)),
                old.at + (self.at - old.at) * change,
            )
        });
        let grows = old.is_some_and(|old| (old.size - self.size).abs() > 0.5);
        let all = self.text.size();
        let writes = self.kept < all;
        let letters = if writes {
            self.kept + ((all - self.kept) as f64 * u).ceil() as usize
        } else {
            all
        };
        let font = self.face(size);
        let cap = font.metrics().cap;
        let (full, high, line) = self.block(size);
        let shown = self.first_letters(letters);
        let (left, top) = (place.x - full / 2.0, place.y - high / 2.0);
        let mut dot = size * if self.capsule { 0.36 } else { 0.4 };
        let mut end = at(
            left + font.advance(shown[shown.len() - 1]) + dot * 1.45,
            top + line * (shown.len() as f64 - 0.5),
        );
        let writing = u < 1.0;
        let half_turn = (std::f64::consts::PI * u).sin();
        if self.capsule {
            let wide = shown
                .iter()
                .map(|one| font.advance(one))
                .fold(0.0, f64::max);
            let mut r = rect(
                left - size * 0.74,
                top - size * 0.36,
                wide + size * 1.48,
                line * shown.len() as f64 + size * 0.72,
            );
            if writing && writes && shown.len() == 1 {
                r.w -= size * 0.3;
                end = at(r.right() + size * 0.12, end.y);
            } else if writing {
                // Only its colour changes: the pen touches it from outside
                end = at(
                    r.right() + size * 0.34 * half_turn,
                    if shown.len() > 1 { end.y } else { r.centre().y },
                );
                dot = size * 0.27;
            }
            look::capsule(p, r, size * 1.02, 1.0);
            if writing && !grows {
                look::drip(p, r, end, dot);
            }
        }
        for (n, one) in shown.iter().enumerate() {
            p.text(
                at(left, top + line * (n as f64 + 0.5) + cap / 2.0),
                one,
                &font,
                ink,
            );
        }
        if grows && change < 1.0 {
            let wide = full + size * if self.capsule { 1.48 } else { 0.2 };
            let tall = high + size * if self.capsule { 0.72 } else { 0.0 };
            let (across, down) = (size * 0.72 + 8.0, size * 0.5 + 6.0);
            look::marquee(
                p,
                Rect::around(place, wide / 2.0 + across, tall / 2.0 + down),
                now,
            );
        }
        if !writing || grows && !writes {
            return None;
        }
        // A changed colour is only touched with the pen, new words are written with it
        let share = if writes {
            1.0
        } else if self.capsule {
            0.34
        } else {
            0.35 + 0.5 * half_turn
        };
        look::pen(p, end, dot, ink, share);
        Some(end)
    }

    fn shape(&self, p: &mut Painter, u: f64) -> Option<Point> {
        let (path, pen) = (self.path(), round(self.ink, self.width));
        if let Some(old) = self.old.as_ref().filter(|_| u < 1.0) {
            // The one before makes room
            p.save();
            p.set_opacity(p.opacity() * (1.0 - u));
            old.shape(p, 1.0);
            p.restore();
        }
        if self.filled {
            p.fill(&path, self.ink.solid(self.ink.alpha() * ease(u)));
            return (u < 1.0).then(|| self.first());
        }
        let (line, end) = look::part(&path, ease(u));
        p.stroke(&line, &pen);
        if self.kind == Kind::Arrow && u > 0.82 && self.points.len() > 1 {
            let back = path.point((1.0 - 14.0 / path.length().max(15.0)).max(0.0));
            let tip = self.points[self.points.len() - 1];
            p.stroke(&look::head(tip, back, self.width * 3.6 + 5.0), &pen);
        }
        (u < 1.0).then_some(end)
    }

    /// Where the pointer waits after it has drawn something.
    pub fn rest(&self) -> Point {
        if self.kind == Kind::Text {
            let r = self.bounds(self.size);
            return at(r.right() + 6.0, r.bottom() + 2.0);
        }
        self.path().current() + at(5.0, 5.0)
    }
}
