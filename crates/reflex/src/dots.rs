//! What the reflexes compute with pictures, many times a second. All of it gives the same dots as OpenCV, with which the limits were measured.

pub use xenode_screen::dots::{Dot, Dots, View};
use xenode_screen::picture::Box4;

/// So far has a colour to be from the ground around it to stand out: of 255.
pub const APART: u8 = 14;

/// Which dots of a picture are meant: one bit for each of them.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Mask {
    pub wide: usize,
    pub high: usize,
    /// Numbers of 64 bits in a line. What lies behind the last dot of a line is 0.
    step: usize,
    bits: Vec<u64>,
}

impl Mask {
    pub fn new(wide: usize, high: usize) -> Mask {
        let step = wide.div_ceil(64);
        Mask {
            wide,
            high,
            step,
            bits: vec![0; step * high],
        }
    }

    pub(crate) fn line(&self, y: usize) -> &[u64] {
        &self.bits[y * self.step..(y + 1) * self.step]
    }

    fn line_mut(&mut self, y: usize) -> &mut [u64] {
        &mut self.bits[y * self.step..(y + 1) * self.step]
    }

    pub fn has(&self, x: usize, y: usize) -> bool {
        self.line(y)[x / 64] >> (x % 64) & 1 == 1
    }

    pub fn set(&mut self, x: usize, y: usize) {
        self.line_mut(y)[x / 64] |= 1 << (x % 64);
    }

    pub fn is_empty(&self) -> bool {
        self.bits.iter().all(|one| *one == 0)
    }

    pub fn count(&self) -> usize {
        self.bits.iter().map(|one| one.count_ones() as usize).sum()
    }

    /// How many are meant in a part of it.
    pub fn count_in(&self, [l, t, r, b]: Box4) -> usize {
        let (l, r) = (l as usize, r as usize);
        (t as usize..b as usize)
            .map(|y| {
                runs(self.line(y))
                    .map(|(from, to)| to.min(r).saturating_sub(from.max(l)))
                    .sum::<usize>()
            })
            .sum()
    }

    /// Those that are not meant.
    pub fn turned(mut self) -> Mask {
        let last = match self.wide % 64 {
            0 => u64::MAX,
            some => (1 << some) - 1,
        };
        for y in 0..self.high {
            let line = self.line_mut(y);
            line.iter_mut().for_each(|one| *one = !*one);
            if let Some(end) = line.last_mut() {
                *end &= last;
            }
        }
        self
    }

    /// Also those that the other one means.
    pub fn with(mut self, other: &Mask) -> Mask {
        for (one, more) in self.bits.iter_mut().zip(&other.bits) {
            *one |= more;
        }
        self
    }

    /// Every dot with everything around it, `by` dots far.
    pub fn grown(&self, by: usize) -> Mask {
        if by == 0 {
            return self.clone();
        }
        let mut wider = self.clone();
        for y in 0..self.high {
            let line = wider.line_mut(y);
            for _ in 0..by {
                let mut before = 0;
                for n in 0..line.len() {
                    let (now, next) = (line[n], line.get(n + 1).copied().unwrap_or(0));
                    line[n] = now | now << 1 | before >> 63 | now >> 1 | next << 63;
                    before = now;
                }
            }
        }
        let mut out = Mask::new(self.wide, self.high);
        let last = match self.wide % 64 {
            0 => u64::MAX,
            some => (1 << some) - 1,
        };
        for y in 0..self.high {
            let (from, to) = (y.saturating_sub(by), (y + by + 1).min(self.high));
            let line = &mut out.bits[y * self.step..(y + 1) * self.step];
            for near in from..to {
                for (one, more) in line.iter_mut().zip(wider.line(near)) {
                    *one |= more;
                }
            }
            if let Some(end) = line.last_mut() {
                *end &= last;
            }
        }
        out
    }

    /// 255 for each dot that is meant, else 0. For tests.
    pub fn bytes(&self) -> Vec<u8> {
        (0..self.high)
            .flat_map(|y| (0..self.wide).map(move |x| if self.has(x, y) { 255 } else { 0 }))
            .collect()
    }
}

/// Where dots in a line follow each other: (the first one, behind the last one).
pub(crate) fn runs(line: &[u64]) -> impl Iterator<Item = (usize, usize)> {
    let mut at = 0;
    let end = line.len() * 64;
    // The next place from `at` on where the bit is this one
    let next = move |at: usize, on: bool| -> usize {
        let mut n = at / 64;
        let Some(first) = line.get(n) else {
            return end;
        };
        let flip = if on { 0 } else { u64::MAX };
        let mut now = (first ^ flip) & u64::MAX << (at % 64);
        while now == 0 {
            n += 1;
            match line.get(n) {
                Some(one) => now = one ^ flip,
                None => return end,
            }
        }
        n * 64 + now.trailing_zeros() as usize
    };
    std::iter::from_fn(move || {
        let from = next(at, true);
        if from >= end {
            return None;
        }
        at = next(from, false);
        Some((from, at))
    })
}

/// For each dot of a line whether one of its colours is further than `most` from the other one. Sixteen at once.
fn far(a: &[Dot], b: &[Dot], most: u8, out: &mut [u64]) {
    #[cfg(target_arch = "x86_64")]
    {
        use std::arch::x86_64::*;
        let many = a.len().min(b.len());
        let whole = many / 16;
        // SAFETY: every load reads 16 bytes of the 64 that belong to the sixteen dots from n * 16 on, and these are inside of both lines. SSE2 is
        // there on every PC of this kind.
        unsafe {
            let (limit, zero) = (_mm_set1_epi8(most as i8), _mm_setzero_si128());
            let colours = _mm_set1_epi32(0x00ff_ffff);
            for n in 0..whole {
                let (a, b) = (
                    a.as_ptr().add(n * 16).cast::<__m128i>(),
                    b.as_ptr().add(n * 16).cast::<__m128i>(),
                );
                let near = |k: usize| {
                    let (a, b) = (_mm_loadu_si128(a.add(k)), _mm_loadu_si128(b.add(k)));
                    let gap = _mm_or_si128(_mm_subs_epu8(a, b), _mm_subs_epu8(b, a));
                    let over = _mm_and_si128(_mm_subs_epu8(gap, limit), colours);
                    _mm_cmpeq_epi32(over, zero)
                };
                let (first, second) = (
                    _mm_packs_epi32(near(0), near(1)),
                    _mm_packs_epi32(near(2), near(3)),
                );
                let near = _mm_movemask_epi8(_mm_packs_epi16(first, second)) as u16;
                out[n / 4] |= (!near as u64) << (n % 4 * 16);
            }
        }
        for n in whole * 16..many {
            if is_far(a[n], b[n], most) {
                out[n / 64] |= 1 << (n % 64);
            }
        }
    }
    #[cfg(not(target_arch = "x86_64"))]
    for (n, (a, b)) in a.iter().zip(b).enumerate() {
        if is_far(*a, *b, most) {
            out[n / 64] |= 1 << (n % 64);
        }
    }
}

fn is_far(a: Dot, b: Dot, most: u8) -> bool {
    (0..3).any(|n| a[n].abs_diff(b[n]) > most)
}

/// Where two pictures of the same size differ.
pub fn between(old: View, new: View, most: u8) -> Mask {
    let mut out = Mask::new(old.wide, old.high);
    for y in 0..old.high.min(new.high) {
        far(old.line(y), new.line(y), most, out.line_mut(y));
    }
    out
}

/// Where a picture has another colour than this one: blue, green, red.
pub fn apart(px: View, colour: [u8; 3], most: u8) -> Mask {
    let [b, g, r] = colour;
    let ground = vec![[b, g, r, 0]; px.wide];
    let mut out = Mask::new(px.wide, px.high);
    for y in 0..px.high {
        far(px.line(y), &ground, most, out.line_mut(y));
    }
    out
}

/// The middle one of many numbers, or the mean of the two in the middle without its fraction. `count[n]`: how often there is an n.
fn median(count: &[u32; 256], many: usize) -> u8 {
    let nth = |n: usize| {
        let mut sum = 0;
        for (value, one) in count.iter().enumerate() {
            sum += *one as usize;
            if sum > n {
                return value;
            }
        }
        0
    };
    ((nth((many - 1) / 2) + nth(many / 2)) / 2) as u8
}

/// The colour that most of these dots have: blue, green, red.
pub fn ground_of(dots: impl Iterator<Item = Dot> + Clone) -> [u8; 3] {
    let bin =
        |[b, g, r, _]: Dot| (b as usize >> 3) << 10 | (g as usize >> 3) << 5 | r as usize >> 3;
    let mut bins = vec![0u32; 1 << 15];
    for dot in dots.clone() {
        bins[bin(dot)] += 1;
    }
    let mut best = 0;
    for (n, many) in bins.iter().enumerate() {
        if *many > bins[best] {
            best = n;
        }
    }
    let many = bins[best] as usize;
    if many == 0 {
        return [0; 3];
    }
    let mut counts = [[0u32; 256]; 3];
    for dot in dots.filter(|dot| bin(*dot) == best) {
        for n in 0..3 {
            counts[n][dot[n] as usize] += 1;
        }
    }
    [0, 1, 2].map(|n| median(&counts[n], many))
}

/// The colour that most of a picture has: blue, green, red.
pub fn ground(px: View) -> [u8; 3] {
    let step = (((px.wide * px.high) as f64 / 40000.0).sqrt() as usize).max(1);
    ground_of(
        (0..px.high)
            .step_by(step)
            .flat_map(move |y| px.line(y).iter().step_by(step).copied()),
    )
}

/// How many colours a picture has, and how evenly they share it: 0 when it has only one.
pub fn variety(px: View) -> f64 {
    let mut bins = vec![0u32; 1 << 12];
    for [b, g, r, _] in px.lines().flatten().copied() {
        bins[(b as usize >> 4) << 8 | (g as usize >> 4) << 4 | r as usize >> 4] += 1;
    }
    let all = (px.wide * px.high) as f64;
    -bins
        .iter()
        .map(|one| *one as f64 / all)
        .filter(|share| *share > 0.002)
        .map(|share| share * share.ln())
        .sum::<f64>()
}

/// Hue (0 to 179), how full a colour is, and how light, as OpenCV counts them.
pub fn hsv([b, g, r, _]: Dot) -> [u8; 3] {
    static TABLES: std::sync::LazyLock<[[i32; 256]; 2]> = std::sync::LazyLock::new(|| {
        let part = |over: f64| -> [i32; 256] {
            std::array::from_fn(|n| match n {
                0 => 0,
                n => (over / n as f64).round_ties_even() as i32,
            })
        };
        [part((255 << 12) as f64), part((180 << 12) as f64 / 6.0)]
    });
    let [fulls, hues] = &*TABLES;
    let (light, dark) = (b.max(g).max(r), b.min(g).min(r));
    let gap = (light - dark) as i32;
    let full = (gap * fulls[light as usize] + (1 << 11)) >> 12;
    let (b, g, r) = (b as i32, g as i32, r as i32);
    let hue = if light as i32 == r {
        g - b
    } else if light as i32 == g {
        b - r + 2 * gap
    } else {
        r - g + 4 * gap
    };
    let hue = (hue * hues[gap as usize] + (1 << 11)) >> 12;
    let hue = if hue < 0 { hue + 180 } else { hue };
    [hue as u8, full as u8, light]
}

/// How much of an old line or row counts for each new one.
type Shares = Vec<Vec<(usize, f32)>>;

fn shares(from: usize, to: usize) -> Shares {
    let scale = 1.0 / (to as f64 / from as f64);
    (0..to)
        .map(|n| {
            let first = n as f64 * scale;
            let last = first + scale;
            let cell = scale.min(from as f64 - first);
            let to = (last.floor() as usize).min(from - 1);
            let begin = (first.ceil() as usize).min(to);
            let mut out = vec![];
            if begin as f64 - first > 1e-3 {
                out.push((begin - 1, ((begin as f64 - first) / cell) as f32));
            }
            out.extend((begin..to).map(|at| (at, (1.0 / cell) as f32)));
            if last - to as f64 > 1e-3 {
                let part = (last - to as f64).min(1.0).min(cell);
                out.push((to, (part / cell) as f32));
            }
            out
        })
        .collect()
}

/// The nearest whole number, the even one when both are as near, and no more than a byte can hold.
fn byte(value: f32) -> u8 {
    value.round_ties_even().clamp(0.0, 255.0) as u8
}

/// A smaller copy, in which every dot is the mean of those that it stands for.
pub fn smaller(px: View, wide: usize, high: usize) -> Dots {
    if (wide, high) == (px.wide, px.high) {
        return px.own();
    }
    let scale = |from: usize, to: usize| 1.0 / (to as f64 / from as f64);
    let (across, down) = (scale(px.wide, wide), scale(px.high, high));
    let (a, d) = (across.round_ties_even(), down.round_ties_even());
    if (across - a).abs() < f64::EPSILON && (down - d).abs() < f64::EPSILON {
        return whole_parts(px, wide, high, a as usize, d as usize);
    }
    let (across, down) = (shares(px.wide, wide), shares(px.high, high));
    let mut out = Dots::new(wide, high, [0, 0, 0, 255]);
    let mut line = vec![[0f32; 3]; wide];
    let mut sums = vec![[0f32; 3]; wide];
    for (y, parts) in down.iter().enumerate() {
        for (n, (from, much)) in parts.iter().enumerate() {
            let old = px.line(*from);
            for (one, parts) in line.iter_mut().zip(&across) {
                let mut now = [0f32; 3];
                for (x, much) in parts {
                    let dot = old[*x];
                    for (now, part) in now.iter_mut().zip(dot) {
                        *now += part as f32 * much;
                    }
                }
                *one = now;
            }
            for (sum, one) in sums.iter_mut().zip(&line) {
                for (sum, one) in sum.iter_mut().zip(one) {
                    *sum = if n == 0 {
                        much * one
                    } else {
                        *sum + much * one
                    };
                }
            }
        }
        for (dot, sum) in out.dots[y * wide..].iter_mut().zip(&sums) {
            *dot = [byte(sum[0]), byte(sum[1]), byte(sum[2]), 255];
        }
    }
    out
}

/// The same when each new dot stands for exactly so many old ones.
fn whole_parts(px: View, wide: usize, high: usize, across: usize, down: usize) -> Dots {
    let mut out = Dots::new(wide, high, [0, 0, 0, 255]);
    let scale = 1.0 / (across * down) as f32;
    for y in 0..high {
        for x in 0..wide {
            let mut sums = [0i32; 3];
            for line in y * down..(y + 1) * down {
                for dot in &px.line(line)[x * across..(x + 1) * across] {
                    for (sum, part) in sums.iter_mut().zip(dot) {
                        *sum += *part as i32;
                    }
                }
            }
            let mean = |sum: i32| {
                if (across, down) == (2, 2) {
                    ((sum + 2) >> 2) as u8
                } else {
                    byte(sum as f32 * scale)
                }
            };
            out.dots[y * wide + x] = [mean(sums[0]), mean(sums[1]), mean(sums[2]), 255];
        }
    }
    out
}
