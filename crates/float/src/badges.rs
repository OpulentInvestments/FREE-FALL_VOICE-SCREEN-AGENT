//! What lies over a screen so that everything on it can be reached by voice: numbers beside the controls, or a grid.
//!
//! No click lands on it and no picture of the screen shows it. All places here are pixels of the screen, whatever its scaling is.

use crate::{Float, stage::Piece};
use xenode_glass::{
    Colour, at,
    colour::hex,
    paint::{Painter, pen},
    rect,
    text::{Font, Hinting, bold},
};
use xenode_mind::{rows::Rect, window::Area};
use xenode_py::Str;

/// The field after these digits: 1 to 9 like on a phone, one inside the other.
pub fn cell(area: Area, path: &str) -> Area {
    let [mut l, mut t, mut r, mut b] = area;
    for digit in path.bytes() {
        let n = (digit as i32 - '1' as i32).clamp(0, 8);
        let (row, column) = (n / 3, n % 3);
        let (wide, high) = (r - l, b - t);
        (l, r) = (
            l + (wide * column).div_euclid(3),
            l + (wide * (column + 1)).div_euclid(3),
        );
        (t, b) = (
            t + (high * row).div_euclid(3),
            t + (high * (row + 1)).div_euclid(3),
        );
    }
    [l, t, r, b]
}

fn whole(value: f64) -> i32 {
    value.round_ties_even() as i32
}

/// So many numbers at once. More would hide the window.
pub const PAGE: usize = 150;

/// How wide and high a tag with 12 points of text is.
pub fn size(text: &str, k: f64) -> (i32, i32) {
    (whole((10 * text.size() + 8) as f64 * k), whole(20.0 * k))
}

/// How many pixels two rectangles have in common.
fn shared(a: Rect, b: Rect) -> i64 {
    let w = (a[0] + a[2]).min(b[0] + b[2]) - a[0].max(b[0]);
    let h = (a[1] + a[3]).min(b[1] + b[3]) - a[1].max(b[1]);
    if w > 0 && h > 0 {
        w as i64 * h as i64
    } else {
        0
    }
}

/// Where the numbers go: beside the control or on its corner, never on more than half of it nor on each other.
pub fn places(rects: &[Rect], area: Area, k: f64) -> Vec<Rect> {
    let (mut tags, far): (Vec<Rect>, f64) = (vec![], 40.0 * k);
    for (n, rect) in rects.iter().enumerate() {
        let [x, y, w, h] = *rect;
        let (tw, th) = size(&(n + 1).to_string(), k);
        let near = |r: &Rect, far: f64| {
            let (left, top) = (x as f64 - far, y as f64 - far);
            let (right, bottom) = ((x + w) as f64 + far, (y + h) as f64 + far);
            (r[0] as f64) < right
                && (r[0] + r[2]) as f64 > left
                && (r[1] as f64) < bottom
                && (r[1] + r[3]) as f64 > top
        };
        let around: Vec<Rect> = (0..rects.len())
            .filter(|m| *m != n && near(&rects[*m], far))
            .map(|m| rects[m])
            .collect();
        let close: Vec<Rect> = tags
            .iter()
            .copied()
            .filter(|tag| near(tag, far * 3.0))
            .collect();
        let half = |value: i32| value.div_euclid(2);
        let (left, right) = (x - half(tw), x + w - half(tw));
        let (up, down, middle) = (y - half(th), y + h - half(th), y + half(h - th));
        let mut spots = vec![
            (left, up),
            (left, down),
            (right, up),
            (right, down),
            (x - tw, middle),
            (x + w, middle),
            (x, y - th),
            (x, y + h),
            (x + 2, y + 2),
        ];
        // It is crowded: a little further away
        for dy in [-2 * th, h + th, 0] {
            spots.extend([-2 * tw, w + tw, 0].map(|dx| (x + dx, y + dy)));
        }
        let mut best: Option<(f64, Rect)> = None;
        for (sx, sy) in spots {
            let tag = [
                sx.max(area[0]).min(area[2] - tw),
                sy.max(area[1]).min(area[3] - th),
                tw,
                th,
            ];
            let own = shared(tag, *rect) as f64 / (w as f64 * h as f64).max(1.0);
            let covers: i64 = around.iter().map(|r| shared(tag, *r)).sum();
            let meets = close.iter().filter(|one| shared(tag, **one) > 0).count();
            let cost = own
                + covers as f64 / (tw * th) as f64 * 0.7
                + if own > 0.5 { 20.0 } else { 0.0 }
                + (10 * meets) as f64;
            if best.is_none_or(|one| cost < one.0) {
                best = Some((cost, tag));
            }
            if cost < 0.3 {
                break;
            }
        }
        tags.extend(best.map(|one| one.1));
    }
    tags
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Tag {
    pub text: String,
    /// left, top, width, height
    pub rect: Rect,
}

/// What lies over one screen.
#[derive(Clone, Debug, PartialEq)]
pub struct Board {
    /// Which screen that is, as the stage counts them, where it lies, and how many pixels one step is there.
    pub screen: usize,
    pub area: Area,
    pub k: f64,
    pub tags: Vec<Tag>,
    /// The part of the grid that is divided now.
    pub field: Option<Area>,
    /// That part is so small that it stays free, and the digits stand beside it.
    pub small: bool,
    /// The place that something is to be dragged from.
    pub mark: Option<(i32, i32)>,
}

impl Board {
    pub fn new(screen: usize, area: Area, k: f64) -> Board {
        Board {
            screen,
            area,
            k,
            tags: vec![],
            field: None,
            small: false,
            mark: None,
        }
    }

    /// Numbers beside these places.
    pub fn number(&mut self, rects: &[Rect], numbers: &[usize]) {
        let places = places(rects, self.area, self.k);
        self.tags = numbers
            .iter()
            .zip(places)
            .map(|(n, rect)| Tag {
                text: n.to_string(),
                rect,
            })
            .collect();
    }

    /// Lines and digits.
    pub fn grid(&mut self, field: Area) {
        let ([mut l, mut t, mut r, mut b], k) = (field, self.k);
        let (tw, th) = size("9", k);
        self.field = Some(field);
        self.small = r - l < 9 * tw || b - t < 6 * th;
        if self.small {
            let (w, h) = (3 * (tw + whole(10.0 * k)), 3 * (th + whole(8.0 * k)));
            let gap = whole(24.0 * k);
            let left = if r + gap + w <= self.area[2] {
                r + gap
            } else {
                l - gap - w
            };
            let top = (t + b - h)
                .div_euclid(2)
                .max(self.area[1])
                .min(self.area[3] - h);
            (l, t, r, b) = (left, top, left + w, top + h);
        }
        let inset = whole(if self.small { 5.0 } else { 4.0 } * k);
        self.tags = (1..=9)
            .map(|n| {
                let text = n.to_string();
                let [x, y, ..] = cell([l, t, r, b], &text);
                Tag {
                    text,
                    rect: [x + inset, y + inset, tw, th],
                }
            })
            .collect();
    }

    /// Paint it. `scaled`: some screen of this PC is scaled. Then Qt makes its letters in another way, on all of them.
    pub fn draw(&self, p: &mut Painter, scaled: bool) {
        let k = self.k;
        p.save();
        p.zoom(1.0 / k, 1.0 / k);
        p.shift(at(-self.area[0] as f64, -self.area[1] as f64));
        if let Some(field) = self.field {
            self.lines(p, field);
        }
        if let Some((x, y)) = self.mark {
            for (ink, width) in [(ink(), 5.0), (paper(), 2.0)] {
                p.circle(at(x as f64, y as f64), 11.0 * k, &pen(ink, width * k));
            }
        }
        let font = letters(k, scaled);
        for tag in &self.tags {
            let [x, y, w, h] = tag.rect.map(f64::from);
            let r = rect(x, y, w, h).grown(-0.75 * k);
            p.rounded(r, 3.0 * k, paper());
            p.outline(r, 3.0 * k, &pen(ink(), 1.5 * k));
            crate::field::centred(p, rect(x, y, w, h), &tag.text, &font, ink());
        }
        p.restore();
    }

    fn lines(&self, p: &mut Painter, [l, t, r, b]: Area) {
        let k = self.k;
        let out = if self.small { whole(4.0 * k) } else { 0 };
        for n in 0..4 {
            let (x, y) = (
                l + ((r - l) * n).div_euclid(3),
                t + ((b - t) * n).div_euclid(3),
            );
            if n == 0 || n == 3 {
                let more = if n == 0 { -out } else { out };
                line(p, k, (x + more, t - out), (x + more, b + out));
                line(p, k, (l - out, y + more), (r + out, y + more));
            } else if self.small {
                // Only marks at the edge, so that what is under it can be seen
                for (a, z) in [(t - 3 * out, t - out), (b + out, b + 3 * out)] {
                    line(p, k, (x, a), (x, z));
                }
                for (a, z) in [(l - 3 * out, l - out), (r + out, r + 3 * out)] {
                    line(p, k, (a, y), (z, y));
                }
            } else {
                line(p, k, (x, t), (x, b));
                line(p, k, (l, y), (r, y));
            }
        }
    }
}

fn paper() -> Colour {
    hex("#ffe14d")
}

fn ink() -> Colour {
    hex("#000000")
}

fn letters(k: f64, scaled: bool) -> Font {
    let size = 16.0 * k; // 12 points
    let how = match scaled {
        false => Hinting::Full,
        true if whole(size) > 16 => Hinting::Soft,
        true => Hinting::Upright,
    };
    bold("Segoe UI", size, how)
}

/// Yellow between black, straight up or straight across. It has no soft edges: only whole pixels are painted, and its ends go as far out as
/// it is wide on one side.
fn line(p: &mut Painter, k: f64, from: (i32, i32), to: (i32, i32)) {
    for (colour, width) in [(ink(), 4.0), (paper(), 2.0)] {
        let half = (width * k).max(1.0) / 2.0;
        let low = |value: i32| (value as f64 - half + 0.5).floor();
        let high = |value: i32| (value as f64 + half - 0.5).floor() + 1.0;
        let (x, y) = (low(from.0), low(from.1));
        p.fill_rect(rect(x, y, high(to.0) - x, high(to.1) - y), colour);
    }
}

impl Float {
    /// What lies over the screens at the moment.
    pub fn boards(&self) -> &[Board] {
        &self.boards
    }

    /// These lie over the screens from now on, and nothing else of the kind. False: Windows would show them in pictures of the screen, so there
    /// is nothing.
    pub fn cover(&mut self, boards: Vec<Board>) -> bool {
        for old in &self.boards {
            if boards.iter().all(|one| one.screen != old.screen) {
                self.stage.hide(Piece::Numbers(old.screen));
            }
        }
        self.boards = boards;
        let screens = self.stage.monitors();
        for n in 0..self.boards.len() {
            let screen = self.boards[n].screen;
            let (piece, place) = (Piece::Numbers(screen), screens.get(screen));
            if let Some(place) = place
                && !self.stage.shown(piece)
            {
                self.stage.place(piece, place.area);
                if self.stage.show(piece) {
                    self.stage.raise(piece);
                }
            }
            if !self.stage.shown(piece) {
                self.cover(Vec::new());
                return false;
            }
            self.dirty(piece, None);
        }
        true
    }
}
