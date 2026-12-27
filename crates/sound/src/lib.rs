//! Sound, and understanding speech on this PC: the microphone without what the loudspeaker plays, whether somebody speaks, the speech model for
//! English and the languages of India, and the recogniser that Windows brings along. No sound leaves the computer here.
#![cfg(windows)]

pub mod grammar;
pub mod indic;
mod library;
pub mod microphone;
pub mod sapi;
pub mod silero;
pub mod speech;
mod transcribe;
pub mod ways;
pub mod windows;

use std::{fmt, path::PathBuf};

/// Something about sound that did not work. The text can be shown to the user.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Problem(pub String);

impl Problem {
    pub fn new(text: &str) -> Problem {
        Problem(text.to_owned())
    }
}

impl fmt::Display for Problem {
    fn fmt(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
        out.write_str(&self.0)
    }
}

impl std::error::Error for Problem {}

impl From<::windows::core::Error> for Problem {
    fn from(error: ::windows::core::Error) -> Problem {
        Problem(format!("audio 0x{:08x}", error.code().0))
    }
}

/// A large part that does not come with the app, such as a speech model. It lies beside the program, with the things of the user or in the folder
/// of the app from before, or in the folder that `XENODE_PARTS` names. The path of the place where it is, else of the place where it belongs.
pub fn part(name: &str) -> PathBuf {
    match std::env::var_os("XENODE_PARTS") {
        Some(folder) => PathBuf::from(folder).join(name),
        None => xenode_home::part(name).unwrap_or_else(|| xenode_home::file(name)),
    }
}

/// 16-bit samples out of the bytes of the microphone.
pub fn samples(pcm: &[u8]) -> impl ExactSizeIterator<Item = i16> + Clone + '_ {
    pcm.as_chunks().0.iter().map(|two| i16::from_le_bytes(*two))
}
