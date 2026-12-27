//! Signing in: a password, a user name or a code goes into the one right field of the page in front, and nowhere else: no keyboard, no
//! clipboard, no model, no log. What comes back is how it went, and never what was filled in.
//!
//! What is filled in lies in the file with the logins, or the user has read it out. A saved login goes only to the site or the program that it
//! was saved for, and that is looked at once more right before it counts.

mod fill;
mod page;
mod place;
mod spoken;

pub use fill::{Care, Sign, fill, look, submit, typed};
pub use page::{Page, What};
pub use place::{called, code_in, host, names};
pub use spoken::{Told, spot};
pub use xenode_secrets::{Login, Look, domain, origin};

use crate::{Done, Halt, Outcome};

/// Seconds between two looks at a page, until a page has reacted, and until a sign-in is over.
const TICK: f64 = 0.3;
const SLOW: f64 = 1.5;
const PATIENCE: f64 = 10.0;

pub(crate) fn blocked(why: impl Into<String>) -> Outcome {
    Outcome::new("blocked", why)
}

/// When Windows could not tell something, this is told. A stop stays a stop.
fn or_else(result: Done<Outcome>, told: impl FnOnce() -> Outcome) -> Done<Outcome> {
    match result {
        Err(Halt::Fault(_)) => Ok(told()),
        other => other,
    }
}
