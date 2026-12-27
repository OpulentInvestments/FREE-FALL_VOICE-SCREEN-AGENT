//! The blossom at the top of the screen with its pill: what the app is doing right now, in a word or two. It is all that there is of it.

use crate::stage::Monitor;
use xenode_glass::{
    Area, Point, Rect, area, at,
    geometry::even,
    look::{self, Bloom, INK, Mood},
    paint::{Painter, Picture},
    rect, rgba,
    text::{self, Font},
};
use xenode_py::text::Str;

/// Seconds from one look to the next.
pub const CHANGE: f64 = 0.28;
/// Seconds in which new words come in.
pub const WIPE: f64 = 0.34;

const WIDE: f64 = 460.0;
const HIGH: f64 = 120.0;
// Sizes as in Windows itself, for a screen of 1080 lines: the blossom and its middle, the pill, its words, its button, the space between them
pub const FLOWER: f64 = 50.0;
pub const MIDDLE: f64 = 30.0;
pub const TOP: f64 = 52.0;
pub const TALL: f64 = 28.0;
const LETTER: f64 = 13.0;
pub const KNOB: f64 = 17.0;
const LEFT: f64 = 12.0;
const GAP: f64 = 8.0;
const RIGHT: f64 = 6.0;
const MOST: f64 = 230.0;

pub struct Pill {
    /// Where its window is.
    pub area: Area,
    pub k: f64,
    pub words: String,
    old: String,
    told: f64,
    pub mood: Mood,
    before: Option<Mood>,
    since: f64,
    pub wide: f64,
    pub aim: f64,
    /// How loud the user speaks.
    level: f64,
    heard: f64,
    /// What lies under the pill, tiny: for the frosted glass.
    pub behind: Option<Picture>,
    pub seen: f64,
    /// Keys that are held down.
    held: String,
    /// It steps aside for a click.
    pub beside: bool,
    /// Put away by the user.
    pub away: bool,
    /// A film fills the screen.
    pub full: bool,
}

/// What else decides how the pill looks.
#[derive(Clone, Copy, Debug)]
pub struct Around<'a> {
    pub set: &'a str,
    pub reduce: bool,
    /// How much of the field is there, 0 to 1. None when its window is not shown.
    pub field: Option<f64>,
    /// The field has a shape, and has finished to go over into it.
    pub covered: bool,
    /// The round button has a window of its own at the moment.
    pub button: bool,
    /// Nobody listens and nothing is done.
    pub resting: bool,
    /// The pointer is not in the blossom.
    pub out: bool,
}

impl Default for Pill {
    fn default() -> Pill {
        Pill {
            area: Area::default(),
            k: 1.0,
            words: "Listening".into(),
            old: String::new(),
            told: 0.0,
            mood: Mood::Listening,
            before: None,
            since: 0.0,
            wide: 0.0,
            aim: 0.0,
            level: 0.0,
            heard: 0.0,
            behind: None,
            seen: 0.0,
            held: String::new(),
            beside: false,
            away: false,
            full: false,
        }
    }
}

impl Pill {
    // ---- what it says

    /// New words, and the look that goes with them.
    pub fn say(&mut self, words: &str, mood: Option<Mood>, now: f64) {
        let mut words = words.squash();
        if !self.held.is_empty() && mood != Some(Mood::Error) {
            words = format!("{} · {words}", self.held);
        }
        if words != self.words {
            // While somebody speaks the words grow at the end: what stands there already does not come in anew
            let same = (self.words.size() as isize - 6).max(4);
            let grows = words.starts_with(self.words.head(same)) && mood == Some(Mood::Hearing);
            self.old = if grows {
                String::new()
            } else {
                std::mem::take(&mut self.words)
            };
            self.words = words;
            self.told = now - if grows { WIPE } else { 0.0 };
            self.measure();
        }
        if let Some(mood) = mood
            && mood != self.mood
        {
            self.before = Some(self.mood);
            (self.mood, self.since) = (mood, now);
        }
    }

    /// How loud it is at the microphone, 0 to 1.
    pub fn loud(&mut self, level: f64) {
        self.heard = self.heard.max(level.min(1.0));
    }

    /// Keys that are held down, "" when none are.
    pub fn sign(&mut self, keys: &str, now: f64) {
        let mut words = self.words.clone();
        if !self.held.is_empty() {
            words = words.without_start(&format!("{} · ", self.held)).to_owned();
        }
        self.held = keys.to_owned();
        self.say(&words, Some(self.mood), now);
    }

    // ---- where it is

    pub fn scale(&mut self, screen: Monitor) {
        self.k = screen.k();
        (self.area.w, self.area.h) = (even(WIDE * self.k), even(HIGH * self.k));
        self.measure();
        self.wide = self.aim;
    }

    pub fn place(&mut self, screen: Monitor) {
        self.scale(screen);
        let g = screen.work;
        self.area.x = g.centre().0 - self.area.w / 2;
        self.area.y = g.top() + even(3.0 * self.k);
        self.behind = None;
    }

    /// The middle of the blossom on the screen: the pointer lives there.
    pub fn centre(&self) -> Point {
        at(
            self.area.x as f64 + self.area.w as f64 / 2.0,
            self.area.y as f64 + MIDDLE * self.k,
        )
    }

    /// What the blossom and the pill cover on the screen. `field`: the field that stands instead of the pill.
    pub fn cover(&self, field: Option<Rect>) -> Rect {
        let corner = at(self.area.x as f64, self.area.y as f64);
        let r = field.unwrap_or_else(|| self.pill().moved(corner));
        r.united(rect(
            self.centre().x - 34.0 * self.k,
            corner.y,
            68.0 * self.k,
            TOP * self.k,
        ))
    }

    fn font(&self) -> Font {
        text::face(LETTER * self.k, 580)
    }

    pub fn measure(&mut self) {
        self.aim = self.font().advance(&self.words).min(MOST * self.k);
    }

    /// The pill in its window, as wide as it is at the moment.
    pub fn pill(&self) -> Rect {
        let k = self.k;
        let wide = self.wide + (LEFT + GAP + KNOB + RIGHT) * k;
        rect(
            self.area.w as f64 / 2.0 - wide / 2.0,
            TOP * k,
            wide,
            TALL * k,
        )
    }

    /// The middle of the button in the pill.
    fn knob(&self, r: Rect) -> Point {
        at(r.right() - (RIGHT + KNOB / 2.0) * self.k, r.centre().y)
    }

    /// The button goes with the end of the pill.
    pub fn button(&self) -> Area {
        let (middle, side) = (self.knob(self.pill()), even((KNOB + 6.0) * self.k));
        let half = side as f64 / 2.0;
        area(
            even(self.area.x as f64 + middle.x - half),
            even(self.area.y as f64 + middle.y - half),
            side,
            side,
        )
    }

    // ---- moving

    /// The part that lies under the glass, on the screen.
    pub fn below(&self) -> Area {
        self.pill()
            .whole()
            .adjusted(-6, -6, 6, 6)
            .moved(self.area.x, self.area.y)
    }

    /// Whether it is time to look at the colours under it again.
    pub fn looks_again(&mut self, now: f64) -> bool {
        let wait = if self.mood != Mood::Asleep { 0.45 } else { 3.0 };
        let due = now - self.seen > wait;
        if due {
            self.seen = now;
        }
        due
    }

    /// One step. Gives whether the pill has another width now, the part that has to be painted, and the seconds until the next step.
    pub fn step(&mut self, now: f64, resting: bool) -> (bool, Area, f64) {
        self.level += (self.heard - self.level) * if self.heard > self.level { 0.5 } else { 0.16 };
        self.heard *= 0.72;
        let mut moved = false;
        if (self.aim - self.wide).abs() > 0.4 {
            self.wide += (self.aim - self.wide) * 0.26;
            moved = true;
        } else if self.wide != self.aim {
            self.wide = self.aim;
            moved = true;
        }
        let busy = now - self.since < CHANGE
            || now - self.told < WIPE + 0.1
            || self.wide != self.aim
            || self.level > 0.04;
        // A sleeping blossom hardly moves, and costs nothing
        let wait = if busy {
            0.016
        } else if self.mood == Mood::Asleep {
            0.2
        } else if resting {
            0.12
        } else if matches!(self.mood, Mood::Working | Mood::Hearing) {
            0.04
        } else {
            0.066
        };
        let (w, k) = (self.area.w as f64, self.k);
        let part = if busy {
            area(0, 0, self.area.w, self.area.h)
        } else {
            rect(w / 2.0 - 44.0 * k, 0.0, 88.0 * k, 64.0 * k).whole()
        };
        (moved, part, wait)
    }

    // ---- painting

    pub fn draw(&self, p: &mut Painter, now: f64, how: &Around) {
        let (k, r) = (self.k, self.pill());
        let glow = 1.0
            + if self.mood == Mood::Working {
                0.03 * (now * 3.2).sin()
            } else {
                0.0
            };
        let shown = 1.0 - how.field.map_or(0.0, |solid| solid.min(1.0));
        if shown > 0.02 && !how.covered {
            p.save();
            p.set_opacity(shown);
            self.draw_pill(p, now, k, r, how);
            p.restore();
        }
        look::blossom(
            p,
            at(self.area.w as f64 / 2.0, MIDDLE * k),
            FLOWER * k * glow,
            now,
            Bloom {
                before: self.before,
                share: ((now - self.since) / CHANGE).min(1.0),
                level: self.level,
                still: how.reduce,
                away: how.out,
                ..Bloom::new(
                    if how.resting {
                        Mood::Listening
                    } else {
                        self.mood
                    },
                    how.set,
                )
            },
        );
    }

    fn draw_pill(&self, p: &mut Painter, now: f64, k: f64, r: Rect, how: &Around) {
        look::frosted(p, r, self.behind.as_ref());
        let room = rect(r.x + LEFT * k, r.y, self.wide.max(1.0), r.h);
        let (font, came) = (self.font(), now - self.told);
        if !self.old.is_empty() && came < 0.13 {
            p.save();
            p.set_opacity(1.0 - came / 0.13);
            look::faded(p, room, &self.old, &font, INK_PILL, 1.0, 30.0 * k, true);
            p.restore();
        }
        let full = font.advance(&self.words);
        if self.mood == Mood::Hearing && full > self.aim + 1.0 {
            look::ending(p, room, &self.words, &font, INK_PILL, 26.0 * k); // what is being said right now
        } else {
            let late = if self.old.is_empty() { 0.0 } else { 0.08 };
            look::faded(
                p,
                room,
                &self.words,
                &font,
                INK_PILL,
                look::out((came - late).max(0.0) / WIPE),
                34.0 * k,
                full > self.aim + 1.0,
            );
        }
        if !how.button {
            look::stop_sign(p, self.knob(r), KNOB * k, false, how.set);
        }
    }

    /// The round button in its own window.
    pub fn draw_button(&self, p: &mut Painter, side: i32, hot: bool, set: &str) {
        let side = side as f64;
        // So much colour that a click counts everywhere on it, and so little that nobody sees it
        p.fill_rect(rect(0.0, 0.0, side, side), rgba(0, 0, 0, 1));
        look::stop_sign(p, at(side / 2.0, side / 2.0), KNOB * self.k, hot, set);
    }

    /// What can be clicked besides that button: the blossom and the words. It cannot be seen.
    pub fn draw_catch(&self, p: &mut Painter, pill: bool) {
        let (k, clear) = (self.k, rgba(0, 0, 0, 1));
        let half = FLOWER * k / 2.0;
        p.disc(at(self.area.w as f64 / 2.0, MIDDLE * k), half, half, clear);
        if pill {
            p.fill_rect(
                self.pill()
                    .adjusted(0.0, 0.0, -(RIGHT + KNOB + GAP / 2.0) * k, 0.0),
                clear,
            );
        }
    }
}

const INK_PILL: xenode_glass::Colour = INK;
