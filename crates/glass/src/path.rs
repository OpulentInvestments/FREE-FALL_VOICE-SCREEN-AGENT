//! Shapes made of lines and curves. Their length, and the point after a share of it, are found the way Qt finds them, because the pen follows them.

use crate::geometry::{Point, Rect, at, rect};

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Piece {
    Move(Point),
    Line(Point),
    Curve(Point, Point, Point),
    Close,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Path {
    pub pieces: Vec<Piece>,
    from: Point,
    now: Point,
}

#[derive(Clone, Copy)]
struct Bezier(Point, Point, Point, Point);

fn middle(a: Point, b: Point) -> Point {
    (a + b) * 0.5
}

impl Bezier {
    fn split(self) -> (Bezier, Bezier) {
        let Bezier(a, b, c, d) = self;
        let (ab, bc, cd) = (middle(a, b), middle(b, c), middle(c, d));
        let (abc, bcd) = (middle(ab, bc), middle(bc, cd));
        let half = middle(abc, bcd);
        (Bezier(a, ab, abc, half), Bezier(half, bcd, cd, d))
    }

    fn length(self) -> f64 {
        let Bezier(a, b, c, d) = self;
        let long = (b - a).length() + (c - b).length() + (d - c).length();
        if long - (d - a).length() > 0.01 {
            let (one, two) = self.split();
            return one.length() + two.length();
        }
        long
    }

    fn at(self, t: f64) -> Point {
        let Bezier(a, b, c, d) = self;
        let m = 1.0 - t;
        a * (m * m * m) + b * (3.0 * m * m * t) + c * (3.0 * m * t * t) + d * (t * t * t)
    }
}

impl Path {
    pub fn new() -> Path {
        Path::default()
    }

    pub fn move_to(&mut self, to: Point) -> &mut Self {
        // Only the last one of several counts
        if matches!(self.pieces.last(), Some(Piece::Move(_))) {
            self.pieces.pop();
        }
        self.pieces.push(Piece::Move(to));
        (self.from, self.now) = (to, to);
        self
    }

    fn begun(&mut self) {
        match self.pieces.last() {
            None => _ = self.move_to(at(0.0, 0.0)),
            Some(Piece::Close) => _ = self.move_to(self.now),
            _ => {}
        }
    }

    pub fn line_to(&mut self, to: Point) -> &mut Self {
        self.begun();
        if to != self.now {
            self.pieces.push(Piece::Line(to));
            self.now = to;
        }
        self
    }

    pub fn curve_to(&mut self, one: Point, two: Point, to: Point) -> &mut Self {
        self.begun();
        if !(one == self.now && two == one && to == two) {
            self.pieces.push(Piece::Curve(one, two, to));
            self.now = to;
        }
        self
    }

    /// A curve with a single handle.
    pub fn quad_to(&mut self, handle: Point, to: Point) -> &mut Self {
        self.begun();
        let from = self.now;
        self.curve_to(
            at(
                (from.x + 2.0 * handle.x) / 3.0,
                (from.y + 2.0 * handle.y) / 3.0,
            ),
            at((to.x + 2.0 * handle.x) / 3.0, (to.y + 2.0 * handle.y) / 3.0),
            to,
        )
    }

    /// A part of the ellipse in this box, in degrees: 0 is at the right side, and it goes on against the clock.
    pub fn arc_to(&mut self, within: Rect, start: f64, sweep: f64) -> &mut Self {
        let (middle, rx, ry) = (within.centre(), within.w / 2.0, within.h / 2.0);
        let on = |angle: f64| {
            let (s, c) = angle.to_radians().sin_cos();
            at(middle.x + rx * c, middle.y - ry * s)
        };
        self.line_to(on(start));
        let end = start + sweep;
        let mut angle = start;
        // Each quarter is a curve of its own
        while (end - angle).abs() > 1e-9 {
            let next = if sweep > 0.0 {
                (((angle + 1e-9) / 90.0).floor() * 90.0 + 90.0).min(end)
            } else {
                (((angle - 1e-9) / 90.0).ceil() * 90.0 - 90.0).max(end)
            };
            let step = (next - angle).to_radians();
            let pull = 4.0 / 3.0 * (step / 4.0).tan();
            let (a, b) = (on(angle), on(next));
            let ((s, c), (t, d)) = (angle.to_radians().sin_cos(), next.to_radians().sin_cos());
            self.curve_to(
                at(a.x - rx * s * pull, a.y - ry * c * pull),
                at(b.x + rx * t * pull, b.y + ry * d * pull),
                b,
            );
            angle = next;
        }
        self
    }

    pub fn close(&mut self) -> &mut Self {
        if !self.pieces.is_empty() && !matches!(self.pieces.last(), Some(Piece::Close)) {
            if self.now != self.from {
                self.pieces.push(Piece::Line(self.from));
            }
            self.pieces.push(Piece::Close);
            self.now = self.from;
        }
        self
    }

    pub fn add_rounded(&mut self, r: Rect, rx: f64, ry: f64) -> &mut Self {
        let (rx, ry) = (rx.min(r.w / 2.0).max(0.0), ry.min(r.h / 2.0).max(0.0));
        if rx <= 0.0 || ry <= 0.0 {
            return self
                .move_to(at(r.x, r.y))
                .line_to(at(r.right(), r.y))
                .line_to(at(r.right(), r.bottom()))
                .line_to(at(r.x, r.bottom()))
                .close();
        }
        let (wide, high) = (2.0 * rx, 2.0 * ry);
        self.move_to(at(r.x, r.y + ry))
            .arc_to(rect(r.x, r.y, wide, high), 180.0, -90.0)
            .arc_to(rect(r.right() - wide, r.y, wide, high), 90.0, -90.0)
            .arc_to(
                rect(r.right() - wide, r.bottom() - high, wide, high),
                0.0,
                -90.0,
            )
            .arc_to(rect(r.x, r.bottom() - high, wide, high), 270.0, -90.0)
            .close()
    }

    pub fn rounded(r: Rect, radius: f64) -> Path {
        let mut path = Path::new();
        path.add_rounded(r, radius, radius);
        path
    }

    pub fn ellipse(centre: Point, rx: f64, ry: f64) -> Path {
        let mut path = Path::new();
        path.move_to(at(centre.x + rx, centre.y))
            .arc_to(Rect::around(centre, rx, ry), 0.0, -360.0)
            .close();
        path
    }

    pub fn empty(&self) -> bool {
        self.pieces.iter().all(|one| matches!(one, Piece::Move(_)))
    }

    /// Where the pen is.
    pub fn current(&self) -> Point {
        self.now
    }

    fn curves(&self) -> Vec<(Bezier, f64)> {
        let mut now = at(0.0, 0.0);
        let mut found = Vec::new();
        for piece in &self.pieces {
            match *piece {
                Piece::Move(to) => now = to,
                Piece::Line(to) => {
                    found.push((Bezier(now, now, to, to), (to - now).length()));
                    now = to;
                }
                Piece::Curve(one, two, to) => {
                    let curve = Bezier(now, one, two, to);
                    found.push((curve, curve.length()));
                    now = to;
                }
                Piece::Close => {}
            }
        }
        found
    }

    pub fn length(&self) -> f64 {
        self.curves().iter().map(|(_, long)| long).sum()
    }

    /// Many points at once, for shares from 0 to 1.
    pub fn points(&self, shares: impl IntoIterator<Item = f64>) -> Vec<Point> {
        let curves = self.curves();
        let whole: f64 = curves.iter().map(|(_, long)| long).sum();
        shares
            .into_iter()
            .map(|share| {
                let (mut gone, last) = (0.0, curves.len().saturating_sub(1));
                for (n, (curve, long)) in curves.iter().enumerate() {
                    if n == last || (gone + long) / whole >= share {
                        return curve.at(((whole * share - gone) / long).clamp(0.0, 1.0));
                    }
                    gone += long;
                }
                self.from
            })
            .collect()
    }

    pub fn point(&self, share: f64) -> Point {
        self.points([share])[0]
    }

    /// The smallest box around it.
    pub fn bounds(&self) -> Rect {
        let mut found: Option<(f64, f64, f64, f64)> = None;
        let mut take = |p: Point| {
            found = Some(match found {
                None => (p.x, p.y, p.x, p.y),
                Some((a, b, c, d)) => (a.min(p.x), b.min(p.y), c.max(p.x), d.max(p.y)),
            });
        };
        let mut now = at(0.0, 0.0);
        for piece in &self.pieces {
            match *piece {
                Piece::Move(to) | Piece::Line(to) => {
                    take(to);
                    now = to;
                }
                Piece::Curve(one, two, to) => {
                    take(to);
                    let curve = Bezier(now, one, two, to);
                    for (a, b, c, d) in [(now.x, one.x, two.x, to.x), (now.y, one.y, two.y, to.y)] {
                        // Where it turns back
                        let (p, q, r) =
                            (-a + 3.0 * b - 3.0 * c + d, 2.0 * (a - 2.0 * b + c), b - a);
                        let ends: Vec<f64> = if p.abs() < 1e-12 {
                            if q.abs() < 1e-12 {
                                vec![]
                            } else {
                                vec![-r / q]
                            }
                        } else {
                            let under = q * q - 4.0 * p * r;
                            if under < 0.0 {
                                vec![]
                            } else {
                                vec![
                                    (-q + under.sqrt()) / (2.0 * p),
                                    (-q - under.sqrt()) / (2.0 * p),
                                ]
                            }
                        };
                        for t in ends.into_iter().filter(|t| (0.0..=1.0).contains(t)) {
                            take(curve.at(t));
                        }
                    }
                    now = to;
                }
                Piece::Close => {}
            }
        }
        found.map_or(Rect::default(), |(a, b, c, d)| rect(a, b, c - a, d - b))
    }

    pub fn moved(&self, by: Point) -> Path {
        Path {
            pieces: self
                .pieces
                .iter()
                .map(|one| match *one {
                    Piece::Move(a) => Piece::Move(a + by),
                    Piece::Line(a) => Piece::Line(a + by),
                    Piece::Curve(a, b, c) => Piece::Curve(a + by, b + by, c + by),
                    Piece::Close => Piece::Close,
                })
                .collect(),
            from: self.from + by,
            now: self.now + by,
        }
    }
}
