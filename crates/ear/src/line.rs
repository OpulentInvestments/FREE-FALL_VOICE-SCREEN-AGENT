//! What the ear needs of a service that writes down speech, whichever it is.

use std::fmt;

/// The service is away right now. The text can be shown to the user.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Gone(pub String);

impl fmt::Display for Gone {
    fn fmt(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
        out.write_str(&self.0)
    }
}

pub const AWAY: &str = "I can't reach the speech server. Is the internet on? Meanwhile I only know my name and “stop”.";

/// Which words of a phrase are wanted.
pub struct Look<'a> {
    /// All of its sound until now, 16 kHz, 16 bits.
    pub pcm: &'a [u8],
    /// The samples that are to be written down.
    pub start: usize,
    pub end: usize,
    pub language: &'a str,
    /// 0: the phrase is over. 1: they pause. 2: they talk on.
    pub rank: u8,
    /// Something more important waits.
    pub hurry: &'a dyn Fn() -> bool,
}

/// An open line to such a service. It lives in threads of its own, so that neither the microphone nor anybody else ever waits for the network.
pub trait Line: Send + Sync {
    /// Its finished words are better than those on the way: it is asked once more when a phrase is over.
    fn settles(&self) -> bool {
        false
    }
    /// It does not accept the key.
    fn refused(&self) -> bool;
    /// Wait a moment for the connection. Whether it is there.
    fn back(&self, seconds: f64) -> bool;
    /// Somebody has begun to talk: what follows goes there at once. Its number, or 0 when the service is away.
    fn begin(&self, pcm: &[u8]) -> u64;
    fn more(&self, number: u64, pcm: &[u8]);
    /// The words on the way of this phrase.
    fn so_far(&self, _number: u64) -> String {
        String::new()
    }
    /// Let the finished words of this phrase come. What is said after that is a new one.
    fn settle(&self, _number: u64) -> bool {
        false
    }
    /// The words of a phrase. "" when something newer came in between.
    fn look(&self, look: &Look) -> Result<String, Gone>;
    /// Seconds that were sent since it was asked the last time, and that somebody pays for.
    fn spent(&self) -> f64 {
        0.0
    }
    fn close(&self);
}

/// 16-bit sound in half the size, as µ-law. It hears just as well with it: 166 and 165 of 195 English sentences, 31.6 and 32.0 % of the words
/// wrong in Tamil.
pub fn small(pcm: &[u8]) -> Vec<u8> {
    pcm.chunks_exact(2)
        .map(|two| {
            let sound = i16::from_le_bytes([two[0], two[1]]) as i32;
            let size = sound.abs().min(32635) + 132;
            let step = size.ilog2() as i32 - 7;
            !(i32::from(sound < 0) << 7 | step << 4 | (size >> (step + 3)) & 15) as u8
        })
        .collect()
}
