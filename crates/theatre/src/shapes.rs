//! Things painted in a window that Windows knows nothing about, as in a game: tiles, words, lights that come and go, also after a click. And
//! somebody who reads the words again.

use crate::stage::Stage;
use serde::{Deserialize, Serialize};
use xenode_mind::rows::Rect;
use xenode_screen::{
    dots::View,
    picture::{Box4, Picture},
    reader::{Reader, Unread},
};

/// A click, and seconds after it. 0: the beginning. -1: every click inside of the thing.
type Moment = (i32, f64);

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Shape {
    pub rect: Rect,
    pub colour: [u8; 3],
    pub round: bool,
    /// What is written in it, in which colour, and how many dots a dot of a letter is wide.
    pub text: String,
    pub ink: [u8; 3],
    pub size: i32,
    /// From when until when it is to be seen. Nothing: always.
    pub when: Vec<(Moment, Moment)>,
    /// Then it takes this colour in so many seconds, before it is gone.
    pub fades: f64,
    pub into: [u8; 3],
}

/// Letters of five columns, the lowest bit at the top.
const LETTERS: &[(char, [u8; 5])] = &[
    ('!', [0x00, 0x00, 0x5F, 0x00, 0x00]),
    ('#', [0x14, 0x7F, 0x14, 0x7F, 0x14]),
    ('%', [0x23, 0x13, 0x08, 0x64, 0x62]),
    ('+', [0x08, 0x08, 0x3E, 0x08, 0x08]),
    ('-', [0x08, 0x08, 0x08, 0x08, 0x08]),
    ('.', [0x00, 0x00, 0x60, 0x60, 0x00]),
    ('/', [0x20, 0x10, 0x08, 0x04, 0x02]),
    ('0', [0x3E, 0x51, 0x49, 0x45, 0x3E]),
    ('1', [0x00, 0x42, 0x7F, 0x40, 0x00]),
    ('2', [0x72, 0x49, 0x49, 0x49, 0x46]),
    ('3', [0x21, 0x41, 0x49, 0x4D, 0x33]),
    ('4', [0x18, 0x14, 0x12, 0x7F, 0x10]),
    ('5', [0x27, 0x45, 0x45, 0x45, 0x39]),
    ('6', [0x3C, 0x4A, 0x49, 0x49, 0x31]),
    ('7', [0x41, 0x21, 0x11, 0x09, 0x07]),
    ('8', [0x36, 0x49, 0x49, 0x49, 0x36]),
    ('9', [0x46, 0x49, 0x49, 0x29, 0x1E]),
    (':', [0x00, 0x00, 0x14, 0x00, 0x00]),
    ('=', [0x14, 0x14, 0x14, 0x14, 0x14]),
    ('?', [0x02, 0x01, 0x59, 0x09, 0x06]),
    ('A', [0x7C, 0x12, 0x11, 0x12, 0x7C]),
    ('B', [0x7F, 0x49, 0x49, 0x49, 0x36]),
    ('C', [0x3E, 0x41, 0x41, 0x41, 0x22]),
    ('D', [0x7F, 0x41, 0x41, 0x41, 0x3E]),
    ('E', [0x7F, 0x49, 0x49, 0x49, 0x41]),
    ('F', [0x7F, 0x09, 0x09, 0x09, 0x01]),
    ('G', [0x3E, 0x41, 0x41, 0x51, 0x73]),
    ('H', [0x7F, 0x08, 0x08, 0x08, 0x7F]),
    ('I', [0x00, 0x41, 0x7F, 0x41, 0x00]),
    ('J', [0x20, 0x40, 0x41, 0x3F, 0x01]),
    ('K', [0x7F, 0x08, 0x14, 0x22, 0x41]),
    ('L', [0x7F, 0x40, 0x40, 0x40, 0x40]),
    ('M', [0x7F, 0x02, 0x1C, 0x02, 0x7F]),
    ('N', [0x7F, 0x04, 0x08, 0x10, 0x7F]),
    ('O', [0x3E, 0x41, 0x41, 0x41, 0x3E]),
    ('P', [0x7F, 0x09, 0x09, 0x09, 0x06]),
    ('Q', [0x3E, 0x41, 0x51, 0x21, 0x5E]),
    ('R', [0x7F, 0x09, 0x19, 0x29, 0x46]),
    ('S', [0x26, 0x49, 0x49, 0x49, 0x32]),
    ('T', [0x03, 0x01, 0x7F, 0x01, 0x03]),
    ('U', [0x3F, 0x40, 0x40, 0x40, 0x3F]),
    ('V', [0x1F, 0x20, 0x40, 0x20, 0x1F]),
    ('W', [0x3F, 0x40, 0x38, 0x40, 0x3F]),
    ('X', [0x63, 0x14, 0x08, 0x14, 0x63]),
    ('Y', [0x03, 0x04, 0x78, 0x04, 0x03]),
    ('Z', [0x61, 0x59, 0x49, 0x4D, 0x43]),
    ('a', [0x20, 0x54, 0x54, 0x78, 0x40]),
    ('b', [0x7F, 0x28, 0x44, 0x44, 0x38]),
    ('c', [0x38, 0x44, 0x44, 0x44, 0x28]),
    ('d', [0x38, 0x44, 0x44, 0x28, 0x7F]),
    ('e', [0x38, 0x54, 0x54, 0x54, 0x18]),
    ('f', [0x00, 0x08, 0x7E, 0x09, 0x02]),
    ('g', [0x18, 0xA4, 0xA4, 0x9C, 0x78]),
    ('h', [0x7F, 0x08, 0x04, 0x04, 0x78]),
    ('i', [0x00, 0x44, 0x7D, 0x40, 0x00]),
    ('j', [0x20, 0x40, 0x40, 0x3D, 0x00]),
    ('k', [0x7F, 0x10, 0x28, 0x44, 0x00]),
    ('l', [0x00, 0x41, 0x7F, 0x40, 0x00]),
    ('m', [0x7C, 0x04, 0x78, 0x04, 0x78]),
    ('n', [0x7C, 0x08, 0x04, 0x04, 0x78]),
    ('o', [0x38, 0x44, 0x44, 0x44, 0x38]),
    ('p', [0xFC, 0x18, 0x24, 0x24, 0x18]),
    ('q', [0x18, 0x24, 0x24, 0x18, 0xFC]),
    ('r', [0x7C, 0x08, 0x04, 0x04, 0x08]),
    ('s', [0x48, 0x54, 0x54, 0x54, 0x24]),
    ('t', [0x04, 0x04, 0x3F, 0x44, 0x24]),
    ('u', [0x3C, 0x40, 0x40, 0x20, 0x7C]),
    ('v', [0x1C, 0x20, 0x40, 0x20, 0x1C]),
    ('w', [0x3C, 0x40, 0x30, 0x40, 0x3C]),
    ('x', [0x44, 0x28, 0x10, 0x28, 0x44]),
    ('y', [0x4C, 0x90, 0x90, 0x90, 0x7C]),
    ('z', [0x44, 0x64, 0x54, 0x4C, 0x44]),
];

/// Columns and rows of a letter, with the gap to the next one.
const WIDE: i32 = 6;
const HIGH: i32 = 8;

impl Shape {
    /// The colour that it has now, or None when it is not there.
    fn now(&self, stage: &Stage) -> Option<[u8; 3]> {
        if self.when.is_empty() {
            return Some(self.colour);
        }
        let [x, y, w, h] = self.rect;
        let inside = |(a, b): (i32, i32)| x <= a && a < x + w && y <= b && b < y + h;
        let after = |n: i32| -> Vec<f64> {
            match n {
                0 => vec![100.0],
                -1 => {
                    let mine = stage.taps.iter().filter(|one| inside(one.1));
                    mine.map(|one| one.0).collect()
                }
                n => stage
                    .taps
                    .get(n as usize - 1)
                    .map(|one| one.0)
                    .into_iter()
                    .collect(),
            }
        };
        for ((from, late), (to, over)) in &self.when {
            for (n, begin) in after(*from).into_iter().enumerate() {
                let ends = if from == to {
                    Some(begin)
                } else {
                    after(*to).get(n).copied()
                };
                let (begin, end) = (begin + late, ends.map_or(f64::INFINITY, |one| one + over));
                if begin <= stage.clock && stage.clock < end {
                    return Some(self.colour);
                }
                let gone = (stage.clock - end) / self.fades.max(1e-9);
                if stage.clock >= end && gone < 1.0 {
                    return Some(std::array::from_fn(|n| {
                        let (a, b) = (self.colour[n] as f64, self.into[n] as f64);
                        (a + (b - a) * gone) as u8
                    }));
                }
            }
        }
        None
    }

    /// Paint it on a part of the screen.
    pub(crate) fn paint(&self, stage: &Stage, dots: &mut Picture, part: Box4) {
        let Some(colour) = self.now(stage) else {
            return;
        };
        let [x, y, w, h] = self.rect;
        let (wide, high) = (dots.wide as i32, dots.high as i32);
        let mut set = |a: i32, b: i32, colour: [u8; 3]| {
            let (a, b) = (a - part[0], b - part[1]);
            if 0 <= a && a < wide && 0 <= b && b < high {
                dots.dots[(b * wide + a) as usize] = colour;
            }
        };
        for b in y..y + h {
            for a in x..x + w {
                // Twice as large, so that the middle is a whole number
                let (dx, dy) = ((2 * (a - x) + 1 - w) as i64, (2 * (b - y) + 1 - h) as i64);
                let (rx, ry) = (w as i64, h as i64);
                if !self.round || dx * dx * ry * ry + dy * dy * rx * rx <= rx * rx * ry * ry {
                    set(a, b, colour);
                }
            }
        }
        let size = self.size.clamp(1, 8);
        let many = self.text.chars().count() as i32;
        let left = x + (w - many * WIDE * size) / 2;
        let top = y + (h - HIGH * size) / 2;
        for (n, letter) in self.text.chars().enumerate() {
            let known = LETTERS.iter().find(|one| one.0 == letter);
            let columns = known.map_or([0; 5], |one| one.1);
            for b in 0..HIGH * size {
                for a in 0..WIDE * size {
                    let (column, row) = (a / size, b / size);
                    let bits = columns.get(column as usize).copied().unwrap_or(0);
                    let shade = if bits >> row & 1 == 1 {
                        self.ink
                    } else {
                        colour
                    };
                    // The last bits tell the reader where in which letter this dot is. Nobody else sees that
                    let [r, g, b_] = shade.map(|one| one & !7);
                    let mark = [r | row as u8, g | column as u8, b_ | (size - 1) as u8];
                    set(left + n as i32 * WIDE * size + a, top + b, mark);
                }
            }
        }
    }
}

/// What the last bits of a dot say: how large the letters are, and the column and the row of the letter.
fn mark(px: View, x: i32, y: i32) -> Option<(i32, i32, i32)> {
    if x < 0 || y < 0 || x >= px.wide as i32 || y >= px.high as i32 {
        return None;
    }
    let [b, g, r, _] = px.at(x as usize, y as usize);
    Some(((b & 7) as i32 + 1, (g & 7) as i32, (r & 7) as i32))
}

/// Whether this dot belongs to a letter: the next column is one further.
fn written(px: View, x: i32, y: i32) -> bool {
    let Some((size, column, row)) = mark(px, x, y) else {
        return false;
    };
    let next = |x: i32, wanted: i32| mark(px, x, y) == Some((size, wanted, row));
    column < WIDE && (next(x + size, (column + 1) % WIDE) || next(x - size, (column + 5) % WIDE))
}

/// The words in a picture, and where they are.
pub fn read(px: View) -> Vec<(String, Box4)> {
    let (wide, high) = (px.wide as i32, px.high as i32);
    let mut out: Vec<(String, Box4)> = vec![];
    for y in 0..high {
        let mut x = 0;
        while x < wide {
            let known = out
                .iter()
                .find(|(_, [l, t, r, b])| *l <= x && x < *r && *t <= y && y < *b);
            if let Some((_, one)) = known {
                x = one[2];
                continue;
            }
            if !written(px, x, y) {
                x += 1;
                continue;
            }
            let right = (x..wide).find(|x| !written(px, *x, y)).unwrap_or(wide);
            let bottom = (y..high).find(|y| !written(px, x, *y)).unwrap_or(high);
            out.push((words(px, [x, y, right, bottom]), [x, y, right, bottom]));
            x = right;
        }
    }
    out.retain(|one| !one.0.is_empty());
    out
}

fn words(px: View, [l, t, r, b]: Box4) -> String {
    let Some((size, ..)) = mark(px, l, t) else {
        return String::new();
    };
    let column = |x: i32| mark(px, x, t).map_or(0, |one| one.1);
    let row = |y: i32| mark(px, l, y).map_or(0, |one| one.2);
    // Where a new column and a new row begin
    let (Some(x), Some(y)) = (
        (l + 1..r).find(|x| column(*x) != column(*x - 1)),
        (t + 1..b).find(|y| row(*y) != row(*y - 1)),
    ) else {
        return String::new();
    };
    let (left, top) = (x - column(x) * size, y - row(y) * size);
    let high_bits = |x: i32, y: i32| px.at(x as usize, y as usize).map(|one| one & !7);
    // Behind each letter is a gap
    let Some(paper) = (l..r)
        .find(|x| column(*x) == WIDE - 1)
        .map(|x| high_bits(x, t))
    else {
        return String::new();
    };
    let mut out = String::new();
    let mut from = left + (l - left).div_euclid(WIDE * size) * WIDE * size;
    while from < r {
        let bit = |column: i32, row: i32| {
            let (x, y) = (from + column * size + size / 2, top + row * size + size / 2);
            let inside = l <= x && x < r && t <= y && y < b;
            inside && high_bits(x, y)[..3] != paper[..3]
        };
        let columns: [u8; 5] = std::array::from_fn(|column| {
            (0..HIGH).fold(0, |bits, row| {
                bits | u8::from(bit(column as i32, row)) << row
            })
        });
        out.push(match columns {
            [0, 0, 0, 0, 0] => ' ',
            columns => LETTERS
                .iter()
                .find(|one| one.1 == columns)
                .map_or('?', |one| one.0),
        });
        from += WIDE * size;
    }
    out.split(' ')
        .filter(|one| !one.is_empty())
        .collect::<Vec<_>>()
        .join(" ")
}

/// Reads what the stage has written.
pub struct Invented;

fn only(text: String, digits: bool) -> String {
    if digits {
        text.chars()
            .filter(|one| "0123456789.,-+%:/ ".contains(*one))
            .collect()
    } else {
        text
    }
}

impl Reader for Invented {
    fn texts(&self, picture: View, digits: bool) -> Result<Vec<(String, Box4)>, Unread> {
        let all = read(picture).into_iter();
        Ok(all
            .map(|(text, place)| (only(text, digits), place))
            .filter(|one| !one.0.is_empty())
            .collect())
    }

    fn lines(&self, pictures: &[View], digits: bool) -> Result<Vec<String>, Unread> {
        let line = |one: &View| {
            let all: Vec<String> = read(*one).into_iter().map(|one| one.0).collect();
            only(all.join(" "), digits)
        };
        Ok(pictures.iter().map(line).collect())
    }
}
