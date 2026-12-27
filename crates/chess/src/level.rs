//! How good a position is, without trying anything out.

use crate::{Game, numbers::GOES, tables::hit};
use std::{
    collections::HashMap,
    hash::{BuildHasherDefault, Hasher},
};

/// The numbers of positions are chance already: nothing has to be mixed.
#[derive(Clone, Copy, Default)]
pub(crate) struct AsItIs(u64);

impl Hasher for AsItIs {
    fn finish(&self) -> u64 {
        self.0
    }
    fn write(&mut self, bytes: &[u8]) {
        for byte in bytes {
            self.0 = (self.0 ^ u64::from(*byte)).wrapping_mul(0x9e37_79b9_7f4a_7c15);
        }
    }
    fn write_u64(&mut self, n: u64) {
        self.0 ^= n.rotate_left(2); // the two highest ones are never set, and the table looks at those first
    }
    fn write_u8(&mut self, n: u8) {
        self.0 = (self.0 ^ u64::from(n)).wrapping_mul(0x9e37_79b9_7f4a_7c15);
    }
}

pub(crate) type Table<K, V> = HashMap<K, V, BuildHasherDefault<AsItIs>>;

/// So many shapes are remembered.
const SHAPES: usize = 60_000;

/// What the pawns and the walls before the kings are worth. Pawns move seldom, so it is remembered.
#[derive(Default)]
pub(crate) struct Shapes(Table<(u64, u8, u8), (i32, i32)>);

impl Shapes {
    fn of(&mut self, game: &Game) -> (i32, i32) {
        let place = (game.pawns, game.king(1), game.king(-1));
        if let Some(found) = self.0.get(&place) {
            return *found;
        }
        let found = shape(game);
        if self.0.len() > SHAPES {
            self.0.clear();
        }
        self.0.insert(place, found);
        found
    }

    /// How good the position is for the side to move, in hundredths of a pawn.
    pub fn level(&mut self, game: &Game) -> i32 {
        let more = self.of(game);
        level(game, more)
    }
}

fn shape(game: &Game) -> (i32, i32) {
    let (mut mg, mut eg) = (0, 0);
    let pawn = |sq: i32, side: i8| (0..64).contains(&sq) && game.b[sq as usize] == side;
    for side in [1i8, -1] {
        let s = i32::from(side);
        let of = |side: i8| (8..56).filter(move |sq| pawn(*sq, side));
        let mut files = [0; 10];
        for sq in of(side) {
            files[(sq & 7) as usize + 1] += 1;
        }
        for sq in of(side) {
            let (x, y) = (sq & 7, sq >> 3);
            let file = x as usize + 1;
            if files[file] > 1 {
                mg -= 6 * s;
                eg -= 14 * s;
            }
            if files[file - 1] == 0 && files[file + 1] == 0 {
                mg -= 12 * s;
                eg -= 12 * s;
            }
            if of(-side).any(|foe| ((foe & 7) - x).abs() < 2 && ((foe >> 3) - y) * s > 0) {
                continue;
            }
            // Nobody can stop it any more
            let far = if side > 0 { y } else { 7 - y };
            let held = i32::from(
                hit(-side, sq as u8)
                    .iter()
                    .any(|t| pawn(i32::from(*t), side)),
            );
            let stop = sq + 8 * s;
            let near = |side: i8| {
                let k = i32::from(game.king(side));
                ((k & 7) - (stop & 7))
                    .abs()
                    .max(((k >> 3) - (stop >> 3)).abs())
            };
            let goes = GOES[far as usize];
            let kings = near(-side) * 5 - near(side) * 2;
            mg += s * (goes / 2 + 6 * held);
            eg += s * (goes + (8 + far * 3) * held + (kings * (far - 2).max(0)).div_euclid(2));
        }
        let king = i32::from(game.king(side));
        let (x, y) = (king & 7, king >> 3);
        let home = if side > 0 { y } else { 7 - y };
        if home > 1 {
            continue;
        }
        for fx in (x.min(6) - 1).max(0)..(x.max(1) + 2).min(8) {
            let wall = |n: i32| pawn(fx + 8 * (y + s * n), side);
            mg += s * if wall(1) {
                12
            } else if wall(2) {
                6
            } else {
                -14
            };
        }
    }
    (mg, eg)
}

fn level(game: &Game, (more, later): (i32, i32)) -> i32 {
    let phase = game.phase.min(24);
    let mut value = ((game.mg + more) * phase + (game.eg + later) * (24 - phase)).div_euclid(24);
    if phase < 7 && value.abs() > 350 {
        // Nearly won: the other king has to go to the edge, and the own one comes near
        let strong = if value > 0 { 1 } else { -1 };
        let (mine, lost) = (i32::from(game.king(strong)), i32::from(game.king(-strong)));
        let out = |at: i32| (3 - at).max(at - 4);
        let apart = ((mine & 7) - (lost & 7)).abs() + ((mine >> 3) - (lost >> 3)).abs();
        let worth = 12 * (out(lost & 7) + out(lost >> 3)) + 5 * (14 - apart);
        value += i32::from(strong) * worth;
    }
    (if game.side > 0 { value } else { -value }) + 10
}

impl Game {
    /// How good the position is for the side to move, in hundredths of a pawn. Nothing is tried out.
    pub fn level(&self) -> i32 {
        level(self, shape(self))
    }
}
