//! The microphone, without what the loudspeaker of this PC plays. Windows can take that out (echo cancellation), and it does when a program says
//! that it is for speech. It also takes away noise then, which the ear does not need in a quiet room. So both ways are open, and the cleaned one
//! counts only while this PC makes a sound. Everything stays on this PC.

use crate::{
    Problem, samples,
    ways::{Plain, Stream},
};
use xenode_py::number::round;

pub const RATE: usize = 16000;
/// 100 ms of sound, in bytes.
pub const CHUNK: usize = 3200;
/// Seconds between two looks whether something plays.
const LOOKS: f64 = 0.25;
/// So many seconds the cleaned way still counts after that: a pause between two songs, or the end of the echo.
const AFTER: f64 = 1.5;
/// Two voices are compared only when both are at least so loud.
const VOICE: (f64, f64) = (300.0, 100.0);

/// What a way to the microphone is for.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Kind {
    Ordinary,
    /// Windows takes the sound of the loudspeaker out.
    Speech,
}

/// One way to the microphone that Windows calls the usual one: 16 kHz, one channel, 16 bits. It is closed when nobody has it any more.
pub trait Way {
    /// What has come since the last time.
    fn read(&mut self) -> Result<Vec<u8>, Problem>;
    /// Whether the microphone is turned off in Windows.
    fn muted(&mut self) -> Result<bool, Problem>;
}

/// The old way to the microphone, which every Windows knows.
pub trait Old {
    /// What has come since the last time. `last`: also what stands in the buffers, as nothing more will be read.
    fn read(&mut self, last: bool) -> Result<Vec<u8>, Problem>;
    /// Seconds of nothing but zeros up to now: a muted microphone. No room is that quiet.
    fn silent(&self) -> f64;
}

enum Ways {
    Both {
        usual: Box<dyn Way>,
        cleaned: Box<dyn Way>,
    },
    Old(Box<dyn Old>),
}

/// Both ways in one. `read` gives what has come since the last time, always whole frames of 100 ms. It is closed when nobody has it any more.
pub struct Microphone {
    /// Seconds for which it is turned off now.
    pub silent: f64,
    /// The setting: without what the loudspeaker plays.
    pub clean: bool,
    ways: Ways,
    /// Whether this PC makes a sound right now.
    loud: Box<dyn FnMut() -> bool>,
    sound: Vec<u8>,
    better: Vec<u8>,
    looked: f64,
    until: f64,
    asked: f64,
    /// How loud the voice was on the usual way, against the cleaned one, and what is taken for it.
    shares: Vec<f64>,
    share: f64,
    off: bool,
}

pub fn level(sound: impl ExactSizeIterator<Item = i16>) -> f64 {
    let many = sound.len().max(1);
    let all: i64 = sound.map(|v| i64::from(v) * i64::from(v)).sum();
    (all as f64 / many as f64).powf(0.5)
}

impl Microphone {
    /// Open the microphone of this PC. `loud`: whether it makes a sound right now.
    pub fn open(loud: impl FnMut() -> bool + 'static) -> Result<Microphone, Problem> {
        Microphone::with(
            |kind| Ok(Box::new(Stream::open(kind)?)),
            loud,
            || Ok(Box::new(Plain::open()?)),
        )
    }

    /// The same with other ways to it.
    pub fn with(
        mut streams: impl FnMut(Kind) -> Result<Box<dyn Way>, Problem>,
        loud: impl FnMut() -> bool + 'static,
        plain: impl FnOnce() -> Result<Box<dyn Old>, Problem>,
    ) -> Result<Microphone, Problem> {
        let mut both = || -> Result<Ways, Problem> {
            let cleaned = streams(Kind::Speech)?;
            let usual = streams(Kind::Ordinary)?;
            Ok(Ways::Both { usual, cleaned })
        };
        let ways = match both() {
            Ok(both) => both,
            Err(_) => Ways::Old(plain()?), // there is no such thing on this PC
        };
        Ok(Microphone {
            silent: 0.0,
            clean: true,
            ways,
            loud: Box::new(loud),
            sound: vec![],
            better: vec![],
            looked: f64::NEG_INFINITY,
            until: f64::NEG_INFINITY,
            asked: f64::NEG_INFINITY,
            shares: vec![],
            share: 1.0,
            off: false,
        })
    }

    /// Whether the cleaned way counts at the moment.
    pub fn cleaning(&self, now: f64) -> bool {
        matches!(self.ways, Ways::Both { .. }) && self.clean && now < self.until
    }

    /// For tests: how many bytes of both ways wait for more, and how loud the voice is on the usual one, against the cleaned one.
    pub fn inside(&self) -> (usize, usize, f64) {
        (self.sound.len(), self.better.len(), self.share)
    }

    /// `now`: seconds that only grow. `last`: see `Old::read`.
    pub fn read(&mut self, now: f64, last: bool) -> Result<Vec<u8>, Problem> {
        let (usual, cleaned) = match &mut self.ways {
            Ways::Old(old) => {
                let data = old.read(last)?;
                self.silent = old.silent();
                return Ok(data);
            }
            Ways::Both { usual, cleaned } => (usual, cleaned),
        };
        if now - self.looked > LOOKS {
            self.looked = now;
            if (self.loud)() {
                self.until = now + AFTER;
            }
        }
        self.sound.extend(usual.read()?);
        self.better.extend(cleaned.read()?);
        let whole = |size: usize| size / CHUNK * CHUNK;
        let mut size = whole(self.sound.len().min(self.better.len()));
        if self.sound.len() > self.better.len() + 5 * CHUNK {
            // The cleaned way has stopped: then the usual one goes on alone
            size = whole(self.sound.len());
            self.better = vec![0; self.sound.len()];
            self.until = f64::NEG_INFINITY;
        }
        if now - self.asked > 1.0 {
            // Nothing but zeros is normal here: the noise is gone. So Windows is asked whether it is turned off
            self.asked = now;
            self.off = usual.muted()?;
        }
        let sound: Vec<u8> = self.sound.drain(..size).collect();
        let better: Vec<u8> = self.better.drain(..size).collect();
        let old = self.better.len().saturating_sub(20 * CHUNK);
        self.better.drain(..old);
        let mut out = Vec::with_capacity(size);
        let (sound, better) = (sound.as_chunks::<CHUNK>().0, better.as_chunks::<CHUNK>().0);
        for (usual, cleaned) in sound.iter().zip(better) {
            self.pick(usual, cleaned, now, &mut out);
        }
        self.silent = if self.off {
            self.silent + size as f64 / (2 * RATE) as f64
        } else {
            0.0
        };
        Ok(out)
    }

    /// One frame. The cleaned one is made as loud as the usual one: the ear tells near from far by that.
    fn pick(&mut self, usual: &[u8], cleaned: &[u8], now: f64, out: &mut Vec<u8>) {
        if !self.cleaning(now) {
            let (here, there) = (level(samples(usual)), level(samples(cleaned)));
            if here > VOICE.0 && there > VOICE.1 {
                self.shares.push(here / there);
                let old = self.shares.len().saturating_sub(40);
                self.shares.drain(..old);
                let mut all = self.shares.clone();
                all.sort_by(f64::total_cmp);
                self.share = all[all.len() / 2].clamp(0.1, 4.0);
            }
            out.extend_from_slice(usual);
        } else if (self.share - 1.0).abs() < 0.05 {
            out.extend_from_slice(cleaned);
        } else {
            for v in samples(cleaned) {
                let v = round(f64::from(v) * self.share).clamp(-32768, 32767);
                out.extend((v as i16).to_le_bytes());
            }
        }
    }
}
