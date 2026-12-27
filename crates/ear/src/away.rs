//! The ear with the model somewhere else. What must not leave this PC does not:
//!
//! - while the app asks for a password or a code, this PC listens by itself, with the speech model when it has one, else with the recogniser of
//!   Windows,
//! - while it sleeps, this PC waits for its name. Only what sounds like that goes to the server,
//! - names on the screen and the user's own words are compared here, as with the ear on this PC.
//!
//! When the server is away, this PC goes on: with the speech model when it has one, else it still knows its name and “stop”.

use crate::{
    ear::{Flag, Heard, Job, Stream},
    here::Near,
    line::{AWAY, Gone, Line, Look},
};
use std::{
    io,
    path::PathBuf,
    sync::{Arc, LazyLock},
};
use xenode_mind::mind::{STOP, bare};
use xenode_py::Re;
use xenode_sound::{
    indic::{self, How, Read, SURE},
    windows::{ALONE, CALLS, DIGITS, Kind, LETTERS, NATO},
};

/// Seconds that a phrase waits for a connection that has just broken off.
pub const BACK: f64 = 1.5;
pub const AWAY_HERE: &str = "The speech server does not answer, so this PC listens by itself.";
pub const AGAIN: &str = "I hear everything again.";
pub const UNSURE: &str = "I did not get that for sure. Please say it slowly: Alpha for A, Bravo for B, and capital before a big letter.";

/// Whether this can have been spelled: behind “capital” stands a letter, behind “double” a letter or a digit.
pub fn spelled(text: &str) -> bool {
    static ODD: LazyLock<Re> = LazyLock::new(|| {
        let (letter, digit) = (NATO.join("|"), DIGITS.join("|"));
        let odd = format!(r"\bcapital\b(?! (?:{letter})\b)|\bdouble\b(?! (?:{letter}|{digit})\b)");
        Re::new(&odd, "")
    });
    !ODD.has(text)
}

/// What stays the same for all phrases.
pub struct Setup {
    pub line: Arc<dyn Line>,
    pub near: Near,
    pub language: String,
    /// The file with the user's own words.
    pub words: PathBuf,
    /// What this PC can open, by small names.
    pub apps: Box<dyn Fn() -> Vec<String> + Send>,
    /// Nothing that is said may leave this PC now.
    pub here: Flag,
    /// Something secret is asked for right now.
    pub asked: Flag,
    /// Tells the user something.
    pub tell: Box<dyn Fn(&str) + Send>,
    /// `BACK`, and less for a test.
    pub back: f64,
}

/// The half that has phrases written down.
pub struct Far {
    setup: Setup,
    /// The server is away, and the user knows that.
    alone: bool,
}

/// The half that gets the sound of the microphone. It is called for every tenth of a second, and never waits.
pub struct Sender {
    line: Arc<dyn Line>,
    here: Flag,
    stream: u64,
}

impl Stream for Sender {
    fn settles(&self) -> bool {
        self.line.settles()
    }

    fn begin(&mut self, sound: &[u8]) {
        self.stream = if (self.here)() {
            0
        } else {
            self.line.begin(sound)
        };
    }

    fn more(&mut self, frame: &[u8]) {
        if self.stream > 0 {
            if (self.here)() {
                self.stream = 0;
            } else {
                self.line.more(self.stream, frame);
            }
        }
    }

    fn so_far(&self) -> String {
        if self.stream > 0 {
            self.line.so_far(self.stream)
        } else {
            String::new()
        }
    }

    fn settle(&mut self) -> bool {
        self.stream > 0 && !(self.here)() && self.line.settle(self.stream)
    }
}

/// These words, when somebody was sure enough of them. Else none.
fn when(sure: bool, text: &str) -> Heard {
    if !sure {
        return Heard::default();
    }
    Heard {
        text: text.to_owned(),
        sure: SURE,
        ..Heard::default()
    }
}

impl From<Read> for Heard {
    fn from(found: Read) -> Heard {
        Heard {
            text: found.text,
            sure: found.sure,
            latin: found.latin,
            excuse: String::new(),
        }
    }
}

impl Far {
    /// It begins without a server as well, and says so with the first phrase.
    pub fn new(setup: Setup) -> (Far, Sender) {
        setup.line.back(4.0);
        let sender = Sender {
            line: setup.line.clone(),
            here: setup.here.clone(),
            stream: 0,
        };
        let far = Far {
            setup,
            alone: false,
        };
        (far, sender)
    }

    /// The words of one phrase, from wherever they may come right now.
    pub fn read(&mut self, job: &Job) -> io::Result<Heard> {
        let here = (self.setup.here)();
        let secret = here && (self.setup.asked)();
        if job.secret && !secret {
            // They were asked for a password when they said it, and are not any more: it goes to no server, and is no command either
            return Ok(Heard {
                excuse: " ".into(),
                ..Heard::default()
            });
        }
        if here || job.apart {
            return if secret {
                self.secret(job)
            } else {
                self.asleep(job)
            };
        }
        let mut last = false;
        loop {
            match self.far(job) {
                Ok(heard) => {
                    if std::mem::take(&mut self.alone) {
                        (self.setup.tell)(AGAIN);
                    }
                    return Ok(heard);
                }
                Err(why) if last || !self.setup.line.back(self.setup.back) => {
                    return self.alone(job, &why.0);
                }
                Err(_) => last = true,
            }
        }
    }

    fn far(&self, job: &Job) -> Result<Heard, Gone> {
        let setup = &self.setup;
        let how = How {
            language: &setup.language,
            names: job.names,
            words: &setup.words,
            apps: &*setup.apps,
            asked: &*setup.asked,
        };
        let found = indic::read(job.sound, &how, |part| {
            setup.line.look(&Look {
                pcm: job.sound,
                start: part.span.0,
                end: part.span.1,
                language: part.language,
                rank: job.rank,
                hurry: job.hurry,
            })
        })?;
        Ok(found.into())
    }

    /// With the speech model on this PC. None: it has none.
    fn whole(&mut self, job: &Job) -> Option<io::Result<Heard>> {
        let model = self.setup.near.whole()?;
        Some(model.read(job.sound, job.names).map(Heard::from))
    }

    /// A password or a code: this PC alone.
    fn secret(&mut self, job: &Job) -> io::Result<Heard> {
        if let Some(heard) = self.whole(job) {
            return heard;
        }
        let (text, sure) = self.setup.near.heard(Kind::Spell, job.sound);
        if sure < LETTERS || !spelled(&text) {
            return Ok(Heard {
                excuse: UNSURE.into(),
                ..Heard::default()
            });
        }
        Ok(when(true, &text))
    }

    /// Only its name wakes it up. What does not sound like that stays here.
    fn asleep(&mut self, job: &Job) -> io::Result<Heard> {
        if let Some(heard) = self.whole(job) {
            return heard;
        }
        let (text, sure) = self.setup.near.heard(Kind::Call, job.sound);
        let alone = || when(sure >= ALONE, &text);
        if STOP.contains(&bare(&text).as_str()) {
            return Ok(alone());
        }
        if sure < CALLS {
            return Ok(Heard::default());
        }
        Ok(self.far(job).unwrap_or_else(|_| alone()))
    }

    /// The server is away. The user hears that once.
    fn alone(&mut self, job: &Job, why: &str) -> io::Result<Heard> {
        let known = std::mem::replace(&mut self.alone, true);
        if self.setup.near.whole().is_some() {
            if !known && self.setup.line.refused() {
                (self.setup.tell)(&format!("{why} This PC listens by itself."));
            } else if !known {
                (self.setup.tell)(AWAY_HERE);
            }
            if let Some(heard) = self.whole(job) {
                return heard;
            }
        }
        let (text, sure) = self.setup.near.heard(Kind::Call, job.sound);
        if !known && why == AWAY {
            (self.setup.tell)(why);
        } else if !known {
            let told = format!("{why} Meanwhile I only know my name and “stop”.");
            (self.setup.tell)(&told);
        }
        Ok(Heard {
            excuse: " ".into(), // nobody has to be told as well that they were not understood
            ..when(sure >= ALONE, &text)
        })
    }
}
