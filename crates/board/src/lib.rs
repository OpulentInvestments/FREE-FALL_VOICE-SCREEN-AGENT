//! A chess board on the screen: where it is, what stands on which square, which move was just made, and playing on it. It knows no website: any page
//! and any program will do, turned to either side.
//!
//! Nothing here thinks about chess: that is `xenode-chess`. The model only says what is wanted.
#![cfg(windows)]

mod board;
mod find;
mod follow;
mod shape;
mod table;
mod words;

pub use board::{Board, Cell, Looks, cells};
pub use find::{checkered, find};
pub use follow::{Signs, follow, rows_in};
pub use shape::Shape;
pub use table::{Player, Stuck, Table, Went, signs_of};
pub use words::{Kind, Want, side_of, wanted};
