//! What stands on which square of a board in a picture, and which side is at the bottom.
//!
//! What the pieces look like it learns from the board itself: at the start of a game everybody knows what stands where. In the middle of a game the
//! model reads the board once, and what it says is compared with what can be seen: pieces that look alike are the same.

use crate::{
    find::middle,
    follow::Signs,
    shape::{SMALL, Shape},
};
use xenode_chess::{Game, Move, letter};
use xenode_py::number::{round, sum};
use xenode_screen::picture::{Box4, Filter, Picture};

/// How much of a square a piece covers at least. A dot that shows where one can go covers less.
const FULL: f64 = 0.09;

/// What is on one square.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Cell {
    /// How much of it is covered.
    pub part: f64,
    /// How light that is.
    pub light: f64,
    pub shape: Shape,
}

impl Cell {
    fn full(&self) -> bool {
        self.part >= FULL
    }

    /// How different two pieces look: 0 the same, 1 nothing in common.
    fn unlike(&self, other: &Cell) -> f64 {
        self.shape.apart(&other.shape) as f64 / (SMALL * SMALL) as f64 * 2.2
            + (self.light - other.light).abs() / 255.0 * 0.9
    }
}

/// The looks of the pieces: a sign, and some pictures of it.
pub type Looks = Vec<(char, Vec<Cell>)>;

/// Where it is in the picture that it was found in, and what is known about it.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Board {
    pub left: f64,
    pub top: f64,
    pub side: f64,
    /// Black is at the bottom.
    pub turned: bool,
    pub looks: Looks,
}

fn mean(all: &[f64]) -> f64 {
    sum(all.iter().copied()) / all.len() as f64
}

/// The board alone, small, with so many dots for each square.
fn small(image: &Picture) -> Picture {
    image.resize(8 * SMALL, 8 * SMALL, Filter::Box)
}

/// What is on each of the 64 squares of the picture, from the top left. `image` is the board alone.
pub fn cells(image: &Picture) -> Vec<Cell> {
    let (n, wide) = (SMALL, 8 * SMALL);
    let small = small(image);
    let grey = small.grey();
    let mut shapes = [Shape::default(); 64];
    for (k, shape) in shapes.iter_mut().enumerate() {
        let (left, top) = (k % 8 * n, k / 8 * n);
        let dot = |x: usize, y: usize| small.dots[(top + y) * wide + left + x];
        let corner = |(u, v): (usize, usize), c: usize| {
            let four = [(0, 0), (0, 1), (1, 0), (1, 1)].map(|(a, b)| dot(u + a, v + b)[c] as f64);
            sum(four) / 4.0
        };
        let ground = [0, 1, 2].map(|c| {
            let corners = [(1, 1), (n - 3, 1), (1, n - 3), (n - 3, n - 3)];
            round(middle(corners.map(|at| corner(at, c)))) as u8
        });
        // The edge of a square has letters, numbers and lines
        let mut dots = Shape::default();
        for y in 2..n - 2 {
            for x in 2..n - 2 {
                let one = dot(x, y);
                if (0..3).any(|c| one[c].abs_diff(ground[c]) >= 24) {
                    dots.set(x, y);
                }
            }
        }
        *shape = dots.outline();
    }
    // Their light, as Pillow takes the mean: first of each line, then of these, and each time with the digits that it keeps
    let part = 1.0 / n as f64;
    let light = |k: usize| {
        let (left, top) = (k % 8 * n, k / 8 * n);
        let line = |y: usize| {
            let seen = |x: usize| {
                let on = shapes[k].has(x, y);
                f64::from(if on {
                    grey.dots[(top + y) * wide + left + x]
                } else {
                    0
                })
            };
            (0..n).fold(0.0, |sum, x| sum + seen(x) * part) as f32
        };
        (0..n).fold(0.0, |sum, y| sum + f64::from(line(y)) * part) as f32
    };
    (0..64)
        .map(|k| {
            let part = shapes[k].count() as f64 / (n * n) as f64;
            Cell {
                part,
                light: if part > 0.01 {
                    f64::from(light(k)) / part
                } else {
                    0.0
                },
                shape: shapes[k],
            }
        })
        .collect()
}

impl Board {
    pub fn new(left: f64, top: f64, side: f64) -> Board {
        Board {
            left,
            top,
            side,
            ..Board::default()
        }
    }

    /// Left, top, right and bottom.
    pub fn area(&self) -> Box4 {
        [
            self.left,
            self.top,
            self.left + self.side,
            self.top + self.side,
        ]
        .map(|one| round(one) as i32)
    }

    /// The middle of a square, in the picture that the board was found in.
    pub fn place(&self, sq: u8) -> (i32, i32) {
        let (file, row) = (sq & 7, sq >> 3);
        let (x, y) = if self.turned {
            (7 - file, row)
        } else {
            (file, 7 - row)
        };
        let s = self.side / 8.0;
        let at = |from: f64, n: u8| round(from + (f64::from(n) + 0.5) * s) as i32;
        (at(self.left, x), at(self.top, y))
    }

    /// Which square the n-th one of the picture is, from the top left.
    pub fn square(&self, n: usize) -> usize {
        let (x, y) = (n % 8, n / 8);
        if self.turned {
            7 - x + 8 * y
        } else {
            x + 8 * (7 - y)
        }
    }

    /// Signs as they are in the picture, from a1 to h8.
    pub fn sorted(&self, seen: &Signs) -> Signs {
        let mut out = ['?'; 64];
        for (n, sign) in seen.iter().enumerate() {
            out[self.square(n)] = *sign;
        }
        out
    }

    /// Whose turn it is, by the two squares that nearly every board marks after a move: one is empty now, and on the other stands the piece that
    /// came from there. 1 White, -1 Black, 0 when the board does not show it for sure. `image` is the board alone, `signs` go from a1 to h8.
    pub fn turn(&self, image: &Picture, signs: &Signs) -> i8 {
        let (n, small) = (SMALL, small(image));
        let grounds: Vec<[f64; 3]> = (0..64)
            .map(|k| {
                let (x, y) = (k % 8 * n, k / 8 * n);
                // A letter or a number stands in one or two of them
                let corners = [(2, 2), (n - 3, 2), (2, n - 3), (n - 3, n - 3)]
                    .map(|(u, v)| small.dots[(y + v) * small.wide + x + u]);
                [0, 1, 2].map(|c| middle(corners.map(|dot| f64::from(dot[c]))))
            })
            .collect();
        let mut marked = vec![];
        for shade in [0, 1] {
            let some: Vec<usize> = (0..64).filter(|k| (k % 8 + k / 8) % 2 == shade).collect();
            let usual = [0, 1, 2].map(|c| {
                let mut all: Vec<f64> = some.iter().map(|k| grounds[*k][c]).collect();
                all.sort_by(f64::total_cmp);
                all[16]
            });
            let other = |k: &&usize| (0..3).any(|c| (grounds[**k][c] - usual[c]).abs() > 22.0);
            marked.extend(some.iter().filter(other).map(|k| self.square(*k)));
        }
        marked.sort_by_key(|sq| signs[*sq] != '.');
        let [left, there] = marked[..] else { return 0 };
        let piece = signs[there];
        if signs[left] != '.' || piece == '.' || piece == '?' {
            return 0;
        }
        let side = if piece.is_uppercase() { 1 } else { -1 };
        let step = |a: usize, b: usize| b as i32 - a as i32;
        let (away, up) = (
            step(left & 7, there & 7).abs(),
            step(left >> 3, there >> 3) * i32::from(side),
        );
        let far = up.abs();
        let kind = piece.to_ascii_uppercase();
        let goes = match kind {
            'N' => (away, far) == (1, 2) || (away, far) == (2, 1),
            'B' => away == far,
            'Q' => away == far || away == 0 || far == 0,
            'R' => away == 0 || far == 0,
            'K' => away.max(far) == 1 || (away, far) == (2, 0),
            _ => away < 2 && (up == 1 || up == 2 && away == 0),
        };
        // Or a pawn became this piece
        let became = kind != 'P' && up == 1 && away < 2 && matches!(there >> 3, 0 | 7);
        if goes || became { -side } else { 0 }
    }

    /// These are the pieces that stand there. From now on they are known by their look.
    pub fn learn(&mut self, cells: &[Cell], signs: &Signs) {
        for (cell, sign) in cells.iter().zip(signs) {
            if *sign == '.' || !cell.full() {
                continue;
            }
            let at = self.looks.iter().position(|one| one.0 == *sign);
            let at = at.unwrap_or_else(|| {
                self.looks.push((*sign, vec![]));
                self.looks.len() - 1
            });
            let known = &mut self.looks[at].1;
            if known.len() < 6 && known.iter().all(|one| cell.unlike(one) > 0.03) {
                known.push(*cell);
            }
        }
    }

    /// The signs as they are in the picture, "?" for what cannot be told.
    pub fn read(&self, cells: &[Cell]) -> Signs {
        let mut out = ['?'; 64];
        for (cell, sign) in cells.iter().zip(&mut out) {
            if !cell.full() {
                *sign = '.';
                continue;
            }
            let near = |some: &[Cell]| some.iter().map(|one| cell.unlike(one)).fold(9.0, f64::min);
            let mut ranks: Vec<(f64, char)> = self
                .looks
                .iter()
                .map(|(sign, some)| (near(some), *sign))
                .collect();
            ranks.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
            if let Some(best) = ranks.first()
                && best.0 <= 0.34
                && ranks.get(1).is_none_or(|next| next.0 - best.0 >= 0.035)
            {
                *sign = best.1;
            }
        }
        out
    }

    /// Whether these are the pieces before the first move. Then it learns them, and which side is at the bottom.
    pub fn start(&mut self, cells: &[Cell]) -> bool {
        if !(0..64).all(|n| cells[n].full() == !(16..48).contains(&n)) {
            return false;
        }
        for row in [&cells[..8], &cells[56..]] {
            if (0..3).any(|n| row[n].unlike(&row[7 - n]) > 0.3) || row[3].unlike(&row[4]) < 0.06 {
                return false;
            }
        }
        let pawns = [&cells[8..16], &cells[48..56]];
        if pawns
            .iter()
            .any(|row| row.iter().any(|one| row[0].unlike(one) > 0.3))
        {
            return false;
        }
        let light = |some: &[Cell]| sum(some.iter().map(|one| one.light)) / 16.0;
        let (top, bottom) = (light(&cells[..16]), light(&cells[48..]));
        if (top - bottom).abs() < 25.0 {
            return false;
        }
        self.turned = top > bottom;
        let order = if self.turned { "RNBKQBNR" } else { "RNBQKBNR" };
        let (white, black) = (
            format!("{order}PPPPPPPP"),
            order.to_lowercase() + "pppppppp",
        );
        let (far, near) = if self.turned {
            (white, black)
        } else {
            (black, white)
        };
        let mut signs = ['.'; 64];
        for (n, sign) in far.chars().enumerate() {
            signs[n] = sign;
        }
        for (n, sign) in near.chars().enumerate() {
            signs[if n < 8 { 56 + n } else { 40 + n }] = sign;
        }
        self.looks.clear();
        self.learn(cells, &signs);
        true
    }

    /// The game one or two moves after its start: then everybody still knows what stands where. It learns the pieces from it.
    pub fn begun(&mut self, cells: &[Cell]) -> Option<Game> {
        let full = (0..64)
            .filter(|n| cells[*n].full())
            .fold(0u64, |all, n| all | 1 << n);
        if !(29..33).contains(&full.count_ones()) {
            return None;
        }
        let light = |some: &[Cell]| -> Vec<f64> {
            some.iter()
                .filter(|one| one.full())
                .map(|one| one.light)
                .collect()
        };
        let (tops, bottoms) = (light(&cells[..16]), light(&cells[48..]));
        if tops.len() < 14 || bottoms.len() < 14 || (mean(&tops) - mean(&bottoms)).abs() < 25.0 {
            return None;
        }
        let was = self.turned;
        self.turned = mean(&tops) > mean(&bottoms);
        let place: Vec<usize> = (0..64).map(|n| self.square(n)).collect();
        let there = |game: &Game| {
            let on = place.iter().enumerate().filter(|(_, sq)| game.b[**sq] != 0);
            on.fold(0u64, |all, (n, _)| all | 1 << n)
        };
        let (mut fitting, mut game): (Vec<Vec<Move>>, _) = (vec![], Game::default());
        for one in game.legal() {
            game.play(one);
            if there(&game) == full {
                fitting.push(vec![one]);
            } else {
                for two in game.legal() {
                    game.play(two);
                    if there(&game) == full {
                        fitting.push(vec![one, two]);
                    }
                    game.back();
                }
            }
            game.back();
        }
        for path in fitting {
            path.iter().for_each(|one| game.play(*one));
            let mut signs = ['.'; 64];
            for (sign, sq) in signs.iter_mut().zip(&place) {
                *sign = letter(game.b[*sq]);
            }
            let (mut alike, mut other) = (vec![], vec![]);
            for a in 0..64 {
                for b in a + 1..64 {
                    if signs[a] == '.' || signs[b] == '.' {
                        continue;
                    }
                    let list = if signs[a] == signs[b] {
                        &mut alike
                    } else {
                        &mut other
                    };
                    list.push(cells[a].unlike(&cells[b]));
                }
            }
            let worst = alike.iter().copied().fold(0.0, f64::max);
            if worst < 0.3 && mean(&alike) < 0.12 && 0.12 < mean(&other) {
                self.looks.clear();
                self.learn(cells, &signs);
                return Some(game);
            }
            path.iter().for_each(|_| game.back());
        }
        self.turned = was;
        None
    }

    /// What the model has read, put right with what can be seen: where nothing is there is nothing, and what looks alike is the same. Gives also
    /// how many it had to change.
    pub fn agreed(&self, cells: &[Cell], signs: &Signs) -> (Signs, usize) {
        let (mut signs, mut changed) = (*signs, 0);
        for (cell, sign) in cells.iter().zip(&mut signs) {
            if !cell.full() && *sign != '.' {
                (*sign, changed) = ('.', changed + 1);
            }
        }
        let some: Vec<usize> = (0..64).filter(|n| cells[*n].full()).collect();
        for &n in &some {
            let mut votes: Vec<(char, f64)> = vec![];
            for &m in &some {
                let d = cells[n].unlike(&cells[m]);
                if d < 0.14 && signs[m] != '.' {
                    match votes.iter_mut().find(|one| one.0 == signs[m]) {
                        Some(one) => one.1 = one.1 + 1.0 - 4.0 * d,
                        None => votes.push((signs[m], 1.0 - 4.0 * d)),
                    }
                }
            }
            let Some(mut best) = votes.first().copied() else {
                continue;
            };
            for one in &votes {
                if one.1 > best.1 {
                    best = *one;
                }
            }
            let own = votes.iter().find(|one| one.0 == signs[n]);
            if best.0 != signs[n] && best.1 > own.map_or(0.0, |one| one.1) + 0.5 {
                (signs[n], changed) = (best.0, changed + 1);
            }
        }
        (signs, changed)
    }
}
