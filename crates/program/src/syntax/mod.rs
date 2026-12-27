//! Reads a program: words and signs, then the rules of the grammar, then its syntax tree.

pub mod ast;
mod grammar;
mod make;
mod parse;
mod text;
mod token;
mod wrong;

pub use parse::parse;
pub use token::Wrong;
