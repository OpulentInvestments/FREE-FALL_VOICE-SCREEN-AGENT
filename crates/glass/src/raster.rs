//! From shapes to pixels: how much of each pixel a shape covers, to the exact area, and how a colour is laid over another.
//!
//! The rules are those of Qt's raster engine, so that the pictures are the same: curves cut into lines until those are near enough, their ends
//! on a grid of a 64th of a pixel, and colours of 8 bits, multiplied with their alpha. They were measured with Qt 6.12.

use crate::{
    colour::Colour,
    geometry::{Area, Point, at},
    path::{Path, Piece},
    stroke::outline,
};

/// How places become pixels: moved, turned, larger.
#[derive(Clone, Copy, Debug)]
pub struct Way(pub [f64; 6]);

impl Default for Way {
    fn default() -> Way {
        Way([1.0, 0.0, 0.0, 1.0, 0.0, 0.0])
    }
}

impl Way {
    pub fn shifted(self, x: f64, y: f64) -> Way {
        let [a, b, c, d, e, f] = self.0;
        Way([a, b, c, d, a * x + c * y + e, b * x + d * y + f])
    }

    pub fn scaled(self, x: f64, y: f64) -> Way {
        let [a, b, c, d, e, f] = self.0;
        Way([a * x, b * x, c * y, d * y, e, f])
    }

    pub fn turned(self, degrees: f64) -> Way {
        let [a, b, c, d, e, f] = self.0;
        let (s, k) = degrees.to_radians().sin_cos();
        Way([
            a * k + c * s,
            b * k + d * s,
            c * k - a * s,
            d * k - b * s,
            e,
            f,
        ])
    }

    pub fn of(self, p: Point) -> Point {
        let [a, b, c, d, e, f] = self.0;
        at(a * p.x + c * p.y + e, b * p.x + d * p.y + f)
    }

    /// From a pixel back to where it is for the painter.
    pub fn back(self) -> Way {
        let [a, b, c, d, e, f] = self.0;
        let under = a * d - b * c;
        if under == 0.0 {
            return Way::default();
        }
        let (a, b, c, d) = (d / under, -b / under, -c / under, a / under);
        Way([a, b, c, d, -(a * e + c * f), -(b * e + d * f)])
    }

    /// Neither turned nor slanted.
    pub fn straight(self) -> bool {
        self.0[1].abs() < 1e-9 && self.0[2].abs() < 1e-9
    }

    pub fn scale(self) -> f64 {
        self.0[0].hypot(self.0[1])
    }
}

#[derive(Clone, Copy, Debug)]
struct Edge {
    /// From top to bottom.
    x: f64,
    top: f64,
    bottom: f64,
    slope: f64,
    down: bool,
}

/// A shape on the grid of the screen.
#[derive(Clone, Debug, Default)]
pub struct Shape {
    edges: Vec<Edge>,
    /// Two layers over each other are none.
    alternate: bool,
    left: f64,
    right: f64,
}

fn grid(value: f64) -> f64 {
    (value * 64.0 + 0.5).floor() / 64.0
}

fn on_grid(p: Point) -> Point {
    at(grid(p.x), grid(p.y))
}

/// How far a curve may be from the lines that it is cut into, in pixels: the sum for its two handles.
const NEAR: f64 = 0.25;
/// So often it is cut at most.
const DEEP: u32 = 9;

/// The corners of a curve when it is cut into lines. `near`: as `NEAR`, in the places of the curve.
fn cut([a, b, c, d]: [Point; 4], near: f64, deep: u32, found: &mut Vec<Point>) {
    let chord = d - a;
    // Qt takes this for the length. So a slanting piece may be further off than a straight one
    let long = chord.x.abs() + chord.y.abs();
    let (one, two) = (a - b, a - c);
    let (off, long) = if long > 1.0 {
        let beside = |p: Point| (chord.x * p.y - chord.y * p.x).abs();
        (beside(one) + beside(two), long)
    } else {
        let far = |p: Point| p.x.abs() + p.y.abs();
        (far(one) + far(two), 1.0)
    };
    if off < near * long || deep == 0 {
        return found.push(d);
    }
    let half = |a: Point, b: Point| (a + b) * 0.5;
    let (ab, bc, cd) = (half(a, b), half(b, c), half(c, d));
    let (abc, bcd) = (half(ab, bc), half(bc, cd));
    let middle = half(abc, bcd);
    cut([a, ab, abc, middle], near, deep - 1, found);
    cut([middle, bcd, cd, d], near, deep - 1, found);
}

impl Shape {
    fn new(alternate: bool) -> Shape {
        Shape {
            edges: Vec::new(),
            alternate,
            left: f64::MAX,
            right: f64::MIN,
        }
    }

    fn edge(&mut self, a: Point, b: Point) {
        self.left = self.left.min(a.x).min(b.x);
        self.right = self.right.max(a.x).max(b.x);
        if a.y == b.y {
            return;
        }
        let (from, to, down) = if a.y < b.y {
            (a, b, true)
        } else {
            (b, a, false)
        };
        self.edges.push(Edge {
            x: from.x,
            top: from.y,
            bottom: to.y,
            slope: (to.x - from.x) / (to.y - from.y),
            down,
        });
    }

    fn ring(&mut self, corners: &[Point]) {
        for (n, a) in corners.iter().enumerate() {
            self.edge(*a, corners[(n + 1) % corners.len()]);
        }
    }

    pub fn filled(path: &Path, way: Way) -> Shape {
        let mut shape = Shape::new(true);
        for corners in lines(path, way) {
            shape.ring(&corners);
        }
        shape
    }

    /// A line of this width along the path.
    pub fn stroked(path: &Path, way: Way, width: f64, round: bool) -> Shape {
        Shape {
            alternate: false,
            ..Shape::filled(&outline(path, width, round), way)
        }
    }

    /// The pixels it touches.
    pub fn area(&self) -> Area {
        if self.edges.is_empty() {
            return Area::default();
        }
        let top = self
            .edges
            .iter()
            .map(|one| one.top)
            .fold(f64::MAX, f64::min)
            .floor() as i32;
        let bottom = self
            .edges
            .iter()
            .map(|one| one.bottom)
            .fold(f64::MIN, f64::max)
            .ceil() as i32;
        let (left, right) = (self.left.floor() as i32, self.right.ceil() as i32);
        Area {
            x: left,
            y: top,
            w: right - left,
            h: bottom - top,
        }
    }

    /// Row after row: `row(y, x, how much of each pixel from x on is covered)`.
    pub fn sweep(&mut self, within: Area, mut row: impl FnMut(i32, i32, &[u8])) {
        let all = self.area().common(within);
        if all.empty() {
            return;
        }
        self.edges.sort_by(|a, b| a.top.total_cmp(&b.top));
        let wide = all.w as usize;
        let mut sums = vec![0f32; wide + 3];
        let mut cover = vec![0u8; wide];
        let (mut active, mut next): (Vec<usize>, usize) = (Vec::new(), 0);
        for y in all.y..all.y + all.h {
            let (top, bottom) = (y as f64, y as f64 + 1.0);
            while next < self.edges.len() && self.edges[next].top < bottom {
                active.push(next);
                next += 1;
            }
            active.retain(|n| self.edges[*n].bottom > top);
            if active.is_empty() {
                continue;
            }
            sums.fill(0.0);
            let (mut first, mut last) = (wide, 0usize);
            for n in &active {
                let edge = &self.edges[*n];
                let (from, to) = (edge.top.max(top), edge.bottom.min(bottom));
                if to <= from {
                    continue;
                }
                let a = edge.x + (from - edge.top) * edge.slope - all.x as f64;
                let b = edge.x + (to - edge.top) * edge.slope - all.x as f64;
                let (low, high) = add(
                    &mut sums,
                    a,
                    b,
                    if edge.down { to - from } else { from - to },
                    wide,
                );
                first = first.min(low);
                last = last.max(high);
            }
            let (mut sum, mut now) = (0f32, 0u8);
            last = last.min(wide);
            for (place, more) in cover[..last].iter_mut().zip(&sums).skip(first) {
                // Between two edges nothing changes
                if *more != 0.0 {
                    sum += more;
                    now = share(sum, self.alternate);
                }
                *place = now;
            }
            // Behind the last edge everything is the same: nothing, or cut off at the right side
            let rest = share(sum + sums[last], self.alternate);
            let end = if rest > 0 && last < wide {
                cover[last..].fill(rest);
                wide
            } else {
                last
            };
            if first < end {
                row(y, all.x + first as i32, &cover[first..end]);
            }
        }
    }
}

fn share(sum: f32, alternate: bool) -> u8 {
    // Rounded down, also below nothing: so a shape that goes the other way round covers a little more
    let mut full = ((sum * 256.0 + 0.004).floor() as i32).abs();
    if alternate {
        full &= 511;
        if full > 256 {
            full = 512 - full;
        }
    }
    full.min(255) as u8
}

/// What an edge in one row, from `a` to `b`, adds to its pixels and to all at their right side. Gives the first pixel and the one after the last.
fn add(sums: &mut [f32], a: f64, b: f64, high: f64, wide: usize) -> (usize, usize) {
    let edge = wide as f64;
    let (mut left, mut right) = if a < b { (a, b) } else { (b, a) };
    let mut high = high;
    let (mut first, mut last) = (wide, 0);
    // What lies left of the picture covers everything in the row
    if left < 0.0 {
        let out = if right <= 0.0 {
            1.0
        } else {
            -left / (right - left)
        };
        sums[0] += (high * out) as f32;
        (first, last) = (0, 1);
        if right <= 0.0 {
            return (first, last);
        }
        high *= 1.0 - out;
        left = 0.0;
    }
    if right > edge {
        if left >= edge {
            return (first.min(wide), last);
        }
        high *= (edge - left) / (right - left);
        right = edge;
    }
    let (start, end) = (left.floor(), right.ceil());
    let (n, m) = (start as usize, end as usize);
    if m <= n + 1 {
        let middle = (left + right) / 2.0 - start;
        sums[n] += (high * (1.0 - middle)) as f32;
        sums[n + 1] += (high * middle) as f32;
        return (first.min(n), last.max(n + 1));
    }
    let steep = 1.0 / (right - left);
    let from = left - start;
    let to = right - end + 1.0;
    let head = 0.5 * steep * (1.0 - from) * (1.0 - from);
    let tail = 0.5 * steep * to * to;
    sums[n] += (high * head) as f32;
    if m == n + 2 {
        sums[n + 1] += (high * (1.0 - head - tail)) as f32;
    } else {
        let second = steep * (1.5 - from);
        sums[n + 1] += (high * (second - head)) as f32;
        for one in &mut sums[n + 2..m - 1] {
            *one += (high * steep) as f32;
        }
        let before = second + (m - n - 3) as f64 * steep;
        sums[m - 1] += (high * (1.0 - before - tail)) as f32;
    }
    sums[m] += (high * tail) as f32;
    first = first.min(n);
    last = last.max(m);
    (first, last)
}

/// The corners of each part of a path when its curves are cut into lines.
fn lines(path: &Path, way: Way) -> Vec<Vec<Point>> {
    let place = |p: Point| on_grid(way.of(p));
    let near = NEAR / way.scale().max(1e-9);
    let mut found: Vec<Vec<Point>> = Vec::new();
    let mut now = at(0.0, 0.0);
    let mut corners = Vec::new();
    for piece in &path.pieces {
        match *piece {
            Piece::Move(to) => {
                found.push(vec![place(to)]);
                now = to;
            }
            Piece::Line(to) => {
                if let Some(line) = found.last_mut() {
                    line.push(place(to));
                }
                now = to;
            }
            Piece::Curve(one, two, to) => {
                cut([now, one, two, to], near, DEEP, &mut corners);
                if let Some(line) = found.last_mut() {
                    line.extend(corners.drain(..).map(place));
                }
                now = to;
            }
            Piece::Close => {}
        }
    }
    found
}

// ---- colours over colours

/// `value * share / 255` for the four parts at once.
pub fn times(value: u32, share: u32) -> u32 {
    let mut a = (value & 0x00ff_00ff) * share;
    a = (a + ((a >> 8) & 0x00ff_00ff) + 0x0080_0080) >> 8;
    a &= 0x00ff_00ff;
    let mut b = ((value >> 8) & 0x00ff_00ff) * share;
    b = b + ((b >> 8) & 0x00ff_00ff) + 0x0080_0080;
    b &= 0xff00_ff00;
    a | b
}

/// A colour that is multiplied with its alpha already, over another one.
pub fn over(under: u32, colour: u32) -> u32 {
    match colour >> 24 {
        0 if colour == 0 => under,
        255 => colour,
        alpha => colour + times(under, 255 - alpha),
    }
}

/// `opacity`: 0 to 256.
pub fn premultiplied(colour: Colour, opacity: u32) -> u32 {
    let a = colour.a as u64 * opacity as u64 / 256;
    let part =
        |one: u16| ((one as u64 * a / 65535 + 128 - ((one as u64 * a / 65535) >> 8)) >> 8) as u32;
    let alpha = ((a + 128 - (a >> 8)) >> 8) as u32;
    alpha << 24 | part(colour.r) << 16 | part(colour.g) << 8 | part(colour.b)
}

/// The colours of a gradient, in 1024 steps.
pub fn steps(stops: &[(f64, Colour)], opacity: u32) -> Vec<u32> {
    let known: Vec<(f64, [f64; 4])> = stops
        .iter()
        .map(|(place, colour)| {
            let a = (colour.a as u64 * opacity as u64 / 256) as f64;
            let part = |one: u16| one as f64 * a / 65535.0;
            (*place, [part(colour.r), part(colour.g), part(colour.b), a])
        })
        .collect();
    (0..1024)
        .map(|n| {
            let t = (n as f64 + 0.5) / 1024.0;
            let after = known.iter().position(|one| one.0 >= t);
            let mixed = match after {
                None => known.last().map_or([0.0; 4], |one| one.1),
                Some(0) => known[0].1,
                Some(n) => {
                    let ((from, a), (to, b)) = (known[n - 1], known[n]);
                    let k = (t - from) / (to - from).max(1e-9);
                    [0, 1, 2, 3].map(|n| a[n] + (b[n] - a[n]) * k)
                }
            };
            let [r, g, b, a] = mixed.map(|one| (one / 257.0 + 0.5) as u32);
            a << 24 | r << 16 | g << 8 | b
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::geometry::{Rect, area, rect};
    use std::f64::consts::PI;

    fn covered(mut shape: Shape, within: Area) -> f64 {
        let mut sum = 0.0;
        shape.sweep(within, |_, _, cover| {
            sum += cover.iter().map(|one| *one as f64 / 255.0).sum::<f64>()
        });
        sum
    }

    #[test]
    fn the_area_is_exact() {
        let big = area(-50, -50, 200, 200);
        let square = Path::rounded(rect(3.25, 4.5, 10.5, 6.25), 0.0);
        assert!((covered(Shape::filled(&square, Way::default()), big) - 65.625).abs() < 0.2);
        // The lines of a disc lie a little inside of it
        let disc = Path::ellipse(at(20.0, 20.0), 15.0, 15.0);
        let whole = covered(Shape::filled(&disc, Way::default()), big);
        assert!(whole < PI * 225.0 && whole > PI * 225.0 * 0.985, "{whole}");
        // Only one half of it is in the picture
        for within in [area(20, 0, 60, 60), area(0, 0, 20, 60)] {
            let half = covered(Shape::filled(&disc, Way::default()), within);
            assert!((half - whole / 2.0).abs() < 0.5, "{half}");
        }
    }

    #[test]
    fn a_line_has_its_width() {
        let big = area(-50, -50, 300, 300);
        let mut path = Path::new();
        path.move_to(at(10.0, 10.0)).line_to(at(110.0, 10.0));
        let plain = covered(Shape::stroked(&path, Way::default(), 4.0, false), big);
        assert!((plain - 400.0).abs() < 2.0, "{plain}");
        let round = covered(Shape::stroked(&path, Way::default(), 4.0, true), big);
        assert!((round - 400.0 - PI * 4.0).abs() < 3.0, "{round}");
        // Around a disc: the way of the pen times its width. Between the quarters Qt makes such a line a little thinner
        let ring = Path::ellipse(at(60.0, 60.0), 40.0, 40.0);
        let made = covered(Shape::stroked(&ring, Way::default(), 6.0, true), big);
        let exact = 2.0 * PI * 40.0 * 6.0;
        assert!(made > exact * 0.95 && made < exact * 1.01, "{made}");
        // One that is only a dot
        let mut dot = Path::new();
        dot.move_to(at(10.0, 10.0));
        assert_eq!(
            covered(Shape::stroked(&dot, Way::default(), 6.0, true), big),
            0.0
        );
    }

    #[test]
    fn a_shape_that_is_far_away_paints_nothing() {
        let far = Path::rounded(Rect::around(at(5000.0, 5000.0), 40.0, 40.0), 8.0);
        assert_eq!(
            covered(Shape::filled(&far, Way::default()), area(0, 0, 100, 100)),
            0.0
        );
    }

    #[test]
    fn colours_lie_over_each_other() {
        assert_eq!(over(0xff00_0000, 0xffff_ffff), 0xffff_ffff);
        assert_eq!(over(0xff10_2030, 0), 0xff10_2030);
        assert_eq!(times(0xffff_ffff, 128), 0x8080_8080);
        assert_eq!(
            premultiplied(crate::rgba(255, 255, 255, 128), 256),
            0x8080_8080
        );
        assert_eq!(over(0xff00_0000, 0x8080_8080), 0xff80_8080);
    }
}
