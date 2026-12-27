//! Chess without the screen: its rules, moves in words, and a player that thinks for about a second. It knows no website and no picture.
//!
//! The 64 squares go from a1 (0) to h8 (63). White's pieces are 1 to 6, Black's the same with a minus.

pub mod dice;
mod game;
mod level;
mod numbers;
#[cfg(windows)]
pub mod stockfish;
mod tables;
mod think;
mod words;

pub use game::Game;
pub use think::{Mind, Thought, Way, think};

pub const PAWN: i8 = 1;
pub const KNIGHT: i8 = 2;
pub const BISHOP: i8 = 3;
pub const ROOK: i8 = 4;
pub const QUEEN: i8 = 5;
pub const KING: i8 = 6;
pub const NAMES: [&str; 7] = ["", "pawn", "knight", "bishop", "rook", "queen", "king"];
/// Won. In so many moves less than this it is over.
pub const MATE: i32 = 30000;
/// No square: nothing can be taken in passing.
pub const NO: u8 = 64;
pub const START: &str = "rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq -";

const LETTERS: &[u8; 7] = b".PNBRQK";

/// The sign of a piece: big for White, small for Black, a dot for nobody.
pub fn letter(piece: i8) -> char {
    let sign = LETTERS[usize::from(piece.unsigned_abs()) % 7] as char;
    if piece < 0 {
        sign.to_ascii_lowercase()
    } else {
        sign
    }
}

/// The piece with this sign.
pub fn piece(sign: char) -> Option<i8> {
    let n = LETTERS
        .iter()
        .position(|one| char::from(*one) == sign.to_ascii_uppercase())? as i8;
    Some(if sign.is_ascii_lowercase() { -n } else { n })
}

/// The number of a square: “e4” is 28.
pub fn square(name: &str) -> Option<u8> {
    match name.as_bytes() {
        [file @ b'a'..=b'h', row @ b'1'..=b'8'] => Some(file - b'a' + 8 * (row - b'1')),
        _ => None,
    }
}

/// The name of a square.
pub fn called(sq: u8) -> String {
    format!(
        "{}{}",
        char::from(b'a' + (sq & 7)),
        char::from(b'1' + (sq >> 3 & 7))
    )
}

/// One move as a number: from, to and what a pawn becomes.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Move(pub u16);

impl Move {
    /// No move at all.
    pub const NONE: Move = Move(0);

    pub const fn new(from: u8, to: u8, becomes: i8) -> Move {
        Move(from as u16 | (to as u16) << 6 | (becomes as u16) << 12)
    }

    pub const fn from(self) -> u8 {
        (self.0 & 63) as u8
    }

    pub const fn to(self) -> u8 {
        (self.0 >> 6 & 63) as u8
    }

    /// What a pawn becomes there, by the number of the piece. 0: it stays what it is.
    pub const fn becomes(self) -> i8 {
        (self.0 >> 12) as i8
    }

    pub const fn is_none(self) -> bool {
        self.0 == 0
    }
}
