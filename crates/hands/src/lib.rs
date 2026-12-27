//! What a person does with the mouse and the keyboard, with a look before each move.
//!
//! Everything outside goes through `World`: windows, controls, pictures, keys, the clock. The real one is Windows (`real`). Tests bring an
//! invented one, so that they never touch the mouse, the keyboard or the screen of anybody.
#![cfg(windows)]

pub mod body;
pub mod dictate;
pub mod fault;
pub mod forms;
pub mod ground;
pub mod input;
pub mod launching;
pub mod named;
pub mod playing;
pub mod pointer;
pub mod real;
pub mod runner;
pub mod sound;
pub mod startmenu;
pub mod steps;
pub mod strokes;
pub mod switching;
pub mod watch;
pub mod windows;
pub mod world;

pub use body::{Body, Held};

use serde_json::{Map, Value};
use xenode_screen::Unseen;

/// Why something was broken off.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Halt {
    /// The user has said stop, or has taken over.
    Stopped,
    /// The user has said something, or begins to. What was planned before that does not count any more.
    Heard,
    /// It is not as it should be. The words are for the user. `sign_in`: a page wants an account.
    Unexpected { why: String, sign_in: bool },
    /// Windows did not do what it always does. The words are for the log.
    Fault(String),
}

impl From<Unseen> for Halt {
    fn from(why: Unseen) -> Halt {
        Halt::Fault(why.0)
    }
}

pub type Done<T> = Result<T, Halt>;

pub fn unexpected<T>(why: impl Into<String>) -> Done<T> {
    Err(Halt::Unexpected {
        why: why.into(),
        sign_in: false,
    })
}

/// Where a task tells what it does, and hears that it has to stop.
pub trait Line: Send + Sync {
    /// `more`: what belongs to this kind of event, by name.
    fn emit(&self, event: &str, more: Map<String, Value>);
    /// The user has said stop.
    fn stopped(&self) -> bool;
    /// A move that is on its way ends here: because of a stop, or because the user begins to speak.
    fn halted(&self) -> bool {
        self.stopped()
    }
    /// Before everything that is done.
    fn check(&self) -> Done<()> {
        if self.stopped() {
            Err(Halt::Stopped)
        } else {
            Ok(())
        }
    }
    /// Where the pointer goes is shown before it does. False when it was called back.
    fn flight(&self, x: i32, y: i32, verb: &str) -> bool {
        self.emit(
            "target",
            said([("x", x.into()), ("y", y.into()), ("verb", verb.into())]),
        );
        true
    }
    /// The own yes or no of the user for one action.
    fn permit(&self, _what: &str, _why: &str) -> bool {
        false
    }
    /// What the desk says to a step while it runs, with all that belongs to it: words that are being said, and whether that was the end of them.
    /// Only the newest counts. None: nothing new.
    fn message(&self, _name: &str) -> Option<Value> {
        None
    }
    /// The same, when it is only a word, such as “faster”. "" for nothing new.
    fn word(&self, name: &str) -> String {
        let one = self.message(name);
        one.map_or(String::new(), |one| {
            one["text"].as_str().unwrap_or("").to_owned()
        })
    }
}

/// The parts of an event.
pub fn said<const N: usize>(all: [(&str, Value); N]) -> Map<String, Value> {
    all.into_iter()
        .map(|(name, value)| (name.to_owned(), value))
        .collect()
}

/// What is told when something went wrong that nobody knows.
const FAULT: &str = "I could not verify the target, or the AI did not answer. Check the window in front and the model.";

/// What came of a step.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Outcome {
    /// "done", "unverified", "failed", "asked", "stopped", "blocked", "many", "defer"
    pub status: &'static str,
    pub summary: String,
    pub more: Map<String, Value>,
}

impl Outcome {
    pub fn new(status: &'static str, summary: impl Into<String>) -> Outcome {
        Outcome {
            status,
            summary: summary.into(),
            more: Map::new(),
        }
    }

    pub fn done(summary: impl Into<String>) -> Outcome {
        Outcome::new("done", summary)
    }

    pub fn failed(summary: impl Into<String>) -> Outcome {
        Outcome::new("failed", summary)
    }

    /// What is told when something was broken off.
    pub fn broken(halt: Halt) -> Outcome {
        match halt {
            Halt::Stopped | Halt::Heard => Outcome::new("stopped", "Stopped."),
            Halt::Unexpected { why, .. } => Outcome::failed(sentence(&why)),
            Halt::Fault(_) => Outcome::new("error", FAULT),
        }
    }

    pub fn with(mut self, name: &str, value: impl Into<Value>) -> Outcome {
        self.more.insert(name.to_owned(), value.into());
        self
    }

    pub fn is(&self, status: &str) -> bool {
        self.status == status
    }

    /// All of it, as it goes to the desk.
    pub fn told(self) -> Map<String, Value> {
        let mut all = said([
            ("status", self.status.into()),
            ("summary", self.summary.into()),
        ]);
        all.extend(self.more);
        all
    }
}

/// “the window changed” -> “The window changed.”
pub fn sentence(why: &str) -> String {
    use xenode_py::Str;
    format!("{}{}.", why.head(1).up(), why.tail(1))
}
