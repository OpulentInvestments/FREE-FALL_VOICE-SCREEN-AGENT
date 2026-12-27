//! The shapes themselves: the pointer, the blossom, frosted glass, capsules, rings and lines as a hand draws them.

use crate::{
    colour::{Colour, WHITE, between, hex, rgb, rgba},
    colours,
    geometry::{Point, Rect, at, rect},
    path::Path,
};
#[cfg(windows)]
use crate::{
    paint::{Brush, Painter, Picture, pen as line, round},
    text::Font,
};
use std::f64::consts::{PI, TAU};

pub use crate::colour::colour;

pub const PETALS: usize = 7;
/// Answers and the pointer: light words on a dark ground, whatever colours are worn.
pub const PAPER: Colour = WHITE;
pub const INK: Colour = rgb(0x17, 0x17, 0x1b);

/// Starts gently and ends gently.
pub fn ease(u: f64) -> f64 {
    let u = u.clamp(0.0, 1.0);
    if u < 0.5 {
        4.0 * u.powi(3)
    } else {
        1.0 - (-2.0 * u + 2.0).powi(3) / 2.0
    }
}

/// Starts at once and ends gently.
pub fn out(u: f64) -> f64 {
    1.0 - (1.0 - u.clamp(0.0, 1.0)).powi(3)
}

/// Seconds the pointer is shown on its way. The click does not wait for it, unless it is slow.
pub fn flight_duration(distance: f64, speed: &str) -> f64 {
    let by = match speed {
        "slow" => 0.2,
        "fast" => 1.8,
        _ => 1.0,
    };
    (distance / 7000.0).clamp(0.08, 0.16) / by
}

pub fn arc_lift(distance: f64) -> f64 {
    (distance * 0.22).min(110.0)
}

// ---- the pointer of the agent: its tip is at 0,0

/// A closed shape through these points with soft corners.
pub fn rounded(points: &[(f64, f64)], radius: f64) -> Path {
    let (mut path, n) = (Path::new(), points.len());
    for (i, now) in points.iter().enumerate() {
        let towards = |other: (f64, f64)| {
            let d = (other.0 - now.0).hypot(other.1 - now.1);
            let k = radius.min(d * 0.45) / d;
            at(now.0 + (other.0 - now.0) * k, now.1 + (other.1 - now.1) * k)
        };
        let (before, after) = (points[(i + n - 1) % n], points[(i + 1) % n]);
        if i == 0 {
            path.move_to(towards(before));
        } else {
            path.line_to(towards(before));
        }
        path.quad_to(at(now.0, now.1), towards(after));
    }
    path.close();
    path
}

const ARROW: [(f64, f64); 4] = [(0.0, 0.0), (103.0, 42.0), (62.0, 62.0), (40.0, 107.0)];

pub fn arrow(size: f64) -> Path {
    let k = size / 107.0;
    rounded(&ARROW.map(|(x, y)| (x * k, y * k)), 13.0 * k)
}

// ---- the blossom

/// What it is doing. From top to bottom: three colours, how solid it is, its arrow, and how strongly it glows.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Look {
    pub top: Colour,
    pub middle: Colour,
    pub bottom: Colour,
    pub solid: f64,
    pub inner: Colour,
    pub glow: f64,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Mood {
    Working,
    Hearing,
    Waiting,
    #[default]
    Listening,
    Asleep,
    Error,
}

impl Mood {
    pub const ALL: [Mood; 6] = [
        Mood::Working,
        Mood::Hearing,
        Mood::Waiting,
        Mood::Listening,
        Mood::Asleep,
        Mood::Error,
    ];

    pub fn name(self) -> &'static str {
        match self {
            Mood::Working => "working",
            Mood::Hearing => "hearing",
            Mood::Waiting => "waiting",
            Mood::Listening => "listening",
            Mood::Asleep => "asleep",
            Mood::Error => "error",
        }
    }

    pub fn named(name: &str) -> Option<Mood> {
        Mood::ALL.into_iter().find(|one| one.name() == name)
    }
}

/// One look of a colour set.
pub fn look(set: &str, mood: Mood) -> Look {
    let one = colours::get(set);
    let made = |all: [Colour; 3], solid, inner, glow| Look {
        top: all[0],
        middle: all[1],
        bottom: all[2],
        solid,
        inner,
        glow,
    };
    let (work, rest) = (one.work.map(hex), one.rest.map(hex));
    match mood {
        Mood::Working => made(work, 0.97, PAPER, 1.0),
        Mood::Hearing => made([rest[0], work[0], work[1]], 0.97, PAPER, 1.0),
        Mood::Waiting => {
            let calm = |n: usize| hex(&between(work[n], rest[n], 0.35).name());
            made([calm(0), calm(1), calm(2)], 0.95, PAPER, 0.85)
        }
        Mood::Listening => made(rest, 0.9, PAPER, 0.5),
        Mood::Asleep => made(
            [
                rgb(0xdd, 0xdd, 0xe1),
                rgb(0xb7, 0xb8, 0xbe),
                rgb(0x8c, 0x8e, 0x96),
            ],
            0.55,
            rgb(0x4c, 0x4d, 0x54),
            0.1,
        ),
        Mood::Error => made(
            [
                rgb(0xff, 0xc6, 0xb3),
                rgb(0xf0, 0x8a, 0x7f),
                rgb(0xc2, 0x3b, 0x50),
            ],
            0.92,
            rgb(0x4a, 0x10, 0x20),
            0.7,
        ),
    }
}

/// Between two looks of a set.
pub fn mixed(a: Mood, b: Mood, share: f64, set: &str) -> Look {
    let (a, b) = (look(set, a), look(set, b));
    let number = |a: f64, b: f64| a + (b - a) * share;
    Look {
        top: between(a.top, b.top, share),
        middle: between(a.middle, b.middle, share),
        bottom: between(a.bottom, b.bottom, share),
        solid: number(a.solid, b.solid),
        inner: between(a.inner, b.inner, share),
        glow: number(a.glow, b.glow),
    }
}

/// The outline: round petals side by side, with narrow notches between them. They breathe a little.
pub fn petals(radius: f64, turn: f64, wobble: f64, now: f64) -> Path {
    let steps = if radius < 70.0 { 12 } else { 28 } * PETALS;
    let centres: Vec<(f64, f64, f64)> = (0..PETALS)
        .map(|n| {
            let n = n as f64;
            let breath = 1.0
                + wobble * (now * 1.9 + n * 1.7).sin()
                + wobble * 0.6 * (now * 1.1 - n * 2.3).sin();
            (
                turn + TAU * n / PETALS as f64 + wobble * 0.8 * (now * 0.9 + n).sin(),
                0.595 * breath,
                0.405 * (1.0 + wobble * 0.5 * (now * 1.5 + n * 2.9).sin()),
            )
        })
        .collect();
    let mut shape = Path::new();
    for i in 0..=steps {
        let a = TAU * i as f64 / steps as f64;
        let mut far = 0.0;
        for (place, away, wide) in &centres {
            let side = away * (a - place).sin();
            if side.abs() < *wide && (a - place).cos() > 0.0 {
                far += (away * (a - place).cos() + (wide * wide - side * side).sqrt()).powi(22);
            }
        }
        // Where two petals meet the notch is soft, not cut
        let r = if far > 0.0 {
            far.powf(1.0 / 22.0).min(1.02)
        } else {
            0.8
        };
        let point = at(a.cos() * r * radius, a.sin() * r * radius);
        if i == 0 {
            shape.move_to(point);
        } else {
            shape.line_to(point);
        }
    }
    shape.close();
    shape
}

/// How a blossom is shown. `before` and `share`: on the way from another look. `level`: how loud the user speaks, 0 to 1.
/// `away`: the pointer that lives in it is out.
#[derive(Clone, Copy, Debug)]
pub struct Bloom<'a> {
    pub mood: Mood,
    pub before: Option<Mood>,
    pub share: f64,
    pub level: f64,
    pub still: bool,
    pub away: bool,
    pub set: &'a str,
}

impl<'a> Bloom<'a> {
    pub fn new(mood: Mood, set: &'a str) -> Bloom<'a> {
        Bloom {
            mood,
            before: None,
            share: 1.0,
            level: 0.0,
            still: false,
            away: false,
            set,
        }
    }
}

#[cfg(windows)]
pub fn blossom(p: &mut Painter, centre: Point, size: f64, now: f64, how: Bloom) {
    let one = colours::get(how.set);
    let main = hex(one.main);
    let Look {
        top,
        middle,
        bottom,
        solid,
        mut inner,
        glow,
    } = mixed(
        how.before.unwrap_or(how.mood),
        how.mood,
        ease(how.share),
        how.set,
    );
    if how.away {
        inner = between(middle, hex(one.deep), 0.5);
    }
    let radius = size / 2.0 * (1.0 + 0.05 * how.level);
    let turn = -PI / 2.0
        + 0.12
        + if how.still {
            0.0
        } else {
            (now * 0.55).sin() * 0.16
        };
    let shape = petals(
        radius,
        turn,
        if how.still {
            0.0
        } else {
            0.012 + 0.03 * how.level
        },
        now,
    );
    p.save();
    p.shift(centre);
    let base = p.opacity();
    // Light around it
    let fine = radius >= 70.0; // a large one shows every step
    let many = if fine { 8 } else { 4 };
    for grow in 1..=many {
        let (grow, many) = (grow as f64, many as f64);
        let shade = middle
            .solid((0.44 / many * (0.25 + glow) * (1.0 - grow / (many * 1.19))).clamp(0.0, 1.0));
        p.stroke(&shape, &round(shade, grow * size * 0.24 / many));
    }
    p.set_opacity(base * solid);
    p.fill(
        &shape,
        Brush::Along(
            at(0.0, -radius),
            at(radius * 0.18, radius),
            vec![(0.0, top), (0.46, middle), (1.0, bottom)],
        ),
    );
    // Deeper towards the lower middle, lighter towards the upper left
    let dark = between(bottom, main, 0.35 * glow).solid(0.85 * (0.35 + glow * 0.65).min(1.0));
    p.fill(
        &shape,
        Brush::Around(
            at(radius * 0.08, radius * 0.42),
            radius * 0.86,
            vec![(0.0, dark), (1.0, dark.solid(0.0))],
        ),
    );
    p.fill(
        &shape,
        Brush::Around(
            at(-radius * 0.34, -radius * 0.52),
            radius * 0.95,
            vec![
                (0.0, rgba(255, 255, 255, 96)),
                (1.0, rgba(255, 255, 255, 0)),
            ],
        ),
    );
    // A soft shade in each notch, so that the petals stand out
    let [r, g, b, _] = main.bytes();
    for n in 0..PETALS {
        let a = turn + TAU * (n as f64 + 0.5) / PETALS as f64;
        p.fill(
            &shape,
            Brush::Around(
                at(a.cos() * radius * 0.82, a.sin() * radius * 0.82),
                radius * 0.34,
                vec![
                    (
                        0.0,
                        rgba(r, g, b, (30.0 + 22.0 * glow).round_ties_even() as u8),
                    ),
                    (1.0, rgba(r, g, b, 0)),
                ],
            ),
        );
    }
    // The bright rim, from inside
    let rim = between(top, WHITE, 0.62);
    p.save();
    p.clip(&shape);
    let edges: &[(f64, f64)] = if fine {
        &[
            (0.34, 0.05),
            (0.29, 0.06),
            (0.24, 0.07),
            (0.20, 0.08),
            (0.16, 0.10),
            (0.125, 0.13),
            (0.09, 0.18),
            (0.06, 0.28),
            (0.035, 0.5),
        ]
    } else {
        &[(0.30, 0.11), (0.20, 0.17), (0.12, 0.26), (0.05, 0.55)]
    };
    for (width, alpha) in edges {
        p.stroke(&shape, &round(rim.solid(*alpha), size * width));
    }
    p.restore();
    // The pointer lives in here
    p.set_opacity(base * (0.55 + solid * 0.5).min(1.0));
    let k = size * 0.33;
    let mark = arrow(k).moved(at(-k * 0.44, -k * 0.46));
    p.stroke(&mark, &round(inner, size * 0.06));
    p.fill(&mark, inner);
    p.restore();
}

/// Black with a white edge and a soft shadow. `turn` in degrees.
#[cfg(windows)]
pub fn pointer(p: &mut Painter, place: Point, size: f64, turn: f64) {
    p.save();
    p.shift(place);
    p.turn(turn);
    let shape = arrow(size);
    for (grow, shade) in [(7.0, 12), (5.0, 18), (3.4, 26)] {
        p.save();
        p.shift(at(0.4, 1.6));
        p.stroke(&shape, &round(rgba(0, 0, 0, shade), grow));
        p.restore();
    }
    p.stroke(&shape, &round(PAPER, size * 0.27));
    p.stroke(&shape, &round(INK, size * 0.11));
    p.fill(&shape, INK);
    p.restore();
}

/// The user's own pointer, where they have left it.
#[cfg(windows)]
pub fn yours(p: &mut Painter, place: Point) {
    const EDGE: [(f64, f64); 7] = [
        (0.0, 0.0),
        (0.0, 16.6),
        (3.9, 13.0),
        (6.7, 19.4),
        (9.4, 18.2),
        (6.7, 11.9),
        (11.9, 11.9),
    ];
    let mut shape = Path::new();
    for (i, (x, y)) in EDGE.into_iter().enumerate() {
        let to = at(x * 1.05, y * 1.05);
        if i == 0 {
            shape.move_to(to);
        } else {
            shape.line_to(to);
        }
    }
    shape.close();
    p.save();
    p.shift(place);
    p.stroke(&shape, &round(rgba(0, 0, 0, 235), 1.8));
    p.fill(&shape, WHITE);
    p.restore();
}

// ---- frosted glass, capsules, rings

/// The light pill below the blossom. `behind`: a tiny picture of what lies under it. Blown up it looks like frosted glass.
#[cfg(windows)]
pub fn frosted(p: &mut Painter, r: Rect, behind: Option<&Picture>) {
    p.save();
    let half = r.h / 2.0;
    for (grow, shade) in [(5.0, 7), (3.4, 10), (1.8, 14)] {
        p.rounded(
            r.adjusted(-grow, -grow + 2.0, grow, grow + 2.0),
            half + grow,
            rgba(24, 24, 34, shade),
        );
    }
    let down = |top, bottom| {
        Brush::Along(
            at(r.x, r.y),
            at(r.x, r.bottom()),
            vec![(0.0, top), (1.0, bottom)],
        )
    };
    match behind {
        Some(picture) => {
            p.save();
            p.clip(&Path::rounded(r, half));
            p.picture(r.grown(4.0), picture);
            p.fill_rect(r, down(rgba(253, 253, 255, 192), rgba(246, 246, 250, 170)));
            p.restore();
        }
        None => p.rounded(
            r,
            half,
            down(rgba(252, 252, 254, 238), rgba(238, 238, 243, 232)),
        ),
    }
    p.outline(
        r.adjusted(0.5, 0.5, -0.5, -0.5),
        half,
        &line(rgba(255, 255, 255, 150), 1.0),
    );
    p.restore();
}

#[cfg(windows)]
pub fn stop_sign(p: &mut Painter, centre: Point, size: f64, hot: bool, set: &str) {
    let ground = if hot {
        rgb(0xb5, 0x30, 0x3f)
    } else {
        hex(colours::get(set).main)
    };
    p.disc(centre, size / 2.0, size / 2.0, ground);
    let k = size * 0.19;
    p.rounded(Rect::around(centre, k, k), k * 0.35, PAPER);
}

/// Where the base line lies, so that capital letters stand in the middle.
#[cfg(windows)]
pub fn base(r: Rect, font: &Font) -> f64 {
    r.centre().y + font.metrics().cap / 2.0
}

/// One line that comes in from the left with a soft edge. `cut`: it is too long, and fades out at the end.
#[cfg(windows)]
#[expect(
    clippy::too_many_arguments,
    reason = "the same as in Python, and only two places call it"
)]
pub fn faded(
    p: &mut Painter,
    r: Rect,
    text: &str,
    font: &Font,
    ink: Colour,
    shown: f64,
    soft: f64,
    cut: bool,
) {
    let width = font.advance(text);
    let end = r.x + (width.min(r.w) + soft) * shown.min(1.0);
    let wide = r.w.max(1.0);
    let mut a = (end - soft - r.x) / wide;
    let mut b = (end - r.x) / wide;
    if cut {
        a = a.min(1.0 - soft / wide);
        b = b.min(1.0);
    }
    let brush = if a >= 1.0 {
        Brush::Plain(ink)
    } else {
        Brush::Along(
            at(r.x, 0.0),
            at(r.x + wide, 0.0),
            vec![
                (a.clamp(0.0, 1.0), ink),
                (b.max(a + 0.001).clamp(0.0, 1.0), ink.solid(0.0)),
            ],
        )
    };
    p.save();
    p.clip_rect(r);
    p.text(at(r.x, base(r, font)), text, font, brush);
    p.restore();
}

/// One line that is too long, from behind: the last words count, and the first ones fade away.
#[cfg(windows)]
pub fn ending(p: &mut Painter, r: Rect, text: &str, font: &Font, ink: Colour, soft: f64) {
    let brush = Brush::Along(
        at(r.x, 0.0),
        at(r.x + soft, 0.0),
        vec![(0.0, ink.solid(0.0)), (1.0, ink)],
    );
    p.save();
    p.clip_rect(r);
    p.text(
        at(r.right() - font.advance(text), base(r, font)),
        text,
        font,
        brush,
    );
    p.restore();
}

/// The black shape behind words. `radius`: 0 for one that is round at its ends.
#[cfg(windows)]
pub fn capsule(p: &mut Painter, r: Rect, radius: f64, alpha: f64) {
    p.save();
    p.set_opacity(p.opacity() * alpha);
    let half = (r.h / 2.0).min(if radius > 0.0 { radius } else { r.h / 2.0 });
    for (grow, shade) in [(8.0, 8), (5.0, 12), (2.6, 18)] {
        p.rounded(
            r.adjusted(-grow, -grow + 3.0, grow, grow + 3.0),
            half + grow,
            rgba(0, 0, 0, shade),
        );
    }
    // A hair of light around it: on a dark app it would be lost
    p.rounded(r.grown(1.0), half + 1.0, rgba(255, 255, 255, 40));
    p.rounded(r, half, INK);
    p.restore();
}

/// The black of a capsule reaches out to the pen, like a drop: broad at the words, narrow at the pen.
#[cfg(windows)]
pub fn drip(p: &mut Painter, r: Rect, to: Point, radius: f64) {
    let (high, black) = (r.h, radius * 1.16);
    let root = r.right() - high / 2.0;
    if to.x <= root {
        return;
    }
    let far = (to.x - r.right()).max(0.0); // beyond the end there is a neck
    let (half, y) = (high / 2.0, to.y);
    let ball = Rect::around(to, black, black);
    let mut path = Path::new();
    path.move_to(at(root, y - half));
    if far < radius * 0.4 {
        path.curve_to(
            at(root + high * 0.22, y - half),
            at(to.x - black * 1.5, y - black * 1.75),
            at(to.x, y - black),
        )
        .arc_to(ball, 90.0, -180.0)
        .curve_to(
            at(to.x - black * 1.5, y + black * 1.75),
            at(root + high * 0.22, y + half),
            at(root, y + half),
        );
    } else {
        let waist = (black * 0.42).max(black * 0.95 - far * 0.16);
        let middle = (r.right() + to.x) / 2.0 - black * 0.35;
        path.curve_to(
            at(r.right() + high * 0.02, y - half),
            at(r.right() - high * 0.02, y - waist * 1.5),
            at(middle, y - waist),
        )
        .quad_to(
            at(to.x - black * 0.75, y - waist),
            at(to.x - black * 0.5, y - black * 0.87),
        )
        .arc_to(ball, 120.0, -240.0)
        .quad_to(at(to.x - black * 0.75, y + waist), at(middle, y + waist))
        .curve_to(
            at(r.right() - high * 0.02, y + waist * 1.5),
            at(r.right() + high * 0.02, y + half),
            at(root, y + half),
        );
    }
    path.close();
    p.fill(&path, INK);
}

/// The dot that writes.
#[cfg(windows)]
pub fn pen(p: &mut Painter, place: Point, radius: f64, ink: Colour, share: f64) {
    p.disc(place, radius * share, radius * share, ink);
}

/// A ring that fills.
#[cfg(windows)]
pub fn ring(p: &mut Painter, centre: Point, size: f64, share: f64, width: f64) {
    p.circle(centre, size / 2.0, &line(rgba(255, 255, 255, 62), width));
    let sweep = -360.0 * share.clamp(0.0, 1.0);
    if sweep < -1.0 / 32.0 {
        let mut path = Path::new();
        path.move_to(at(centre.x, centre.y - size / 2.0)).arc_to(
            Rect::around(centre, size / 2.0, size / 2.0),
            90.0,
            sweep,
        );
        p.stroke(&path, &round(PAPER, width));
    }
}

/// Dashes around something that changes its size: four dark, four light, once around with the clock.
#[cfg(windows)]
pub fn marquee(p: &mut Painter, r: Rect, now: f64) {
    let (left, top) = (r.x.floor(), r.y.floor());
    let (wide, high) = (r.right().floor() - left, r.bottom().floor() - top);
    if wide < 1.0 || high < 1.0 {
        return;
    }
    let shift = (now * 12.0).rem_euclid(8.0).round() as i32;
    let mut place = 0;
    // Where a side begins, where it goes, and how long it is
    for (x, y, dx, dy, long) in [
        (left, top, 1.0, 0.0, wide),
        (left + wide, top, 0.0, 1.0, high),
        (left + wide, top + high, -1.0, 0.0, wide),
        (left, top + high, 0.0, -1.0, high),
    ] {
        let mut n = 0;
        while n < long as i32 {
            let step = (place + n + shift).rem_euclid(8);
            let many = (4 - step % 4).min(long as i32 - n);
            let (a, b) = (n as f64, (n + many - 1) as f64);
            let ink = if step < 4 {
                rgb(0x10, 0x12, 0x14)
            } else {
                WHITE
            };
            p.fill_rect(
                rect(
                    (x + dx * a).min(x + dx * b),
                    (y + dy * a).min(y + dy * b),
                    dx.abs() * (b - a) + 1.0,
                    dy.abs() * (b - a) + 1.0,
                ),
                ink,
            );
            n += many;
        }
        place += long as i32;
    }
}

// ---- hand-drawn lines

/// A line through these points as a hand draws it.
pub fn smooth(points: &[Point]) -> Path {
    let mut path = Path::new();
    let Some(first) = points.first() else {
        return path;
    };
    path.move_to(*first);
    if points.len() == 2 {
        path.line_to(points[1]);
        return path;
    }
    let last = points.len() - 1;
    for i in 0..last {
        let (a, b) = (points[i.saturating_sub(1)], points[i]);
        let (c, d) = (points[i + 1], points[(i + 2).min(last)]);
        // A sharp corner stays one: a star, the hands of a clock
        path.curve_to(
            b + (c - a) * (1.0 / 6.0) * bend(a, b, c),
            c - (d - b) * (1.0 / 6.0) * bend(b, c, d),
            c,
        );
    }
    path
}

/// 1 where a line goes on softly, 0 at a corner.
fn bend(a: Point, b: Point, c: Point) -> f64 {
    let (u, v) = (b - a, c - b);
    let lengths = u.length() * v.length();
    if lengths < 1e-6 {
        return 0.0;
    }
    (((u.x * v.x + u.y * v.y) / lengths + 0.15) / 0.7).clamp(0.0, 1.0)
}

/// The first piece of a line, and where it ends.
pub fn part(path: &Path, share: f64) -> (Path, Point) {
    let share = share.clamp(0.0, 1.0);
    let long = path.length();
    if share >= 1.0 {
        let end = if long > 0.0 {
            path.point(1.0)
        } else {
            path.current()
        };
        return (path.clone(), end);
    }
    let steps = ((long * share / 3.0) as usize).max(2);
    let points = path.points((0..=steps).map(|i| share * i as f64 / steps as f64));
    let mut line = Path::new();
    for (i, point) in points.into_iter().enumerate() {
        if i == 0 {
            line.move_to(point);
        } else {
            line.line_to(point);
        }
    }
    let end = line.current();
    (line, end)
}

/// The head of a drawn arrow.
pub fn head(tip: Point, back: Point, size: f64) -> Path {
    let a = (tip.y - back.y).atan2(tip.x - back.x);
    let side = |turn: f64| tip - at((a + turn).cos() * size, (a + turn).sin() * size);
    let mut path = Path::new();
    path.move_to(side(-0.5)).line_to(tip).line_to(side(0.5));
    path
}
