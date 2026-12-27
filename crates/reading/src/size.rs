//! Gives a picture another size. The dots are the same as those of OpenCV, with which the networks were used until now.

use crate::Picture;

/// What becomes of dots that fall together, or that have to be made up.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum How {
    /// The mean of all that a new dot covers.
    Area,
    /// Between two dots in each direction.
    Linear,
    /// Between four of them.
    Cubic,
}

/// The parts of a weight in whole numbers.
const ONE: i32 = 2048;

type Dot = [u8; 3];
/// Four numbers instead of three: the processor takes them at once.
type Light = [f32; 4];

pub fn sized(from: Picture, wide: usize, high: usize, how: How) -> Vec<Dot> {
    if from.is_empty() || wide == 0 || high == 0 {
        return vec![[0; 3]; wide * high];
    }
    if (from.wide, from.high) == (wide, high) {
        return (0..high).flat_map(|y| from.line(y)).collect();
    }
    let (x, y) = (Scale::new(from.wide, wide), Scale::new(from.high, high));
    let whole = x.whole().zip(y.whole());
    let area = how == How::Area || how == How::Linear && whole == Some((2, 2));
    if area && x.scale >= 1.0 && y.scale >= 1.0 {
        return match whole {
            Some((across, down)) => blocks(from, wide, high, across, down),
            None => mean(from, wide, high, &x, &y),
        };
    }
    match how {
        How::Cubic if from.wide < 4 || from.high < 4 => tiny(from, wide, high, &x, &y),
        How::Cubic => cubic(from, wide, high, &x, &y),
        _ => linear(from, wide, high, &x, &y, area),
    }
}

/// One direction: so many old dots become so many new ones.
struct Scale {
    old: usize,
    new: usize,
    /// How many old dots a new one is wide.
    scale: f64,
}

impl Scale {
    fn new(old: usize, new: usize) -> Scale {
        // Divided twice, as there: the last bit of it matters
        let scale = 1.0 / (new as f64 / old as f64);
        Scale { old, new, scale }
    }

    /// When exactly so many old dots make a new one.
    fn whole(&self) -> Option<usize> {
        let near = self.scale.round_ties_even();
        ((self.scale - near).abs() < f64::EPSILON).then_some(near as usize)
    }

    /// For each new dot: the old one before it, and how far it is on the way to the next.
    fn between(&self, area: bool) -> Vec<(i64, f32)> {
        let back = self.new as f64 / self.old as f64;
        let one = |n: usize| {
            if area {
                let at = (n as f64 * self.scale).floor();
                let far = ((n + 1) as f64 - (at + 1.0) * back) as f32;
                let far = if far <= 0.0 { 0.0 } else { far - far.floor() };
                return (at as i64, far);
            }
            let at = ((n as f64 + 0.5) * self.scale - 0.5) as f32;
            (at.floor() as i64, at - at.floor())
        };
        (0..self.new).map(one).collect()
    }

    /// (new dot, old dot, how much it counts), for the mean of all that a new dot covers.
    fn covers(&self) -> Vec<(usize, usize, f32)> {
        let mut all = vec![];
        for new in 0..self.new {
            let from = new as f64 * self.scale;
            let to = from + self.scale;
            let room = self.scale.min(self.old as f64 - from);
            let last = (to.floor() as i64).min(self.old as i64 - 1);
            let first = (from.ceil() as i64).min(last);
            if first as f64 - from > 1e-3 {
                all.push((
                    new,
                    first as usize - 1,
                    ((first as f64 - from) / room) as f32,
                ));
            }
            for old in first..last {
                all.push((new, old as usize, (1.0 / room) as f32));
            }
            if to - last as f64 > 1e-3 {
                let part = (to - last as f64).min(1.0).min(room) / room;
                all.push((new, last as usize, part as f32));
            }
        }
        all
    }
}

/// The nearest whole number, of two equally near ones the even one. It must be from 0 to 255 afterwards.
fn near(value: f32) -> u8 {
    const MIDDLE: f32 = 8_388_608.0; // from here on there are only whole numbers
    ((value.clamp(0.0, 255.0) + MIDDLE).to_bits() - MIDDLE.to_bits()) as u8
}

fn shown(line: &[Light]) -> impl Iterator<Item = Dot> {
    line.iter()
        .map(|dot| [near(dot[0]), near(dot[1]), near(dot[2])])
}

fn light(dot: Dot) -> Light {
    [f32::from(dot[0]), f32::from(dot[1]), f32::from(dot[2]), 0.0]
}

/// The mean of blocks that begin and end between dots.
fn blocks(from: Picture, wide: usize, high: usize, across: usize, down: usize) -> Vec<Dot> {
    let mut out = Vec::with_capacity(wide * high);
    let part = 1.0 / (across * down) as f32;
    let mut sums = vec![[0i32; 3]; wide];
    for y in 0..high {
        sums.fill([0; 3]);
        for old in y * down..(y + 1) * down {
            for (n, dot) in from.line(old).enumerate() {
                let sum = &mut sums[n / across];
                for part in 0..3 {
                    sum[part] += i32::from(dot[part]);
                }
            }
        }
        out.extend(sums.iter().map(|sum| {
            if (across, down) == (2, 2) {
                sum.map(|one| ((one + 2) >> 2) as u8)
            } else {
                sum.map(|one| near(one as f32 * part))
            }
        }));
    }
    out
}

/// The mean of everything that a new dot covers, also when that begins and ends in the middle of old ones.
fn mean(from: Picture, wide: usize, high: usize, x: &Scale, y: &Scale) -> Vec<Dot> {
    let (across, down) = (x.covers(), y.covers());
    let mut out = Vec::with_capacity(wide * high);
    let mut old: Vec<Light> = vec![[0.0; 4]; from.wide];
    let mut line: Vec<Light> = vec![[0.0; 4]; wide];
    let mut sum: Vec<Light> = vec![[0.0; 4]; wide];
    let (mut last, mut read) = (0, usize::MAX);
    for (new, at, share) in down {
        if read != at {
            for (to, dot) in old.iter_mut().zip(from.line(at)) {
                *to = light(dot);
            }
            line.fill([0.0; 4]);
            for (n, k, share) in &across {
                let (to, dot) = (&mut line[*n], &old[*k]);
                for part in 0..4 {
                    to[part] += dot[part] * share;
                }
            }
            read = at;
        }
        if new != last {
            out.extend(shown(&sum));
            last = new;
            sum.fill([0.0; 4]);
        }
        for (sum, dot) in sum.iter_mut().zip(&line) {
            for part in 0..4 {
                sum[part] += share * dot[part];
            }
        }
    }
    out.extend(shown(&sum));
    out
}

fn whole(weight: f32) -> i32 {
    (weight * ONE as f32).round_ties_even() as i32
}

fn linear(from: Picture, wide: usize, high: usize, x: &Scale, y: &Scale, area: bool) -> Vec<Dot> {
    let last = from.wide as i64 - 1;
    let across: Vec<(usize, usize, i32, i32)> = x
        .between(area)
        .into_iter()
        .map(|(at, far)| match at {
            at if at < 0 => (0, 0, ONE, 0),
            at if at >= last => (last as usize, last as usize, ONE, 0),
            at => (at as usize, at as usize + 1, whole(1.0 - far), whole(far)),
        })
        .collect();
    let line = |y: usize| -> Vec<[i32; 3]> {
        let old: Vec<Dot> = from.line(y).collect();
        across
            .iter()
            .map(|(a, b, one, two)| {
                let (a, b) = (old[*a], old[*b]);
                std::array::from_fn(|n| i32::from(a[n]) * one + i32::from(b[n]) * two)
            })
            .collect()
    };
    let mut out = Vec::with_capacity(wide * high);
    let mut known: [(usize, Vec<[i32; 3]>); 2] = [(usize::MAX, vec![]), (usize::MAX, vec![])];
    for (at, far) in y.between(area) {
        let rows = [at, at + 1].map(|one| one.clamp(0, from.high as i64 - 1) as usize);
        if known[0].0 != rows[0] {
            if known[1].0 == rows[0] {
                known.swap(0, 1);
            } else {
                known[0] = (rows[0], line(rows[0]));
            }
        }
        if known[1].0 != rows[1] {
            known[1] = (rows[1], line(rows[1]));
        }
        let (one, two) = (whole(1.0 - far), whole(far));
        out.extend(known[0].1.iter().zip(&known[1].1).map(|(a, b)| {
            std::array::from_fn(|n| {
                let sum = ((one * (a[n] >> 4)) >> 16) + ((two * (b[n] >> 4)) >> 16);
                ((sum + 2) >> 2) as u8
            })
        }));
    }
    out
}

/// How much each of four dots counts for something between the two in the middle.
fn weights(x: f64) -> [f32; 4] {
    let y = 1.0 - x;
    [
        (-0.75 * x * y * y) as f32,
        ((1.25 * x - 2.25) * x * x + 1.0) as f32,
        ((1.25 * y - 2.25) * y * y + 1.0) as f32,
        (-0.75 * y * x * x) as f32,
    ]
}

/// For each new dot: the four old ones around it, those at the edge several times, and what they count.
fn around(one: &Scale) -> Vec<([usize; 4], [f32; 4])> {
    let last = one.old as i64 - 1;
    let scale = one.old as f64 / one.new as f64;
    (0..one.new)
        .map(|n| {
            let at = (n as f64 + 0.5) * scale - 0.5;
            let first = at.floor();
            let dots =
                std::array::from_fn(|k| (first as i64 - 1 + k as i64).clamp(0, last) as usize);
            (dots, weights(at - first))
        })
        .collect()
}

/// OpenCV leaves this to a library of Intel, which computes with fractions. Where the result lies exactly between two whole numbers its last bit
/// decides, and that is not known: of a million parts of dots 40 are other ones by 1.
fn cubic(from: Picture, wide: usize, high: usize, x: &Scale, y: &Scale) -> Vec<Dot> {
    if is_x86_feature_detected!("avx2") && is_x86_feature_detected!("fma") {
        // SAFETY: the processor was just asked whether it can do that.
        unsafe { fused(from, wide, high, x, y) }
    } else {
        with(from, wide, high, x, y, |a, b, c| a * b + c)
    }
}

/// Multiplies and adds in one go, as that library does it here.
#[target_feature(enable = "avx2,fma")]
fn fused(from: Picture, wide: usize, high: usize, x: &Scale, y: &Scale) -> Vec<Dot> {
    with(from, wide, high, x, y, f32::mul_add)
}

/// `both(a, b, c)`: a times b, and c.
#[inline(always)]
fn with(
    from: Picture,
    wide: usize,
    high: usize,
    x: &Scale,
    y: &Scale,
    both: impl Fn(f32, f32, f32) -> f32 + Copy,
) -> Vec<Dot> {
    let (across, down) = (around(x), around(y));
    let mut lines: Vec<Vec<Light>> = Vec::with_capacity(from.high);
    let mut old: Vec<Light> = vec![[0.0; 4]; from.wide];
    for y in 0..from.high {
        for (to, dot) in old.iter_mut().zip(from.line(y)) {
            *to = light(dot);
        }
        let mut line: Vec<Light> = vec![[0.0; 4]; wide];
        for (to, (dots, share)) in line.iter_mut().zip(&across) {
            let [a, b, c, d] = dots.map(|n| old[n]);
            for n in 0..4 {
                to[n] =
                    both(b[n], share[1], c[n] * share[2]) + both(a[n], share[0], d[n] * share[3]);
            }
        }
        lines.push(line);
    }
    let mut out = Vec::with_capacity(wide * high);
    let mut sum: Vec<Light> = vec![[0.0; 4]; wide];
    for (dots, share) in down {
        let [a, b, c, d] = dots.map(|n| lines[n][..wide].as_flattened());
        for (n, sum) in sum.as_flattened_mut().iter_mut().enumerate() {
            *sum = both(a[n], share[0], b[n] * share[1]) + both(c[n], share[2], d[n] * share[3]);
        }
        out.extend(shown(&sum));
    }
    out
}

/// The same for pictures with less than four dots in one direction: that library does not take them, so it is computed with whole numbers.
fn tiny(from: Picture, wide: usize, high: usize, x: &Scale, y: &Scale) -> Vec<Dot> {
    let shares = |far: f32| -> [i32; 4] {
        const A: f32 = -0.75;
        let (x, y) = (far, 1.0 - far);
        let first = ((A * (x + 1.0) - 5.0 * A) * (x + 1.0) + 8.0 * A) * (x + 1.0) - 4.0 * A;
        let second = ((A + 2.0) * x - (A + 3.0)) * x * x + 1.0;
        let third = ((A + 2.0) * y - (A + 3.0)) * y * y + 1.0;
        [first, second, third, 1.0 - first - second - third].map(whole)
    };
    let around = |one: &Scale| -> Vec<([usize; 4], [i32; 4])> {
        let last = one.old as i64 - 1;
        let all = one.between(false).into_iter();
        all.map(|(at, far)| {
            let dots = std::array::from_fn(|k| (at - 1 + k as i64).clamp(0, last) as usize);
            (dots, shares(far))
        })
        .collect()
    };
    let (across, down) = (around(x), around(y));
    let lines: Vec<Vec<i32>> = (0..from.high)
        .map(|y| {
            let old: Vec<Dot> = from.line(y).collect();
            across
                .iter()
                .flat_map(|(dots, share)| {
                    std::array::from_fn::<i32, 3, _>(|part| {
                        (0..4)
                            .map(|k| i32::from(old[dots[k]][part]) * share[k])
                            .sum()
                    })
                })
                .collect()
        })
        .collect();
    let mut out: Vec<u8> = Vec::with_capacity(wide * high * 3);
    for (dots, share) in down {
        let row = dots.map(|n| &lines[n]);
        let fine = share.map(|one| one as f32 * (1.0 / (ONE * ONE) as f32));
        for n in 0..wide * 3 {
            // Eight at a time are computed with fractions, the rest at the end of the line is not
            out.push(if n < wide * 3 / 8 * 8 {
                let part = |k: usize| row[k][n] as f32 * fine[k];
                near(part(0) + (part(1) + (part(2) + part(3))))
            } else {
                let sum: i32 = (0..4).map(|k| row[k][n] * share[k]).sum();
                ((sum + (1 << 21)) >> 22).clamp(0, 255) as u8
            });
        }
    }
    out.as_chunks::<3>()
        .0
        .iter()
        .map(|dot| [dot[0], dot[1], dot[2]])
        .collect()
}
