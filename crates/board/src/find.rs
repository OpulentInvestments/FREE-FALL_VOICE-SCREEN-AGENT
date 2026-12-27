//! Where a chess board is in a picture. It knows no website: it looks for eight times eight squares in two colours, on any page and in any program.

use crate::Board;
use xenode_py::number::{round, round_to, sum};
use xenode_screen::picture::{Filter, Grey, Picture};

/// A width of a square, and for each column how much of an edge is there.
type Lines = Vec<(usize, Vec<f64>)>;
/// How good it fits, where the first square begins, and how wide one is.
type Comb = (f64, i64, f64);

/// For each column of a small grey picture, how much of it is an edge that turns around after so many dots further down, as only a chess board has
/// it.
fn lines(grey: &Grey, sizes: std::ops::Range<usize>) -> Lines {
    let (wide, high) = (grey.wide, grey.high);
    // Brighter to the right, or darker
    let slope = |x: usize, y: usize| {
        let line = &grey.dots[y * wide..][..wide];
        line[(x + 1) % wide] as i32 - line[(x + wide - 1) % wide] as i32
    };
    let slopes: Vec<i32> = (0..high)
        .flat_map(|y| (0..wide).map(move |x| slope(x, y)))
        .collect();
    let (up, down): (Vec<bool>, Vec<bool>) = slopes.iter().map(|s| (*s >= 10, *s <= -10)).unzip();
    sizes
        .map(|size| {
            let left = high - size;
            let mut counts = vec![0usize; wide];
            for y in 0..left {
                let (here, there) = (y * wide, (y + size) * wide);
                for (x, count) in counts.iter_mut().enumerate() {
                    let turns = up[here + x] && down[there + x] || down[here + x] && up[there + x];
                    *count += usize::from(turns);
                }
            }
            // The mean of a column as Pillow has it, with its small errors
            let part = 255.0 * (1.0 / left as f64);
            let mut means = vec![0.0f64; left + 1];
            for n in 1..=left {
                means[n] = means[n - 1] + part;
            }
            let much = |count: &usize| means[*count] as f32 as f64 * left as f64 / 255.0;
            (size, counts.iter().map(much).collect())
        })
        .collect()
}

/// The best place and width for seven lines with the same distance.
fn comb(row: &[f64], size: usize) -> Comb {
    let mut best = (0.0, 0, 0.0);
    let most = |n: usize| {
        let near = &row[n.saturating_sub(1)..(n + 2).min(row.len())];
        near.iter().copied().fold(f64::MIN, f64::max)
    };
    let smooth: Vec<f64> = (0..row.len()).map(most).collect();
    let end = row.len() as i64;
    for step in -2..=2 {
        let s = size as f64 + step as f64 / 4.0;
        let far: Vec<i64> = (1..8).map(|k| round(k as f64 * s)).collect();
        for x in -1..end - round(8.0 * s) + 2 {
            if x + far[0] < 0 || x + far[6] >= end {
                continue;
            }
            let hits: Vec<f64> = far.iter().map(|f| smooth[(x + f) as usize]).collect();
            let value = sum(hits.iter().copied()) / (49.0 * s);
            if value > best.0 && hits.iter().copied().fold(f64::MAX, f64::min) > 2.2 * s {
                best = (value, x, s);
            }
        }
    }
    best
}

/// The same comb, laid on the lines themselves: where the first square begins, and how wide one is. The first search lets a line be some pixels
/// away.
fn sharpen(row: &[f64], x: i64, s: f64) -> (f64, f64) {
    let at = |place: f64| {
        let n = place as i64;
        if n < 0 || n >= row.len() as i64 - 1 {
            return 0.0;
        }
        let one = row[n as usize];
        one + (row[n as usize + 1] - one) * (place - n as f64)
    };
    let mut best = (f64::MIN, 0.0, 0.0);
    let (size, start) = (round(16.0 * s), 4 * x);
    for width in size - 24..size + 25 {
        for begin in start - 24..start + 25 {
            let from = begin as f64 / 4.0;
            let good = sum((1..8).map(|k| at(from + (k * width) as f64 / 16.0)));
            best = later(best, (good, from, width as f64 / 16.0));
        }
    }
    (best.1, best.2)
}

/// The larger one, as Python compares several numbers one after the other.
fn later<T: PartialOrd>(old: T, new: T) -> T {
    if new > old { new } else { old }
}

/// The one of this width, or of the nearest.
fn nearest(all: &Lines, s: f64) -> &[f64] {
    let far = |size: usize| (size as f64 - s).abs();
    let mut best = &all[0];
    for one in all {
        if far(one.0) < far(best.0) {
            best = one;
        }
    }
    &best.1
}

/// The largest chess board in a picture.
pub fn find(image: &Picture) -> Option<Board> {
    const LEAST: usize = 200;
    let shrink = round(image.wide.max(image.high) as f64 / 480.0).max(1) as usize;
    let grey = image.grey();
    let grey = if shrink > 1 {
        grey.reduce(shrink)
    } else {
        grey
    };
    let (wide, high) = (grey.wide, grey.high);
    let across = lines(&grey, (LEAST / 8 / shrink).max(4)..wide.min(high) / 8 + 2);
    let mut found: Vec<Comb> = across
        .iter()
        .map(|(size, row)| comb(row, *size))
        .filter(|one| one.0 > 0.38)
        .collect();
    found.sort_by(|a, b| b.partial_cmp(a).unwrap_or(std::cmp::Ordering::Equal));
    found.truncate(6);
    let rank = |one: &Comb| (round_to(one.0, 1), one.2);
    found.sort_by(|a, b| {
        rank(b)
            .partial_cmp(&rank(a))
            .unwrap_or(std::cmp::Ordering::Equal)
    });
    for (_, x, s) in found {
        let (x, s) = sharpen(nearest(&across, s), x, s);
        let part = [
            round(x).max(0) as i32,
            0,
            round(x + 8.0 * s).min(wide as i64) as i32,
            high as i32,
        ];
        let strip = grey.crop(part).transpose();
        let down = lines(
            &strip,
            (s as usize).saturating_sub(1).max(4)..s as usize + 3,
        );
        let best = down
            .iter()
            .map(|(size, row)| comb(row, *size))
            .fold((f64::MIN, 0, 0.0), later);
        let (value, y, t) = best;
        if value < 0.38 {
            continue;
        }
        let (y, t) = sharpen(nearest(&down, t), y, t);
        if (t - s).abs() > 0.6 {
            continue;
        }
        let k = shrink as f64;
        let board = exact(image, x * k, y * k, (s + t) / 2.0 * k, shrink as i64);
        if let Some(board) = board.filter(|one| checkered(image, one)) {
            return Some(board);
        }
    }
    None
}

/// The same place to a part of a pixel.
fn exact(image: &Picture, x: f64, y: f64, s: f64, slack: i64) -> Option<Board> {
    let pad = (2 * slack + 4) as f64;
    let (wide, high) = (image.wide as i64, image.high as i64);
    let part = [
        round(x - pad).max(0),
        round(y - pad).max(0),
        round(x + 8.0 * s + pad).min(wide),
        round(y + 8.0 * s + pad).min(high),
    ]
    .map(|one| one as i32);
    let grey = image.crop(part).grey();
    let edges = |picture: &Grey| -> Vec<f64> {
        let (wide, high) = (picture.wide as i32, picture.high as i32);
        let (left, right) = (
            picture.crop([0, 0, wide - 1, high]),
            picture.crop([1, 0, wide, high]),
        );
        left.difference(&right).columns()
    };
    let rows = [edges(&grey), edges(&grey.transpose())];
    let starts = [x - part[0] as f64, y - part[1] as f64];
    let mut best: Option<(f64, [f64; 2], f64)> = None;
    for step in -4 * slack..4 * slack + 1 {
        let size = s + step as f64 / 8.0;
        let (mut value, mut at) = (0.0, [0.0; 2]);
        for (n, row) in rows.iter().enumerate() {
            let start = round(2.0 * starts[n]);
            let mut top = (f64::MIN, 0.0);
            for begin in start - 3 * slack - 4..start + 3 * slack + 5 {
                let from = begin as f64 / 2.0;
                let hits = (1..8).filter_map(|k| {
                    let place = round(from + k as f64 * size) - 1;
                    row.get(usize::try_from(place).ok()?).copied()
                });
                top = later(top, (sum(hits), from));
            }
            value += top.0;
            at[n] = top.1;
        }
        if best.as_ref().is_none_or(|one| value > one.0) {
            best = Some((value, at, size));
        }
    }
    let (_, at, size) = best?;
    let out = Board::new(part[0] as f64 + at[0], part[1] as f64 + at[1], 8.0 * size);
    let inside = out.side >= 160.0
        && out.left > -4.0
        && out.top > -4.0
        && out.left + out.side < (wide + 4) as f64
        && out.top + out.side < (high + 4) as f64;
    inside.then_some(out)
}

/// The two in the middle of four, without what a letter or a number in a corner makes of it.
pub(crate) fn middle(mut four: [f64; 4]) -> f64 {
    four.sort_by(f64::total_cmp);
    (four[1] + four[2]) / 2.0
}

type Colour = [f64; 3];

fn far(a: &Colour, b: &Colour) -> f64 {
    (0..3).map(|n| (a[n] - b[n]).abs()).fold(0.0, f64::max)
}

/// Whether the squares there really have two colours in turn.
pub fn checkered(image: &Picture, board: &Board) -> bool {
    let small = image.crop(board.area()).resize(128, 128, Filter::Box);
    let colours: Vec<Colour> = (0..64)
        .map(|n| {
            let (x, y) = (n % 8 * 16, n / 8 * 16);
            let corners = [(1, 1), (14, 1), (1, 14), (14, 14)]
                .map(|(u, v)| small.dots[(y + v) * small.wide + x + u]);
            [0, 1, 2].map(|k| middle(corners.map(|c| c[k] as f64)))
        })
        .collect();
    let shade = |odd: usize| -> Vec<&Colour> {
        (0..64)
            .filter(|n| (n % 8 + n / 8) % 2 == odd)
            .map(|n| &colours[n])
            .collect()
    };
    let (pale, dark) = (shade(0), shade(1));
    let usual = |some: &[&Colour]| -> Colour {
        [0, 1, 2].map(|k| {
            let mut all: Vec<f64> = some.iter().map(|c| c[k]).collect();
            all.sort_by(f64::total_cmp);
            all[16]
        })
    };
    let (light, deep) = (usual(&pale), usual(&dark));
    if far(&light, &deep) < 14.0 {
        return false;
    }
    let near = |some: &[&Colour], own: &Colour, other: &Colour| {
        some.iter().filter(|c| far(c, own) <= far(c, other)).count()
    };
    near(&pale, &light, &deep) + near(&dark, &deep, &light) >= 52
}
