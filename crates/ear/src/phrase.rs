//! One phrase: its sound, the words that are known of it so far, and what these words tell about its end.

use std::sync::LazyLock;
use xenode_mind::{
    launcher::Apps,
    mind::{HOLD, QUIET, STOP, after_opening, bare, obvious, quick, tidy},
    tongues,
};
use xenode_py::{Re, Str, number::round, re};

/// 100 ms of 16 kHz mono PCM
pub const FRAME: usize = 3200;
/// frames of quiet after which the words are read, in case that was all
pub const LOOK: usize = 2;
/// frames that end a phrase which is a complete, known command
pub const SURE: usize = 3;
/// frames that end a sentence whose finished words are there, and which can end there
pub const ENOUGH: usize = 4;
/// frames that end any other phrase
pub const PAUSE: usize = 5;
/// frames that end a sentence which is clearly not finished: "open Notepad and"
pub const WAIT: usize = 12;
/// frames kept from before the voice was noticed
pub const LEAD: usize = 5;
/// voiced frames. Anything less is a click or a cough
pub const SHORTEST: usize = 2;
/// 20 s, after which a phrase ends where somebody breathes, and goes on as the next one
pub const LONG: usize = 200;
/// 40 s, after which it ends anywhere
pub const LONGEST: usize = 400;
/// frames between two looks at the words while somebody talks on, or
pub const PEEK: f64 = 5.0;
/// so many for each second that the last look took: the end of the phrase must not wait for one
pub const EASE: f64 = 30.0;
/// the same two numbers while somebody says what to open: that is opened before they have finished
pub const HURRY: (f64, f64) = (3.0, 12.0);
/// seconds after which a phrase is too old to act on
pub const LATE: f64 = 25.0;
/// a phrase this much quieter than the user is a radio, or somebody across the room
pub const FAR: f64 = 0.2;
/// seconds of silence after which it counts all the same: maybe the loud one was the helper
pub const FADES: f64 = 20.0;
/// seconds between two signs of life while the model loads
pub const BEAT: f64 = 4.0;
/// seconds after which a page is asked for its names again: the first time it has none ready
pub const ONCE_MORE: f64 = 0.3;
/// so many times for each phrase
pub const ASKED: u32 = 4;
/// voiced frames after which it can be told how loud a voice is
pub const KNOWN: usize = 3;
/// so many times in one phrase the finished words are asked for before it is over. Each time somebody goes on after that, the whole phrase is sent, and paid for, again
pub const AHEAD: u32 = 2;
/// frames, 8 s: a longer phrase is asked for only when it is over
pub const SOON: usize = 80;
/// a phrase this much quieter than those of the user is not sent to a server
pub const QUIETER: f64 = 0.25;
/// seconds after the last phrase in which dictation is taken to be still on
pub const WRITES: f64 = 600.0;
/// In Tamil the verb stands at the end. A word that only leads to it says that more comes, however long somebody thinks: “Asha-க்கு”, “desktop-இல்”, “அதுக்கு வந்து”, “happy birthday அப்படின்னு”.
pub static HANGS: LazyLock<Re> = LazyLock::new(|| {
    Re::new(
        r"\S\s*(?:க்கு|ட்டு|ந்து|த்து|ச்சு|ஞ்சு|ன்னு|னு|ஐ|ஐயும்|இல்|இலிருந்து|லேருந்து|ோட|உடைய|ஓட|ஆக|கூட|ஒரு|இந்த|அந்த|எந்த|என்னோட|போய்|பண்ணி|மாதிரி|பத்தி|உள்ள|வந்தா|னா|ண்டு)[\s.,!?]*$",
        "",
    )
});
pub static ENDS: LazyLock<Re> = LazyLock::new(|| {
    Re::new(
        r"(?:காட்டு|கூட்டு|ஓட்டு|மாட்டு|நிறுத்து|மாத்து|ஏத்து|சேர்த்து விடு|ஒத்து|கேட்டு சொல்லு)[\s.,!?]*$",
        "",
    )
});
pub static MAY_GO_ON: LazyLock<Re> = LazyLock::new(|| {
    Re::new(
        r"\b(?:clos|shut|quit|exit|start|launch|open(?!.*\btab\b))",
        "i",
    )
});
pub static TYPES: LazyLock<Re> = LazyLock::new(|| {
    Re::new(
        r"\W*(?:(?:please|and|then|now)\W+)*(?:type|(?:start|begin) (?:the )?dictat\w+)\b",
        "i",
    )
});

/// Whether these words are carried out while the phrase still goes on: “stop”, “wait”, “be quiet”.
pub fn at_once(text: &str) -> bool {
    let key = bare(text);
    [STOP, HOLD, QUIET]
        .iter()
        .any(|all| all.contains(&key.as_str()))
}

/// How loud a frame is (root mean square).
pub fn loudness(frame: &[u8]) -> f64 {
    let sound = frame
        .chunks_exact(2)
        .map(|two| i16::from_le_bytes([two[0], two[1]]) as i64);
    let many = (frame.len() / 2).max(1);
    (sound.map(|v| v * v).sum::<i64>() as f64 / many as f64).powf(0.5)
}

/// The sentence cannot end here, so a pause is only a pause.
pub fn unfinished(text: &str) -> bool {
    let text = text.bare();
    if tongues::GOES_ON.has(text) || HANGS.has(text) && !ENDS.has(text) {
        return true;
    }
    if text.is_empty() || text.ends_with(['.', '!', '?']) && !text.ends_with("...") {
        return false;
    }
    text.ends_any(&[",", "...", "…", "-", ":"])
        || re!(
            r"\b(?:and|then|also|the|a|an|to|of|with|for|or|but|about|from|my|your|into|because|that|is|are|called|named|saying)$|\b(?:and|then) (?:play|open|type|write|say|send|search|click|press|put|add)$",
            "i"
        )
        .has(text)
}

/// A whole command that means the same on every screen. What closes or opens something is none: “close this” may go on with “tab”, and “open
/// Notepad” with what to do there.
pub fn brisk(text: &str, apps: &Apps) -> bool {
    let some = |steps: Option<Vec<_>>| steps.is_some_and(|all| !all.is_empty());
    some(quick(text)) || !MAY_GO_ON.has(text) && some(obvious(text, apps))
}

/// False for what is written when it was only a noise. A number is a code, or something on the screen.
pub fn meant(text: &str, sure: f64) -> bool {
    if re!(r"[^\W\d_]").has(text) {
        return sure >= 0.35;
    }
    let digits = re!(r"\d").all(text).len();
    if digits > 3 {
        sure >= 0.35
    } else {
        sure >= 0.5 && digits > 0
    }
}

/// How long a pause ends a phrase, as the user set it: half a second to four. 0 or nothing: as it is.
pub fn frames_of(seconds: &str) -> usize {
    match seconds.bare().parse::<f64>().ok() {
        Some(seconds) if seconds > 0.0 => {
            // Nobody waits for ever, and a number that is none counts as nothing
            (round((seconds * 10.0).min(1e6)).clamp(5, 40)) as usize
        }
        _ => PAUSE,
    }
}

pub struct Phrase {
    pub id: u64,
    pub sound: Vec<u8>,
    /// Frames with a voice in them, and those without one since the last.
    pub voiced: usize,
    pub quiet: usize,
    /// When it was over. None: it goes on.
    pub ended: Option<f64>,
    /// Voiced frames that `text` covers since somebody paused, and all frames at the last look.
    pub seen: usize,
    pub looked: usize,
    pub text: String,
    pub sure: f64,
    /// The same in English letters, when a secret was asked for.
    pub latin: String,
    /// Names on the screen that somebody may say.
    pub names: Vec<String>,
    pub levels: Vec<f64>,
    /// It was sent to the server. Or it stays here, because it is too quiet.
    pub sent: bool,
    pub apart: bool,
    /// A password or a code was asked for while it was said.
    pub secret: bool,
    /// Frames in it when the server was told that this may be all, 0 when they go on. And how often it was told that.
    pub settled: usize,
    pub told: u32,
    /// `text` is what the server makes of all of it, not the words on the way.
    pub whole: bool,
    /// When the voice was there last.
    pub spoke: f64,
}

impl Phrase {
    pub fn new(id: u64, sound: Vec<u8>, now: f64) -> Phrase {
        Phrase {
            id,
            looked: sound.len() / FRAME,
            sound,
            voiced: 1,
            quiet: 0,
            ended: None,
            seen: 0,
            text: String::new(),
            sure: 0.0,
            latin: String::new(),
            names: vec![],
            levels: vec![],
            sent: false,
            apart: false,
            secret: false,
            settled: 0,
            told: 0,
            whole: false,
            spoke: now,
        }
    }

    pub fn frames(&self) -> usize {
        self.sound.len() / FRAME
    }

    /// The sentence cannot end here. The finished words have a full stop in any case, so that says nothing.
    pub fn hangs(&self) -> bool {
        unfinished(if self.whole {
            self.text.rstrip(" .")
        } else {
            &self.text
        })
    }

    /// The loudness of the voice in it, whatever pauses it has.
    pub fn level(&self) -> f64 {
        let mut all = self.levels.clone();
        all.sort_by(f64::total_cmp);
        let at = (all.len() as f64 * 0.7) as usize;
        all.get(at).copied().unwrap_or(0.0)
    }

    /// They begin with “open …”: what that is should be known as soon as possible. And what is to be typed appears while they say it.
    pub fn hurries(&self) -> bool {
        hurries(&self.text, self.frames())
    }
}

pub fn hurries(text: &str, frames: usize) -> bool {
    if tongues::OTHER.has(text) {
        return true; // what they want comes last there: “Notepad open பண்ணி …”
    }
    if TYPES.starts(text) || TYPES.starts(&after_opening(text)) {
        return true;
    }
    frames < 40
        && re!(
            r"(?:opens?|launch|start|go to|switch to|bring up)\b(?!.*\b(?:and|then)\b)",
            "i"
        )
        .starts(&tidy(text))
}
