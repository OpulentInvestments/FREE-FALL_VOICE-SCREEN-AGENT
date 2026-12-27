//! A chess board on a page, as a website or a program shows one. It knows no rules: it takes the moves that the piece tells, one after the other, and
//! nothing else. The men on it are simple forms, made for this stage.

use crate::stage::{Effect, Stage};
use serde::{Deserialize, Serialize};
use std::{
    collections::HashMap,
    sync::{Arc, LazyLock, Mutex, PoisonError},
};
use xenode_mind::rows::Rect;

type Colour = [u8; 3];

/// "e2e4", or "e7e8q" for a pawn that becomes a queen. With seconds it comes by itself: the other side, or the user's own hand. Without, the board
/// waits for somebody who makes it there.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Played(pub String, pub Option<f64>);

/// A man on its way.
#[derive(Clone, Copy, Debug)]
struct Slide {
    sign: char,
    from: usize,
    to: usize,
    began: f64,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Board {
    /// Its left and upper edge, and how long each side is.
    pub at: (i32, i32, i32),
    /// The rows from the eighth down: "rnbqkbnr/pppppppp/8/…"
    pub rows: String,
    /// Black is at the bottom.
    pub turned: bool,
    /// Which colours and forms.
    pub look: usize,
    /// How large the men are, in percent of the usual size.
    pub size: i32,
    /// Letters and numbers at its edge.
    pub edge: bool,
    /// It marks the two squares of the last move.
    pub marks: bool,
    /// "e2e4": what is marked now.
    pub last: String,
    pub line: Vec<Played>,
    /// Seconds that a man needs to its new square.
    pub slides: f64,
    /// How a move is made: "" as one likes, "click", "drag", or "none"
    pub takes: String,
    /// Four men come up to choose from when a pawn arrives.
    pub asks: bool,
    #[serde(skip)]
    chosen: Option<usize>,
    #[serde(skip)]
    slide: Option<Slide>,
    #[serde(skip)]
    arrives: Option<(usize, usize)>,
}

/// Pale squares, dark ones, what the marked ones are mixed with, White's men and their edge, Black's men and their edge.
const LOOKS: &[[Colour; 7]] = &[
    [
        [236, 238, 214],
        [112, 148, 86],
        [250, 240, 70],
        [249, 249, 247],
        [60, 58, 56],
        [66, 62, 60],
        [24, 22, 20],
    ],
    [
        [240, 217, 181],
        [181, 136, 99],
        [160, 200, 60],
        [255, 255, 255],
        [0, 0, 0],
        [30, 30, 30],
        [210, 200, 190],
    ],
    [
        [222, 230, 238],
        [120, 152, 182],
        [255, 210, 90],
        [255, 252, 244],
        [70, 80, 96],
        [52, 58, 74],
        [180, 190, 205],
    ],
    [
        [205, 205, 205],
        [160, 160, 160],
        [120, 200, 230],
        [250, 250, 250],
        [90, 90, 90],
        [40, 40, 40],
        [40, 40, 40],
    ],
    [
        [92, 98, 110],
        [54, 60, 72],
        [190, 160, 40],
        [226, 226, 230],
        [20, 20, 24],
        [14, 14, 18],
        [150, 150, 160],
    ],
    [
        [255, 255, 255],
        [201, 213, 199],
        [250, 200, 80],
        [238, 232, 214],
        [40, 40, 40],
        [90, 74, 64],
        [250, 250, 250],
    ],
];

const FILES: &str = "abcdefgh";

/// a1 is 0, and h8 is 63.
fn square(name: &str) -> Option<usize> {
    let mut signs = name.chars();
    let x = FILES.find(signs.next()?)?;
    let y = signs.next()?.to_digit(10)?.checked_sub(1)? as usize;
    (y < 8).then_some(x + 8 * y)
}

impl Board {
    /// What stands on each square, from a1 to h8.
    fn men(&self) -> [char; 64] {
        let mut out = ['.'; 64];
        for (y, row) in self.rows.split('/').take(8).enumerate() {
            let mut x = 0;
            for sign in row.chars() {
                match sign.to_digit(10) {
                    Some(free) => x += free as usize,
                    None if x < 8 => {
                        out[x + 8 * (7 - y)] = sign;
                        x += 1;
                    }
                    None => {}
                }
            }
        }
        out
    }

    fn put(&mut self, men: &[char; 64]) {
        let row = |y: usize| -> String {
            let signs = men[8 * y..8 * y + 8].iter();
            signs
                .map(|one| if *one == '.' { '1' } else { *one })
                .collect()
        };
        self.rows = (0..8).rev().map(row).collect::<Vec<_>>().join("/");
    }

    /// Where a square lies on the screen.
    fn area(&self, sq: usize) -> Rect {
        let (file, row) = (sq as i32 & 7, sq as i32 >> 3);
        let (x, y) = if self.turned {
            (7 - file, row)
        } else {
            (file, 7 - row)
        };
        let (left, top, side) = self.at;
        let along = |n: i32| n * side / 8;
        [
            left + along(x),
            top + along(y),
            along(x + 1) - along(x),
            along(y + 1) - along(y),
        ]
    }

    fn square_at(&self, (x, y): (i32, i32)) -> Option<usize> {
        let inside = |sq: &usize| {
            let [l, t, w, h] = self.area(*sq);
            (l..l + w).contains(&x) && (t..t + h).contains(&y)
        };
        (0..64).find(inside)
    }

    pub fn shift(&mut self, x: i32, y: i32) {
        (self.at.0, self.at.1) = (self.at.0 + x, self.at.1 + y);
    }

    /// What it waits for, when somebody has to make it here.
    fn wanted(&self) -> Option<&str> {
        let next = self.line.first()?;
        next.1.is_none().then_some(&*next.0)
    }

    /// Somebody moves a man here. Gives whether the board takes it.
    fn tries(&mut self, from: usize, to: usize, clock: f64) -> bool {
        let Some(wanted) = self.wanted().map(str::to_owned) else {
            return false;
        };
        if square(&wanted) != Some(from) || wanted.get(2..).and_then(square) != Some(to) {
            return false;
        }
        if wanted.len() > 4 && self.asks {
            self.arrives = Some((from, to));
            return false;
        }
        self.plays(clock);
        true
    }

    /// The next move of its line is made.
    fn plays(&mut self, clock: f64) {
        (self.chosen, self.arrives) = (None, None);
        if self.line.is_empty() {
            return;
        }
        let by = self.line.remove(0).0;
        let (Some(from), Some(to)) = (square(&by), by.get(2..).and_then(square)) else {
            return;
        };
        let mut men = self.men();
        let man = men[from];
        self.slide = Some(Slide {
            sign: man,
            from,
            to,
            began: clock,
        });
        if man.eq_ignore_ascii_case(&'p') && from & 7 != to & 7 && men[to] == '.' {
            men[(from & !7) + (to & 7)] = '.'; // taken in passing
        }
        if man.eq_ignore_ascii_case(&'k') && from.abs_diff(to) == 2 {
            let (old, new) = if to > from {
                (to + 1, to - 1)
            } else {
                (to - 2, to + 1)
            };
            (men[old], men[new]) = ('.', men[old]);
        }
        let becomes = by.chars().nth(4);
        let new = becomes.map_or(man, |one| {
            if man.is_uppercase() {
                one.to_ascii_uppercase()
            } else {
                one
            }
        });
        (men[from], men[to]) = ('.', new);
        self.put(&men);
        self.last = by;
    }

    /// Somebody clicks there. Gives whether something was played.
    pub fn click(&mut self, at: (i32, i32), clock: f64) -> bool {
        let Some(sq) = self.square_at(at) else {
            return false;
        };
        if let Some((_, to)) = self.arrives {
            // The queen lies on the square where the pawn has arrived
            if sq == to {
                self.plays(clock);
                return true;
            }
            (self.arrives, self.chosen) = (None, None);
            return false;
        }
        if !["", "click"].contains(&&*self.takes) {
            return false;
        }
        let chosen = self.chosen;
        match chosen {
            Some(from) if from != sq && self.tries(from, sq, clock) => return true,
            _ if self.arrives.is_some() => {}
            Some(from) if from == sq => self.chosen = None,
            _ => self.chosen = Some(sq).filter(|sq| self.men()[*sq] != '.'),
        }
        false
    }

    /// Somebody drags a man from one square to another.
    pub fn drag(&mut self, from: (i32, i32), to: (i32, i32), clock: f64) -> bool {
        let (Some(from), Some(to)) = (self.square_at(from), self.square_at(to)) else {
            return false;
        };
        ["", "drag"].contains(&&*self.takes) && self.tries(from, to, clock)
    }

    // ---- how it looks

    fn colours(&self) -> &'static [Colour; 7] {
        &LOOKS[self.look % LOOKS.len()]
    }

    /// The dots of the whole board, as they are put on the screen.
    pub fn painted(&self, clock: f64, mut put: impl FnMut(i32, i32, Colour)) {
        let look = self.colours();
        let (left, top, side) = self.at;
        let men = self.men();
        let marked: Vec<usize> = if self.marks {
            [self.last.get(..2), self.last.get(2..)]
                .into_iter()
                .filter_map(|name| square(name?))
                .collect()
        } else {
            vec![]
        };
        let ground = |sq: usize| {
            let own = look[usize::from(((sq & 7) + (sq >> 3)) & 1 == 0)];
            if self.chosen == Some(sq) {
                mixed(own, [90, 200, 120], 128)
            } else if marked.contains(&sq) {
                mixed(own, look[2], 128)
            } else {
                own
            }
        };
        let gone = self
            .slide
            .map(|one| (clock - one.began) / self.slides.max(0.001));
        let slide = self.slide.zip(gone).filter(|(_, gone)| *gone < 1.0);
        for (sq, &one) in men.iter().enumerate() {
            let [l, t, w, h] = self.area(sq);
            let under = ground(sq);
            for y in t..t + h {
                for x in l..l + w {
                    put(x, y, under);
                }
            }
            if self.edge {
                self.lettered(sq, [l, t, w, h], &mut put);
            }
            let hides = slide.is_some_and(|(slid, _)| slid.to == sq);
            if one != '.' && !hides {
                self.man(one, (l, t), |x, y, colour, much| {
                    put(x, y, mixed(under, colour, much));
                });
            }
            let free = self.chosen.is_some() && one == '.' && sq % 5 == 2;
            if free {
                // Where one could go: a dot
                let (x, y, r) = (l + w / 2, t + h / 2, w / 9);
                for v in -r..=r {
                    for u in -r..=r {
                        if u * u + v * v <= r * r {
                            put(x + u, y + v, mixed(under, [40, 60, 50], 90));
                        }
                    }
                }
            }
        }
        if let Some((one, gone)) = slide {
            let (a, b) = (self.area(one.from), self.area(one.to));
            let at = |n: usize| a[n] + ((b[n] - a[n]) as f64 * gone).round() as i32;
            self.man(one.sign, (at(0), at(1)), |x, y, colour, much| {
                if much > 127 && (left..left + side).contains(&x) && (top..top + side).contains(&y)
                {
                    put(x, y, colour);
                }
            });
        }
        if let Some((from, to)) = self.arrives {
            let down = if to > 31 { -8 } else { 8 };
            for (n, sign) in ['q', 'n', 'r', 'b'].into_iter().enumerate() {
                let sq = (to as i32 + down * n as i32) as usize;
                let [l, t, w, h] = self.area(sq);
                for y in t..t + h {
                    for x in l..l + w {
                        put(x, y, [252, 252, 252]);
                    }
                }
                let white = men[from].is_uppercase();
                let sign = if white {
                    sign.to_ascii_uppercase()
                } else {
                    sign
                };
                self.man(sign, (l, t), |x, y, colour, much| {
                    put(x, y, mixed([252, 252, 252], colour, much));
                });
            }
        }
    }

    /// A number in the squares at the left, a letter in those at the bottom: a few lines that are different on each.
    fn lettered(&self, sq: usize, [l, t, w, h]: Rect, put: &mut impl FnMut(i32, i32, Colour)) {
        let look = self.colours();
        let (file, row) = (sq & 7, sq >> 3);
        let ink = look[usize::from((file + row) & 1 == 1)];
        let (left, bottom) = if self.turned {
            (file == 7, row == 7)
        } else {
            (file == 0, row == 0)
        };
        let small = (w / 6).max(3);
        let mut sign = |x: i32, y: i32, n: usize| {
            for v in 0..small {
                for u in 0..small * 2 / 3 {
                    let bar = v % 3 == 0 && n >> (v / 3 % 3) & 1 == 1 || u == n as i32 % 3;
                    if bar {
                        put(x + u, y + v, ink);
                    }
                }
            }
        };
        if left {
            sign(l + w / 20, t + h / 20, row + 1);
        }
        if bottom {
            sign(
                l + w - w / 20 - small * 2 / 3,
                t + h - h / 20 - small,
                file + 2,
            );
        }
    }

    /// The dots of one man: their place, their colour, and how much of them it covers, up to 255.
    fn man(&self, sign: char, (l, t): (i32, i32), mut put: impl FnMut(i32, i32, Colour, i32)) {
        let look = self.colours();
        let own = if sign.is_uppercase() {
            &look[3..5]
        } else {
            &look[5..7]
        };
        let side = self.at.2 / 8;
        let form = form(
            sign.to_ascii_lowercase(),
            side,
            if self.size > 0 { self.size } else { 100 },
        );
        for (n, [inside, edge]) in form.iter().enumerate() {
            let much = i32::from(*inside) + i32::from(*edge);
            if much > 0 {
                let colour = mixed(own[0], own[1], i32::from(*edge) * 255 / much);
                let (x, y) = (n as i32 % side, n as i32 / side);
                put(l + x, t + y, colour, much);
            }
        }
    }
}

/// So much of the second one, of 255.
fn mixed(a: Colour, b: Colour, much: i32) -> Colour {
    let one = |n: usize| (i32::from(a[n]) * (255 - much) + i32::from(b[n]) * much + 127) / 255;
    [one(0), one(1), one(2)].map(|one| one as u8)
}

/// For each dot of a square, how much of it is the inside of a man, and how much is his edge.
type Form = Arc<Vec<[u8; 2]>>;
/// By their kind, the side of a square and their size.
type Forms = Mutex<HashMap<(char, i32, i32), Form>>;

/// They are cut out once for each size.
fn form(kind: char, side: i32, size: i32) -> Form {
    static ALL: LazyLock<Forms> = LazyLock::new(Mutex::default);
    let mut all = ALL.lock().unwrap_or_else(PoisonError::into_inner);
    let made = || {
        const FINE: i32 = 4;
        let scale = 100.0 / f64::from(size);
        let thin = 0.028;
        let within = |u: f64, v: f64| holds(kind, (u - 0.5) * scale + 0.5, (v - 0.5) * scale + 0.5);
        let dot = |n: i32| {
            let (mut inside, mut edge) = (0, 0);
            for part in 0..FINE * FINE {
                let along = |at: i32, part: i32| {
                    (f64::from(at) + (f64::from(part) + 0.5) / f64::from(FINE)) / f64::from(side)
                };
                let (u, v) = (along(n % side, part % FINE), along(n / side, part / FINE));
                if !within(u, v) {
                    continue;
                }
                let near = [(thin, 0.0), (-thin, 0.0), (0.0, thin), (0.0, -thin)];
                if near.iter().all(|(x, y)| within(u + x, v + y)) {
                    inside += 1;
                } else {
                    edge += 1;
                }
            }
            [inside, edge].map(|one: i32| (one * 255 / (FINE * FINE)) as u8)
        };
        Arc::new((0..side * side).map(dot).collect())
    };
    all.entry((kind, side, size)).or_insert_with(made).clone()
}

/// Whether a point belongs to a man. The square goes from 0 to 1.
fn holds(kind: char, u: f64, v: f64) -> bool {
    let round = |x: f64, y: f64, wide: f64, high: f64| {
        let (a, b) = ((u - x) / wide, (v - y) / high);
        a * a + b * b <= 1.0
    };
    let within = |l: f64, t: f64, r: f64, b: f64| l <= u && u <= r && t <= v && v <= b;
    let body = |top: f64, narrow: f64, wide: f64| {
        let at = (v - top) / (0.78 - top);
        (0.0..=1.0).contains(&at) && (u - 0.5).abs() <= narrow + (wide - narrow) * at
    };
    let foot = |wide: f64| within(0.5 - wide, 0.76, 0.5 + wide, 0.86);
    match kind {
        'p' => round(0.5, 0.36, 0.13, 0.13) || body(0.44, 0.07, 0.19) || foot(0.23),
        'r' => {
            within(0.33, 0.34, 0.67, 0.78)
                || foot(0.28)
                || [(0.27, 0.39), (0.44, 0.56), (0.61, 0.73)]
                    .iter()
                    .any(|(l, r)| within(*l, 0.18, *r, 0.36))
        }
        'n' => {
            const HORSE: [(f64, f64); 9] = [
                (0.32, 0.80),
                (0.42, 0.52),
                (0.24, 0.56),
                (0.20, 0.44),
                (0.40, 0.24),
                (0.46, 0.14),
                (0.62, 0.24),
                (0.74, 0.48),
                (0.72, 0.80),
            ];
            polygon(&HORSE, u, v) || foot(0.26)
        }
        'b' => {
            round(0.5, 0.45, 0.16, 0.24)
                || round(0.5, 0.17, 0.05, 0.05)
                || body(0.6, 0.09, 0.17)
                || foot(0.30)
        }
        'q' => {
            const CROWN: [(f64, f64); 9] = [
                (0.14, 0.26),
                (0.34, 0.50),
                (0.36, 0.16),
                (0.50, 0.46),
                (0.64, 0.16),
                (0.66, 0.50),
                (0.86, 0.26),
                (0.72, 0.78),
                (0.28, 0.78),
            ];
            polygon(&CROWN, u, v) || foot(0.24)
        }
        _ => {
            within(0.455, 0.08, 0.545, 0.36)
                || within(0.38, 0.15, 0.62, 0.23)
                || body(0.34, 0.27, 0.16)
                || foot(0.25)
        }
    }
}

fn polygon(all: &[(f64, f64)], u: f64, v: f64) -> bool {
    let mut inside = false;
    for (n, a) in all.iter().enumerate() {
        let b = all[(n + 1) % all.len()];
        if (a.1 > v) != (b.1 > v) && u < (b.0 - a.0) * (v - a.1) / (b.1 - a.1) + a.0 {
            inside = !inside;
        }
    }
    inside
}

impl Stage {
    /// What a board in this window plays by itself, once it is due.
    pub fn board_waits(&mut self, hwnd: isize) {
        let next = self
            .win(hwnd)
            .and_then(|win| win.page.boards.iter().find_map(|one| one.line.first()?.1));
        if let Some(seconds) = next {
            self.later
                .push((self.clock + seconds, vec![Effect::Played(hwnd)]));
        }
    }

    pub fn board_plays(&mut self, hwnd: isize) {
        let clock = self.clock;
        let Some(win) = self.win_mut(hwnd) else {
            return;
        };
        let due = |one: &&mut Board| one.line.first().is_some_and(|next| next.1.is_some());
        if let Some(board) = win.page.boards.iter_mut().find(due) {
            board.plays(clock);
            self.board_waits(hwnd);
        }
    }

    /// A click or a drag on a board. False when none lies there.
    pub fn board_touched(&mut self, hwnd: isize, from: (i32, i32), to: (i32, i32)) -> bool {
        let clock = self.clock;
        let Some(win) = self.win_mut(hwnd) else {
            return false;
        };
        let Some(board) = win
            .page
            .boards
            .iter_mut()
            .find(|one| one.square_at(from).is_some())
        else {
            return false;
        };
        let played = if from == to {
            board.click(from, clock)
        } else {
            board.drag(from, to, clock)
        };
        if played {
            self.board_waits(hwnd);
        }
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn board(line: &[(&str, Option<f64>)]) -> Board {
        Board {
            at: (100, 50, 400),
            rows: "r3k2r/pppppppp/8/8/4P3/8/PPPP1PPP/R3K2R".into(),
            line: line
                .iter()
                .map(|(by, wait)| Played((*by).into(), *wait))
                .collect(),
            ..Board::default()
        }
    }

    fn middle(board: &Board, name: &str) -> (i32, i32) {
        let [l, t, w, h] = board.area(square(name).expect("a square"));
        (l + w / 2, t + h / 2)
    }

    #[test]
    fn it_takes_only_what_comes_next() {
        let mut one = board(&[("e1g1", None), ("e8c8", Some(1.0)), ("e4e5", None)]);
        let at = |one: &Board, name: &str| middle(one, name);
        assert!(!one.click(at(&one, "e1"), 1.0));
        assert!(!one.click(at(&one, "d1"), 1.0)); // that is not it
        assert!(!one.click(at(&one, "e1"), 1.0));
        assert!(one.click(at(&one, "g1"), 1.0));
        assert_eq!(
            one.rows,
            "r111k11r/pppppppp/11111111/11111111/1111P111/11111111/PPPP1PPP/R1111RK1"
        );
        assert!(!one.drag(at(&one, "e4"), at(&one, "e5"), 2.0)); // it is not their turn
        one.plays(2.0);
        assert!(one.rows.starts_with("11kr111r/"));
        assert!(one.drag(at(&one, "e4"), at(&one, "e5"), 3.0));
        assert_eq!((&*one.last, one.line.len()), ("e4e5", 0));
    }

    #[test]
    fn a_pawn_arrives_or_is_taken_in_passing() {
        let mut one = board(&[("e4d5", None), ("a7a8q", None)]);
        one.rows = "8/P7/8/3pP3/8/8/8/8".into();
        one.line[0].0 = "e5d6".into();
        assert!(one.drag(middle(&one, "e5"), middle(&one, "d6"), 1.0));
        assert_eq!(
            one.rows,
            "11111111/P1111111/111P1111/11111111/11111111/11111111/11111111/11111111"
        );
        one.asks = true;
        assert!(!one.click(middle(&one, "a7"), 1.0));
        assert!(!one.click(middle(&one, "a8"), 1.0));
        assert!(one.click(middle(&one, "a8"), 1.0));
        assert!(one.rows.starts_with("Q1111111/11111111/"));
    }

    #[test]
    fn it_can_be_turned() {
        let mut one = board(&[]);
        assert_eq!(one.square_at((101, 51)), square("a8"));
        one.turned = true;
        assert_eq!(one.square_at((101, 51)), square("h1"));
        assert_eq!(one.square_at((99, 51)), None);
        one.shift(-10, 0);
        assert_eq!(one.square_at((99, 51)), square("h1"));
    }
}
