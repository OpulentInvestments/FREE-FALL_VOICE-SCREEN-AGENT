//! Points and rectangles. `Rect` has fractions, `Area` is one of whole pixels, whose right and bottom edge are the last pixel in it, as in Qt.

use std::ops::{Add, AddAssign, Mul, Sub};

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Point {
    pub x: f64,
    pub y: f64,
}

pub const fn at(x: f64, y: f64) -> Point {
    Point { x, y }
}

impl Point {
    pub fn length(self) -> f64 {
        self.x.hypot(self.y)
    }

    /// The nearest whole pixel.
    pub fn rounded(self) -> (i32, i32) {
        (nearest(self.x), nearest(self.y))
    }
}

/// `qRound`: a half goes away from zero.
pub fn nearest(value: f64) -> i32 {
    if value >= 0.0 {
        (value + 0.5) as i32
    } else {
        -((0.5 - value) as i32)
    }
}

/// Python's `round` to a whole number: a half goes to the even one.
pub fn even(value: f64) -> i32 {
    value.round_ties_even() as i32
}

impl Add for Point {
    type Output = Point;
    fn add(self, other: Point) -> Point {
        at(self.x + other.x, self.y + other.y)
    }
}

impl AddAssign for Point {
    fn add_assign(&mut self, other: Point) {
        *self = *self + other;
    }
}

impl Sub for Point {
    type Output = Point;
    fn sub(self, other: Point) -> Point {
        at(self.x - other.x, self.y - other.y)
    }
}

impl Mul<f64> for Point {
    type Output = Point;
    fn mul(self, by: f64) -> Point {
        at(self.x * by, self.y * by)
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Rect {
    pub x: f64,
    pub y: f64,
    pub w: f64,
    pub h: f64,
}

pub const fn rect(x: f64, y: f64, w: f64, h: f64) -> Rect {
    Rect { x, y, w, h }
}

impl Rect {
    /// All around a point.
    pub fn around(centre: Point, across: f64, down: f64) -> Rect {
        rect(centre.x - across, centre.y - down, 2.0 * across, 2.0 * down)
    }

    pub fn left(self) -> f64 {
        self.x
    }

    pub fn top(self) -> f64 {
        self.y
    }

    pub fn right(self) -> f64 {
        self.x + self.w
    }

    pub fn bottom(self) -> f64 {
        self.y + self.h
    }

    pub fn centre(self) -> Point {
        at(self.x + self.w / 2.0, self.y + self.h / 2.0)
    }

    /// Its edges moved by so much, left, top, right and bottom.
    pub fn adjusted(self, left: f64, top: f64, right: f64, bottom: f64) -> Rect {
        rect(
            self.x + left,
            self.y + top,
            self.w + right - left,
            self.h + bottom - top,
        )
    }

    /// Larger on all sides.
    pub fn grown(self, by: f64) -> Rect {
        self.adjusted(-by, -by, by, by)
    }

    pub fn moved(self, by: Point) -> Rect {
        rect(self.x + by.x, self.y + by.y, self.w, self.h)
    }

    pub fn empty(self) -> bool {
        self.w <= 0.0 || self.h <= 0.0
    }

    fn null(self) -> bool {
        self.w == 0.0 && self.h == 0.0
    }

    pub fn united(self, other: Rect) -> Rect {
        if self.null() {
            return other;
        }
        if other.null() {
            return self;
        }
        let (x, y) = (self.x.min(other.x), self.y.min(other.y));
        rect(
            x,
            y,
            self.right().max(other.right()) - x,
            self.bottom().max(other.bottom()) - y,
        )
    }

    pub fn intersects(self, other: Rect) -> bool {
        !self.null()
            && !other.null()
            && self.x < other.right()
            && other.x < self.right()
            && self.y < other.bottom()
            && other.y < self.bottom()
    }

    /// The edge belongs to it.
    pub fn contains(self, point: Point) -> bool {
        !self.null()
            && point.x >= self.x
            && point.x <= self.right()
            && point.y >= self.y
            && point.y <= self.bottom()
    }

    /// The smallest one of whole pixels that covers it.
    pub fn whole(self) -> Area {
        let (left, top) = (self.x.floor() as i32, self.y.floor() as i32);
        let (right, bottom) = (self.right().ceil() as i32, self.bottom().ceil() as i32);
        Area {
            x: left,
            y: top,
            w: right - left,
            h: bottom - top,
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct Area {
    pub x: i32,
    pub y: i32,
    pub w: i32,
    pub h: i32,
}

pub const fn area(x: i32, y: i32, w: i32, h: i32) -> Area {
    Area { x, y, w, h }
}

impl Area {
    pub fn left(self) -> i32 {
        self.x
    }

    pub fn top(self) -> i32 {
        self.y
    }

    /// The last pixel in it.
    pub fn right(self) -> i32 {
        self.x + self.w - 1
    }

    /// The last pixel in it.
    pub fn bottom(self) -> i32 {
        self.y + self.h - 1
    }

    pub fn centre(self) -> (i32, i32) {
        ((self.x + self.right()) / 2, (self.y + self.bottom()) / 2)
    }

    pub fn empty(self) -> bool {
        self.w <= 0 || self.h <= 0
    }

    pub fn moved(self, x: i32, y: i32) -> Area {
        area(self.x + x, self.y + y, self.w, self.h)
    }

    pub fn adjusted(self, left: i32, top: i32, right: i32, bottom: i32) -> Area {
        area(
            self.x + left,
            self.y + top,
            self.w + right - left,
            self.h + bottom - top,
        )
    }

    pub fn contains(self, x: i32, y: i32) -> bool {
        x >= self.x && x < self.x + self.w && y >= self.y && y < self.y + self.h
    }

    pub fn united(self, other: Area) -> Area {
        if self.empty() {
            return other;
        }
        if other.empty() {
            return self;
        }
        let (x, y) = (self.x.min(other.x), self.y.min(other.y));
        area(
            x,
            y,
            (self.x + self.w).max(other.x + other.w) - x,
            (self.y + self.h).max(other.y + other.h) - y,
        )
    }

    pub fn common(self, other: Area) -> Area {
        let (x, y) = (self.x.max(other.x), self.y.max(other.y));
        let (w, h) = (
            (self.x + self.w).min(other.x + other.w) - x,
            (self.y + self.h).min(other.y + other.h) - y,
        );
        if w <= 0 || h <= 0 {
            Area::default()
        } else {
            area(x, y, w, h)
        }
    }

    pub fn fine(self) -> Rect {
        rect(self.x as f64, self.y as f64, self.w as f64, self.h as f64)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn whole_pixels_end_with_the_last_one() {
        let one = area(0, 0, 1920, 1080);
        assert_eq!((one.right(), one.bottom()), (1919, 1079));
        assert_eq!(one.centre(), (959, 539));
        assert_eq!(area(-1920, -40, 1920, 1080).centre(), (-960, 499));
        assert_eq!(area(-5, 0, 4, 1).centre(), (-3, 0));
        assert_eq!(rect(1.2, 1.0, 2.0, 2.0).whole(), area(1, 1, 3, 2));
    }

    #[test]
    fn halves_are_rounded_as_there() {
        assert_eq!((nearest(2.5), nearest(-2.5), nearest(-0.4)), (3, -3, 0));
        assert_eq!((even(2.5), even(3.5), even(-2.5)), (2, 4, -2));
    }
}
