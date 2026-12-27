//! How Python reads text.
//!
//! The rules of the app were written and measured in Python: patterns, comparisons without case, ratios with limits,
//! rounding. This crate gives Rust the same results, so that the rules can be taken over instead of invented anew.

pub mod difflib;
pub mod idna;
pub mod json;
pub mod number;
pub mod re;
#[rustfmt::skip]
pub mod tables;
pub mod text;
pub mod url;

pub use difflib::unique;
pub use re::{Caps, Re};
pub use text::{Kind, Str};
