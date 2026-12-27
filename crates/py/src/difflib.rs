//! `difflib.SequenceMatcher`: how much two texts have in common. Several rules compare its result with a measured
//! limit such as 0.86, so it has to be the same number, not just a similar one.

use std::{
    collections::{HashMap, HashSet},
    hash::Hash,
};

pub struct Matcher<T> {
    a: Vec<T>,
    b: Vec<T>,
    places: HashMap<T, Vec<usize>>,
}

/// `(tag, a from, a to, b from, b to)`
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Tag {
    Equal,
    Replace,
    Delete,
    Insert,
}

impl Matcher<char> {
    /// `SequenceMatcher(None, a, b)`
    pub fn text(a: &str, b: &str) -> Self {
        Matcher::new(a.chars().collect(), b.chars().collect(), true)
    }

    /// `SequenceMatcher(None, a, b, autojunk=False)`
    pub fn exact(a: &str, b: &str) -> Self {
        Matcher::new(a.chars().collect(), b.chars().collect(), false)
    }
}

impl<T: Eq + Hash + Clone> Matcher<T> {
    /// `autojunk`: in long texts, what comes very often says nothing.
    pub fn new(a: Vec<T>, b: Vec<T>, autojunk: bool) -> Self {
        let mut places: HashMap<T, Vec<usize>> = HashMap::new();
        for (n, x) in b.iter().enumerate() {
            places.entry(x.clone()).or_default().push(n);
        }
        if autojunk && b.len() >= 200 {
            let most = b.len() / 100 + 1;
            places.retain(|_, at| at.len() <= most);
        }
        Matcher { a, b, places }
    }

    /// `(where in a, where in b, how long)`
    pub fn longest(&self, a: (usize, usize), b: (usize, usize)) -> (usize, usize, usize) {
        let (mut x, mut y, mut size) = (a.0, b.0, 0);
        let mut before: HashMap<usize, usize> = HashMap::new();
        for i in a.0..a.1 {
            let mut now = HashMap::new();
            for &j in self.places.get(&self.a[i]).map_or(&[][..], |at| at) {
                if j < b.0 {
                    continue;
                }
                if j >= b.1 {
                    break;
                }
                let k = j
                    .checked_sub(1)
                    .and_then(|j| before.get(&j))
                    .copied()
                    .unwrap_or(0)
                    + 1;
                now.insert(j, k);
                if k > size {
                    (x, y, size) = (i + 1 - k, j + 1 - k, k);
                }
            }
            before = now;
        }
        while x > a.0 && y > b.0 && self.a[x - 1] == self.b[y - 1] {
            (x, y, size) = (x - 1, y - 1, size + 1);
        }
        while x + size < a.1 && y + size < b.1 && self.a[x + size] == self.b[y + size] {
            size += 1;
        }
        (x, y, size)
    }

    /// `get_matching_blocks()`, with the empty one at the end.
    pub fn blocks(&self) -> Vec<(usize, usize, usize)> {
        let (la, lb) = (self.a.len(), self.b.len());
        let mut open = vec![(0, la, 0, lb)];
        let mut found = vec![];
        while let Some((a0, a1, b0, b1)) = open.pop() {
            let (i, j, k) = self.longest((a0, a1), (b0, b1));
            if k == 0 {
                continue;
            }
            found.push((i, j, k));
            if a0 < i && b0 < j {
                open.push((a0, i, b0, j));
            }
            if i + k < a1 && j + k < b1 {
                open.push((i + k, a1, j + k, b1));
            }
        }
        found.sort_unstable();
        let mut out: Vec<(usize, usize, usize)> = vec![];
        for (i, j, k) in found {
            match out.last_mut() {
                Some(last) if last.0 + last.2 == i && last.1 + last.2 == j => last.2 += k,
                _ => out.push((i, j, k)),
            }
        }
        out.push((la, lb, 0));
        out
    }

    pub fn ratio(&self) -> f64 {
        let same: usize = self.blocks().iter().map(|b| b.2).sum();
        share(same, self.a.len() + self.b.len())
    }

    /// Never less than `ratio`, and quicker.
    pub fn quick_ratio(&self) -> f64 {
        let mut left: HashMap<&T, i64> = HashMap::new();
        for x in &self.b {
            *left.entry(x).or_default() += 1;
        }
        let same = self
            .a
            .iter()
            .filter(|x| {
                left.get_mut(x).is_some_and(|n| {
                    *n -= 1;
                    *n >= 0
                })
            })
            .count();
        share(same, self.a.len() + self.b.len())
    }

    pub fn opcodes(&self) -> Vec<(Tag, usize, usize, usize, usize)> {
        let (mut i, mut j) = (0, 0);
        let mut out = vec![];
        for (a, b, size) in self.blocks() {
            let tag = match (i < a, j < b) {
                (true, true) => Some(Tag::Replace),
                (true, false) => Some(Tag::Delete),
                (false, true) => Some(Tag::Insert),
                (false, false) => None,
            };
            out.extend(tag.map(|tag| (tag, i, a, j, b)));
            (i, j) = (a + size, b + size);
            if size > 0 {
                out.push((Tag::Equal, a, i, b, j));
            }
        }
        out
    }
}

fn share(same: usize, all: usize) -> f64 {
    if all > 0 {
        2.0 * same as f64 / all as f64
    } else {
        1.0
    }
}

/// `SequenceMatcher(None, a, b).ratio()`
pub fn ratio(a: &str, b: &str) -> f64 {
    Matcher::text(a, b).ratio()
}

/// The parts of a list without repeats, in their order: `list(dict.fromkeys(parts))`.
pub fn unique<T: Eq + Hash + Clone>(parts: impl IntoIterator<Item = T>) -> Vec<T> {
    let mut seen = HashSet::new();
    parts
        .into_iter()
        .filter(|x| seen.insert(x.clone()))
        .collect()
}
