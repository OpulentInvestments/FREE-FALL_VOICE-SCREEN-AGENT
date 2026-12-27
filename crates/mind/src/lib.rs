//! What the user's words mean.
//!
//! Text rules only: fixed commands, languages, names, numbers, spelling. No window, no network, no clock. Every module
//! has the name of the Python file that it was taken from, and gives the same results (see `tests/`).

pub mod browser_actions;
pub mod called;
pub mod consent;
pub mod intent;
pub mod launcher;
pub mod likeness;
pub mod mind;
pub mod names;
pub mod numerals;
pub mod onpage;
pub mod privacy;
pub mod product;
pub mod router;
pub mod rows;
#[rustfmt::skip]
pub mod sounds;
pub mod spelling;
pub mod spoken;
pub mod styles;
pub mod tamil;
pub mod tongues;
pub mod veil;
pub mod window;
pub mod window_actions;
pub mod withheld;
pub mod writing;
