//! Things on a picture: the parts of it that hang together, and where something is written in them.

use crate::dots::{Dots, Mask, View, apart, ground, runs};
use xenode_py::number::round;
use xenode_screen::picture::Box4;

/// Things on one picture that are looked at.
const MOST: usize = 400;

/// A part that hangs together: where it is, and how many dots it has.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Part {
    pub edge: Box4,
    pub dots: usize,
}

/// Which parts belong together.
#[derive(Default)]
struct Joined(Vec<usize>);

impl Joined {
    fn new_one(&mut self) -> usize {
        self.0.push(self.0.len());
        self.0.len() - 1
    }

    fn first(&mut self, mut n: usize) -> usize {
        while self.0[n] != n {
            self.0[n] = self.0[self.0[n]];
            n = self.0[n];
        }
        n
    }

    fn join(&mut self, a: usize, b: usize) -> usize {
        let (a, b) = (self.first(a), self.first(b));
        let (low, high) = (a.min(b), a.max(b));
        self.0[high] = low;
        low
    }
}

/// All parts whose dots touch each other, also at a corner. In the order in which OpenCV meets them: it goes through the picture in little squares of
/// two by two dots. That decides which one of two that are as large as each other comes first.
pub fn parts(mask: &Mask) -> Vec<Part> {
    let mut joined = Joined::default();
    let mut all: Vec<Part> = vec![];
    let mut met: Vec<(usize, usize)> = vec![];
    let (mut above, mut now): (Vec<(usize, usize, usize)>, Vec<_>) = (vec![], vec![]);
    for y in 0..mask.high {
        now.clear();
        let mut next = 0;
        for (from, to) in runs(mask.line(y)) {
            // Those above that end before this one begins touch none of the later ones either
            while above.get(next).is_some_and(|one| one.1 < from) {
                next += 1;
            }
            let mut mine = None;
            for one in above[next..].iter().take_while(|one| one.0 <= to) {
                mine = Some(match mine {
                    None => joined.first(one.2),
                    Some(mine) => joined.join(mine, one.2),
                });
            }
            let mine = mine.unwrap_or_else(|| {
                all.push(Part {
                    edge: [i32::MAX, i32::MAX, 0, 0],
                    dots: 0,
                });
                met.push((y / 2, from / 2));
                joined.new_one()
            });
            met[mine] = met[mine].min((y / 2, from / 2));
            let Part { edge, dots } = &mut all[mine];
            *edge = [
                edge[0].min(from as i32),
                edge[1].min(y as i32),
                edge[2].max(to as i32),
                y as i32 + 1,
            ];
            *dots += to - from;
            now.push((from, to, mine));
        }
        std::mem::swap(&mut above, &mut now);
    }
    for n in (0..all.len()).rev() {
        let whole = joined.first(n);
        if whole != n {
            met[whole] = met[whole].min(met[n]);
            let (part, more) = (all[whole], all[n]);
            let edge = |k: usize, low: bool| {
                let (a, b) = (part.edge[k], more.edge[k]);
                if low { a.min(b) } else { a.max(b) }
            };
            all[whole] = Part {
                edge: [edge(0, true), edge(1, true), edge(2, false), edge(3, false)],
                dots: part.dots + more.dots,
            };
        }
    }
    let mut out: Vec<usize> = (0..all.len()).filter(|n| joined.0[*n] == *n).collect();
    out.sort_by_key(|n| met[*n]);
    out.into_iter().map(|n| all[n]).collect()
}

fn size([l, t, r, b]: Box4) -> i64 {
    (r - l) as i64 * (b - t) as i64
}

/// The parts that hang together and are at least so many dots wide and high, the largest first. Gaps of up to 2 * `join` dots do not part them.
pub fn blobs(mask: &Mask, least: f64, join: usize) -> Vec<Box4> {
    let mut found = if join > 0 {
        parts(&mask.grown(join))
    } else {
        parts(mask)
    };
    if found.len() > MOST {
        found.sort_by_key(|one| std::cmp::Reverse(one.dots));
        found.truncate(MOST);
    }
    let (wide, high, by) = (mask.wide as i32, mask.high as i32, join as i32);
    let mut out: Vec<Box4> = found
        .into_iter()
        .map(|Part { edge, .. }| {
            let [l, t, r, b] = edge;
            [
                if l > 0 { l + by } else { 0 },
                if t > 0 { t + by } else { 0 },
                if r < wide { r - by } else { wide },
                if b < high { b - by } else { high },
            ]
        })
        .filter(|[l, t, r, b]| (r - l) as f64 >= least && (b - t) as f64 >= least)
        .collect();
    out.sort_by_key(|one| std::cmp::Reverse(size(*one)));
    out
}

/// Things without the parts that lie inside them. A frame around everything is no thing: then its content is what counts.
pub fn whole(boxes: &[Box4], mask: &Mask) -> Vec<Box4> {
    let mut out: Vec<Box4> = vec![];
    for one in boxes {
        let [l, t, r, b] = *one;
        let large =
            (r - l) as f64 > 0.6 * mask.wide as f64 && (b - t) as f64 > 0.6 * mask.high as f64;
        let inside = |o: &Box4| o[0] > l && o[1] > t && o[2] < r && o[3] < b;
        if large
            && (mask.count_in(*one) as f64 / size(*one).max(1) as f64) < 0.45
            && boxes.iter().any(inside)
        {
            continue;
        }
        let holds = |o: &Box4| o[0] <= l && o[1] <= t && o[2] >= r && o[3] >= b;
        if !out.iter().any(holds) {
            out.push(*one);
        }
    }
    out
}

/// The part of a picture in which something is written. Its frame and its round corners do not count.
pub fn ink(px: View) -> Option<Box4> {
    let (wide, high) = (px.wide as i32, px.high as i32);
    let mut all = parts(&apart(px, ground(px), 44));
    all.retain(|one| one.dots > 2);
    let mut inner: Vec<Part> = all
        .iter()
        .copied()
        .filter(|one| {
            let [l, t, r, b] = one.edge;
            l > 0 && t > 0 && r < wide && b < high
        })
        .collect();
    if inner.len() > 1 {
        // A line around it
        let mut big = 0;
        for (n, one) in inner.iter().enumerate() {
            if size(one.edge) > size(inner[big].edge) {
                big = n;
            }
        }
        let frame = inner[big];
        let [l, t, r, b] = frame.edge;
        let around = |one: &Part| {
            let o = one.edge;
            o[0] > l && o[1] > t && o[2] < r && o[3] < b
        };
        let others = inner.iter().enumerate().filter(|(n, _)| *n != big);
        if (frame.dots as f64) < 0.4 * size(frame.edge) as f64
            && others.map(|one| one.1).all(around)
        {
            inner.remove(big);
        }
    }
    let all = if inner.is_empty() { all } else { inner };
    all.into_iter().map(|one| one.edge).reduce(|a, b| {
        [
            a[0].min(b[0]),
            a[1].min(b[1]),
            a[2].max(b[2]),
            a[3].max(b[3]),
        ]
    })
}

/// A picture of the one line that is written in this one, with some room around it, as the reader likes it. None when nothing is.
pub fn line_of(px: View) -> Option<Dots> {
    let [l, t, r, b] = ink(px)?;
    let room = (round(0.22 * (b - t) as f64) as i32).max(4);
    let (wide, high) = (px.wide as i32, px.high as i32);
    let cut = px.cut([l - room, t - room, r + room, b + room]);
    let more =
        [room - t, b + room - high, room - l, r + room - wide].map(|one| one.max(0) as usize);
    if more == [0; 4] {
        return Some(cut.own());
    }
    let [above, below, left, right] = more;
    let [b, g, r] = ground(px);
    let mut out = Dots::new(
        cut.wide + left + right,
        cut.high + above + below,
        [b, g, r, 0],
    );
    out.put(cut, left, above);
    Some(out)
}

/// Boxes as one reads them: line by line, from the left to the right.
pub fn in_order(boxes: &[Box4]) -> Vec<Box4> {
    let mut all = boxes.to_vec();
    all.sort_by_key(|one| one[1] + one[3]);
    let mut rows: Vec<Vec<Box4>> = vec![];
    for one in all {
        // Twice as large, so that nothing is lost by halves
        let middle = one[1] + one[3];
        let fits = |row: &&mut Vec<Box4>| {
            row.last().is_some_and(|last| {
                2 * last[1] <= middle && middle <= 2 * last[3]
                    || 2 * one[1] <= last[1] + last[3] && last[1] + last[3] <= 2 * one[3]
            })
        };
        match rows.iter_mut().find(fits) {
            Some(row) => row.push(one),
            None => rows.push(vec![one]),
        }
    }
    for row in &mut rows {
        row.sort_unstable();
    }
    rows.concat()
}
