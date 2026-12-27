//! Pictures as Windows gives them, for what is looked at many times a second. None of them ever leaves this PC.

use crate::picture::Box4;

/// Blue, green, red, and one byte without a meaning.
pub type Dot = [u8; 4];

/// A part of a picture. It is only looked at.
#[derive(Clone, Copy)]
pub struct View<'a> {
    pub wide: usize,
    pub high: usize,
    dots: &'a [Dot],
    /// Dots from one line to the next.
    step: usize,
}

/// A picture of its own.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Dots {
    pub wide: usize,
    pub high: usize,
    pub dots: Vec<Dot>,
}

impl<'a> View<'a> {
    pub fn new(dots: &'a [Dot], wide: usize, high: usize) -> View<'a> {
        View {
            wide,
            high,
            dots: &dots[..wide * high],
            step: wide,
        }
    }

    /// A part of it: left, top, right, bottom. What is outside of the picture is left out.
    pub fn cut(self, [l, t, r, b]: Box4) -> View<'a> {
        let inside = |at: i32, most: usize| (at.max(0) as usize).min(most);
        let (l, r) = (inside(l, self.wide), inside(r, self.wide));
        let (t, b) = (inside(t, self.high), inside(b, self.high));
        let (wide, high) = (r.saturating_sub(l), b.saturating_sub(t));
        let dots = if wide == 0 || high == 0 {
            &[]
        } else {
            &self.dots[t * self.step + l..(b - 1) * self.step + r]
        };
        View {
            wide,
            high: if wide == 0 { 0 } else { high },
            dots,
            step: self.step,
        }
    }

    /// All dots from its first to its last one, with those between its lines, and how many there are from one line to the next.
    pub fn raw(self) -> (&'a [Dot], usize) {
        (self.dots, self.step)
    }

    pub fn line(self, y: usize) -> &'a [Dot] {
        &self.dots[y * self.step..y * self.step + self.wide]
    }

    pub fn lines(self) -> impl Iterator<Item = &'a [Dot]> {
        (0..self.high).map(move |y| self.line(y))
    }

    pub fn at(self, x: usize, y: usize) -> Dot {
        self.line(y)[x]
    }

    pub fn own(self) -> Dots {
        let mut dots = Vec::with_capacity(self.wide * self.high);
        for line in self.lines() {
            dots.extend_from_slice(line);
        }
        Dots {
            wide: self.wide,
            high: self.high,
            dots,
        }
    }
}

impl Dots {
    pub fn new(wide: usize, high: usize, with: Dot) -> Dots {
        Dots {
            wide,
            high,
            dots: vec![with; wide * high],
        }
    }

    pub fn view(&self) -> View<'_> {
        View::new(&self.dots, self.wide, self.high)
    }

    /// Lay a part of another picture over this one, its left top corner there.
    pub fn put(&mut self, part: View, left: usize, top: usize) {
        for (y, line) in part.lines().enumerate() {
            let from = (top + y) * self.wide + left;
            self.dots[from..from + part.wide].copy_from_slice(line);
        }
    }
}
