//! One position, and how it came about. It is followed forwards and backwards, thousands of times in a second.

use crate::{
    BISHOP, KING, KNIGHT, Move, NO, PAWN, QUEEN, ROOK, START, called, letter, piece, square,
    tables::{KEYS, LATE, MIDDLE, RAYS, RIGHTS, WEIGHT, hit, jumps, n, near},
};

/// What a move has changed, to take it back.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Past {
    /// None: the other side has moved twice, only to see how bad that is.
    pub by: Move,
    /// What was taken on the square that it went to.
    pub got: i8,
    castle: u8,
    ep: u8,
    pub key: u64,
    mg: i32,
    eg: i32,
    phase: i32,
    pawns: u64,
    still: u32,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Game {
    /// What stands on each square.
    pub b: [i8; 64],
    /// Who has the move: 1 White, -1 Black.
    pub side: i8,
    /// Which castling is still allowed: 1 and 2 for White, short and long, 4 and 8 for Black.
    pub castle: u8,
    /// The square on which a pawn can be taken in passing.
    pub ep: u8,
    /// Its own number. The same position has the same one again.
    pub key: u64,
    /// How good it is for White in the middle and at the end of the game, by the places of the pieces.
    pub(crate) mg: i32,
    pub(crate) eg: i32,
    pub(crate) phase: i32,
    pub(crate) pawns: u64,
    kings: [u8; 3],
    /// Moves since the last pawn moved or something was taken.
    pub still: u32,
    pub past: Vec<Past>,
}

impl Default for Game {
    fn default() -> Game {
        Game::read(START).unwrap_or_else(Game::empty)
    }
}

impl Game {
    fn empty() -> Game {
        Game {
            b: [0; 64],
            side: 1,
            castle: 0,
            ep: NO,
            key: 0,
            mg: 0,
            eg: 0,
            phase: 0,
            pawns: 0,
            kings: [0; 3],
            still: 0,
            past: vec![],
        }
    }

    /// From a text like `START`. None: it is none.
    pub fn read(text: &str) -> Option<Game> {
        let mut words: Vec<&str> = text.split_whitespace().collect();
        if words.len() < 4 {
            words.extend(["w", "-", "-"]);
        }
        let [rows, side, castle, passing] = *words.get(..4)? else {
            return None;
        };
        let mut game = Game::empty();
        for (y, row) in (0..8u8).rev().zip(rows.split('/')) {
            let mut x = 0;
            for sign in row.chars() {
                if let Some(far) = sign.to_digit(10) {
                    x += far as u8;
                    continue;
                }
                let p = piece(sign)?;
                if x > 7 || p.abs() == PAWN && (y == 0 || y == 7) {
                    return None;
                }
                game.b[usize::from(x + 8 * y)] = p;
                if p.abs() == KING {
                    game.kings[king(p.signum())] = x + 8 * y;
                }
                x += 1;
            }
        }
        game.side = if side == "w" { 1 } else { -1 };
        for (sign, bit, home, corner) in [
            ('K', 1, 4, 7),
            ('Q', 2, 4, 0),
            ('k', 4, 60, 63),
            ('q', 8, 60, 56),
        ] {
            let own = if bit < 4 { 1 } else { -1 };
            if castle.contains(sign) && game.b[home] == KING * own && game.b[corner] == ROOK * own {
                game.castle |= bit;
            }
        }
        game.ep = if passing == "-" { NO } else { square(passing)? };
        game.count();
        Some(game)
    }

    /// What is kept up to date with each move, from the beginning.
    fn count(&mut self) {
        (self.key, self.pawns) = (0, 0);
        (self.mg, self.eg, self.phase) = (0, 0, 0);
        for (sq, p) in self.b.into_iter().enumerate().filter(|one| one.1 != 0) {
            self.key ^= KEYS.pieces[n(p)][sq];
            self.mg += MIDDLE[n(p)][sq];
            self.eg += LATE[n(p)][sq];
            self.phase += WEIGHT[n(p)];
            if p.abs() == PAWN {
                self.pawns ^= KEYS.pieces[n(p)][sq];
            }
        }
        self.key ^= KEYS.castle[usize::from(self.castle)]
            ^ KEYS.passing[usize::from(self.ep)]
            ^ if self.side < 0 { KEYS.side } else { 0 };
    }

    /// The same position without what was before it.
    pub(crate) fn alone(&self) -> Game {
        Game {
            past: vec![],
            ..*self
        }
    }

    /// What stands on this square.
    pub fn at(&self, sq: u8) -> i8 {
        self.b[usize::from(sq & 63)]
    }

    /// What is kept up to date with each move: how it stands in the middle and at the end of the game, how much is left, and the number of its pawns.
    pub fn sums(&self) -> [i64; 4] {
        let whole = |one: i32| i64::from(one);
        [
            whole(self.mg),
            whole(self.eg),
            whole(self.phase),
            self.pawns as i64,
        ]
    }

    /// Where the king of this side stands.
    pub fn king(&self, side: i8) -> u8 {
        self.kings[king(side)]
    }

    /// The board as text, from the eighth row down.
    pub fn rows(&self) -> Vec<String> {
        let row = |y: usize| {
            self.b[8 * y..8 * y + 8]
                .iter()
                .copied()
                .map(letter)
                .collect()
        };
        (0..8).rev().map(row).collect()
    }

    pub fn fen(&self) -> String {
        let mut rows = vec![];
        for row in self.rows() {
            let (mut text, mut free) = (String::new(), 0);
            for sign in row.chars().chain(['/']) {
                if sign == '.' {
                    free += 1;
                    continue;
                }
                if free > 0 {
                    text += &free.to_string();
                }
                free = 0;
                if sign != '/' {
                    text.push(sign);
                }
            }
            rows.push(text);
        }
        let mut castle: String = "KQkq"
            .chars()
            .zip([1, 2, 4, 8])
            .filter(|(_, bit)| self.castle & bit > 0)
            .map(|(sign, _)| sign)
            .collect();
        if castle.is_empty() {
            castle.push('-');
        }
        let side = if self.side > 0 { 'w' } else { 'b' };
        let passing = if self.ep < NO {
            called(self.ep)
        } else {
            "-".into()
        };
        format!("{} {side} {castle} {passing}", rows.join("/"))
    }

    // ---- the rules

    /// Whether the side `by` could take something on this square.
    pub fn attacked(&self, sq: u8, by: i8) -> bool {
        let b = &self.b;
        let on = |t: &u8| b[usize::from(*t)];
        if jumps(sq).iter().any(|t| on(t) == KNIGHT * by) {
            return true;
        }
        for (way, ray) in RAYS[usize::from(sq)].iter().enumerate() {
            let along = if way < 4 { ROOK } else { BISHOP } * by;
            for (far, t) in ray.all().iter().enumerate() {
                let p = on(t);
                if p != 0 {
                    if p == along || p == QUEEN * by || p == KING * by && far == 0 {
                        return true;
                    }
                    break;
                }
            }
        }
        hit(-by, sq).iter().any(|t| on(t) == PAWN * by)
    }

    pub fn checked(&self) -> bool {
        self.attacked(self.king(self.side), -self.side)
    }

    /// All moves, also those that would leave the own king in check: `make` refuses them. `takes`: only captures and new queens.
    pub fn moves(&self, takes: bool) -> Vec<Move> {
        let mut out = Vec::with_capacity(48);
        self.each(takes, |one| out.push(one));
        out
    }

    pub(crate) fn each(&self, takes: bool, mut add: impl FnMut(Move)) {
        let (b, side) = (&self.b, self.side);
        let ahead = 8 * side;
        for sq in 0..64u8 {
            let kind = b[usize::from(sq)] * side;
            if kind <= 0 {
                continue;
            }
            match kind {
                PAWN => {
                    let y = sq >> 3;
                    let last = y == if side > 0 { 6 } else { 1 };
                    for &to in hit(side, sq) {
                        if b[usize::from(to)] * side < 0 || to == self.ep {
                            if last {
                                for new in [QUEEN, KNIGHT, ROOK, BISHOP] {
                                    add(Move::new(sq, to, new));
                                }
                            } else {
                                add(Move::new(sq, to, 0));
                            }
                        }
                    }
                    let to = sq.wrapping_add_signed(ahead);
                    if b.get(usize::from(to)) != Some(&0) {
                        continue;
                    }
                    if last {
                        let all = [QUEEN, KNIGHT, ROOK, BISHOP];
                        for new in &all[..if takes { 1 } else { 4 }] {
                            add(Move::new(sq, to, *new));
                        }
                    } else if !takes {
                        add(Move::new(sq, to, 0));
                        let far = to.wrapping_add_signed(ahead);
                        if y == if side > 0 { 1 } else { 6 } && b[usize::from(far)] == 0 {
                            add(Move::new(sq, far, 0));
                        }
                    }
                }
                KNIGHT | KING => {
                    let all = if kind == KNIGHT { jumps(sq) } else { near(sq) };
                    for &to in all {
                        let q = b[usize::from(to)] * side;
                        if q < 0 || q == 0 && !takes {
                            add(Move::new(sq, to, 0));
                        }
                    }
                }
                _ => {
                    let rays = &RAYS[usize::from(sq)];
                    let rays = match kind {
                        ROOK => &rays[..4],
                        BISHOP => &rays[4..],
                        _ => &rays[..],
                    };
                    for ray in rays {
                        for &to in ray.all() {
                            let q = b[usize::from(to)] * side;
                            if q < 0 || q == 0 && !takes {
                                add(Move::new(sq, to, 0));
                            }
                            if q != 0 {
                                break;
                            }
                        }
                    }
                }
            }
        }
        let (short, long, home) = if side > 0 { (1, 2, 4u8) } else { (4, 8, 60) };
        if takes || self.castle & (short | long) == 0 || self.attacked(home, -side) {
            return;
        }
        let free = |all: &[u8]| all.iter().all(|sq| b[usize::from(*sq)] == 0);
        if self.castle & short > 0 && free(&[home + 1, home + 2]) && !self.attacked(home + 1, -side)
        {
            add(Move::new(home, home + 2, 0));
        }
        if self.castle & long > 0
            && free(&[home - 1, home - 2, home - 3])
            && !self.attacked(home - 1, -side)
        {
            add(Move::new(home, home - 2, 0));
        }
    }

    /// Carry a move out. False, and nothing has changed, when it leaves the own king in check.
    pub fn make(&mut self, by: Move) -> bool {
        self.play(by);
        if self.attacked(self.king(-self.side), self.side) {
            self.back();
            return false;
        }
        true
    }

    /// The same for a move that was looked at already.
    pub fn play(&mut self, by: Move) {
        let side = self.side;
        let (sq, to, new) = (by.from(), by.to(), by.becomes());
        let (from, goal) = (usize::from(sq), usize::from(to));
        let (mut p, got, ep) = (self.b[from], self.b[goal], self.ep);
        self.keep(by, got);
        let mut key =
            self.key ^ KEYS.side ^ KEYS.passing[usize::from(ep)] ^ KEYS.pieces[n(p)][from];
        self.mg -= MIDDLE[n(p)][from];
        self.eg -= LATE[n(p)][from];
        self.b[from] = 0;
        self.still += 1;
        self.ep = NO;
        let mut lose = |game: &mut Game, p: i8, at: usize| {
            key ^= KEYS.pieces[n(p)][at];
            game.mg -= MIDDLE[n(p)][at];
            game.eg -= LATE[n(p)][at];
            if p.abs() == PAWN {
                game.pawns ^= KEYS.pieces[n(p)][at];
            }
        };
        if got != 0 {
            lose(self, got, goal);
            self.phase -= WEIGHT[n(got)];
            self.still = 0;
        }
        if p == side {
            self.still = 0;
            self.pawns ^= KEYS.pieces[n(p)][from] ^ KEYS.pieces[n(p)][goal];
            if to == ep {
                let at = usize::from(to.wrapping_add_signed(-8 * side)) & 63;
                self.b[at] = 0;
                lose(self, -p, at);
            } else if to.wrapping_sub(sq) as i8 == 16 * side {
                // Only when somebody could take it there
                let foe = |at: usize| self.b[at] == -side;
                if to & 7 > 0 && foe(goal - 1) || to & 7 < 7 && foe(goal + 1) {
                    self.ep = sq.wrapping_add_signed(8 * side);
                }
            }
            if new != 0 {
                self.pawns ^= KEYS.pieces[n(p)][goal];
                p = new * side;
                self.phase += WEIGHT[n(p)];
            }
        } else if p == KING * side {
            self.kings[king(side)] = to;
            if sq.abs_diff(to) == 2 {
                let (old, now) = if to > sq {
                    (goal + 1, goal - 1)
                } else {
                    (goal - 2, goal + 1)
                };
                let rook = ROOK * side;
                (self.b[old], self.b[now]) = (0, rook);
                key ^= KEYS.pieces[n(rook)][old] ^ KEYS.pieces[n(rook)][now];
                self.mg += MIDDLE[n(rook)][now] - MIDDLE[n(rook)][old];
                self.eg += LATE[n(rook)][now] - LATE[n(rook)][old];
            }
        }
        self.b[goal] = p;
        let lost = self.castle & (RIGHTS[from] | RIGHTS[goal]);
        if lost > 0 {
            key ^= KEYS.castle[usize::from(self.castle)];
            self.castle ^= lost;
            key ^= KEYS.castle[usize::from(self.castle)];
        }
        self.key = key ^ KEYS.pieces[n(p)][goal] ^ KEYS.passing[usize::from(self.ep)];
        self.mg += MIDDLE[n(p)][goal];
        self.eg += LATE[n(p)][goal];
        self.side = -side;
    }

    fn keep(&mut self, by: Move, got: i8) {
        self.past.push(Past {
            by,
            got,
            castle: self.castle,
            ep: self.ep,
            key: self.key,
            mg: self.mg,
            eg: self.eg,
            phase: self.phase,
            pawns: self.pawns,
            still: self.still,
        });
    }

    /// Take the last move back.
    pub fn back(&mut self) {
        let Some(last) = self.past.pop() else { return };
        (self.castle, self.ep, self.key) = (last.castle, last.ep, last.key);
        (self.mg, self.eg, self.phase) = (last.mg, last.eg, last.phase);
        (self.pawns, self.still) = (last.pawns, last.still);
        self.side = -self.side;
        if last.by.is_none() {
            return;
        }
        let (side, sq, to) = (self.side, last.by.from(), last.by.to());
        let (from, goal) = (usize::from(sq), usize::from(to));
        let p = if last.by.becomes() != 0 {
            side
        } else {
            self.b[goal]
        };
        (self.b[from], self.b[goal]) = (p, last.got);
        if p == KING * side {
            self.kings[king(side)] = sq;
            if sq.abs_diff(to) == 2 {
                let (old, now) = if to > sq {
                    (goal + 1, goal - 1)
                } else {
                    (goal - 2, goal + 1)
                };
                (self.b[old], self.b[now]) = (ROOK * side, 0);
            }
        } else if p == side && to == self.ep {
            self.b[usize::from(to.wrapping_add_signed(-8 * side)) & 63] = -side;
        }
    }

    /// The other side moves twice. Only to see how bad that is.
    pub(crate) fn skip(&mut self) {
        self.keep(Move::NONE, 0);
        self.key ^= KEYS.side ^ KEYS.passing[usize::from(self.ep)] ^ KEYS.passing[usize::from(NO)];
        (self.ep, self.side, self.still) = (NO, -self.side, 0);
    }

    /// The moves that the rules allow.
    pub fn legal(&self) -> Vec<Move> {
        let mut game = self.alone();
        let mut out = self.moves(false);
        out.retain(|one| {
            let good = game.make(*one);
            if good {
                game.back();
            }
            good
        });
        out
    }

    /// Why nobody can move on: "checkmate", "stalemate", "draw", or "".
    pub fn over(&self) -> &'static str {
        if self.legal().is_empty() {
            return if self.checked() {
                "checkmate"
            } else {
                "stalemate"
            };
        }
        let men = self.b.iter().filter(|p| **p != 0);
        let few =
            men.clone().count() < 4 && !men.clone().any(|p| [PAWN, ROOK, QUEEN].contains(&p.abs()));
        let again = self.past.iter().filter(|one| one.key == self.key).count();
        if few || self.still > 99 || again >= 2 {
            "draw"
        } else {
            ""
        }
    }
}

/// The place of a side's king in the list of both.
fn king(side: i8) -> usize {
    if side > 0 { 1 } else { 2 }
}
