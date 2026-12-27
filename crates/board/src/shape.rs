//! The dots of a piece on its square.

/// Dots of a square across and down, when two are compared.
pub const SMALL: usize = 24;
const LINE: u32 = (1 << SMALL) - 1;

/// One number for each line. The dot on the left is the highest place in it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Shape([u32; SMALL]);

impl Shape {
    fn of(line: impl FnMut(usize) -> u32) -> Shape {
        Shape(std::array::from_fn(line))
    }

    pub fn set(&mut self, x: usize, y: usize) {
        self.0[y] |= 1 << (SMALL - 1 - x);
    }

    pub fn has(&self, x: usize, y: usize) -> bool {
        self.0[y] >> (SMALL - 1 - x) & 1 == 1
    }

    pub fn count(&self) -> u32 {
        self.0.iter().map(|line| line.count_ones()).sum()
    }

    /// In how many dots two of them are different.
    pub fn apart(&self, other: &Shape) -> u32 {
        let lines = self.0.iter().zip(&other.0);
        lines.map(|(a, b)| (a ^ b).count_ones()).sum()
    }

    fn and(&self, other: &Shape) -> Shape {
        Shape::of(|y| self.0[y] & other.0[y])
    }

    fn not(&self) -> Shape {
        Shape::of(|y| !self.0[y] & LINE)
    }

    /// The dots at the edge of the square.
    fn edge() -> Shape {
        Shape::of(|y| {
            if y == 0 || y == SMALL - 1 {
                LINE
            } else {
                1 << (SMALL - 1) | 1
            }
        })
    }

    /// One dot larger to all four sides.
    fn spread(&self) -> Shape {
        let line = |y: usize| self.0.get(y).copied().unwrap_or(0);
        Shape::of(|y| {
            let one = self.0[y];
            (one | one << 1 | one >> 1 | line(y + 1) | line(y.wrapping_sub(1))) & LINE
        })
    }

    /// The whole piece out of the dots that stand out from the ground: what the ground cannot reach from the edge belongs to it. Single dots are no
    /// piece.
    pub fn outline(&self) -> Shape {
        let (free, edge) = (self.not(), Shape::edge());
        let mut reach = free.and(&edge);
        loop {
            let more = reach.spread().and(&free);
            if more == reach {
                break;
            }
            reach = more;
        }
        let whole = reach.not();
        let outside = Shape::of(|y| reach.0[y] | edge.0[y]);
        outside.spread().not().spread().and(&whole)
    }

    /// As the desk keeps it between two tasks.
    pub fn written(&self) -> String {
        let all: String = self.0.iter().map(|line| format!("{line:06x}")).collect();
        match all.trim_start_matches('0') {
            "" => "0".into(),
            some => some.into(),
        }
    }

    pub fn read(text: &str) -> Option<Shape> {
        let all = format!("{text:0>width$}", width = 6 * SMALL);
        let line = |y: usize| u32::from_str_radix(all.get(6 * y..6 * y + 6)?, 16).ok();
        let lines: Option<Vec<u32>> = (0..SMALL).map(line).collect();
        let shape = Shape(lines?.try_into().ok()?);
        (all.len() == 6 * SMALL).then_some(shape)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_is_kept_and_found_again() {
        let mut one = Shape::default();
        assert_eq!(one.written(), "0");
        assert_eq!(Shape::read("0"), Some(one));
        for (x, y) in [(23, 23), (0, 5), (7, 11)] {
            one.set(x, y);
        }
        assert_eq!(Shape::read(&one.written()), Some(one));
        assert!(one.has(7, 11) && !one.has(11, 7));
        assert_eq!(Shape::read("no number"), None);
        assert_eq!(Shape::read(&"f".repeat(145)), None);
    }
}
