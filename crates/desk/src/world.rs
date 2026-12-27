//! Everything outside of the desk: Windows, other programs, the internet. The desk only knows this. The tests have an invented world.

use crate::Desk;
use serde_json::Value;
use std::{
    io,
    path::{Path, PathBuf},
    sync::Arc,
};
use xenode_hands::world::World as Screen;
use xenode_mind::{veil::Veil, window::Window};
use xenode_secrets::Look;
use xenode_thinker::Set;
use xenode_update::{Newest, No};

/// Something that comes back from another thread.
pub type Errand = Box<dyn FnOnce(&mut Desk) + Send>;
/// Something that takes a while, and what is to be done with it on the desk.
pub type Work = Box<dyn FnOnce() -> Errand + Send>;

/// What was found out about a newer version. None: there is none.
pub type Found = Result<Option<Newest>, No>;

/// How Windows wants its windows.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Wishes {
    pub dark: bool,
    /// Less movement.
    pub reduce: bool,
}

/// A model server on this PC: its name, its address, its models.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Home {
    pub name: String,
    pub base: String,
    pub models: Vec<String>,
}

/// A question to a provider that is no task: which models there are, or whether this one sees.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Ask {
    Models,
    Sight {
        model: String,
    },
    /// An answer in words, and nothing is done.
    Answer {
        model: String,
        text: String,
    },
}

/// A question of a task process for whoever thinks.
#[derive(Clone, Debug, PartialEq)]
pub struct Thought {
    /// The number of that process.
    pub worker: u64,
    pub event: Value,
}

/// A task process, as the desk has it.
pub trait Worker {
    fn pid(&self) -> u32;
    /// One line for it. It never waits.
    fn send(&self, line: Value);
    fn is_alive(&self) -> bool;
    /// End it at once, whatever it is doing.
    fn kill(&self);
}

/// What comes from the ear process.
#[derive(Clone, Debug, PartialEq)]
pub enum Heard {
    Event(Value),
    /// A line that nobody can read.
    Garbled,
    /// It is over.
    Ended,
}

/// The ear process, as the desk has it.
pub trait Ear {
    /// Sound for it: 16,000 samples a second, one channel, two bytes each. It never waits. False: it takes nothing any more.
    fn hear(&self, sound: Vec<u8>) -> bool;
    /// End it at once.
    fn kill(&self);
}

/// The microphone. It is closed when nobody has it any more.
pub trait Microphone {
    /// What has come since the last time, always whole frames of 100 ms.
    fn read(&mut self) -> io::Result<Vec<u8>>;
    /// Whether what the loudspeaker of this PC plays is taken out.
    fn clean(&mut self, on: bool);
    /// That is being done right now, because something plays.
    fn cleaning(&self) -> bool;
    /// Seconds without any sound at all: it is switched off somewhere.
    fn silent(&self) -> f64;
}

/// A question to the office with the accounts.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Office {
    /// Begin to connect this PC: gives `[key, code, url]`.
    Link,
    /// What the account has. With this key, or with the one that is kept.
    Account(Option<String>),
    /// This PC does not belong to the account any more. Its key is forgotten.
    Leave,
    Subscribe(String),
    TopUp(String),
    Cancel,
    Redeem(String),
}

/// Why the office said no: what the user hears, and a fixed word.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Refused {
    pub text: String,
    pub code: String,
}

impl Refused {
    pub fn new(text: &str, code: &str) -> Refused {
        Refused {
            text: text.to_owned(),
            code: code.to_owned(),
        }
    }
}

pub trait World {
    /// Do this beside the desk. What it gives comes back as soon as the desk has time.
    fn aside(&mut self, work: Work);
    fn wishes(&self) -> Wishes;
    /// 2026-12-27
    fn day(&self) -> String;
    /// Whether Windows starts the app after the sign-in.
    fn starts(&self) -> io::Result<bool>;
    fn start(&mut self, on: bool) -> io::Result<()>;
    /// A page, a folder or a file, with whatever Windows opens it with.
    fn open(&mut self, what: &str);
    /// Say this with the voice of Windows. False: there is no loudspeaker, or no voice.
    fn speak(&mut self, text: &str) -> bool;
    /// Whether it still talks.
    fn speaks(&self) -> bool;
    fn hush(&mut self);
    /// How fast, -10 to 10, and how loud, 0 to 100.
    fn tune_voice(&mut self, rate: i32, volume: i32);
    /// The sign beside the clock: what it says, and the name of the colour set that it wears.
    fn tray(&mut self, tip: &str, set: &str);
    /// Ctrl, Alt and this key work everywhere from now on, as the shortcut with this number. False: another program has it.
    fn shortcut(&mut self, number: usize, key: u32) -> bool;
    /// Whether the speech model is on this PC.
    fn speech_model(&self) -> bool;
    /// Whether this PC can read what is on the screen by itself. Quick reflexes need that.
    fn reads(&self) -> bool;
    /// These four take a while, so they are only handed over here: they run beside the desk. The first one: the user chooses a file, or none.
    fn choose_file(&self, title: &str) -> Box<dyn FnOnce() -> Option<PathBuf> + Send>;
    fn servers(&self) -> Box<dyn FnOnce() -> Vec<Home> + Send>;
    fn ask(
        &self,
        provider: &str,
        base: &str,
        ask: Ask,
    ) -> Box<dyn FnOnce() -> Result<Value, String> + Send>;
    fn office(&self, ask: Office) -> Box<dyn FnOnce() -> Result<Value, Refused> + Send>;

    // ---- tasks

    /// The screen of the user, as the hands see it.
    fn screen(&self) -> Arc<dyn Screen>;
    /// A new task process, which waits until it gets something to do. What it tells goes to `Desk::task_told` with this number.
    fn worker(&mut self, number: u64) -> io::Result<Box<dyn Worker>>;
    /// Let go of every key and button that is down.
    fn let_go(&mut self);
    /// Ask whoever thinks. What comes of it goes to `Desk::part_came` and `Desk::answer_came`.
    fn think(&mut self, question: Thought);
    /// From now on these think, and this may be told to nobody.
    fn thinks(&mut self, set: Set, veil: &Veil);
    /// Open the way to them ahead of time. `agent`: also whoever keeps the conversation.
    fn warm(&mut self, agent: bool);
    /// Lines to them that nobody has used for a while are closed.
    fn rest(&mut self);
    /// A task is over. Whoever keeps the conversation learns how.
    fn task_over(&mut self, outcome: &Value);
    /// “Friday 26 December 2026, 10:00 where the user is (India Standard Time, UTC+05:30), in the country IN”
    fn whereabouts(&self) -> String;

    // ---- the ear

    fn microphone(&mut self) -> io::Result<Box<dyn Microphone>>;
    /// A new ear process, with what it has to know. What it tells goes to `Desk::ear_told` with this number.
    fn ear(&mut self, number: u64, how: &[String]) -> io::Result<Box<dyn Ear>>;
    /// Signs that the ear process sees at once. `letters`: a password or a code comes. `here`: nothing that is said may leave this PC.
    fn signs(&mut self, letters: bool, here: bool);
    /// The last phrase was meant for the app: so the ear process knows how loud the user is.
    fn owned(&mut self);
    /// The PC does not fall asleep, or it could not hear the user any more.
    fn stay_awake(&mut self, on: bool);
    /// Windows asks for the permission of an administrator right now.
    fn prompted(&self) -> bool;

    // ---- passwords

    /// What this window wants from somebody who signs in. No value is told. None: it cannot be read.
    fn sign_in(&self, win: &Window) -> Box<dyn FnOnce() -> Option<Look> + Send>;
    /// What the user has written there already as their name for a new account.
    fn written_name(&self, win: &Window) -> Box<dyn FnOnce() -> Option<String> + Send>;
    /// The folder with the user's own files.
    fn documents(&self) -> PathBuf;
    /// Seconds since 1970.
    fn date(&self) -> f64;
    /// A number below this one that nobody can guess.
    fn dice(&mut self, below: usize) -> usize;

    // ---- numbers and the grid

    // ---- new versions

    /// Look what is newest. None: nobody has set where new versions are, and nothing of this ever happens.
    fn newest(&self) -> Option<Box<dyn FnOnce() -> Found + Send>> {
        None
    }
    /// Bring its installer. What comes is the one that was announced.
    fn bring(&self, _: &Newest) -> Box<dyn FnOnce() -> Result<PathBuf, No> + Send> {
        Box::new(|| Err(No::Away))
    }
    /// Start that installer. It closes the app, and starts the new one.
    fn install(&mut self, _: &Path, _: &Newest) -> Result<(), No> {
        Err(No::Other)
    }
}

impl Desk {
    /// Do this beside the desk, and `then` with what comes of it on the desk again.
    pub(crate) fn aside<T: Send + 'static>(
        &mut self,
        work: Box<dyn FnOnce() -> T + Send>,
        then: impl FnOnce(&mut Desk, T) + Send + 'static,
    ) {
        self.world.aside(Box::new(move || {
            let found = work();
            Box::new(move |desk: &mut Desk| then(desk, found))
        }));
    }
}
