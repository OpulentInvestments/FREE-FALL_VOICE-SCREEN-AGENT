//! Short spoken replies with the voice that is built into Windows. Offline: nothing leaves this PC. Without a voice what would be said is only
//! kept, for “say that again”.

use crate::Desk;
use std::collections::{HashSet, VecDeque};
use xenode_py::{difflib::Matcher, re, text::Str};

/// The first sentence or two, without links, so a reply never turns into a reading.
pub fn short(text: &str, limit: usize) -> String {
    let text = re!(r"https?://\S+").sub("", text).squash();
    if text.size() <= limit {
        return text;
    }
    let cut = text.head(limit as isize);
    let end = [". ", "? ", "! "]
        .into_iter()
        .filter_map(|mark| cut.rplace(mark))
        .max();
    match end {
        Some(end) if end > 20 => cut.head(end as isize + 1).to_owned(),
        _ => cut.rpartition(" ").0.to_owned(),
    }
}

/// What may be heard by everybody in the room: codes and card numbers stay on the screen.
pub fn aloud(text: &str) -> String {
    const KEY: &str = r"(?<!zip )(?<!post )(?<!postal )(?<!area )(?<!country )(?<!error )(?<!promo )\b(?:codes?|pin|otp|tan|passcode|password|passwort|kennwort|cvv|cvc|mot de passe|contraseña)\b";
    const NUMBER: &str = r"\d(?:[ -]?\d){3,}";
    static SECRET: std::sync::LazyLock<xenode_py::Re> = std::sync::LazyLock::new(|| {
        xenode_py::Re::new(
            &format!(
                r"(?P<a>{KEY}\D{{0,24}}){NUMBER}|{NUMBER}(?P<b>\D{{0,24}}{KEY})|(?<!\d)\d(?:[ -]?\d){{12,18}}(?!\d)"
            ),
            "i",
        )
    });
    SECRET.sub_with(text, 0, |found| {
        format!("{}on the screen{}", found.n("a"), found.n("b"))
    })
}

pub fn words(text: &str) -> Vec<String> {
    let text = text.casefold().replace(['\'', '’'], "");
    re!(r"[^\W_]+")
        .all(&text)
        .into_iter()
        .map(str::to_owned)
        .collect()
}

/// What the user said, when the microphone also heard the app talk. "" when it was only the app.
pub fn without_echo(heard: &str, said: &str) -> String {
    let spoken = words(said);
    let marks: Vec<(usize, usize)> = re!(r"[^\W_]+(?:['’][^\W_]+)*")
        .iter(heard)
        .map(|one| (one.start(), one.end()))
        .collect();
    let mine: Vec<String> = marks
        .iter()
        .map(|(a, b)| words(&heard[*a..*b]).swap_remove(0))
        .collect();
    if spoken.is_empty() || mine.is_empty() {
        return heard.to_owned();
    }
    let many = mine.len();
    let blocks = Matcher::new(mine.clone(), spoken, false).blocks();
    // One word in common proves nothing, unless it is all that was heard
    let mut echo: Vec<usize> = blocks
        .into_iter()
        .filter(|(_, _, size)| *size >= 2 || *size > 0 && many <= 2)
        .flat_map(|(a, _, size)| a..a + size)
        .collect();
    if echo.len() < many.min(2) {
        return heard.to_owned();
    }
    // A misheard word in the middle of the echo is echo too
    let (first, last) = (
        echo.iter().min().copied().unwrap_or(0),
        echo.iter().max().copied().unwrap_or(0),
    );
    if echo.len() as f64 >= 0.6 * (last - first + 1) as f64 {
        echo.extend(first..=last);
    }
    let left: Vec<usize> = (0..many).filter(|n| !echo.contains(n)).collect();
    let counts = left.len() == 1
        && matches!(
            mine[left[0]].as_str(),
            "stop" | "wait" | "cancel" | "no" | "yes"
        );
    if left.len() as f64 <= (0.15 * many as f64).max(1.0) && !counts {
        return String::new();
    }
    // The longest run of the user's own words, with its punctuation
    let mut best = (left[0], left[0]);
    let mut start = left[0];
    for (n, a) in left.iter().enumerate() {
        if left.get(n + 1) != Some(&(a + 1)) {
            if a - start > best.1 - best.0 || (start, *a) == (left[0], left[0]) {
                best = (start, *a);
            }
            start = left.get(n + 1).copied().unwrap_or(0);
        }
    }
    let end = marks.get(best.1 + 1).map_or(heard.len(), |one| one.0);
    heard[marks[best.0].0..end].bare().to_owned()
}

/// Whether the words of a phrase so far show that somebody talks into what the app says. Its own voice may be misheard, and the last word cut off.
pub fn interrupts(heard: &str, said: &str) -> bool {
    let begin = |word: &String| word.head(3).to_owned();
    let own: HashSet<String> = words(said).iter().map(begin).collect();
    let left: Vec<String> = words(&without_echo(heard, said))
        .into_iter()
        .filter(|word| !own.contains(&begin(word)))
        .collect();
    left.len() > 1
        || left.iter().any(|word| {
            matches!(
                word.as_str(),
                "stop" | "wait" | "cancel" | "pause" | "no" | "yes"
            )
        })
}

/// Seconds in which something that was said may still be in what the microphone hears.
const ECHO: f64 = 45.0;

/// Talks without blocking. `said` keeps the last replies, so that their echo is never taken for a command.
#[derive(Default)]
pub struct Voice {
    /// Off: nothing is ever heard.
    pub on: bool,
    /// -10 to 10, and 0 to 100.
    pub rate: i32,
    pub volume: i32,
    pub said: VecDeque<(f64, String)>,
    /// The last text in full, and what was left out of it.
    pub last: String,
    pub rest: String,
    until: f64,
    pub ended: f64,
}

impl Voice {
    /// Everything said lately enough to be in the microphone's last phrase.
    pub fn echo(&self, now: f64) -> String {
        let lately: Vec<&str> = self
            .said
            .iter()
            .filter(|one| now - one.0 < ECHO)
            .map(|one| one.1.as_str())
            .collect();
        lately.join(" ")
    }
}

impl Desk {
    /// Whether it is talking.
    pub(crate) fn speaks(&self) -> bool {
        self.voice.until > 0.0 && self.world.speaks()
    }

    /// Say it now. Something newer always replaces what is being said.
    pub(crate) fn speak_out(&mut self, text: &str, limit: usize) {
        if !self.voice.on {
            // Whoever says it shows all of it
            (self.voice.last, self.voice.rest) = (text.to_owned(), String::new());
            return;
        }
        let all = aloud(text);
        let mut text = short(&all, limit);
        let whole = short(&all, all.size() + 1);
        self.voice.last = all;
        self.voice.rest = if text.size() < whole.size() {
            whole.tail(text.size() as isize).bare().to_owned()
        } else {
            String::new()
        };
        if text.is_empty() {
            return;
        }
        if self.voice.rest.size() > 40 {
            text += " There is more. Say “read on”.";
        }
        if !self.world.speak(&text) {
            self.voice.until = 0.0; // no loudspeaker: the text is shown, and nothing heard is an echo of it
            return;
        }
        if self.voice.said.len() == 6 {
            self.voice.said.pop_front();
        }
        self.voice.said.push_back((self.now, text));
        self.voice.until = self.now;
        self.every("voice", 0.1, |desk| {
            if !desk.speaks() {
                desk.voice.ended = desk.now;
                desk.calm("voice");
            }
        });
    }

    /// Stop talking, keep the voice.
    pub(crate) fn hush_voice(&mut self) {
        if self.voice.until > 0.0 {
            self.world.hush();
            if self.waits("voice") {
                self.voice.ended = self.now;
                self.calm("voice");
            }
        }
        self.voice.until = 0.0;
    }

    /// The voice as it is set.
    pub(crate) fn tune_voice(&mut self) {
        let s = &self.s;
        let (rate, volume) = (
            s.number_or("voice_rate", 1.0) as i32,
            s.number_or("voice_volume", 100.0) as i32,
        );
        (self.voice.rate, self.voice.volume, self.voice.on) = (rate, volume, s.on("voice_replies"));
        if self.voice.on {
            self.world.tune_voice(rate, volume);
        } else {
            self.hush_voice();
        }
    }
}
