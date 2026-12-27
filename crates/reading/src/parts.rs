//! Dots that lie together, also across a corner, are one part.

use crate::Box4;

/// One of them: the box around it, and how many dots it has.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Part {
    pub place: Box4,
    pub dots: i64,
    /// The first block of two by two dots in which it is: line, then column. OpenCV counts them in this order.
    first: (usize, usize),
}

/// All parts of a picture, where `on` tells for each dot whether it counts. In the order of OpenCV.
pub fn parts(on: &[bool], wide: usize) -> Vec<Part> {
    // Which run of dots belongs together with which earlier one
    let mut above: Vec<usize> = vec![];
    let mut all: Vec<Part> = vec![];
    fn top(above: &mut [usize], mut n: usize) -> usize {
        while above[n] != n {
            above[n] = above[above[n]];
            n = above[n];
        }
        n
    }
    let (mut last, mut line): (Vec<(usize, usize, usize)>, Vec<_>) = (vec![], vec![]);
    for (y, dots) in on.chunks_exact(wide.max(1)).enumerate() {
        std::mem::swap(&mut last, &mut line);
        line.clear();
        let (mut x, mut near) = (0, 0);
        while x < wide {
            if !dots[x] {
                x += 1;
                continue;
            }
            let from = x;
            while x < wide && dots[x] {
                x += 1;
            }
            let n = all.len();
            above.push(n);
            all.push(Part {
                place: [from as i32, y as i32, x as i32, y as i32 + 1],
                dots: (x - from) as i64,
                first: (y / 2, from / 2),
            });
            // Runs of the line before that touch this one, also at a corner
            while near < last.len() && last[near].1 < from {
                near += 1;
            }
            for (start, _, k) in last[near..].iter().take_while(|one| one.0 <= x) {
                debug_assert!(*start <= x);
                let (a, b) = (top(&mut above, *k), top(&mut above, n));
                if a == b {
                    continue;
                }
                let (a, b) = (a.min(b), a.max(b));
                above[b] = a;
                let other = all[b];
                let one = &mut all[a];
                let ([l, t, r, u], [l2, t2, r2, u2]) = (one.place, other.place);
                one.place = [l.min(l2), t.min(t2), r.max(r2), u.max(u2)];
                one.dots += other.dots;
                one.first = one.first.min(other.first);
            }
            line.push((from, x, n));
        }
    }
    let mut out: Vec<Part> = (0..all.len())
        .filter(|n| above[*n] == *n)
        .map(|n| all[n])
        .collect();
    out.sort_by_key(|one| one.first);
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn seen(picture: &[&str]) -> Vec<(Box4, i64)> {
        let on: Vec<bool> = picture
            .iter()
            .flat_map(|line| line.chars().map(|one| one == '#'))
            .collect();
        parts(&on, picture[0].len())
            .iter()
            .map(|one| (one.place, one.dots))
            .collect()
    }

    #[test]
    fn a_corner_joins() {
        assert_eq!(seen(&["#..", ".#.", "..#"]), [([0, 0, 3, 3], 3)]);
        assert_eq!(
            seen(&["#.#", "...", "#.#"]),
            [
                ([0, 0, 1, 1], 1),
                ([2, 0, 3, 1], 1),
                ([0, 2, 1, 3], 1),
                ([2, 2, 3, 3], 1)
            ]
        );
    }

    #[test]
    fn what_joins_late_is_one() {
        assert_eq!(
            seen(&["#...#", "#...#", "#####", ".....", "..#.."]),
            [([0, 0, 5, 3], 9), ([2, 4, 3, 5], 1)]
        );
        assert_eq!(
            seen(&["..#..", "#.#.#", "#.#.#", ".#.#."]),
            [([0, 0, 5, 4], 9)]
        );
        assert_eq!(seen(&["....", "...."]), []);
    }
}
