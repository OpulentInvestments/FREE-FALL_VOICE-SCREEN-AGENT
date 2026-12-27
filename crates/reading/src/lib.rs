//! Reads what stands on the screen, on this PC and in a few hundredths of a second. The big model needs a whole second to look at a picture. That
//! is too long for a word that is gone after half of one, or for numbers that have to be clicked at once.
//!
//! Two small networks (PP-OCR, Apache 2.0) do it on the processor: one finds the lines of text, the other reads them. Nothing leaves the PC. They
//! are no part of the source: without their files `able()` says no, and the app works as well.
#![cfg(windows)]

mod net;
pub mod parts;
mod picture;
pub mod size;

use net::Net;
use parts::parts;
pub use picture::{Box4, Picture};
use size::{How, sized};
use std::{
    path::PathBuf,
    sync::{LazyLock, OnceLock},
};

const FIND: &str = "PP-OCRv6_det_small.onnx";
const READ: &str = "PP-OCRv6_rec_small.onnx";
/// The library that runs them.
const RUNS: &str = "onnxruntime.dll";
/// The height of a line for the reader.
const HIGH: usize = 48;
/// The longest side of a picture for the finder. Larger ones take longer and find no more.
const LONG: usize = 960;
/// From here on a dot belongs to a text.
const SURE: f32 = 0.3;
/// So many lines go to the reader at once.
const LINES: usize = 24;

/// In the folder of the app from before, the library lies here.
const RUNS_BEFORE: &str = "app/brain/python/Lib/site-packages/onnxruntime/capi";

/// Where a file is: in the folder that the environment names, beside the program, with the things of the user, or in the folder of the app from
/// before.
fn file(name: &str) -> Option<PathBuf> {
    let named = |name| std::env::var_os(name).map(PathBuf::from);
    let library = named("XENODE_ONNXRUNTIME").filter(|_| name == RUNS);
    let places = xenode_home::places();
    let own = places.iter().map(|one| one.join("models/reading"));
    let before = places.iter().filter(|_| name == RUNS);
    library
        .into_iter()
        .chain(
            named("XENODE_READING")
                .into_iter()
                .chain(own)
                .chain(before.map(|one| one.join(RUNS_BEFORE)))
                .map(|folder| folder.join(name)),
        )
        .find(|file| file.is_file())
}

/// Whether everything is there that reading needs. It is only looked for on the disk: nothing is loaded.
pub fn able() -> bool {
    [FIND, READ, RUNS].iter().all(|name| file(name).is_some())
}

/// The library and both networks. The first time takes a quarter of a second.
pub fn load() -> Result<(), String> {
    finder()?;
    reader().map(|_| ())
}

fn open(name: &str) -> Result<Net, String> {
    let missing = |name: &str| format!("{name} is not on this PC");
    let library = file(RUNS).ok_or_else(|| missing(RUNS))?;
    Net::open(&library, &file(name).ok_or_else(|| missing(name))?)
}

fn finder() -> Result<&'static Net, String> {
    static NET: OnceLock<Result<Net, String>> = OnceLock::new();
    NET.get_or_init(|| open(FIND))
        .as_ref()
        .map_err(Clone::clone)
}

/// The network that reads, and the letters that may come out of it.
struct Reader {
    net: Net,
    letters: Vec<Letter>,
}

struct Letter {
    /// Its place in what the network says.
    place: usize,
    /// None: here is no letter.
    sign: Option<char>,
}

impl Letter {
    /// It can be part of a number.
    fn counts(&self) -> bool {
        self.sign
            .is_none_or(|one| "0123456789.,-+%:/ ".contains(one))
    }
}

/// It knows Chinese as well, and would take an 8 for one of its signs.
fn plain(one: char) -> bool {
    matches!(u32::from(one), 32..127 | 0xC0..0x250) || "€£°×÷".contains(one)
}

fn reader() -> Result<&'static Reader, String> {
    static READER: OnceLock<Result<Reader, String>> = OnceLock::new();
    let made = || {
        let net = open(READ)?;
        let all = net.about(c"character")?;
        let single = |text: &str| {
            let mut signs = text.chars();
            signs.next().filter(|_| signs.next().is_none())
        };
        let known = all.split('\n').map(single).chain([Some(' ')]).enumerate();
        let known = known.filter_map(|(n, sign)| {
            let sign = sign.filter(|one| plain(*one))?;
            Some(Letter {
                place: n + 1,
                sign: Some(sign),
            })
        });
        let none = Letter {
            place: 0,
            sign: None,
        };
        let letters = [none].into_iter().chain(known).collect();
        Ok(Reader { net, letters })
    };
    READER.get_or_init(made).as_ref().map_err(Clone::clone)
}

/// Load both and use them once, so that the first picture is read at once.
pub fn warm() -> Result<(), String> {
    let white = vec![[255u8; 3]; 40 * 120];
    let blank = Picture::new(&white, 120, 40, 120);
    lines(&[blank], false)?;
    boxes(blank).map(|_| ())
}

/// The numbers that the reader gets for the bytes of a dot, from -1 to 1.
static SHADES: LazyLock<[f32; 256]> =
    LazyLock::new(|| std::array::from_fn(|n| n as f32 / 127.5 - 1.0));

/// What is written in pictures that hold one line each, and how sure that is. All at once: ten take about as long as one. `digits`: only numbers
/// can be in them.
pub fn lines(pictures: &[Picture], digits: bool) -> Result<Vec<(String, f32)>, String> {
    let mut out = vec![(String::new(), 0.0); pictures.len()];
    // Long lines beside long ones: the short ones would have to wait for them
    let wide = |one: &Picture| {
        let wide = (HIGH * one.wide) as f64 / one.high as f64;
        (wide.round_ties_even() as usize).max(1)
    };
    let mut order: Vec<(usize, usize)> = pictures
        .iter()
        .enumerate()
        .filter(|(_, one)| !one.is_empty())
        .map(|(n, one)| (wide(one), n))
        .collect();
    order.sort_by_key(|one| one.0);
    let mut rest = &order[..];
    while let Some(first) = rest.first() {
        let far = |one: &&(usize, usize)| one.0 <= 3 * first.0 + 160;
        let many = rest.iter().take(LINES).take_while(far).count();
        let (some, later) = rest.split_at(many);
        rest = later;
        let room = some.iter().map(|one| one.0).max().unwrap_or(0).max(HIGH);
        let mut batch = vec![0.0f32; some.len() * 3 * HIGH * room];
        for (one, planes) in some.iter().zip(batch.chunks_exact_mut(3 * HIGH * room)) {
            let picture = pictures[one.1];
            let how = if picture.high > HIGH {
                How::Area
            } else {
                How::Cubic
            };
            let small = sized(picture, one.0, HIGH, how);
            for (part, plane) in planes.chunks_exact_mut(HIGH * room).enumerate() {
                for (line, to) in small.chunks_exact(one.0).zip(plane.chunks_exact_mut(room)) {
                    for (dot, to) in line.iter().zip(to) {
                        *to = SHADES[usize::from(dot[part])];
                    }
                }
            }
        }
        let reader = reader()?;
        let letters: Vec<&Letter> = reader
            .letters
            .iter()
            .filter(|one| !digits || one.counts())
            .collect();
        let shape = [some.len() as i64, 3, HIGH as i64, room as i64];
        reader.net.run(&batch, &shape, |shape, said| {
            let &[_, steps, signs] = shape else { return };
            let (steps, signs) = (steps as usize, signs as usize);
            for (one, said) in some.iter().zip(said.chunks_exact((steps * signs).max(1))) {
                out[one.1] = told(said, signs, &letters);
            }
        })?;
    }
    Ok(out)
}

/// The best sign at each step. The same one again without a break is one letter.
fn told(said: &[f32], signs: usize, letters: &[&Letter]) -> (String, f32) {
    let (mut text, mut sure, mut last) = (String::new(), vec![], 0);
    for step in said.chunks_exact(signs) {
        let mut best = (0, f32::NEG_INFINITY);
        for (n, letter) in letters.iter().enumerate() {
            let one = step.get(letter.place).copied().unwrap_or(0.0);
            if one > best.1 {
                best = (n, one);
            }
        }
        if best.0 != last {
            last = best.0;
            if let Some(sign) = letters[best.0].sign {
                text.push(sign);
                sure.push(best.1);
            }
        }
    }
    let sum = if sure.is_empty() {
        0.0
    } else {
        added(&sure) / sure.len() as f32
    };
    (text.trim_matches(' ').to_owned(), sum)
}

/// The sum as numpy makes it: eight at a time. In another order the last bits are other ones.
fn added(all: &[f32]) -> f32 {
    if all.len() < 8 {
        return all.iter().sum();
    }
    if all.len() > 128 {
        let half = all.len() / 2;
        let (one, two) = all.split_at(half - half % 8);
        return added(one) + added(two);
    }
    let mut sums = [0.0f32; 8];
    let (eights, rest) = all.as_chunks::<8>();
    for eight in eights {
        for (sum, one) in sums.iter_mut().zip(eight) {
            *sum += one;
        }
    }
    let [a, b, c, d, e, f, g, h] = sums;
    let sum = ((a + b) + (c + d)) + ((e + f) + (g + h));
    rest.iter().fold(sum, |sum, one| sum + one)
}

/// The mean of each colour in the pictures that the finder has learned from, and how far they go from it.
const MEANS: [(f64, f64); 3] = [(0.485, 0.229), (0.456, 0.224), (0.406, 0.225)];

static LIGHTS: LazyLock<[[f32; 256]; 3]> = LazyLock::new(|| {
    MEANS.map(|(mean, far)| {
        std::array::from_fn(|n| ((f64::from(n as f32 / 255.0) - mean) / far) as f32)
    })
});

/// Where a line of text is, for each of them, in reading order. In Python this is `where`.
pub fn boxes(picture: Picture) -> Result<Vec<Box4>, String> {
    if picture.is_empty() {
        return Ok(vec![]);
    }
    let (high, wide) = (picture.high, picture.wide);
    let longest = high.max(wide);
    let k = if longest < 320 {
        (320.0 / longest as f64).min(2.0) // a small field is made larger: the finder was made for photos
    } else {
        (LONG as f64 / longest as f64).min(1.0)
    };
    let side = |one: usize| ((one as f64 * k / 32.0).round_ties_even() as usize * 32).max(32);
    let (h, w) = (side(high), side(wide));
    let how = if k < 1.0 { How::Area } else { How::Linear };
    let small = sized(picture, w, h, how);
    let mut lights = Vec::with_capacity(3 * h * w);
    for (part, light) in LIGHTS.iter().enumerate() {
        lights.extend(small.iter().map(|dot| light[usize::from(dot[part])]));
    }
    let found = finder()?.run(&lights, &[1, 3, h as i64, w as i64], |_, heat| {
        let Some(heat) = heat.get(..h * w) else {
            return vec![];
        };
        let on: Vec<bool> = heat.iter().map(|one| *one > SURE).collect();
        let mut found = vec![];
        for part in parts(&on, w) {
            let [l, t, r, b] = part.place;
            let (a, d) = (f64::from(r - l), f64::from(b - t));
            if a < 3.0 || d < 3.0 || (part.dots as f64) < 0.3 * a * d {
                continue;
            }
            let lines = heat.chunks_exact(w).take(b as usize).skip(t as usize);
            let hot = lines.flat_map(|line| &line[l as usize..r as usize]);
            if hot.fold(f32::NEG_INFINITY, |most, one| most.max(*one)) < 0.5 {
                continue;
            }
            let room = 1.6 * a * d / (2.0 * (a + d)); // the network marks the middle of a line only
            let across = |at: f64| (at * wide as f64 / w as f64) as i32;
            let down = |at: f64| (at * high as f64 / h as f64) as i32;
            found.push([
                across(f64::from(l) - room).max(0),
                down(f64::from(t) - room).max(0),
                (across(f64::from(l) + a + room) + 1).min(wide as i32),
                (down(f64::from(t) + d + room) + 1).min(high as i32),
            ]);
        }
        found
    })?;
    Ok(in_order(found))
}

/// Boxes as one reads them: line by line, from the left to the right.
pub fn in_order(mut boxes: Vec<Box4>) -> Vec<Box4> {
    boxes.sort_by_key(|one| one[1] + one[3]);
    let mut rows: Vec<Vec<Box4>> = vec![];
    for one in boxes {
        // Twice the middle, so that nothing is lost
        let middle = one[1] + one[3];
        let row = rows.iter_mut().find(|row| {
            row.last().is_some_and(|last| {
                let other = last[1] + last[3];
                2 * last[1] <= middle && middle <= 2 * last[3]
                    || 2 * one[1] <= other && other <= 2 * one[3]
            })
        });
        match row {
            Some(row) => row.push(one),
            None => rows.push(vec![one]),
        }
    }
    rows.iter_mut().for_each(|row| row.sort_unstable());
    rows.concat()
}

/// A line of text in a picture.
#[derive(Clone, Debug, PartialEq)]
pub struct Line {
    pub text: String,
    pub place: Box4,
    /// From 0 to 1.
    pub sure: f32,
}

/// All that is written in a picture.
pub fn texts(picture: Picture, digits: bool) -> Result<Vec<Line>, String> {
    let places = boxes(picture)?;
    let parts: Vec<Picture> = places.iter().map(|one| picture.part(*one)).collect();
    let read = lines(&parts, digits)?;
    let all = places.into_iter().zip(read);
    let all = all.map(|(place, (text, sure))| Line { text, place, sure });
    Ok(all
        .filter(|one| !one.text.is_empty() && one.sure > 0.4)
        .collect())
}
