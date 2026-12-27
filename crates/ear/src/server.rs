//! The speech model on a server of one's own, so that this PC needs none, and no graphics card. Only the sound of somebody who talks goes there,
//! while they talk, and raw words come back.

use crate::{
    line::{AWAY, Gone, Line, Look, small},
    wire::{Message, Way, Wire},
};
use serde_json::{Value, json};
use std::{
    collections::{BTreeMap, VecDeque},
    sync::{
        Arc, Condvar, Mutex, MutexGuard, PoisonError,
        mpsc::{self, Receiver, Sender},
    },
    thread,
    time::{Duration, Instant},
};
use xenode_cloud::socket::{No, Said};
use xenode_py::{json::plain, url::Url};

/// phrases of which it is known here what the server has
pub const KEPT: usize = 3;
/// seconds after which an answer does not come any more
pub const SLOW: f64 = 12.0;
/// seconds between two attempts to connect: the first, and the longest
pub const TRIES: (f64, f64) = (0.3, 8.0);
pub const PEEK: u8 = 2;
pub const REFUSED: &str = "The speech server does not know the key of this PC.";

/// How long is waited, in seconds.
#[derive(Clone, Copy, Debug)]
pub struct Times {
    /// After so long an answer does not come any more.
    pub slow: f64,
    /// Between two attempts to connect: the first, and the longest.
    pub tries: (f64, f64),
}

impl Default for Times {
    fn default() -> Times {
        Times {
            slow: SLOW,
            tries: TRIES,
        }
    }
}

/// How to get there.
pub struct Setup {
    /// Where it is, as it stands in the settings.
    pub server: String,
    pub key: String,
    /// The way that is shorter than the one by its name, when it was found before.
    pub address: String,
    /// Remembers that way for the next time.
    pub keep: Box<dyn Fn(&str) + Send + Sync>,
    pub times: Times,
}

struct State {
    wire: Option<Arc<Wire>>,
    /// Counts the connections. What was meant for an older one is not sent any more.
    round: u64,
    over: bool,
    refused: bool,
    number: u64,
    phrase: u32,
    /// What the server has of the last phrases.
    sent: VecDeque<(u32, Vec<u8>)>,
    /// What it was asked, and its answers.
    answers: BTreeMap<u64, Option<Value>>,
    address: String,
    out: Sender<Option<(u64, Message)>>,
}

struct Inner {
    setup: Setup,
    state: Mutex<State>,
    news: Condvar,
}

/// The connection.
pub struct Server(Arc<Inner>);

impl Server {
    pub fn new(setup: Setup) -> Server {
        let (out, sent) = mpsc::channel();
        let inner = Arc::new(Inner {
            state: Mutex::new(State {
                wire: None,
                round: 0,
                over: false,
                refused: false,
                number: 0,
                phrase: 0,
                sent: VecDeque::new(),
                answers: BTreeMap::new(),
                address: setup.address.clone(),
                out,
            }),
            setup,
            news: Condvar::new(),
        });
        let (reads, writes) = (inner.clone(), inner.clone());
        thread::spawn(move || reads.run());
        thread::spawn(move || writes.write(&sent));
        Server(inner)
    }

    /// The bytes of the last phrases that have gone there.
    pub fn has(&self) -> usize {
        self.0.state().sent.iter().map(|one| one.1.len()).sum()
    }
}

impl Inner {
    fn state(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn wait<'a>(&self, state: MutexGuard<'a, State>, wait: Duration) -> MutexGuard<'a, State> {
        let woken = self.news.wait_timeout(state, wait);
        woken.unwrap_or_else(PoisonError::into_inner).0
    }

    // ---- the network

    /// Connect, and hear its greeting.
    fn open(&self, address: Option<&str>) -> Result<(Wire, Value), No> {
        let url = Url::split(&self.setup.server).unwrap_or_default();
        let safe = matches!(url.scheme.as_str(), "https" | "wss");
        let host = match url.port() {
            Ok(Some(port)) if port != if safe { 443 } else { 80 } => {
                format!("{}:{port}", url.hostname())
            }
            _ => url.hostname(),
        };
        let there = format!("{}://{host}/hear", if safe { "wss" } else { "ws" });
        let wire = Wire::open(Way {
            url: &there,
            address,
            key: ("Authorization", format!("Bearer {}", self.setup.key)),
            wait: Duration::from_secs(6),
            patience: Duration::from_secs(15),
        })?;
        let greeting = match wire.hear(Some(Duration::from_secs(5)))? {
            Said::Text(text) => serde_json::from_str(&text),
            Said::Bytes(data) => serde_json::from_slice(&data),
        };
        Ok((wire, greeting.map_err(|_| No::Closed)?))
    }

    /// Straight to the server when its address is known: its name may lead over another continent. The certificate is checked for the name
    /// either way.
    fn dial(&self) -> Result<Wire, No> {
        let known = self.state().address.clone();
        if !known.is_empty()
            && let Ok((wire, _)) = self.open(Some(&known))
        {
            return Ok(wire);
        }
        // It has moved, or the way is closed
        let (wire, greeting) = self.open(None)?;
        let address = greeting["address"].as_str().unwrap_or("");
        if !address.is_empty()
            && let Ok((better, _)) = self.open(Some(address))
        {
            wire.close();
            if address != known {
                address.clone_into(&mut self.state().address);
                (self.setup.keep)(address);
            }
            return Ok(better);
        }
        Ok(wire)
    }

    fn run(&self) {
        let tries = self.setup.times.tries;
        let mut wait = tries.0;
        while !self.state().over {
            let wire = match self.dial() {
                Ok(wire) => Arc::new(wire),
                Err(why) => {
                    let mut state = self.state();
                    state.refused = matches!(why, No::Refused(401));
                    self.news.notify_all();
                    let end = Instant::now() + Duration::from_secs_f64(wait);
                    while !state.over && Instant::now() < end {
                        state = self.wait(state, end.saturating_duration_since(Instant::now()));
                    }
                    wait = tries.1.min(wait * 2.0);
                    continue;
                }
            };
            wait = tries.0;
            self.turn(Some(wire.clone()));
            while let Ok(said) = wire.hear(None) {
                let told = match said {
                    Said::Text(text) => serde_json::from_str::<Value>(&text),
                    Said::Bytes(data) => serde_json::from_slice(&data),
                };
                let Ok(told) = told else { break };
                let mut state = self.state();
                let look = told["look"].as_u64().unwrap_or(0);
                if let Some(answer) = state.answers.get_mut(&look) {
                    *answer = Some(told);
                    self.news.notify_all();
                }
            }
            self.turn(None);
            wire.close();
        }
    }

    /// A new connection knows nothing of the old one.
    fn turn(&self, wire: Option<Arc<Wire>>) {
        let mut state = self.state();
        if wire.is_some() {
            state.refused = false;
        }
        state.wire = wire;
        state.round += 1;
        state.sent.clear();
        self.news.notify_all();
    }

    fn write(&self, sent: &Receiver<Option<(u64, Message)>>) {
        while let Ok(Some((round, message))) = sent.recv() {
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

    fn new_phrase(&mut self) -> u32 {
        self.phrase += 1;
        self.sent.push_back((self.phrase, vec![]));
        while self.sent.len() > KEPT {
            self.sent.pop_front();
        }
        self.put(Message::Text(plain(&json!({"phrase": self.phrase}))));
        self.phrase
    }

    fn add(&mut self, number: u32, pcm: &[u8]) {
        let Some(kept) = self.sent.iter_mut().find(|one| one.0 == number) else {
            return;
        };
        kept.1.extend_from_slice(pcm);
        for some in small(pcm).chunks(1 << 16) {
            let mut data = number.to_le_bytes().to_vec();
            data.extend_from_slice(some);
            self.put(Message::Bytes(data));
        }
    }
}

impl Line for Server {
    fn refused(&self) -> bool {
        self.0.state().refused
    }

    fn back(&self, seconds: f64) -> bool {
        let end = Instant::now() + Duration::from_secs_f64(seconds);
        let mut state = self.0.state();
        while !(state.wire.is_some() || state.over || state.refused) {
            let left = end.saturating_duration_since(Instant::now());
            if left.is_zero() {
                break;
            }
            state = self.0.wait(state, left);
        }
        state.wire.is_some()
    }

    fn begin(&self, pcm: &[u8]) -> u64 {
        let mut state = self.0.state();
        if state.wire.is_none() {
            return 0;
        }
        let number = state.new_phrase();
        state.add(number, pcm);
        number.into()
    }

    fn more(&self, number: u64, pcm: &[u8]) {
        self.0.state().add(number as u32, pcm);
    }

    /// The words of a part of a phrase. "" when something newer came in between, or when something more important waits.
    fn look(&self, look: &Look) -> Result<String, Gone> {
        let (pcm, mut state) = (look.pcm, self.0.state());
        if state.wire.is_none() {
            let why = if state.refused { REFUSED } else { AWAY };
            return Err(Gone(why.into()));
        }
        let known = state.sent.iter().rev().find_map(|(number, there)| {
            let size = there.len().min(pcm.len());
            (size > 0 && there[..size] == pcm[..size]).then_some((*number, size))
        });
        let (number, has) = known.unwrap_or_else(|| (state.new_phrase(), 0));
        if has < pcm.len() {
            state.add(number, &pcm[has..]);
        }
        state.number += 1;
        let (mine, turn) = (state.number, state.round);
        state.answers.insert(mine, None);
        let mut asked = json!({
            "look": mine, "phrase": number, "to": look.end, "language": look.language, "rank": look.rank
        });
        if look.start > 0 {
            asked["from"] = look.start.into();
        }
        state.put(Message::Text(plain(&asked)));
        let end = Instant::now() + Duration::from_secs_f64(self.0.setup.times.slow);
        let glance = look.rank >= PEEK;
        let told = |state: &State| state.answers.get(&mine).cloned().flatten();
        while told(&state).is_none() && state.round == turn && !state.over {
            let left = end.saturating_duration_since(Instant::now());
            if left.is_zero() {
                break;
            }
            let nap = Duration::from_millis(50);
            state = self.0.wait(state, if glance { nap } else { left });
            if glance && told(&state).is_none() {
                drop(state);
                let hurries = (look.hurry)();
                state = self.0.state();
                if hurries {
                    state.answers.remove(&mine);
                    return Ok(String::new()); // the server breaks it off as soon as the next look comes
                }
            }
        }
        let told = state.answers.remove(&mine).flatten();
        if let Some(told) = &told {
            if let Some(text) = told["text"].as_str() {
                return Ok(text.to_owned());
            }
            if told["skipped"] == true {
                return Ok(String::new());
            }
        } else if state.round == turn
            && let Some(wire) = state.wire.clone()
        {
            drop(state);
            wire.close(); // it hangs: a new connection may do better
        }
        Err(Gone(AWAY.into()))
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

impl Drop for Server {
    fn drop(&mut self) {
        self.close();
    }
}
