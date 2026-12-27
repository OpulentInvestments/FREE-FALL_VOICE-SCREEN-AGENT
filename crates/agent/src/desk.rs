//! The other end of the line: the user speaks there, and the AI answers from there.

use crate::words::{PATIENCE, SPEECH};
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};
use std::sync::{
    Arc, Mutex, MutexGuard, PoisonError,
    atomic::{AtomicBool, Ordering},
};
use xenode_chess::{Game, Thought, Way, stockfish};
use xenode_hands::{Done, Halt, Line, world::World};

/// A picture of the window in front, as the model gets it.
#[derive(Clone, Debug, Default)]
pub struct Photo {
    pub jpeg: Vec<u8>,
    /// How much smaller it is than the window.
    pub scale: f64,
    pub size: (i32, i32),
    /// The same in grey, to see whether a place still looks like that.
    pub grey: xenode_screen::picture::Grey,
}

/// A question in its parts, for an AI that keeps the conversation: what the user said, what the last lines did, and the screen.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Parts {
    pub first: bool,
    pub said: String,
    pub words: Vec<String>,
    pub context: String,
    pub did: String,
    pub screen: String,
}

/// One question to the AI.
#[derive(Clone, Debug, Default)]
pub struct Question<'a> {
    pub text: &'a str,
    /// "see", "check", "wish", "proof", "page", "scope" or "explain"
    pub kind: &'a str,
    pub effort: &'a str,
    pub photo: Option<&'a Photo>,
    pub parts: Option<Parts>,
}

/// Why there is no answer.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Silence {
    Halt(Halt),
    /// The user has said something. The answer may still come under this number, and counts when their words change nothing.
    Spoken(String),
}

impl From<Halt> for Silence {
    fn from(halt: Halt) -> Silence {
        Silence::Halt(halt)
    }
}

/// Something that the user has read out for a field: a password, a code. It goes there and nowhere else.
#[derive(Clone, Default, Deserialize)]
#[serde(default)]
pub struct Secret {
    pub what: String,
    pub text: String,
    pub place: String,
    /// Into the place with the cursor, without a look at the window.
    pub blind: bool,
    pub sure: bool,
}

impl std::fmt::Debug for Secret {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "Secret({})", self.what)
    }
}

pub type Early<'a> = &'a mut dyn FnMut(&str) -> Done<()>;

pub trait Desk: Send + Sync {
    /// There is a voice right now.
    fn talking(&self) -> bool;
    /// And words come of it.
    fn speaking(&self) -> bool;
    /// No words come of that voice.
    fn hush(&self);
    /// They have said something that was not taken in yet.
    fn has_words(&self) -> bool;
    fn has_secrets(&self) -> bool;
    /// Until something comes, or the time is over.
    fn wait(&self, seconds: f64);
    /// What the user has said since the last time.
    fn taken(&self) -> Vec<String>;
    /// What was read out since the last time.
    fn handed(&self) -> Vec<Secret>;
    /// How much of what they said was taken in.
    fn heard(&self) -> usize;
    /// One question to the AI. `early` gets the first lines of the answer while the rest is still being written.
    fn ask(&self, question: &Question, early: Option<Early>) -> Result<String, Silence>;
    /// The answer to a question that was broken off, once it is there. "" when it does not come.
    fn later(&self, token: &str) -> String;
    /// From now on this may stand in no question, in no picture and in no log, wherever it is on the screen.
    fn hide(&self, _secret: &str) {}
    /// The user plays with the mouse there: a click on it does not end the task.
    fn leaves(&self, _board: Option<[i32; 4]>) {}
    /// The best move in a game of chess. `own`: seconds for our own program, when Stockfish is not there.
    fn thinks(&self, game: &Game, way: &Way, own: f64) -> Thought {
        stockfish::think(game, way, own)
    }
}

/// The line of a task that listens to the user as well. Nothing is done while they speak, and nothing old once they have spoken.
pub struct Listening {
    line: Arc<dyn Line>,
    pub desk: Arc<dyn Desk>,
    world: Arc<dyn World>,
    /// Seconds that it holds still for a voice from which no words come.
    patience: Mutex<f64>,
    /// A click is on its way. It ends when the user begins to speak.
    moving: AtomicBool,
    broke: AtomicBool,
}

impl Listening {
    pub fn new(line: Arc<dyn Line>, desk: Arc<dyn Desk>, world: Arc<dyn World>) -> Listening {
        Listening {
            line,
            desk,
            world,
            patience: Mutex::new(PATIENCE),
            moving: AtomicBool::new(false),
            broke: AtomicBool::new(false),
        }
    }

    fn patience(&self) -> MutexGuard<'_, f64> {
        self.patience.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Words have come: the next voice is waited for as long as the first one.
    pub fn patient(&self) {
        *self.patience() = PATIENCE;
    }

    fn spoken(&self) -> bool {
        self.desk.has_words() || self.desk.has_secrets()
    }

    /// From now on a voice ends the move that is on its way.
    pub fn begin(&self) {
        self.broke.store(false, Ordering::SeqCst);
        self.moving.store(true, Ordering::SeqCst);
    }

    /// The move is over. Gives whether a voice has ended it.
    pub fn end(&self) -> bool {
        self.moving.store(false, Ordering::SeqCst);
        self.broke.load(Ordering::SeqCst)
    }
}

impl Line for Listening {
    fn emit(&self, event: &str, more: Map<String, Value>) {
        self.line.emit(event, more);
    }

    fn stopped(&self) -> bool {
        self.line.stopped()
    }

    fn halted(&self) -> bool {
        if self.moving.load(Ordering::SeqCst) {
            if self.desk.talking() || self.spoken() {
                self.broke.store(true, Ordering::SeqCst);
            }
            if self.broke.load(Ordering::SeqCst) {
                return true;
            }
        }
        self.stopped()
    }

    fn check(&self) -> Done<()> {
        if self.stopped() {
            return Err(Halt::Stopped);
        }
        let waits = || self.desk.talking() && !self.desk.has_words();
        if waits() {
            let began = self.world.now();
            while waits() {
                if self.stopped() {
                    return Err(Halt::Stopped);
                }
                let patience = *self.patience();
                let most = if self.desk.speaking() {
                    SPEECH
                } else {
                    patience
                };
                if self.world.now() - began > most {
                    // No words come of it. It goes on, but only after a new look
                    self.desk.hush();
                    *self.patience() = (patience / 2.0).max(1.0);
                    return Err(Halt::Heard);
                }
                self.desk.wait(0.05);
            }
        }
        if self.spoken() {
            return Err(Halt::Heard);
        }
        Ok(())
    }

    fn permit(&self, what: &str, why: &str) -> bool {
        self.line.permit(what, why)
    }

    fn word(&self, name: &str) -> String {
        self.line.word(name)
    }
}
