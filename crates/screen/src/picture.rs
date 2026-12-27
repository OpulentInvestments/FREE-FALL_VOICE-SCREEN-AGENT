//! Pictures of the screen, and what is computed with them. All of it gives the same dots as Pillow, with which the limits were measured.

/// Left, top, right, bottom.
pub type Box4 = [i32; 4];

/// Red, green and blue of each dot, line after line.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Picture {
    pub wide: usize,
    pub high: usize,
    pub dots: Vec<[u8; 3]>,
}

/// How bright each dot is.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Grey {
    pub wide: usize,
    pub high: usize,
    pub dots: Vec<u8>,
}

/// How a picture gets another size.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Filter {
    /// Only one dot of all that fall together.
    Nearest,
    /// Their mean.
    Box,
    Bilinear,
    /// What Pillow takes when nothing is said.
    Bicubic,
    Lanczos,
}

impl Filter {
    fn support(self) -> f64 {
        match self {
            Filter::Nearest => 0.0,
            Filter::Box => 0.5,
            Filter::Bilinear => 1.0,
            Filter::Bicubic => 2.0,
            Filter::Lanczos => 3.0,
        }
    }

    fn weight(self, x: f64) -> f64 {
        let far = x.abs();
        match self {
            Filter::Nearest => 0.0,
            Filter::Box => (x > -0.5 && x <= 0.5) as u8 as f64,
            Filter::Bilinear => (1.0 - far).max(0.0),
            Filter::Bicubic => {
                const A: f64 = -0.5;
                if far < 1.0 {
                    ((A + 2.0) * far - (A + 3.0)) * far * far + 1.0
                } else if far < 2.0 {
                    (((far - 5.0) * far + 8.0) * far - 4.0) * A
                } else {
                    0.0
                }
            }
            Filter::Lanczos => {
                let sinc = |x: f64| {
                    if x == 0.0 {
                        1.0
                    } else {
                        let x = x * std::f64::consts::PI;
                        x.sin() / x
                    }
                };
                if (-3.0..3.0).contains(&x) {
                    sinc(x) * sinc(x / 3.0)
                } else {
                    0.0
                }
            }
        }
    }
}

const PRECISION: u32 = 32 - 8 - 2;

/// For each new dot: where the old ones begin that count for it, and how much each of them does.
fn shares(from: usize, to: usize, filter: Filter) -> Vec<(usize, Vec<f64>)> {
    let scale = from as f64 / to as f64;
    let wider = scale.max(1.0);
    let support = filter.support() * wider;
    (0..to)
        .map(|n| {
            let middle = (n as f64 + 0.5) * scale;
            let first = ((middle - support + 0.5) as i64).max(0) as usize;
            let last = ((middle + support + 0.5) as i64).min(from as i64) as usize;
            let mut all: Vec<f64> = (first..last)
                .map(|x| filter.weight((x as f64 - middle + 0.5) * (1.0 / wider)))
                .collect();
            let sum: f64 = all.iter().sum();
            if sum != 0.0 {
                all.iter_mut().for_each(|one| *one /= sum);
            }
            (first, all)
        })
        .collect()
}

fn whole(shares: Vec<(usize, Vec<f64>)>) -> Vec<(usize, Vec<i32>)> {
    let part = |one: f64| {
        let one = one * (1u32 << PRECISION) as f64;
        (if one < 0.0 { one - 0.5 } else { one + 0.5 }) as i32
    };
    shares
        .into_iter()
        .map(|(first, all)| (first, all.into_iter().map(part).collect()))
        .collect()
}

/// One dot, whatever it is made of.
trait Dot: Copy + Default {
    const PARTS: usize;
    fn part(self, n: usize) -> u8;
    fn made(parts: &[u8; 3]) -> Self;
}

impl Dot for u8 {
    const PARTS: usize = 1;
    fn part(self, _: usize) -> u8 {
        self
    }
    fn made(parts: &[u8; 3]) -> u8 {
        parts[0]
    }
}

impl Dot for [u8; 3] {
    const PARTS: usize = 3;
    fn part(self, n: usize) -> u8 {
        self[n]
    }
    fn made(parts: &[u8; 3]) -> [u8; 3] {
        *parts
    }
}

fn mixed<D: Dot>(share: &[i32], at: impl Fn(usize) -> D) -> D {
    let mut sums = [1i32 << (PRECISION - 1); 3];
    for (n, part) in share.iter().enumerate() {
        let dot = at(n);
        for (one, sum) in sums.iter_mut().enumerate().take(D::PARTS) {
            *sum = sum.wrapping_add(dot.part(one) as i32 * part);
        }
    }
    D::made(&sums.map(|sum| (sum >> PRECISION).clamp(0, 255) as u8))
}

fn resized<D: Dot>(
    dots: &[D],
    (wide, high): (usize, usize),
    (to_wide, to_high): (usize, usize),
    filter: Filter,
) -> Vec<D> {
    if (wide, high) == (to_wide, to_high) {
        return dots.to_vec();
    }
    if wide == 0 || high == 0 {
        return vec![D::default(); to_wide * to_high];
    }
    if filter == Filter::Nearest {
        let place = |to: usize, from: usize| -> Vec<usize> {
            let step = from as f64 / to as f64;
            // Added up as Pillow does it, with the same small errors
            let mut at = step * 0.5;
            (0..to)
                .map(|_| {
                    let now = (at as usize).min(from - 1);
                    at += step;
                    now
                })
                .collect()
        };
        let (across, down) = (place(to_wide, wide), place(to_high, high));
        return down
            .iter()
            .flat_map(|y| across.iter().map(move |x| dots[y * wide + x]))
            .collect();
    }
    let across = |now: Vec<D>| -> Vec<D> {
        if to_wide == wide {
            return now;
        }
        let shares = whole(shares(wide, to_wide, filter));
        now.chunks_exact(wide)
            .flat_map(|line| {
                shares
                    .iter()
                    .map(|(first, share)| mixed(share, |n| line[first + n]))
            })
            .collect()
    };
    let down = |now: Vec<D>, wide: usize| -> Vec<D> {
        if to_high == high {
            return now;
        }
        let shares = whole(shares(high, to_high, filter));
        let now = &now;
        shares
            .iter()
            .flat_map(|(first, share)| {
                (0..wide).map(move |x| mixed(share, |n| now[(first + n) * wide + x]))
            })
            .collect()
    };
    // Both ways are rounded, so it matters which one comes first. Pillow 13 goes down first when that leaves far fewer lines. Measured
    let (less_wide, less_high) = (wide as i64 - to_wide as i64, high as i64 - to_high as i64);
    if less_high > 0 && less_high > 2 * less_wide {
        across(down(dots.to_vec(), wide))
    } else {
        down(across(dots.to_vec()), to_wide)
    }
}

fn cropped<D: Dot>(dots: &[D], wide: usize, high: usize, part: Box4) -> (usize, usize, Vec<D>) {
    let [l, t, r, b] = part;
    let (to_wide, to_high) = (
        (r - l).unsigned_abs() as usize,
        (b - t).unsigned_abs() as usize,
    );
    let mut out = vec![D::default(); to_wide * to_high];
    for y in 0..to_high {
        let from = t as i64 + y as i64;
        if !(0..high as i64).contains(&from) {
            continue;
        }
        // What lies outside of the picture is black
        let (first, last) = (
            (l as i64).max(0),
            (l as i64 + to_wide as i64).min(wide as i64),
        );
        if first < last {
            let line = from as usize * wide;
            let to = y * to_wide + (first - l as i64) as usize;
            out[to..to + (last - first) as usize]
                .copy_from_slice(&dots[line + first as usize..line + last as usize]);
        }
    }
    (to_wide, to_high, out)
}

/// Fill a box, with its right and lower edge.
fn painted<D: Copy>(dots: &mut [D], wide: usize, high: usize, part: Box4, with: D) {
    let [l, t, r, b] = part;
    let (first, last) = (l.max(0) as usize, (r + 1).clamp(0, wide as i32) as usize);
    for y in t.max(0)..(b + 1).min(high as i32) {
        if first < last {
            let line = y as usize * wide;
            dots[line + first..line + last].fill(with);
        }
    }
}

impl Picture {
    pub fn new(wide: usize, high: usize) -> Picture {
        Picture {
            wide,
            high,
            dots: vec![[0; 3]; wide * high],
        }
    }

    /// From what Windows gives: blue, green, red and one byte without a meaning.
    pub fn from_windows(wide: usize, high: usize, bytes: &[u8]) -> Picture {
        Picture {
            wide,
            high,
            dots: bytes
                .as_chunks::<4>()
                .0
                .iter()
                .map(|one| [one[2], one[1], one[0]])
                .collect(),
        }
    }

    pub fn grey(&self) -> Grey {
        let bright = |[r, g, b]: &[u8; 3]| {
            ((*r as u32 * 19595 + *g as u32 * 38470 + *b as u32 * 7471 + 0x8000) >> 16) as u8
        };
        Grey {
            wide: self.wide,
            high: self.high,
            dots: self.dots.iter().map(bright).collect(),
        }
    }

    pub fn crop(&self, part: Box4) -> Picture {
        let (wide, high, dots) = cropped(&self.dots, self.wide, self.high, part);
        Picture { wide, high, dots }
    }

    pub fn resize(&self, wide: usize, high: usize, filter: Filter) -> Picture {
        Picture {
            wide,
            high,
            dots: resized(&self.dots, (self.wide, self.high), (wide, high), filter),
        }
    }

    /// Fill a box, with its right and lower edge.
    pub fn fill(&mut self, part: Box4, with: [u8; 3]) {
        painted(&mut self.dots, self.wide, self.high, part, with);
    }
}

impl Grey {
    pub fn new(wide: usize, high: usize) -> Grey {
        Grey {
            wide,
            high,
            dots: vec![0; wide * high],
        }
    }

    pub fn crop(&self, part: Box4) -> Grey {
        let (wide, high, dots) = cropped(&self.dots, self.wide, self.high, part);
        Grey { wide, high, dots }
    }

    pub fn resize(&self, wide: usize, high: usize, filter: Filter) -> Grey {
        Grey {
            wide,
            high,
            dots: resized(&self.dots, (self.wide, self.high), (wide, high), filter),
        }
    }

    pub fn fill(&mut self, part: Box4, with: u8) {
        painted(&mut self.dots, self.wide, self.high, part, with);
    }

    /// How far each dot is from that of another picture. It is as large as the smaller one of both.
    pub fn difference(&self, other: &Grey) -> Grey {
        let (wide, high) = (self.wide.min(other.wide), self.high.min(other.high));
        let line = |one: &Grey, y: usize| y * one.wide..y * one.wide + wide;
        let dots = (0..high)
            .flat_map(|y| {
                let (a, b) = (&self.dots[line(self, y)], &other.dots[line(other, y)]);
                a.iter().zip(b).map(|(a, b)| a.abs_diff(*b))
            })
            .collect();
        Grey { wide, high, dots }
    }

    pub fn mean(&self) -> f64 {
        let sum: u64 = self.dots.iter().map(|one| *one as u64).sum();
        sum as f64 / self.dots.len().max(1) as f64
    }

    /// How many dots are brighter than this.
    pub fn above(&self, limit: u8) -> usize {
        self.dots.iter().filter(|one| **one > limit).count()
    }

    /// Smaller by a whole number: each new dot is the mean of so many across and down. What is left at the edge counts for itself.
    pub fn reduce(&self, by: usize) -> Grey {
        let by = by.max(1);
        let (wide, high) = (self.wide.div_ceil(by), self.high.div_ceil(by));
        let mut dots = Vec::with_capacity(wide * high);
        for y in 0..high {
            for x in 0..wide {
                let across = x * by..(x * by + by).min(self.wide);
                let down = y * by..(y * by + by).min(self.high);
                let many = (across.len() * down.len()) as u32;
                let lines = down.map(|y| &self.dots[y * self.wide..][across.clone()]);
                let sum: u32 = lines.flatten().map(|one| *one as u32).sum();
                // Divided as Pillow does it, by a product
                let part = (4_294_967_296.0 / (256 * many) as f32) as u32;
                dots.push((((sum + many / 2) as u64 * part as u64) >> 24) as u8);
            }
        }
        Grey { wide, high, dots }
    }

    /// Lines become columns.
    pub fn transpose(&self) -> Grey {
        let dots = (0..self.wide)
            .flat_map(|x| (0..self.high).map(move |y| self.dots[y * self.wide + x]))
            .collect();
        Grey {
            wide: self.high,
            high: self.wide,
            dots,
        }
    }

    /// The mean of each column, with the digits that Pillow keeps.
    pub fn columns(&self) -> Vec<f64> {
        let part = 1.0 / self.high as f64;
        let mut sums = vec![0.0f64; self.wide];
        for line in self.dots.chunks_exact(self.wide.max(1)) {
            for (sum, dot) in sums.iter_mut().zip(line) {
                *sum += *dot as f64 * part;
            }
        }
        sums.into_iter().map(|sum| sum as f32 as f64).collect()
    }

    /// The darkest and the brightest one.
    pub fn extremes(&self) -> (u8, u8) {
        let least = self.dots.iter().min().copied().unwrap_or(0);
        (least, self.dots.iter().max().copied().unwrap_or(0))
    }
}
