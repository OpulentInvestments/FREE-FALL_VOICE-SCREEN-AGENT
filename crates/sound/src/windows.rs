//! The ear that Windows brings along, for a PC without a speech model: only for what must not go to the server, or when that cannot be reached.
//!
//! It knows a few words, not a language: the name of the app, “stop”, and letters, digits and signs for a password. Nothing is downloaded, and no
//! sound leaves the PC.

use crate::{
    grammar::Piece,
    sapi::{Ear, Found},
};
use std::{
    sync::{
        Mutex, MutexGuard,
        mpsc::{Receiver, RecvTimeoutError, SyncSender, sync_channel},
    },
    thread,
    time::Duration,
};
use xenode_mind::{
    called::{Called, FREEFALL},
    mind::STOP,
};
use xenode_py::{Str, unique};

/// so sure at least that somebody calls it. Real calls had .59 to .99, and 4 of 100 other sentences came over .5. The server then reads what was really said
pub const CALLS: f64 = 0.45;
/// the same when nobody can read it once more
pub const ALONE: f64 = 0.55;
pub const LETTERS: f64 = 0.3;
/// seconds for an answer
const SLOW: Duration = Duration::from_secs(6);
pub const SAY: &[&str] = &[
    "done",
    "i am done",
    "i'm done",
    "that's it",
    "finished",
    "delete the last group",
    "remove the last group",
    "start over",
    "start again",
    "how many",
    "the last two",
    "last two",
    "stop",
    "cancel",
    "yes",
    "no",
    "okay",
    "repeat",
    "say that again",
    "help",
    "wait",
    "skip it",
    "none",
    "go to sleep",
];
/// Only what it does not mix up: no single letters (B, D and E sound alike), and one name for each sign
pub const NATO: &[&str] = &[
    "alpha", "bravo", "charlie", "delta", "echo", "foxtrot", "golf", "hotel", "india", "juliet",
    "kilo", "lima", "mike", "november", "oscar", "papa", "quebec", "romeo", "sierra", "tango",
    "uniform", "victor", "whiskey", "yankee", "zulu", "x ray",
];
pub const DIGITS: &[&str] = &[
    "zero", "one", "two", "three", "four", "five", "six", "seven", "eight", "nine",
];
pub const SIGNS: &[&str] = &[
    "underscore",
    "at sign",
    "hash sign",
    "dollar sign",
    "percent sign",
    "question mark",
    "exclamation mark",
    "plus sign",
    "dot",
    "dash",
    "star",
    "slash",
    "space bar",
];

/// Which words are listened for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    /// Somebody calls the app, or says “stop”.
    Call,
    /// Letters, digits and signs.
    Spell,
}

fn all<'a>(words: impl IntoIterator<Item = &'a &'a str>) -> Vec<String> {
    words.into_iter().map(|one| (*one).to_owned()).collect()
}

/// What it listens for. `called`: the name that the user has given the app.
pub fn rules(called: &Called, kind: Kind) -> Vec<Vec<Piece>> {
    match kind {
        Kind::Call => {
            let names = [FREEFALL, called.name()].map(Str::casefold);
            let names = unique(names.into_iter().filter(|name| !name.is_empty()));
            let call = vec![
                Piece::Maybe(all(&["hey", "hi", "hello", "okay"])),
                Piece::One(names),
            ];
            let more = [call.clone(), vec![Piece::Anything]].concat();
            let mut stops: Vec<&str> = STOP.iter().copied().filter(|one| one.is_ascii()).collect();
            stops.sort_unstable();
            stops.insert(0, "wake up");
            vec![call, more, vec![Piece::One(all(&stops))]]
        }
        // One flat loop: it follows that much better than a nested one
        Kind::Spell => {
            let words = NATO.iter().chain(DIGITS).chain(SIGNS);
            let words = words.chain(&["capital", "double", "done"]);
            vec![vec![Piece::Many(all(words))], vec![Piece::One(all(SAY))]]
        }
    }
}

/// The words, and how sure it is of them, with three digits. “...” stands for words that it does not know.
///
/// Of a call the whole counts: with a woman's voice it was sure of the name itself to .00, though it was right. Of something that is spelled
/// every single word counts.
fn judged(kind: Kind, found: &[Found]) -> (String, f64) {
    if found.is_empty() {
        return Default::default();
    }
    let least = |all: &mut dyn Iterator<Item = f32>| all.reduce(f32::min).unwrap_or(0.0);
    let sure = found.iter().map(|one| match kind {
        Kind::Call => one.sure,
        Kind::Spell => least(
            &mut one
                .words
                .iter()
                .filter(|word| word.0 != "...")
                .map(|word| word.1),
        ),
    });
    let sure = f64::from(sure.fold(1.0, f32::min));
    let text: Vec<&str> = found.iter().flat_map(|one| one.text.words()).collect();
    (text.join(" "), (sure * 1000.0 + 0.5).floor() / 1000.0)
}

/// One piece of sound, and who waits for what was heard in it.
type Job = (Kind, Vec<u8>, SyncSender<Option<Vec<Found>>>);

struct Inside {
    /// What tells whether this PC has it. Nobody has asked for that yet when it is still here.
    ready: Option<Receiver<bool>>,
    there: bool,
    jobs: SyncSender<Job>,
}

/// It is loaded in the background, on a thread of its own, and ends when nobody has it any more.
pub struct Windows(Mutex<Inside>);

impl Windows {
    /// `called`: the name that the user has given the app. It is listened for as well.
    pub fn new(called: &Called) -> Windows {
        let (ready, waits) = sync_channel(1);
        let (jobs, work) = sync_channel::<Job>(1);
        let rules = [Kind::Call, Kind::Spell].map(|kind| rules(called, kind));
        let listen = move || {
            let ears: Option<Vec<Ear>> = rules.iter().map(|all| Ear::new(all).ok()?).collect();
            _ = ready.send(ears.is_some());
            let Some(ears) = ears else { return };
            while let Ok((kind, pcm, told)) = work.recv() {
                let ear = &ears[usize::from(kind == Kind::Spell)];
                _ = told.send(ear.hear(&pcm, SLOW).ok());
            }
        };
        let name = "recogniser".to_owned();
        let there = thread::Builder::new().name(name).spawn(listen).is_ok();
        Windows(Mutex::new(Inside {
            ready: Some(waits),
            there,
            jobs,
        }))
    }

    /// Whether this PC has such a thing, and it still works. It waits until that is known, but not for ever.
    pub fn there(&self) -> bool {
        self.inside().there()
    }

    fn inside(&self) -> MutexGuard<'_, Inside> {
        self.0.lock().unwrap_or_else(|broken| broken.into_inner())
    }

    /// The words, and how sure it is of them from 0 to 1. "" when it understood nothing, or when this PC has no such thing.
    pub fn heard(&self, kind: Kind, pcm: &[u8]) -> (String, f64) {
        let mut inside = self.inside();
        if !inside.there() {
            return Default::default();
        }
        let (told, answer) = sync_channel(1);
        let sent = inside.jobs.send((kind, pcm.to_vec(), told)).is_ok();
        // One that hangs is of no use
        let found = sent.then(|| answer.recv_timeout(SLOW).ok().flatten());
        match found.flatten() {
            Some(found) => judged(kind, &found),
            None => {
                inside.there = false;
                Default::default()
            }
        }
    }
}

impl Inside {
    fn there(&mut self) -> bool {
        if let Some(ready) = &self.ready {
            match ready.recv_timeout(SLOW) {
                Ok(there) => self.there = there,
                Err(RecvTimeoutError::Timeout) => return false, // it is still being loaded
                Err(RecvTimeoutError::Disconnected) => self.there = false,
            }
            self.ready = None;
        }
        self.there
    }
}
