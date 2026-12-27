//! A picture as the networks look at it.

/// Left, top, right, bottom.
pub type Box4 = [i32; 4];

/// A picture, or a part of one. It is only looked at. Of each dot the first three bytes count: blue, green and red, as Windows has them.
#[derive(Clone, Copy)]
pub struct Picture<'a> {
    pub wide: usize,
    pub high: usize,
    bytes: &'a [u8],
    /// Bytes from one dot to the next, and from one line to the next.
    dot: usize,
    step: usize,
}

impl<'a> Picture<'a> {
    /// `step`: dots from the beginning of one line to that of the next. The dots have three or more bytes.
    pub fn new<const N: usize>(
        dots: &'a [[u8; N]],
        wide: usize,
        high: usize,
        step: usize,
    ) -> Picture<'a> {
        const { assert!(N >= 3) };
        let whole = wide > 0 && high > 0;
        let bytes = if whole {
            &dots.as_flattened()[..((high - 1) * step + wide) * N]
        } else {
            &[]
        };
        Picture {
            wide: if whole { wide } else { 0 },
            high: if whole { high } else { 0 },
            bytes,
            dot: N,
            step: step * N,
        }
    }

    /// A part of it. What is outside of the picture is left out.
    pub fn part(self, [l, t, r, b]: Box4) -> Picture<'a> {
        let inside = |at: i32, most: usize| (at.max(0) as usize).min(most);
        let (l, r) = (inside(l, self.wide), inside(r, self.wide));
        let (t, b) = (inside(t, self.high), inside(b, self.high));
        if r <= l || b <= t {
            return Picture {
                wide: 0,
                high: 0,
                bytes: &[],
                ..self
            };
        }
        let (from, to) = (
            t * self.step + l * self.dot,
            (b - 1) * self.step + r * self.dot,
        );
        Picture {
            wide: r - l,
            high: b - t,
            bytes: &self.bytes[from..to],
            ..self
        }
    }

    pub fn is_empty(&self) -> bool {
        self.wide == 0
    }

    /// The dots of one line, from the left to the right.
    pub(crate) fn line(self, y: usize) -> impl Iterator<Item = [u8; 3]> + 'a {
        let from = y * self.step;
        self.bytes[from..from + self.wide * self.dot]
            .chunks_exact(self.dot)
            .map(|dot| [dot[0], dot[1], dot[2]])
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_part_of_a_part() {
        let dots: Vec<[u8; 4]> = (0..20).map(|n| [n, 100 + n, 200, 255]).collect();
        let all = Picture::new(&dots, 5, 4, 5);
        let part = all.part([1, 1, 9, 3]);
        assert_eq!((part.wide, part.high), (4, 2));
        let seen: Vec<_> = part.line(1).map(|one| one[0]).collect();
        assert_eq!(seen, [11, 12, 13, 14]);
        let inner = part.part([1, 1, 3, 2]);
        assert_eq!(
            inner.line(0).collect::<Vec<_>>(),
            [[12, 112, 200], [13, 113, 200]]
        );
        assert!(all.part([3, 2, 3, 4]).is_empty() && all.part([7, 0, 9, 2]).is_empty());
        assert!(Picture::new(&dots, 0, 4, 5).is_empty());
    }
}
