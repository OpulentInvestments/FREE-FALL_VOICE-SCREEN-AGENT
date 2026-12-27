//! The way around a line of some width, as Qt finds it: curves stay curves, and corners are joined round or pointed.

use crate::{
    geometry::{Point, Rect, at},
    path::{Path, Piece},
};

/// From one point to another.
#[derive(Clone, Copy, Debug)]
struct Line(Point, Point);

impl Line {
    fn way(self) -> Point {
        self.1 - self.0
    }

    fn long(self) -> f64 {
        self.way().length()
    }

    /// Against the clock from the right side, 0 to 360.
    fn angle(self) -> f64 {
        let d = self.way();
        let angle = (-d.y).atan2(d.x).to_degrees();
        if angle < 0.0 { angle + 360.0 } else { angle }
    }

    fn angle_to(self, other: Line) -> f64 {
        let turn = other.angle() - self.angle();
        if (turn - 360.0).abs() < 1e-9 {
            0.0
        } else if turn < 0.0 {
            turn + 360.0
        } else {
            turn
        }
    }

    fn moved(self, by: Point) -> Line {
        Line(self.0 + by, self.1 + by)
    }

    fn of_length(self, long: f64) -> Line {
        let now = self.long();
        if now == 0.0 {
            return self;
        }
        Line(self.0, self.0 + self.way() * (long / now))
    }

    /// Where two lines meet, and whether that is within both of them. None when they run side by side.
    fn meets(self, other: Line) -> Option<(Point, bool)> {
        let (a, b, c) = (self.way(), other.0 - other.1, self.0 - other.0);
        let under = a.y * b.x - a.x * b.y;
        if under == 0.0 || !under.is_finite() {
            return None;
        }
        let one = (b.y * c.x - b.x * c.y) / under;
        let two = (a.x * c.y - a.y * c.x) / under;
        Some((
            self.0 + a * one,
            (0.0..=1.0).contains(&one) && (0.0..=1.0).contains(&two),
        ))
    }
}

/// To the left of a way, as long as one.
fn aside(way: Point) -> Point {
    let long = way.length();
    at(way.y / long, -way.x / long)
}

type Curve = [Point; 4];

fn halves([a, b, c, d]: Curve) -> (Curve, Curve) {
    let half = |a: Point, b: Point| (a + b) * 0.5;
    let (ab, bc, cd) = (half(a, b), half(b, c), half(c, d));
    let (abc, bcd) = (half(ab, bc), half(bc, cd));
    let middle = half(abc, bcd);
    ([a, ab, abc, middle], [middle, bcd, cd, d])
}

fn on([a, b, c, d]: Curve, t: f64) -> Point {
    let m = 1.0 - t;
    a * (m * m * m) + b * (3.0 * m * m * t) + c * (3.0 * m * t * t) + d * (t * t * t)
}

/// Across the way of a curve at this place.
fn across([a, b, c, d]: Curve, t: f64) -> Point {
    let m = 1.0 - t;
    let (x, y, z) = (m * m, t * m, t * t);
    let one = |a: f64, b: f64, c: f64, d: f64| (b - a) * x + (c - b) * y + (d - c) * z;
    at(one(a.y, b.y, c.y, d.y), -one(a.x, b.x, c.x, d.x))
}

fn equal(a: Point, b: Point) -> bool {
    let near = |a: f64, b: f64| (a - b).abs() * 1e12 <= a.abs().min(b.abs());
    near(a.x, b.x) && near(a.y, b.y)
}

enum Shift {
    Fine,
    Split,
    Nothing,
    HalfCircle,
}

/// The curve beside another one.
fn shift(curve: Curve, off: f64, rough: f64) -> (Shift, Curve) {
    let mut points = vec![curve[0]];
    let mut place = [0; 4];
    for n in 1..4 {
        if !equal(curve[n - 1], curve[n]) {
            points.push(curve[n]);
        }
        place[n] = points.len() - 1;
    }
    if points.len() == 1 {
        return (Shift::Nothing, curve);
    }
    let mut path = Path::new();
    path.move_to(curve[0])
        .curve_to(curve[1], curve[2], curve[3]);
    let bounds = path.bounds();
    if points.len() == 4 && bounds.w < 0.1 * off && bounds.h < 0.1 * off {
        let (u, v) = (curve[0] - curve[1], curve[2] - curve[3]);
        let long = u.x * u.x + u.y * u.y * v.x * v.x + v.y * v.y;
        let dot = u.x * v.x + u.y * v.y;
        if dot < 0.0 && dot * dot < 0.8 * long {
            return (Shift::HalfCircle, curve);
        }
    }
    let last = points.len() - 1;
    if (points[1] - points[0]).length() == 0.0 {
        return (Shift::Nothing, curve);
    }
    let mut before = aside(points[1] - points[0]);
    let mut moved = vec![points[0] + before * off];
    for n in 1..last {
        let next = aside(points[n + 1] - points[n]);
        let r = 1.0 + before.x * next.x + before.y * next.y;
        moved.push(if r.abs() <= 1e-12 {
            points[n] + before * off
        } else {
            points[n] + (before + next) * (off / r)
        });
        before = next;
    }
    moved.push(points[last] + before * off);
    let made = place.map(|n| moved[n]);
    if points.len() > 2 {
        for t in [0.25, 0.5, 0.75] {
            let (p, q) = (on(curve, t), on(made, t));
            let gap = p - q;
            if (gap.x * gap.x + gap.y * gap.y - off * off).abs() > rough * off * off {
                return (Shift::Split, made);
            }
            let normal = across(curve, t);
            let long = normal.x.abs() + normal.y.abs();
            if long != 0.0 && (normal.x * gap.y - normal.y * gap.x).abs() / long > rough * off {
                return (Shift::Split, made);
            }
        }
    }
    (Shift::Fine, made)
}

fn half_circle(curve: Curve, off: f64) -> Option<[Curve; 2]> {
    const KAPPA: f64 = 0.552_284_749_8;
    let mut normals = [Point::default(); 3];
    normals[0] = at(curve[1].y - curve[0].y, curve[0].x - curve[1].x);
    if normals[0].length() == 0.0 {
        return None;
    }
    normals[0] = normals[0] * (-1.0 / normals[0].length());
    normals[2] = at(curve[3].y - curve[2].y, curve[2].x - curve[3].x);
    if normals[2].length() == 0.0 {
        return None;
    }
    normals[2] = normals[2] * (-1.0 / normals[2].length());
    normals[1] = at(
        curve[0].x - curve[1].x - curve[2].x + curve[3].x,
        curve[0].y - curve[1].y - curve[2].y + curve[3].y,
    );
    normals[1] = normals[1] * (-1.0 / normals[1].length());
    let mut angles = [0.0; 2];
    let mut sign = 1.0;
    for n in 0..2 {
        let dot =
            (normals[n].x * normals[n + 1].x + normals[n].y * normals[n + 1].y).clamp(-1.0, 1.0);
        angles[n] = dot.acos() / std::f64::consts::PI;
    }
    if angles[0] + angles[1] > 1.0 {
        // More than half a circle
        normals[1] = normals[1] * -1.0;
        angles = angles.map(|one| 1.0 - one);
        sign = -1.0;
    }
    let circle = [
        curve[0] + normals[0] * off,
        at(
            (curve[0].x + curve[3].x) * 0.5,
            (curve[0].y + curve[3].y) * 0.5,
        ) + normals[1] * off,
        curve[3] + normals[2] * off,
    ];
    Some([0, 1].map(|n| {
        let k = 2.0 * KAPPA * sign * off * angles[n];
        [
            circle[n],
            at(
                circle[n].x + normals[n].y * k,
                circle[n].y - normals[n].x * k,
            ),
            at(
                circle[n + 1].x - normals[n + 1].y * k,
                circle[n + 1].y + normals[n + 1].x * k,
            ),
            circle[n + 1],
        ]
    }))
}

/// All curves beside this one. In a wide line they may be off by a smaller share of its width.
fn beside(curve: Curve, off: f64) -> Vec<Curve> {
    if equal(curve[0], curve[1]) && equal(curve[0], curve[2]) && equal(curve[0], curve[3]) {
        return Vec::new();
    }
    let mut rough = ROUGH.min(0.5 / off);
    const MOST: usize = 15;
    let mut found: Vec<Curve> = Vec::new();
    let mut left = vec![curve];
    while let Some(now) = left.last().copied() {
        if left.len() == 10 || found.len() == MOST - left.len() {
            rough *= 1.5;
            if rough > 2.0 {
                // It gives up: whatever comes out is taken
                while let Some(now) = left.pop() {
                    if let (Shift::Fine | Shift::Split, made) = shift(now, off, rough) {
                        found.push(made);
                    }
                }
                break;
            }
            found.clear();
            left = vec![curve];
            continue;
        }
        left.pop();
        match shift(now, off, rough) {
            (Shift::Nothing, _) => {}
            (Shift::Fine, made) => found.push(made),
            (Shift::HalfCircle, _) if MOST - found.len() >= 2 => {
                found.extend(half_circle(now, off).into_iter().flatten());
            }
            _ => {
                let (one, two) = halves(now);
                left.push(two);
                left.push(one);
            }
        }
    }
    found
}

/// How two pieces are joined, or how an end looks.
#[derive(Clone, Copy, PartialEq)]
enum Join {
    Round,
    RoundEnd,
    FlatEnd,
    Pointed,
}

struct Around {
    path: Path,
    half: f64,
    /// The last two points: where the way comes from.
    before: Point,
    last: Point,
}

impl Around {
    fn start(&mut self, to: Point) {
        (self.before, self.last) = (self.last, to);
        self.path.move_to(to);
    }

    fn line(&mut self, to: Point) {
        (self.before, self.last) = (self.last, to);
        self.path.line_to(to);
    }

    fn curve(&mut self, one: Point, two: Point, to: Point) {
        self.before = if two != to {
            two
        } else if one != to {
            one
        } else {
            self.last
        };
        self.last = to;
        self.path.curve_to(one, two, to);
    }

    fn join(&mut self, corner: Point, next: Line, how: Join) {
        if self.last == next.0 {
            return;
        }
        let before = Line(self.before, self.last);
        let meets = before.meets(next);
        let within = meets.is_some_and(|one| one.1);
        let short = Line(before.1, next.0).angle_to(before);
        match how {
            Join::FlatEnd => {
                if within || short > 90.0 + 1e-9 {
                    self.line(corner);
                }
            }
            Join::Pointed => {
                const LIMIT: f64 = 2.0;
                if within || short > 90.0 + 1e-9 {
                    self.line(corner);
                } else if let Some((point, _)) = meets
                    && (point - self.last).length() <= 2.0 * self.half * LIMIT
                {
                    self.line(point);
                } else {
                    let most = 2.0 * self.half * LIMIT;
                    let one = before.of_length(most).moved(before.way());
                    let two = next.of_length(most);
                    self.line(one.1);
                    self.line(two.moved(two.way() * -1.0).0);
                }
            }
            Join::Round => {
                if (within || short > 90.01) && next.long() > self.half {
                    self.line(corner);
                } else {
                    let flat = Line(at(0.0, 0.0), at(1.0, 0.0));
                    let (a, b) = (flat.angle_to(before), flat.angle_to(next));
                    let mut arc = Path::new();
                    arc.move_to(self.last);
                    arc.arc_to(
                        Rect::around(corner, self.half, self.half),
                        a + 90.0,
                        -(b - a).abs(),
                    );
                    for piece in arc.pieces {
                        if let Piece::Curve(one, two, to) = piece {
                            self.curve(one, two, to);
                        }
                    }
                }
            }
            Join::RoundEnd => {
                const KAPPA: f64 = 0.552_284_749_8;
                let long = KAPPA * self.half;
                let one = before.moved(before.way()).of_length(long);
                let normal = Line(corner, before.1).way();
                let two = Line(corner, before.1)
                    .moved(at(-normal.y, normal.x))
                    .of_length(long);
                self.curve(one.1, two.1, two.0);
                let two = Line(two.0, two.0 - two.way());
                let one = one.moved(next.0 - one.0);
                self.curve(two.1, one.1, one.0);
            }
        }
        self.line(next.0);
    }

    /// One side of a line. Gives where it began, and whether the line comes back to its beginning.
    fn side(&mut self, pieces: &[Piece], first: Option<Join>, join: Join) -> (Option<Line>, bool) {
        let Some(Piece::Move(start)) = pieces.first().copied() else {
            return (None, false);
        };
        let mut now = start;
        let mut began: Option<Line> = None;
        for piece in &pieces[1..] {
            let (first_line, to) = match *piece {
                Piece::Line(to) if to != now => {
                    let line = Line(now, to);
                    (line.moved(aside(line.way()) * self.half), to)
                }
                Piece::Curve(one, two, to) => {
                    let made = beside([now, one, two, to], self.half);
                    if made.is_empty() {
                        now = to;
                        continue;
                    }
                    let tangent = if one != now {
                        Line(now, one)
                    } else if two != now {
                        Line(now, two)
                    } else {
                        Line(now, to)
                    };
                    let tangent = tangent.moved(made[0][0] - now);
                    self.begin(now, tangent, &mut began, first, join);
                    for [_, one, two, to] in made {
                        self.curve(one, two, to);
                    }
                    now = to;
                    continue;
                }
                _ => continue,
            };
            self.begin(now, first_line, &mut began, first, join);
            self.line(first_line.1);
            now = to;
        }
        let closed = start == now;
        if closed && let Some(line) = began {
            self.join(now, line, join);
        }
        (began, closed)
    }

    fn begin(
        &mut self,
        corner: Point,
        line: Line,
        began: &mut Option<Line>,
        first: Option<Join>,
        join: Join,
    ) {
        if began.is_some() {
            return self.join(corner, line, join);
        }
        match first {
            Some(end) => self.join(corner, line, end),
            None => self.start(line.0),
        }
        *began = Some(line);
    }
}

fn reversed(pieces: &[Piece]) -> Vec<Piece> {
    let mut points = Vec::new();
    for piece in pieces {
        match *piece {
            Piece::Move(to) | Piece::Line(to) => points.push(to),
            Piece::Curve(_, _, to) => points.push(to),
            Piece::Close => {}
        }
    }
    let mut found = vec![Piece::Move(points[points.len() - 1])];
    for (n, piece) in pieces.iter().enumerate().skip(1).rev() {
        match *piece {
            Piece::Curve(one, two, _) => found.push(Piece::Curve(two, one, points[n - 1])),
            _ => found.push(Piece::Line(points[n - 1])),
        }
    }
    found
}

/// How far a curve beside another one may be off at most, as a share of the width.
const ROUGH: f64 = 0.25;

/// The shape of a line of this width. It is to be filled as a whole, whatever overlaps.
pub fn outline(path: &Path, width: f64, round: bool) -> Path {
    let (join, end) = if round {
        (Join::Round, Join::RoundEnd)
    } else {
        (Join::Pointed, Join::FlatEnd)
    };
    let mut around = Around {
        path: Path::new(),
        half: width / 2.0,
        before: Point::default(),
        last: Point::default(),
    };
    let mut parts: Vec<Vec<Piece>> = Vec::new();
    for piece in &path.pieces {
        match piece {
            Piece::Move(_) => parts.push(vec![*piece]),
            Piece::Close => {}
            _ => {
                if let Some(part) = parts.last_mut() {
                    part.push(*piece);
                }
            }
        }
    }
    for part in parts {
        if part.len() < 2 {
            continue;
        }
        if part_is_a_dot(&part) {
            if let (true, Piece::Move(centre)) = (round, part[0]) {
                let mut dot = Path::ellipse(centre, width / 2.0, width / 2.0);
                around.path.pieces.append(&mut dot.pieces);
            }
            continue;
        }
        let (began, closed) = around.side(&part, None, join);
        let back = reversed(&part);
        around.side(&back, (!closed).then_some(end), join);
        if let (false, Some(line), Piece::Move(start)) = (closed, began, part[0]) {
            around.join(start, line, end);
        }
    }
    around.path
}

fn part_is_a_dot(part: &[Piece]) -> bool {
    let Piece::Move(start) = part[0] else {
        return false;
    };
    part[1..].iter().all(|piece| match *piece {
        Piece::Line(to) => to == start,
        Piece::Curve(one, two, to) => one == start && two == start && to == start,
        _ => true,
    })
}
