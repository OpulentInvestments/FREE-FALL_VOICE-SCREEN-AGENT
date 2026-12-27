//! What the app answers: words on a black capsule below the blossom, written by its pen. Nothing is spoken.
//!
//! No click lands on it, no picture of the screen shows it, and it goes away by itself once it can be read. A question stays.

use crate::{
    stage::Monitor,
    thing::{Kind, Thing},
};
use xenode_glass::{
    Area, Point, Rect, area, at,
    look::{self, PAPER},
    paint::Painter,
    rect,
    text::{self, Font},
};
use xenode_py::text::Str;

/// That many a second, and never longer than `LONGEST` seconds.
const LETTERS: f64 = 52.0;
const LONGEST: f64 = 1.3;
/// Around the capsule: for its shadow and the pen.
const AIR: i32 = 26;

/// One line without blanks to spare. The two strokes of an address are set a little apart: this typeface makes one of them.
pub fn plain(line: &str) -> String {
    line.squash().replace("//", "/\u{200a}/")
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Spot {
    #[default]
    Top,
    Bottom,
    Pointer,
}

impl Spot {
    pub fn named(name: &str) -> Spot {
        match name {
            "bottom" => Spot::Bottom,
            "pointer" => Spot::Pointer,
            _ => Spot::Top,
        }
    }
}

/// Where an answer appears. `asks`: two buttons will stand below it.
#[derive(Clone, Copy, Debug)]
pub struct There {
    pub screen: Monitor,
    pub pointer: Point,
    pub asks: bool,
}

#[derive(Default)]
pub struct Caption {
    pub area: Area,
    pub visible: bool,
    pub larger: f64,
    pub spot: Spot,
    pub lines: Vec<String>,
    /// What is shown, and what of it did not fit.
    pub text: String,
    pub left: String,
    /// An open question.
    pub waits: String,
    pub size: f64,
    pub many: bool,
    anchor: Option<Point>,
    /// A question, where otherwise the pill or the field stands.
    pub raised: bool,
    since: f64,
    /// Since when it goes away. 0: it stays.
    pub gone: f64,
    /// When it goes away by itself.
    pub dismiss: Option<f64>,
    /// It has to be painted anew all the time.
    pub moving: bool,
}

impl Caption {
    pub fn new() -> Caption {
        Caption {
            larger: 1.0,
            size: 30.0,
            ..Caption::default()
        }
    }

    pub fn tune(&mut self, size: f64, spot: Spot) {
        (self.larger, self.spot) = (size / 15.0, spot);
    }

    // ---- coming and going

    pub fn clear(&mut self, now: f64, reduce: bool) {
        self.dismiss = None;
        self.anchor = None;
        if self.visible && self.gone == 0.0 && !reduce {
            self.gone = now;
            self.moving = true;
        } else {
            self.away();
        }
    }

    pub fn away(&mut self) {
        self.moving = false;
        self.gone = 0.0;
        self.visible = false;
    }

    /// The user speaks again: the answer stays a little, because they may mean it: “make that red”.
    pub fn linger(&mut self, now: f64) {
        if self.visible && self.gone == 0.0 && self.text != self.waits {
            self.dismiss = Some(now + 6.0);
        }
    }

    /// The answer is changed: from now on it is something drawn.
    pub fn taken(&mut self, name: &str) {
        if name == "answer" {
            self.dismiss = None;
            self.away();
        }
    }

    /// The answer as something drawn, when it is short enough for that.
    pub fn lend(&self) -> Option<Thing> {
        if !self.visible || self.gone != 0.0 || self.many || self.lines.len() != 1 {
            return None;
        }
        let r = self
            .capsule()
            .moved(at(self.area.x as f64, self.area.y as f64));
        Some(Thing {
            at: r.centre(),
            text: self.lines[0].clone(),
            whole: self.lines[0].clone(),
            size: self.size,
            ink: PAPER,
            capsule: true,
            ..Thing::new(Kind::Text, "answer")
        })
    }

    // ---- what it shows

    /// A text, or a list of many lines that stays for a minute.
    pub fn present(&mut self, texts: &[&str], many: bool, finished: bool, there: There, now: f64) {
        let There {
            screen,
            pointer,
            asks,
        } = there;
        let texts: Vec<String> = if many {
            texts.to_vec()
        } else {
            texts.iter().flat_map(|one| one.split('\n')).collect()
        }
        .into_iter()
        .filter(|line| !line.bare().is_empty())
        .map(plain)
        .collect();
        if texts.is_empty() {
            return;
        }
        self.dismiss = None;
        let text = texts.join("\n");
        let same = self.visible && self.gone == 0.0 && text == self.text;
        let (work, k) = (screen.work, screen.k());
        let letters = text.size();
        (self.text, self.many, self.gone) = (text, many, 0.0);
        self.left.clear();
        // As large as text in Windows. “Larger captions” makes it larger
        self.size = if many {
            13.5
        } else if letters <= 84 {
            17.0
        } else if letters <= 220 {
            15.5
        } else {
            14.5
        } * k
            * self.larger;
        let (font, line) = (self.font(), self.size * 1.38);
        let most_wide = if many || letters > 220 { 480.0 } else { 440.0 };
        let widest = (work.w as f64 - 120.0).min(most_wide * k * (self.larger * 0.8).max(1.0));
        let most = ((work.h as f64 * 0.72 / line) as usize).max(1);
        self.broken(&texts, &font, widest, most);
        let wide = self
            .lines
            .iter()
            .map(|one| font.advance(one))
            .fold(0.0, f64::max);
        let air = self.air();
        self.area = self.place(
            screen,
            (wide + 2.0 * air.0).ceil() as i32 + 2 * AIR,
            (line * self.lines.len() as f64 + 2.0 * air.1).ceil() as i32 + 2 * AIR,
            pointer,
            asks,
        );
        if !same {
            self.since = now;
        }
        self.visible = true;
        self.moving = true;
        if finished {
            // Until it can be read. The next request clears it anyway
            self.dismiss = Some(
                now + if many {
                    60.0
                } else {
                    (4600 + 66 * letters) as f64 / 1000.0
                },
            );
        }
    }

    /// Cut the texts into lines, and keep what does not fit.
    fn broken(&mut self, texts: &[String], font: &Font, widest: f64, most: usize) {
        self.lines.clear();
        for text in texts {
            let mut one: &str = text;
            while !one.is_empty() && self.lines.len() < most {
                let mut n = one.size();
                if font.advance(one) > widest {
                    let (mut low, mut high) = (1, n);
                    // How many letters fit
                    while low < high {
                        let middle = (low + high).div_ceil(2);
                        if font.advance(one.head(middle as isize)) <= widest {
                            low = middle;
                        } else {
                            high = middle - 1;
                        }
                    }
                    n = match one.head(low as isize + 1).rplace(" ") {
                        Some(blank) if blank > 0 => blank,
                        _ => low,
                    };
                    if self.lines.len() == most - 1 {
                        if !self.many {
                            self.left = one.cut(n as isize, isize::MAX).bare().to_owned();
                        }
                        self.lines
                            .push(format!("{} …", one.head(n as isize).rbare()));
                        break;
                    }
                }
                self.lines.push(one.head(n as isize).rbare().to_owned());
                one = one.cut(n as isize, isize::MAX).lbare();
            }
        }
    }

    fn font(&self) -> Font {
        text::face(self.size, 430)
    }

    /// Between the words and the edge of the capsule.
    fn air(&self) -> (f64, f64) {
        if self.lines.len() == 1 {
            (self.size * 0.74, self.size * 0.36)
        } else {
            (self.size * 1.15, self.size * 0.85)
        }
    }

    /// Where on the screen.
    fn place(&mut self, screen: Monitor, wide: i32, high: i32, pointer: Point, asks: bool) -> Area {
        let (work, k) = (screen.work, screen.k());
        let (x, y) = if self.spot == Spot::Pointer {
            let (x, y) = self.anchor.get_or_insert(pointer).rounded();
            (x + 6 - AIR, y + 26 - AIR)
        } else {
            // The two buttons stand below a question, and nothing between it and the blossom
            self.raised = asks && self.spot == Spot::Top;
            let y = if self.spot == Spot::Bottom {
                work.bottom() - high - 10
            } else {
                work.top() + (if asks { 58.0 } else { 97.0 } * k).round_ties_even() as i32 - AIR
            };
            (work.centre().0 - wide.div_euclid(2), y)
        };
        area(
            (work.left() + 6 - AIR).max(x.min(work.right() - wide - 6 + AIR)),
            (work.top() + 6 - AIR).max(y.min(work.bottom() - high - 6 + AIR)),
            wide,
            high,
        )
    }

    pub fn capsule(&self) -> Rect {
        rect(0.0, 0.0, self.area.w as f64, self.area.h as f64).grown(-AIR as f64)
    }

    // ---- painting

    /// One step while it moves. False when it has gone away.
    pub fn step(&mut self, now: f64, reduce: bool) -> bool {
        if self.gone != 0.0 && now - self.gone > 0.2 {
            self.away();
            return false;
        }
        if self.gone == 0.0 && now - self.since > self.writes(reduce) + 0.3 {
            self.moving = false;
        }
        true
    }

    /// Seconds until all of it is written.
    fn writes(&self, reduce: bool) -> f64 {
        if self.many || reduce {
            0.001
        } else {
            (self.text.size() as f64 / LETTERS).min(LONGEST)
        }
    }

    pub fn draw(&self, p: &mut Painter, now: f64, reduce: bool) {
        if self.lines.is_empty() {
            return;
        }
        if self.gone != 0.0 {
            p.set_opacity((1.0 - (now - self.gone) / 0.2).max(0.0));
        }
        let (came, long) = (now - self.since, self.writes(reduce));
        let u = (came / long).min(1.0);
        let whole: usize = self.lines.iter().map(|one| one.size()).sum();
        let mut letters = (whole as f64 * u).ceil() as isize;
        let (font, (x, y), full) = (self.font(), self.air(), self.capsule());
        let (metrics, line) = (font.metrics(), self.size * 1.38);
        let mut shown: Vec<&str> = Vec::new();
        for one in &self.lines {
            shown.push(one.head(letters.max(0)));
            letters -= one.size() as isize;
            if letters <= 0 {
                break;
            }
        }
        let (single, dot) = (self.lines.len() == 1, self.size * 0.36);
        let wide = if single {
            font.advance(shown[0])
        } else {
            full.w - 2.0 * x
        };
        let rows = if u < 1.0 {
            shown.len()
        } else {
            self.lines.len()
        };
        let mut r = rect(full.x, full.y, wide + 2.0 * x, line * rows as f64 + 2.0 * y);
        let left = r.x + x;
        let writing = came < long + 0.16 && !self.many;
        // How far the pen is on its way out
        let done = (came - long).max(0.0) / 0.16;
        if single && writing {
            // The capsule runs out into the pen
            r.w -= self.size * 0.3 * (1.0 - done);
        }
        let end = if single {
            at(r.right() + self.size * 0.12, r.centre().y)
        } else {
            at(
                left + font.advance(shown[shown.len() - 1]) + dot * 1.3,
                r.y + y + line * (shown.len() as f64 - 0.5),
            )
        };
        look::capsule(p, r, if single { 0.0 } else { self.size * 1.25 }, 1.0);
        if single && writing {
            look::drip(p, r, end, dot * (1.0 - done) + 0.01);
        }
        for (n, one) in shown.iter().enumerate() {
            p.text(
                at(left, r.y + y + line * (n as f64 + 0.5) + metrics.cap / 2.0),
                one,
                &font,
                PAPER,
            );
        }
        if writing {
            look::pen(
                p,
                end,
                if single { dot } else { dot * 0.8 },
                PAPER,
                1.0 - done,
            );
        }
    }
}
