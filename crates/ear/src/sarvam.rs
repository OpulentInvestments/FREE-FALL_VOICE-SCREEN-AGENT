//! Sarvam AI as the ear: English and 22 languages of India, over a live connection. It is paid by the second of sound that is sent, so only the
//! sound of somebody who talks is.
//!
//! While somebody talks it sends words on the way. The finished words, with English in Latin letters, come about 0.15 s after they have stopped.
//! A PC with the plan has no key for it: then the way leads through our own gateway, which takes the seconds from the credits of the account.

use crate::{
    line::{AWAY, Gone, Line, Look, small},
    wire::{Message, Way, Wire},
};
use serde_json::Value;
use std::{
    sync::{
        Arc, Condvar, Mutex, MutexGuard, PoisonError,
        mpsc::{self, Receiver, RecvTimeoutError, Sender},
    },
    thread,
    time::{Duration, Instant},
};
use xenode_cloud::socket::{No, Said};
use xenode_py::{
    Str,
    json::{LETTERS, dumps},
    unique,
    url::urlencode,
};

pub const NAME: &str = "sarvam";
/// its key is kept under this name
pub const BASE: &str = "https://api.sarvam.ai";
pub const WAY: &str = "wss://api.sarvam.ai/speech-to-text-realtime/ws?";
pub const KNOWN: &[&str] = &[
    "as", "bn", "brx", "doi", "en", "gu", "hi", "kn", "kok", "ks", "mai", "ml", "mni", "mr", "ne",
    "or", "pa", "sa", "sat", "sd", "ta", "te", "ur",
];
/// seconds after which it is told that somebody is still there: it hangs up after 60
pub const STILL: f64 = 25.0;
/// seconds for the finished words
pub const SLOW: f64 = 5.0;
/// seconds between two attempts to connect: the first, the longest, and when the key is not accepted
pub const TRIES: (f64, f64, f64) = (0.3, 8.0, 60.0);
/// hints that it takes, of up to 64 letters
pub const MOST: usize = 50;
pub const REFUSED: &str = "Sarvam does not accept the key of this PC, or its credits are used up.";
pub const USED_UP: &str =
    "Your credits are used up. Somebody can add some in the settings, on the page Plan.";
pub const UNKNOWN: &str = "This PC is not connected to your account any more. Somebody can connect it again in the settings, on the page Plan.";

/// Seconds that opening the line may take, and the greeting after that.
const OPENS: f64 = 8.0;

/// "auto": it finds out by itself what is spoken, in every phrase anew. That is even better for who mixes languages: told that all is Tamil it
/// wrote “stop” in Tamil letters, and 18 of 20 short English commands were right instead of 20. The dialects of Hindi that it does not know are
/// Hindi to it.
pub fn language(code: &str) -> String {
    match code {
        "auto" => code.to_owned(),
        _ if KNOWN.contains(&code) => format!("{code}-IN"),
        _ => "hi-IN".to_owned(),
    }
}

/// Whose service it is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Whose {
    /// Sarvam itself, with a key of one's own.
    Own,
    /// The same service with the credits of an account, and with the key that this PC got when it was connected to it.
    Plan,
}

impl Whose {
    /// How it is told the key.
    fn head(self, key: &str) -> (&'static str, String) {
        match self {
            Whose::Own => ("api-subscription-key", key.to_owned()),
            Whose::Plan => ("Authorization", format!("Bearer {key}")),
        }
    }

    /// What it says no with, and what that means.
    fn refusal(self, code: u16) -> Option<&'static str> {
        match (self, code) {
            (Whose::Own, 401 | 402 | 403 | 1003) => Some(REFUSED),
            (Whose::Plan, 401 | 4401) => Some(UNKNOWN),
            (Whose::Plan, 402 | 4402) => Some(USED_UP),
            _ => None,
        }
    }
}

/// How long is waited, in seconds.
#[derive(Clone, Copy, Debug)]
pub struct Times {
    /// After so long it is told that somebody is still there: it hangs up after 60.
    pub still: f64,
    /// For the finished words.
    pub slow: f64,
    /// Between two attempts to connect: the first, the longest, and when the key is not accepted.
    pub tries: (f64, f64, f64),
}

impl Default for Times {
    fn default() -> Times {
        Times {
            still: STILL,
            slow: SLOW,
            tries: TRIES,
        }
    }
}

/// How to get there.
pub struct Setup {
    pub whose: Whose,
    pub key: String,
    /// "auto", or the language that is spoken.
    pub code: String,
    /// Words of the user that it should know. Never a name of the app: it then hears that in every short command that is not clear.
    pub hints: Box<dyn Fn() -> Vec<String> + Send + Sync>,
    pub way: String,
    pub times: Times,
}

struct Phrase {
    turn: i64,
    sound: Vec<u8>,
    /// Those on the way, and the finished ones.
    words: String,
    whole: Option<String>,
    over: bool,
}

type Shared = Arc<Mutex<Phrase>>;

struct State {
    wire: Option<Arc<Wire>>,
    /// Counts the connections. What was meant for an older one is not sent any more.
    round: u64,
    over: bool,
    refused: bool,
    refusal: &'static str,
    number: u64,
    turns: i64,
    phrases: Vec<(u64, Shared)>,
    last: Option<Shared>,
    /// Of sound that was sent, and that somebody pays for.
    seconds: f64,
    out: Sender<Option<(u64, Message)>>,
}

struct Inner {
    setup: Setup,
    state: Mutex<State>,
    news: Condvar,
}

pub struct Sarvam(Arc<Inner>);

fn own<T>(lock: &Mutex<T>) -> MutexGuard<'_, T> {
    lock.lock().unwrap_or_else(PoisonError::into_inner)
}

impl Sarvam {
    pub fn new(setup: Setup) -> Sarvam {
        let (out, sent) = mpsc::channel();
        let inner = Arc::new(Inner {
            setup,
            state: Mutex::new(State {
                wire: None,
                round: 0,
                over: false,
                refused: false,
                refusal: REFUSED,
                number: 0,
                turns: 0,
                phrases: vec![],
                last: None,
                seconds: 0.0,
                out,
            }),
            news: Condvar::new(),
        });
        let (reads, writes) = (inner.clone(), inner.clone());
        thread::spawn(move || reads.run());
        thread::spawn(move || writes.write(&sent));
        Sarvam(inner)
    }
}

impl Inner {
    fn state(&self) -> MutexGuard<'_, State> {
        own(&self.state)
    }

    /// Wait until something is so, at most so long.
    fn wait<'a>(
        &self,
        mut state: MutexGuard<'a, State>,
        seconds: f64,
        is_so: impl Fn(&State) -> bool,
    ) -> MutexGuard<'a, State> {
        let end = Instant::now() + Duration::from_secs_f64(seconds);
        while !is_so(&state) {
            let left = end.saturating_duration_since(Instant::now());
            if left.is_zero() {
                break;
            }
            let woken = self.news.wait_timeout(state, left);
            state = woken.unwrap_or_else(PoisonError::into_inner).0;
        }
        state
    }

    // ---- the network

    /// The address with everything that is asked for.
    fn url(&self) -> String {
        let code = language(&self.setup.code);
        let mut asked = vec![
            ("language_code", code.as_str()),
            ("model", "saaras:v4"),
            ("mode", "codemix"),
            ("stream_type", "fast"),
            ("endpointing", "manual"),
            ("encoding", "mulaw"),
            ("sample_rate", "16000"),
        ];
        let hints: Vec<Value> = unique((self.setup.hints)())
            .iter()
            .take(MOST)
            .map(|one| one.head(64).into())
            .collect();
        let terms = dumps(&Value::from(hints.clone()), LETTERS);
        if !hints.is_empty() {
            asked.push(("keyterms", &terms));
        }
        format!("{}{}", self.setup.way, urlencode(&asked))
    }

    /// Stay connected, until it is over.
    fn run(&self) {
        let tries = self.setup.times.tries;
        let mut wait = tries.0;
        while !self.state().over {
            let refusal = match self.connected(&mut wait) {
                // It has hung up in a friendly way
                Ok(()) => None,
                Err(code) => self.setup.whose.refusal(code),
            };
            let mut state = self.state();
            state.refused = refusal.is_some();
            if let Some(why) = refusal {
                state.refusal = why;
            }
            let wire = state.wire.take();
            state.round += 1;
            state.phrases.clear();
            state.last = None;
            self.news.notify_all();
            let pause = if state.refused { tries.2 } else { wait };
            drop(state);
            if let Some(wire) = wire {
                wire.close();
            }
            drop(self.wait(self.state(), pause, |state| state.over));
            wait = tries.1.min(wait * 2.0);
        }
    }

    /// One connection, from its beginning to its end. An error has the number that was told: of the greeting, or of the farewell. 0: none was.
    fn connected(&self, wait: &mut f64) -> Result<(), u16> {
        let opens = Duration::from_secs_f64(OPENS);
        let url = self.url();
        let wire = Wire::open(Way {
            url: &url,
            address: None,
            key: self.setup.whose.head(&self.setup.key),
            wait: opens,
            patience: Duration::from_secs(20),
        });
        let wire = match wire {
            Ok(wire) => Arc::new(wire),
            Err(No::Refused(status)) => return Err(status),
            Err(_) => return Err(0),
        };
        let read = |said: Result<Said, No>| match said {
            Ok(Said::Text(text)) => serde_json::from_str::<Value>(&text).map_err(|_| 0),
            Ok(Said::Bytes(data)) => serde_json::from_slice::<Value>(&data).map_err(|_| 0),
            Err(_) => Err(wire.farewell()),
        };
        let first = read(wire.hear(Some(opens)));
        if first
            .as_ref()
            .is_ok_and(|told| told["event"] != "session.begin")
            || first.is_err()
        {
            wire.close();
            return Err(first.err().unwrap_or(0));
        }
        {
            let mut state = self.state();
            state.wire = Some(wire.clone());
            (state.refused, state.turns, state.last) = (false, 0, None);
            state.round += 1;
            state.phrases.clear();
            self.news.notify_all();
        }
        *wait = self.setup.times.tries.0;
        loop {
            match read(wire.hear(None)) {
                Ok(told) => self.heard(&told),
                Err(1000 | 1001) => return Ok(()),
                Err(code) => return Err(code),
            }
        }
    }

    fn heard(&self, told: &Value) {
        let state = self.state();
        let turn = told["utterance_idx"].as_i64().unwrap_or(-1);
        let phrase = state.phrases.iter().find(|one| own(&one.1).turn == turn);
        if let Some((_, phrase)) = phrase {
            let mut phrase = own(phrase);
            let text = told["text"].as_str().unwrap_or("");
            match told["event"].as_str() {
                Some("transcript.partial") if !text.is_empty() => phrase.words = text.to_owned(),
                Some("transcript.final") => phrase.whole = Some(text.to_owned()),
                _ => {}
            }
        }
        self.news.notify_all();
    }

    fn write(&self, sent: &Receiver<Option<(u64, Message)>>) {
        let still = Duration::from_secs_f64(self.setup.times.still);
        loop {
            let (round, message) = match sent.recv_timeout(still) {
                Ok(Some(item)) => item,
                Err(RecvTimeoutError::Timeout) => {
                    let ping = Message::Text(r#"{"event": "ping"}"#.into());
                    (self.state().round, ping)
                }
                Ok(None) | Err(RecvTimeoutError::Disconnected) => return,
            };
            let wire = {
                let state = self.state();
                state.wire.clone().filter(|_| state.round == round)
            };
            if let Some(wire) = wire {
                _ = wire.say(&message); // whoever reads notices it as well
            }
        }
    }
}

// ---- phrases

impl State {
    fn put(&self, message: Message) {
        _ = self.out.send(Some((self.round, message))); // nobody reads it any more when it is over
    }

    fn say(&self, text: &str) {
        self.put(Message::Text(text.to_owned()));
    }

    fn end(&self, phrase: &Shared) {
        let mut phrase = own(phrase);
        if !phrase.over {
            phrase.over = true;
            self.say(r#"{"event": "speech_end"}"#);
        }
    }

    fn new_phrase(&mut self) -> Shared {
        if let Some(last) = &self.last {
            self.end(last);
        }
        self.number += 1;
        let phrase = Arc::new(Mutex::new(Phrase {
            turn: self.turns,
            sound: vec![],
            words: String::new(),
            whole: None,
            over: false,
        }));
        self.phrases.push((self.number, phrase.clone()));
        self.last = Some(phrase.clone());
        self.turns += 1;
        if self.phrases.len() > 3 {
            self.phrases.remove(0);
        }
        self.say(r#"{"event": "speech_start"}"#);
        phrase
    }

    fn add(&mut self, phrase: &Shared, pcm: &[u8]) {
        own(phrase).sound.extend_from_slice(pcm);
        self.seconds += pcm.len() as f64 / 32000.0;
        for some in pcm.chunks(6400) {
            self.put(Message::Bytes(small(some))); // it takes no more than half a second at once
        }
    }

    fn find(&self, number: u64) -> Option<Shared> {
        let found = self.phrases.iter().find(|one| one.0 == number);
        found.map(|one| one.1.clone())
    }

    fn gone(&self) -> Gone {
        let why = if self.refused { self.refusal } else { AWAY };
        Gone(why.to_owned())
    }
}

impl Line for Sarvam {
    fn settles(&self) -> bool {
        true
    }

    fn refused(&self) -> bool {
        self.0.state().refused
    }

    fn back(&self, seconds: f64) -> bool {
        let state = self.0.wait(self.0.state(), seconds, |state| {
            state.wire.is_some() || state.over || state.refused
        });
        state.wire.is_some()
    }

    fn begin(&self, pcm: &[u8]) -> u64 {
        let mut state = self.0.state();
        if state.wire.is_none() {
            return 0;
        }
        let before = state.last.clone();
        let phrase = state.new_phrase();
        if let Some(before) = before {
            let before = own(&before);
            if before.over && !before.sound.is_empty() && pcm.starts_with(&before.sound) {
                // They went on after a pause: what is known of it is still true
                own(&phrase).words.clone_from(&before.words);
            }
        }
        state.add(&phrase, pcm);
        state.number
    }

    fn more(&self, number: u64, pcm: &[u8]) {
        let mut state = self.0.state();
        if let Some(phrase) = state.find(number).filter(|one| !own(one).over) {
            state.add(&phrase, pcm);
        }
    }

    fn so_far(&self, number: u64) -> String {
        let phrase = self.0.state().find(number);
        phrase.map_or(String::new(), |phrase| own(&phrase).words.clone())
    }

    fn settle(&self, number: u64) -> bool {
        let state = self.0.state();
        match state.find(number).filter(|one| !own(one).over) {
            Some(phrase) => {
                state.end(&phrase);
                true
            }
            None => false,
        }
    }

    fn spent(&self) -> f64 {
        std::mem::take(&mut self.0.state().seconds)
    }

    /// The words of a phrase: those on the way while it goes on, the finished ones when it is over.
    fn look(&self, look: &Look) -> Result<String, Gone> {
        if look.start > 0 {
            return Ok(String::new()); // it takes a long phrase in one piece
        }
        let (pcm, mut state) = (look.pcm, self.0.state());
        if state.wire.is_none() {
            return Err(state.gone());
        }
        let phrase = state.phrases.iter().rev().map(|one| &one.1).find(|one| {
            let one = own(one);
            one.sound.starts_with(pcm)
                || !one.over && !one.sound.is_empty() && pcm.starts_with(&one.sound)
        });
        let phrase = match phrase.cloned() {
            Some(phrase) => {
                let (over, has) = {
                    let one = own(&phrase); // once: a second time in the same line would wait for itself
                    (one.over, one.sound.len())
                };
                if !over {
                    if has < pcm.len() {
                        state.add(&phrase, &pcm[has..]);
                    }
                    if look.rank > 0 {
                        return Ok(own(&phrase).words.clone());
                    }
                }
                phrase
            }
            // It was kept here until now, such as a call while the app sleeps
            None => {
                let phrase = state.new_phrase();
                state.add(&phrase, pcm);
                phrase
            }
        };
        state.end(&phrase);
        let turn = state.round;
        let state = self.0.wait(state, self.0.setup.times.slow, |state| {
            own(&phrase).whole.is_some() || state.round != turn || state.over
        });
        let phrase = own(&phrase);
        match &phrase.whole {
            Some(whole) => Ok(whole.clone()),
            None if state.round != turn => Err(state.gone()),
            None => Ok(phrase.words.clone()),
        }
    }

    fn close(&self) {
        let wire = {
            let mut state = self.0.state();
            state.over = true;
            _ = state.out.send(None);
            self.0.news.notify_all();
            state.wire.clone()
        };
        if let Some(wire) = wire {
            wire.close();
        }
    }
}

impl Drop for Sarvam {
    fn drop(&mut self) {
        self.close();
    }
}
