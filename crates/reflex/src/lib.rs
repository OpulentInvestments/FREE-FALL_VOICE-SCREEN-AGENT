//! The reflexes. A question to the AI takes a second, and a person reacts within a quarter of one. So for everything that is quick the AI is asked
//! only once: it looks, understands what is going on and writes a small program. Here are the eyes and the hands of such a program. They look at
//! the window in front with every picture that the monitor shows, sixty times a second, find on it what stands out, what changes and what lights
//! up, read text, and click a few thousandths of a second later.
//!
//! Nothing in here knows a game or a page. Everything happens on this PC, and in no other window than the one that is in front when it begins.
#![cfg(windows)]

mod acts;
pub mod colour;
pub mod dots;
pub mod fingers;
mod flashes;
pub mod given;
pub mod parts;
pub mod playing;
pub mod senses;
pub mod spot;

use fingers::No;
use xenode_hands::Halt;
use xenode_screen::Unseen;

/// Exercise the image filters and local OCR before the first program needs them.
pub fn warm() -> Result<(), String> {
    xenode_reading::load()?;
    let mut sample = dots::Dots::new(160, 120, [0; 4]);
    for row in &mut sample.dots.as_chunks_mut::<160>().0[40..80] {
        row[50..90].fill([255; 4]);
    }
    let view = sample.view();
    let foreground = dots::apart(view, dots::ground(view), dots::APART);
    parts::blobs(&foreground, 6.0, 2);
    colour::only(view, &colour::Wanted::of("green"))?;
    xenode_reading::warm()
}

/// Why something in a program ends.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Stop {
    /// It can deal with this one itself: the name of the exception, and what it says.
    Raise(&'static str, String),
    /// It is over: it said so itself, its time is up, or something is not as it was at the start.
    Over(String),
    /// The user wants something else.
    Halt(Halt),
}

/// What Python says when a number without an end shall be a whole one.
pub(crate) const ENDLESS: &str = "cannot convert float infinity to integer";

impl Stop {
    /// A number with a point where a whole one is needed.
    pub(crate) fn whole(x: f64) -> Result<f64, Stop> {
        if x.is_nan() {
            return Stop::value("cannot convert float NaN to integer");
        }
        if x.is_infinite() {
            return Err(Stop::Raise("OverflowError", ENDLESS.into()));
        }
        Ok(x)
    }

    pub fn value<T>(why: impl Into<String>) -> Result<T, Stop> {
        Err(Stop::Raise("ValueError", why.into()))
    }
}

impl From<No> for Stop {
    fn from(no: No) -> Stop {
        match no {
            No::Over(why) => Stop::Over(why),
            // Python has another name for this one
            No::Wrong(why) if why == ENDLESS => Stop::Raise("OverflowError", why),
            No::Wrong(why) => Stop::Raise("ValueError", why),
            No::Halt(halt) => Stop::Halt(halt),
        }
    }
}

impl From<Unseen> for Stop {
    fn from(why: Unseen) -> Stop {
        Stop::Raise("OSError", why.0)
    }
}
