//! The black field below the blossom. It stands there while nobody listens: a click, or Ctrl+Alt+F, opens it, and then it takes what is typed.
//! For a question that wants a yes or a no it holds the two buttons.
//!
//! It is always black, whatever colours are worn, like the answers. It takes the keyboard only when it is clicked or called.

use crate::{
    entry::Entry,
    line::{self, Look},
};
use xenode_glass::{
    Area, Colour, Path, Point, Rect, area, at, colours,
    geometry::even,
    hex,
    look::{self, INK, PAPER},
    paint::{Painter, round},
    rect, rgb, rgba,
    text::{self, Font},
};

/// Around the capsule, for its shadow.
pub const AIR: f64 = 16.0;
/// Words that only say what could stand there.
const QUIET: Colour = rgb(0x9a, 0x9a, 0xa3);
pub const HINT: &str = "Ask or type";
const LETTER: f64 = 13.5;
/// Seconds from one shape to the next.
pub const LONG: f64 = 0.23;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Shape {
    /// It is not there.
    #[default]
    None,
    Rest,
    /// Something is typed.
    Open,
    /// Yes and no.
    Ask,
}

impl Shape {
    fn size(self) -> Option<(f64, f64)> {
        match self {
            Shape::None => None,
            Shape::Rest => Some((168.0, 32.0)),
            Shape::Open => Some((460.0, 40.0)),
            Shape::Ask => Some((172.0, 38.0)),
        }
    }
}

/// What can be pressed in it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Part {
    Microphone,
    Settings,
    Send,
    No,
    Yes,
    Entry,
    /// The black itself.
    Ground,
}

impl Part {
    pub fn hint(self) -> &'static str {
        match self {
            Part::Microphone => "Listen",
            Part::Settings => "Settings",
            Part::Send => "Send",
            _ => "",
        }
    }
}

#[derive(Default)]
pub struct Field {
    pub area: Area,
    pub k: f64,
    pub shape: Shape,
    pub wide: f64,
    pub high: f64,
    /// How much of it is there, 0 to 1.
    pub solid: f64,
    pub hint: String,
    pub entry: Entry,
    /// The keyboard writes here.
    pub focused: bool,
    /// The microphone is on.
    pub hears: bool,
    /// What the mouse is over, and what it has gone down on.
    pub over: Option<Part>,
    pub down: Option<Part>,
    /// Since when it goes over from one shape into another, and between which sizes.
    pub since: Option<f64>,
    from: [f64; 3],
    to: [f64; 3],
    /// How far the text is pushed to the left.
    scroll: i32,
    /// Since when the caret stands still: it blinks from then on.
    pub blink: f64,
    /// Where the choice was begun with the mouse.
    pub drags: bool,
}

/// The parts that are there at the moment, with their places.
pub type Parts = Vec<(Part, Rect)>;

impl Field {
    pub fn new() -> Field {
        Field {
            k: 1.0,
            hint: HINT.into(),
            ..Field::default()
        }
    }

    // ---- where it is

    /// Large enough for its widest shape. What is not painted lets every click through.
    pub fn fit(&mut self, k: f64, pill: Area, top: f64) {
        self.k = k;
        let wide = (460.0 * k + 2.0 * AIR).ceil() as i32;
        let high = (40.0 * k + 2.0 * AIR).ceil() as i32;
        self.area = area(
            even(pill.x as f64 + pill.w as f64 / 2.0 - wide as f64 / 2.0),
            even(top - AIR),
            wide,
            high,
        );
    }

    pub fn capsule(&self) -> Rect {
        rect(
            self.area.w as f64 / 2.0 - self.wide / 2.0,
            AIR,
            self.wide,
            self.high,
        )
    }

    /// Everything in the field goes with its ends.
    pub fn parts(&self) -> Parts {
        let (k, r) = (self.k, self.capsule());
        let side = (r.h - 6.0 * k).min(30.0 * k);
        let middle = r.centre().y;
        let whole = |x: f64, y: f64, w: f64, h: f64| {
            rect(
                even(x) as f64,
                even(y) as f64,
                even(w) as f64,
                even(h) as f64,
            )
        };
        let put = |x: f64, wide: f64| whole(x, middle - side / 2.0, wide, side);
        let mut found = Parts::new();
        let Some((full, _)) = self.shape.size() else {
            return found;
        };
        let grown = self.wide > 0.8 * full * k;
        let open = self.shape == Shape::Open;
        let writes = open && !self.entry.blank();
        if self.shape == Shape::Ask {
            if grown {
                let half = (r.w - 14.0 * k) / 2.0;
                found.push((Part::No, put(r.x + 5.0 * k, half)));
                found.push((Part::Yes, put(r.right() - 5.0 * k - half, half)));
            }
            return found;
        }
        if grown {
            let more = if writes { side + 3.0 * k } else { 0.0 };
            found.push((Part::Microphone, put(r.x + 4.0 * k, side)));
            found.push((Part::Settings, put(r.right() - side - 4.0 * k - more, side)));
            if writes {
                found.push((Part::Send, put(r.right() - side - 4.0 * k, side)));
            }
        }
        if open {
            let x = r.x + side + 12.0 * k;
            let taken = if writes { 2.0 * side } else { side };
            let wide = even(r.right() - x - taken - 14.0 * k).max(10) as f64;
            found.push((
                Part::Entry,
                rect(
                    even(x) as f64,
                    even(r.y + 2.0) as f64,
                    wide,
                    even(r.h - 4.0) as f64,
                ),
            ));
        }
        found
    }

    pub fn part_at(&self, p: Point) -> Option<Part> {
        // What is painted last lies on top
        let inside = |r: &Rect| p.x >= r.x && p.x < r.right() && p.y >= r.y && p.y < r.bottom();
        self.parts()
            .into_iter()
            .rev()
            .find(|(_, r)| inside(r))
            .map(|one| one.0)
            .or_else(|| self.capsule().contains(p).then_some(Part::Ground))
    }

    // ---- its shapes

    /// Go over into this shape. `pill`: how large the pill is that stood there, or comes back.
    pub fn go(&mut self, was: Shape, pill: Rect, now: f64) {
        if was == Shape::None && self.shape != Shape::None {
            (self.wide, self.high, self.solid) = (pill.w.max(60.0 * self.k), pill.h, 0.0);
        }
        self.from = [self.wide, self.high, self.solid];
        self.to = match self.shape.size() {
            Some((wide, high)) => [wide * self.k, high * self.k, 1.0],
            None => [pill.w, pill.h, 0.0],
        };
        self.since = Some(now);
    }

    /// At its end at once.
    pub fn jump(&mut self) {
        [self.wide, self.high, self.solid] = self.to;
        self.since = None;
    }

    /// One step on the way. True when it has arrived.
    pub fn step(&mut self, now: f64) -> bool {
        let Some(since) = self.since else { return true };
        let t = ((now - since) / LONG).clamp(0.0, 1.0);
        let u = 1.0 + (t - 1.0).powi(3);
        let mix = |n: usize| self.from[n] + (self.to[n] - self.from[n]) * u;
        (self.wide, self.high, self.solid) = (mix(0), mix(1), mix(2));
        if self.shape != Shape::None {
            self.solid = (self.solid * 1.6).min(1.0);
        }
        if t >= 1.0 {
            self.since = None;
        }
        t >= 1.0
    }

    pub fn font(&self) -> Font {
        text::face((LETTER + 1.0) * self.k, 430)
    }

    fn look(&self) -> Look {
        Look {
            font: self.font(),
            ink: PAPER,
            // The style of the line wins over the grey that Python sets for it: half of the ink
            quiet: PAPER.solid(128.0 / 255.0),
            chosen: rgb(0x5a, 0x5a, 0x64),
            chosen_ink: PAPER,
            secret: false,
        }
    }

    fn line(&self) -> Option<Rect> {
        let mut parts = self.parts().into_iter();
        parts.find(|one| one.0 == Part::Entry).map(|one| one.1)
    }

    /// Push the text so that the caret can be seen.
    pub fn follow(&mut self) {
        if let Some(r) = self.line() {
            self.scroll = line::follow(r, &self.entry, self.scroll, &self.look());
        }
    }

    /// The byte of what is shown that lies at this place.
    pub fn byte_at(&self, p: Point) -> usize {
        self.line().map_or(0, |r| {
            line::byte_at(r, &self.entry, self.scroll, &self.look(), p.x)
        })
    }

    /// Where the caret is in the window, and how high it is.
    pub fn caret(&self) -> Option<(Point, f64)> {
        Some(line::caret(
            self.line()?,
            &self.entry,
            self.scroll,
            &self.look(),
        ))
    }

    // ---- painting

    pub fn draw(&self, p: &mut Painter, now: f64, blink: f64, set: &str) {
        if self.wide <= 0.0 {
            return;
        }
        let (r, k) = (self.capsule(), self.k);
        look::capsule(p, r, 0.0, self.solid);
        let hot = self.shape == Shape::Rest && self.over.is_some();
        if hot {
            p.rounded(r, r.h / 2.0, rgba(255, 255, 255, 14));
        }
        if self.shape == Shape::Rest && self.solid > 0.5 {
            let font = text::face(LETTER * k, 430);
            p.save();
            p.set_opacity(((self.solid - 0.5) * 2.0).min(1.0));
            p.text(
                at(r.x + 40.0 * k, r.centre().y + font.metrics().cap / 2.0),
                &font.elided(HINT, r.w - 74.0 * k),
                &font,
                if hot { rgb(0xd4, 0xd4, 0xda) } else { QUIET },
            );
            p.restore();
        }
        for (part, place) in self.parts() {
            let hot = self.over == Some(part);
            match part {
                Part::Microphone => self.knob(p, place, "\u{e720}", hot, self.hears),
                Part::Settings => self.knob(p, place, "\u{e713}", hot, false),
                Part::Send => send(p, place, hot),
                Part::No => self.word(
                    p,
                    place,
                    "No",
                    rgba(255, 255, 255, if hot { 46 } else { 28 }),
                ),
                Part::Yes => {
                    let main = hex(colours::get(set).main);
                    self.word(p, place, "Yes", if hot { main.lighter(116) } else { main });
                }
                Part::Entry => self.typed(p, place, now, blink),
                Part::Ground => {}
            }
        }
    }

    fn knob(&self, p: &mut Painter, r: Rect, sign: &str, hot: bool, on: bool) {
        if hot {
            p.disc(r.centre(), r.w / 2.0, r.h / 2.0, rgba(255, 255, 255, 30));
        }
        let ink = rgba(255, 255, 255, if hot || on { 255 } else { 190 });
        centred(p, r, sign, &text::glyphs(r.h * 0.5), ink);
    }

    fn word(&self, p: &mut Painter, r: Rect, word: &str, fill: Colour) {
        p.rounded(r, r.h / 2.0, fill);
        centred(p, r, word, &text::face(LETTER * self.k, 430), PAPER);
    }

    fn typed(&self, p: &mut Painter, r: Rect, now: f64, blink: f64) {
        // The caret blinks as Windows wants it. 0: it does not
        let seen = blink <= 0.0 || ((now - self.blink) / blink).rem_euclid(2.0) < 1.0;
        let caret = self.focused && seen;
        line::draw(
            p,
            r,
            &self.entry,
            self.scroll,
            &self.look(),
            &self.hint,
            caret,
        );
    }
}

/// Words in the middle of a box, where Qt puts them.
pub fn centred(p: &mut Painter, r: Rect, words: &str, font: &Font, ink: Colour) {
    let m = font.reaches(words);
    let x = r.x + (r.w - font.advance(words)) / 2.0;
    p.text(
        at(x, r.y + (r.h - m.height()) / 2.0 + m.ascent),
        words,
        font,
        ink,
    );
}

/// An arrow that points up, on white.
fn send(p: &mut Painter, r: Rect, hot: bool) {
    let c = r.centre();
    p.disc(
        c,
        r.w / 2.0 - 1.0,
        r.h / 2.0 - 1.0,
        rgba(255, 255, 255, if hot { 255 } else { 232 }),
    );
    let k = r.h * 0.17;
    let pen = round(INK, r.h * 0.075);
    let mut way = Path::new();
    way.move_to(at(c.x, c.y + 1.25 * k))
        .line_to(at(c.x, c.y - 1.25 * k));
    p.stroke(&way, &pen);
    let mut tip = Path::new();
    tip.move_to(at(c.x - k, c.y - 0.25 * k))
        .line_to(at(c.x, c.y - 1.25 * k))
        .line_to(at(c.x + k, c.y - 0.25 * k));
    p.stroke(&tip, &pen);
}
