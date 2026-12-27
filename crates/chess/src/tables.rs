//! Where each piece can go from each square, what it is worth there, and the numbers from which a position gets its own one. All of it is made while the
//! program is built.

use crate::{
    dice::Dice,
    numbers::{PLACE, VALUE, WEIGHT as WEIGHTS, WORTH as WORTHS},
};

/// The row of a table that belongs to a piece. A minus counts from the end.
pub(crate) const fn n(piece: i8) -> usize {
    (piece & 15) as usize
}

/// Some squares, in the order in which they are looked at.
#[derive(Clone, Copy)]
pub(crate) struct Squares {
    many: u8,
    all: [u8; 8],
}

impl Squares {
    const NONE: Squares = Squares {
        many: 0,
        all: [0; 8],
    };

    const fn add(&mut self, sq: u8) {
        self.all[self.many as usize] = sq;
        self.many += 1;
    }

    pub fn all(&self) -> &[u8] {
        &self.all[..usize::from(self.many)]
    }
}

const STRAIGHT: [(i8, i8); 4] = [(0, 1), (1, 0), (0, -1), (-1, 0)];
const SLANT: [(i8, i8); 4] = [(1, 1), (1, -1), (-1, -1), (-1, 1)];
const JUMP: [(i8, i8); 8] = [
    (-2, -1),
    (-2, 1),
    (-1, -2),
    (-1, 2),
    (1, -2),
    (1, 2),
    (2, -1),
    (2, 1),
];

const fn ray(sq: usize, (dx, dy): (i8, i8), far: u8, out: &mut Squares) {
    let (mut x, mut y, mut gone) = ((sq & 7) as i8 + dx, (sq >> 3) as i8 + dy, 0);
    while 0 <= x && x < 8 && 0 <= y && y < 8 && gone < far {
        out.add((x + 8 * y) as u8);
        (x, y, gone) = (x + dx, y + dy, gone + 1);
    }
}

/// Four ways of the rook, then four of the bishop. The queen has all of them.
const fn rays() -> [[Squares; 8]; 64] {
    let mut out = [[Squares::NONE; 8]; 64];
    let mut sq = 0;
    while sq < 64 {
        let mut way = 0;
        while way < 4 {
            ray(sq, STRAIGHT[way], 8, &mut out[sq][way]);
            ray(sq, SLANT[way], 8, &mut out[sq][way + 4]);
            way += 1;
        }
        sq += 1;
    }
    out
}

const fn hops() -> [[Squares; 64]; 2] {
    let mut out = [[Squares::NONE; 64]; 2];
    let mut sq = 0;
    while sq < 64 {
        let mut way = 0;
        while way < 8 {
            ray(sq, JUMP[way], 1, &mut out[0][sq]);
            let step = if way < 4 {
                STRAIGHT[way]
            } else {
                SLANT[way - 4]
            };
            ray(sq, step, 1, &mut out[1][sq]);
            way += 1;
        }
        sq += 1;
    }
    out
}

const fn hits(side: i8) -> [Squares; 64] {
    let mut out = [Squares::NONE; 64];
    let mut sq = 0;
    while sq < 64 {
        ray(sq, (-1, side), 1, &mut out[sq]);
        ray(sq, (1, side), 1, &mut out[sq]);
        sq += 1;
    }
    out
}

pub(crate) static RAYS: [[Squares; 8]; 64] = rays();
static HOPS: [[Squares; 64]; 2] = hops();
static WHITE_HITS: [Squares; 64] = hits(1);
static BLACK_HITS: [Squares; 64] = hits(-1);

/// Where a knight jumps.
pub(crate) fn jumps(sq: u8) -> &'static [u8] {
    HOPS[0][usize::from(sq)].all()
}

/// The squares around the king.
pub(crate) fn near(sq: u8) -> &'static [u8] {
    HOPS[1][usize::from(sq)].all()
}

/// What a pawn of this side can take from there.
pub(crate) fn hit(side: i8, sq: u8) -> &'static [u8] {
    let all = if side > 0 { &WHITE_HITS } else { &BLACK_HITS };
    all[usize::from(sq)].all()
}

const fn by_piece(kinds: &[i32; 7]) -> [i32; 16] {
    let mut out = [0; 16];
    let mut kind = 1;
    while kind < 7 {
        (out[kind], out[16 - kind]) = (kinds[kind], kinds[kind]);
        kind += 1;
    }
    out
}

pub(crate) static WORTH: [i32; 16] = by_piece(&WORTHS);
pub(crate) static WEIGHT: [i32; 16] = by_piece(&WEIGHTS);

/// What each piece is worth on each square, seen from White. 0: in the middle of the game, 1: at its end.
const fn places(when: usize) -> [[i32; 64]; 16] {
    let mut out = [[0; 64]; 16];
    let mut kind = 1;
    while kind < 7 {
        let mut sq = 0;
        while sq < 64 {
            let (x, y) = (sq & 7, sq >> 3);
            let file = if x < 4 { x } else { 7 - x };
            let worth = VALUE[kind][when] + PLACE[kind][when][4 * (7 - y) + file];
            out[kind][sq] = worth;
            out[16 - kind][sq ^ 56] = -worth;
            sq += 1;
        }
        kind += 1;
    }
    out
}

pub(crate) static MIDDLE: [[i32; 64]; 16] = places(0);
pub(crate) static LATE: [[i32; 64]; 16] = places(1);

/// Which castling is over once something moves from or to this square.
pub(crate) static RIGHTS: [u8; 64] = {
    let mut out = [0; 64];
    (out[0], out[7], out[4]) = (2, 1, 3);
    (out[56], out[63], out[60]) = (8, 4, 12);
    out
};

/// Every fact about a position has a number of its own. All of them together make the number of the position.
pub(crate) struct Keys {
    pub pieces: [[u64; 64]; 16],
    pub side: u64,
    pub castle: [u64; 16],
    pub passing: [u64; 65],
}

pub(crate) static KEYS: Keys = {
    let mut dice = Dice::new(2203);
    let mut keys = Keys {
        pieces: [[0; 64]; 16],
        side: 0,
        castle: [0; 16],
        passing: [0; 65],
    };
    let mut row = 0;
    while row < 13 {
        let mut sq = 0;
        while sq < 64 {
            // The rows from 7 on belong to the pieces of Black, the king first
            keys.pieces[if row < 7 { row } else { row + 3 }][sq] = dice.bits(62);
            sq += 1;
        }
        row += 1;
    }
    keys.side = dice.bits(62);
    let mut at = 0;
    while at < 16 {
        keys.castle[at] = dice.bits(62);
        at += 1;
    }
    at = 0;
    while at < 65 {
        keys.passing[at] = dice.bits(62);
        at += 1;
    }
    keys
};
