//! Finds each phrase in the sound. `feed` takes the sound in one thread, `work` has the words written down in another.
//!
//! A phrase is read at the first short pause, so its words are usually ready when it is over, and "stop" is passed on at once. Nothing heard is
//! kept or logged.

use crate::phrase::{
    AHEAD, ASKED, EASE, ENOUGH, FADES, FAR, FRAME, HURRY, KNOWN, LATE, LEAD, LONG, LONGEST, LOOK,
    ONCE_MORE, PAUSE, PEEK, Phrase, QUIETER, SHORTEST, SOON, SURE, WAIT, WRITES, at_once, brisk,
    loudness, meant,
};
use serde_json::{Value, json};
use std::{
    collections::VecDeque,
    io,
    sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError},
    thread,
    time::Duration,
};
use xenode_mind::{
    called::Called,
    launcher::Apps,
    mind::{FOLLOW, STOP, after_opening, bare, quick},
    tongues,
};
use xenode_py::{Str, number::round, re};
use xenode_sound::indic;

/// Tells a voice from silence, a tenth of a second at a time.
pub trait Detector: Send {
    /// `active`: somebody is talking already. Then a weaker voice is enough.
    fn speech(&mut self, frame: &[u8], active: bool) -> io::Result<bool>;
    /// A phrase is over.
    fn reset(&mut self);
}

/// Gets the sound of a phrase while somebody still talks. It never waits.
pub trait Stream: Send {
    /// Its finished words are better than those on the way: it is asked once more when a phrase is over.
    fn settles(&self) -> bool {
        false
    }
    /// All of the phrase until now.
    fn begin(&mut self, sound: &[u8]);
    fn more(&mut self, frame: &[u8]);
    /// The words on the way of what is being said.
    fn so_far(&self) -> String {
        String::new()
    }
    /// That may have been all: the finished words are to come already. Whether they will.
    fn settle(&mut self) -> bool {
        false
    }
}

/// One phrase, or the first part of it, that is to be written down.
pub struct Job<'a> {
    pub sound: &'a [u8],
    /// Names on the screen that somebody may have said.
    pub names: &'a [String],
    /// 0: the phrase is over. 1: they pause. 2: they talk on.
    pub rank: u8,
    /// It is much quieter than the user.
    pub apart: bool,
    /// A password or a code was asked for while it was said.
    pub secret: bool,
    /// Something waits that counts more than a glance at half a sentence.
    pub hurry: &'a dyn Fn() -> bool,
}

/// What came of it.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Heard {
    pub text: String,
    /// How sure that is, from 0 to 1.
    pub sure: f64,
    /// The same in English letters, when a secret was asked for.
    pub latin: String,
    /// What the user is told when nothing was understood. " ": they are told nothing, as somebody else tells them.
    pub excuse: String,
}

/// Where what it hears is told.
pub type Notify = Arc<dyn Fn(Value) + Send + Sync>;
/// Names that somebody may say right now.
pub type Names = Arc<dyn Fn() -> Vec<String> + Send + Sync>;
/// Whether a sign is up.
pub type Flag = Arc<dyn Fn() -> bool + Send + Sync>;

/// How it listens.
pub struct Ways {
    pub detector: Box<dyn Detector>,
    pub notify: Notify,
    /// None: names are not looked for.
    pub names: Option<Names>,
    /// Frames that end a phrase.
    pub pause: usize,
    /// It gets the sound at once.
    pub far: Option<Box<dyn Stream>>,
    /// Whether the last phrase was meant for the app: then it was the user, and that is how loud they are.
    pub owned: Flag,
    /// Whether a password or a code is asked for right now, and nothing of it may leave this PC.
    pub secret: Flag,
    pub called: Called,
    pub apps: Arc<dyn Fn() -> Arc<Apps> + Send + Sync>,
    /// Seconds that only go on.
    pub clock: Arc<dyn Fn() -> f64 + Send + Sync>,
}

struct State {
    detector: Box<dyn Detector>,
    far: Option<Box<dyn Stream>>,
    /// Frames from before the voice was noticed, and whether a secret was asked for at that time.
    lead: VecDeque<(Vec<u8>, bool)>,
    /// Phrases that are not finished yet, the oldest first.
    todo: Vec<Phrase>,
    /// The one that is being said.
    now: Option<u64>,
    count: u64,
    busy: bool,
    over: bool,
    /// Seconds that the last look took.
    took: f64,
    /// Until when every word is written down, as far as can be told from here.
    writes: f64,
    /// How loud the user has been: when, and the level.
    usual: VecDeque<(f64, f64)>,
    /// How loud those phrases were that were meant for the app, and how loud the last phrase was.
    user: VecDeque<f64>,
    last: f64,
    excuse: String,
}

pub struct Ear {
    state: Mutex<State>,
    news: Condvar,
    notify: Notify,
    names: Option<Names>,
    pause: usize,
    owned: Flag,
    secret: Flag,
    called: Called,
    apps: Arc<dyn Fn() -> Arc<Apps> + Send + Sync>,
    clock: Arc<dyn Fn() -> f64 + Send + Sync>,
}

fn push<T>(all: &mut VecDeque<T>, one: T, most: usize) {
    if all.len() == most {
        all.pop_front();
    }
    all.push_back(one);
}

fn middle(mut all: Vec<f64>) -> f64 {
    all.sort_by(f64::total_cmp);
    all.get(all.len() / 2).copied().unwrap_or(0.0)
}

impl State {
    fn at(&self, id: u64) -> Option<usize> {
        self.todo.iter().position(|one| one.id == id)
    }

    fn settles(&self) -> bool {
        self.far.as_ref().is_some_and(|far| far.settles())
    }
}

impl Ear {
    pub fn new(ways: Ways) -> Arc<Ear> {
        Arc::new(Ear {
            state: Mutex::new(State {
                detector: ways.detector,
                far: ways.far,
                lead: VecDeque::new(),
                todo: vec![],
                now: None,
                count: 0,
                busy: false,
                over: false,
                took: 0.0,
                writes: 0.0,
                usual: VecDeque::new(),
                user: VecDeque::new(),
                last: 0.0,
                excuse: String::new(),
            }),
            news: Condvar::new(),
            notify: ways.notify,
            names: ways.names,
            pause: ways.pause,
            owned: ways.owned,
            secret: ways.secret,
            called: ways.called,
            apps: ways.apps,
            clock: ways.clock,
        })
    }

    fn state(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn now(&self) -> f64 {
        (self.clock)()
    }

    fn tell(&self, event: Value) {
        (self.notify)(event);
    }

    fn brisk(&self, text: &str) -> bool {
        brisk(text, &(self.apps)())
    }

    // ---- the microphone

    /// The next tenth of a second.
    pub fn feed(self: &Arc<Self>, frame: &[u8]) -> io::Result<()> {
        let mut state = self.state();
        let s = &mut *state;
        let here = s.now.and_then(|id| s.at(id));
        let voice = s.detector.speech(frame, here.is_some())?;
        let n = match here {
            None => {
                s.now = None;
                let secret = (self.secret)();
                push(&mut s.lead, (frame.to_vec(), secret), LEAD);
                if !voice {
                    return Ok(());
                }
                s.count += 1;
                // The end of a password does not get into what is said after it
                let lead = s.lead.drain(..).filter(|one| secret || !one.1);
                let sound = lead.flat_map(|one| one.0).collect();
                let mut phrase = Phrase::new(s.count, sound, self.now());
                phrase.secret = secret;
                s.todo.push(phrase);
                s.now = Some(s.count);
                self.tell(json!({"event": "hearing"}));
                self.learn(s.count);
                Some(s.todo.len() - 1)
            }
            Some(n) => {
                s.todo[n].secret |= (self.secret)();
                self.goes_on(s, n, frame, voice)
            }
        };
        // It may be over and finished by now
        if let Some(n) = n {
            if voice {
                s.todo[n].levels.push(loudness(frame));
            }
            if s.far.is_some() && !s.todo[n].sent && s.todo[n].voiced >= KNOWN {
                // All of it until now goes there at once: nothing gets lost by waiting for this
                let apart = self.apart(s, n);
                let phrase = &mut s.todo[n];
                (phrase.sent, phrase.apart) = (true, apart);
                if !(apart || phrase.secret)
                    && let Some(far) = &mut s.far
                {
                    far.begin(&phrase.sound);
                }
            }
        }
        self.news.notify_all();
        Ok(())
    }

    /// One more frame of a phrase. Gives where it is, when it is still to be finished.
    fn goes_on(&self, s: &mut State, n: usize, frame: &[u8], voice: bool) -> Option<usize> {
        let phrase = &mut s.todo[n];
        phrase.sound.extend_from_slice(frame);
        phrase.voiced += usize::from(voice);
        if voice {
            phrase.spoke = self.now();
        }
        // What stays here because it is too quiet is added to nothing that was sent before
        if let Some(far) = &mut s.far
            && phrase.sent
            && !(phrase.apart || phrase.secret)
        {
            if voice && phrase.settled > 0 {
                // They go on: all of it once more, as one sentence
                (phrase.settled, phrase.whole) = (0, false);
                far.begin(&phrase.sound);
            } else if phrase.settled == 0 {
                far.more(frame);
            }
        }
        phrase.quiet = if voice { 0 } else { phrase.quiet + 1 };
        self.settle(s, n);
        let phrase = &s.todo[n];
        let known = phrase.seen == phrase.voiced;
        let frames = phrase.frames();
        if !(phrase.quiet >= self.rests(phrase)
            || frames >= LONG && phrase.quiet >= LOOK
            || frames >= LONGEST)
        {
            return Some(n);
        }
        s.now = None;
        s.todo[n].ended = Some(self.now());
        s.detector.reset();
        self.tell(json!({"event": "quiet"}));
        let phrase = &s.todo[n];
        if phrase.voiced < SHORTEST {
            self.drop(s, n);
            return None;
        }
        let ready = || {
            phrase.whole
                || !s.settles()
                || quick(&phrase.text).is_some_and(|steps| !steps.is_empty())
                || at_once(&phrase.text)
        };
        if known && ready() {
            self.finish(s, n);
            return None;
        }
        Some(n)
    }

    /// Somebody pauses, and that may have been all: the server is told so at once, as it takes a moment for the finished words. Those on the way
    /// lag behind, and lack the end.
    fn settle(&self, s: &mut State, n: usize) {
        let phrase = &s.todo[n];
        if !s.settles()
            || !phrase.sent
            || phrase.apart
            || phrase.secret
            || phrase.settled > 0
            || phrase.quiet == 0
            || phrase.told >= AHEAD
            || phrase.frames() > SOON
            || self.pause != PAUSE
            || self.now() < s.writes
        {
            return;
        }
        let Some(far) = &mut s.far else { return };
        let so_far = far.so_far();
        if at_once(&so_far) || phrase.quiet < LOOK && !self.brisk(&so_far) {
            return; // “stop” is read right now, and waits for nothing
        }
        if far.settle() {
            let phrase = &mut s.todo[n];
            phrase.settled = phrase.frames();
            phrase.told += 1;
            if phrase.quiet >= LOOK && meant(&so_far, indic::SURE) && !self.faint(s, n) {
                // Enough to open an app that was named
                self.tell(json!({"event": "partial", "text": so_far, "paused": true}));
            }
        }
    }

    /// After how many quiet frames this phrase is over.
    fn rests(&self, phrase: &Phrase) -> usize {
        if phrase.seen != phrase.voiced || phrase.settled > 0 && !phrase.whole {
            self.pause // its last words are not there yet
        } else if self.brisk(&phrase.text) {
            if phrase.whole { LOOK } else { SURE }
        } else if phrase.hangs() {
            self.pause + WAIT - PAUSE
        } else if phrase.whole {
            ENOUGH
        } else {
            self.pause
        }
    }

    /// Much quieter than the user usually is: a television, or somebody across the room. Nobody pays for that. Its name still gets through, from
    /// any distance.
    fn apart(&self, s: &mut State, n: usize) -> bool {
        if (self.owned)() && s.last > 0.0 {
            push(&mut s.user, s.last, 9);
        }
        s.user.len() >= 3 && s.todo[n].level() < QUIETER * middle(s.user.iter().copied().collect())
    }

    /// Much quieter than the user was a moment ago. Their name for the app and "stop" count from any distance.
    fn faint(&self, s: &State, n: usize) -> bool {
        let (now, phrase) = (self.now(), &s.todo[n]);
        let known: Vec<f64> = s
            .usual
            .iter()
            .filter(|(at, _)| now - at < 180.0)
            .map(|one| one.1)
            .collect();
        let Some((at, _)) = s.usual.back().filter(|_| !known.is_empty()) else {
            return false;
        };
        let fades = 1.0 - (now - at) / FADES;
        fades > 0.0
            && phrase.level() < FAR * fades * middle(known)
            && !at_once(&phrase.text)
            && !self.called.there(&phrase.text)
    }

    /// Names on the screen, for a phrase that has just begun. A page is asked again: the first time it has none ready.
    fn learn(self: &Arc<Self>, id: u64) {
        let Some(names) = self.names.clone() else {
            return;
        };
        let ear = self.clone();
        // Without them the words are written as they were heard
        _ = thread::Builder::new().name("names".into()).spawn(move || {
            for n in 0..ASKED {
                thread::sleep(Duration::from_secs_f64(ONCE_MORE * f64::from(n)));
                if ear.state().at(id).is_none() {
                    return;
                }
                let found = names();
                let mut state = ear.state();
                let Some(n) = state.at(id) else { return };
                if found.len() > state.todo[n].names.len() {
                    state.todo[n].names = found;
                }
            }
        });
    }

    // ---- the words

    /// The next phrase to read: a finished one first, then the one that is being said.
    fn job(&self, s: &State) -> Option<usize> {
        s.todo.iter().position(|phrase| {
            if phrase.ended.is_some() {
                return true;
            }
            let hurries = self.now() < s.writes || phrase.hurries();
            let (peek, ease) = if hurries { HURRY } else { (PEEK, EASE) };
            phrase.voiced > phrase.seen
                && phrase.voiced >= SHORTEST
                && (phrase.quiet >= LOOK
                    || phrase.settled > 0
                    || (phrase.frames() - phrase.looked) as f64 >= peek.max(s.took * ease))
        })
    }

    /// Something waits that counts more than a glance at half a sentence.
    fn pressing(&self) -> bool {
        self.state().todo.iter().any(|phrase| {
            phrase.ended.is_some() || phrase.voiced > phrase.seen && phrase.quiet >= LOOK
        })
    }

    /// Has the words written down until `close`. An error ends it.
    pub fn work(&self, write: &mut dyn FnMut(&Job) -> io::Result<Heard>) -> io::Result<()> {
        loop {
            let mut state = self.state();
            let n = loop {
                match self.job(&state) {
                    Some(n) => break n,
                    None if state.over => return Ok(()),
                    None => {
                        state = self
                            .news
                            .wait(state)
                            .unwrap_or_else(PoisonError::into_inner);
                    }
                }
            };
            state.busy = true;
            let phrase = &mut state.todo[n];
            if phrase.ended.is_some_and(|at| self.now() - at > LATE) {
                let told = "That was too long ago. Please say it again.";
                self.tell(json!({"event": "notice", "text": told}));
                self.drop(&mut state, n);
                state.busy = false;
                continue;
            }
            let (id, seen, over) = (phrase.id, phrase.voiced, phrase.ended.is_some());
            let paused = phrase.quiet >= LOOK || phrase.settled > 0 || over;
            // What the server has got of it
            let frames = match phrase.settled {
                0 => phrase.frames(),
                settled => settled,
            };
            let sound = phrase.sound[..frames * FRAME].to_vec();
            let asked = if phrase.settled > 0 { phrase.told } else { 0 };
            // Half a sentence is only shown
            let names = if paused { phrase.names.clone() } else { vec![] };
            phrase.looked = phrase.frames();
            let job = Job {
                sound: &sound,
                names: &names,
                rank: if over {
                    0
                } else if paused {
                    1
                } else {
                    2
                },
                apart: phrase.apart,
                secret: phrase.secret,
                hurry: &|| self.pressing(),
            };
            drop(state);
            let since = self.now();
            let heard = write(&job)?;
            let took = self.now() - since;
            let mut state = self.state();
            let s = &mut *state;
            s.took = took;
            s.excuse = heard.excuse;
            if let Some(n) = s.at(id) {
                let phrase = &mut s.todo[n];
                phrase.text = heard.text.squash();
                phrase.sure = heard.sure;
                phrase.latin = heard.latin;
                if paused {
                    phrase.seen = seen;
                }
                phrase.whole = asked > 0 && phrase.settled > 0 && phrase.told == asked;
                self.read(s, n, seen, paused);
            }
            s.busy = false;
            self.news.notify_all();
        }
    }

    /// The words of a phrase are there, or those of its beginning.
    fn read(&self, s: &mut State, n: usize, seen: usize, paused: bool) {
        let phrase = &s.todo[n];
        if phrase.ended.is_some() {
            if phrase.seen == phrase.voiced {
                self.finish(s, n);
            }
        } else if seen == phrase.voiced
            && phrase.quiet >= LOOK
            && (at_once(&phrase.text) || phrase.whole && phrase.quiet >= self.rests(phrase))
        {
            self.finish(s, n); // "stop": now
            self.tell(json!({"event": "quiet"}));
        } else if meant(&phrase.text, phrase.sure) && !self.faint(s, n) {
            let text = s.todo[n].text.as_str();
            self.tell(json!({"event": "partial", "text": text, "paused": paused}));
        }
    }

    fn finish(&self, s: &mut State, n: usize) {
        let faint = self.faint(s, n);
        let phrase = s.todo.remove(n);
        if !meant(&phrase.text, phrase.sure) {
            if s.far.is_none() || s.excuse.is_empty() {
                return self.tell(json!({"event": "nothing"}));
            }
            self.tell(json!({"event": "nothing", "told": true}));
            if !s.excuse.bare().is_empty() {
                self.tell(json!({"event": "notice", "text": s.excuse}));
            }
            return;
        }
        if faint {
            self.tell(json!({"event": "nothing"}));
            return self.tell(json!({"event": "faint"}));
        }
        let level = phrase.level();
        push(&mut s.usual, (self.now(), level), 7);
        s.last = level;
        let plain = tongues::plain(&phrase.text);
        if re!(r"\b(?:stop|end|finish|quit) (?:the )?dictat", "i").has(&plain)
            || STOP.contains(&bare(&phrase.text).as_str())
        {
            s.writes = 0.0;
        } else {
            let rest = after_opening(&phrase.text);
            let rest = if rest.is_empty() { &phrase.text } else { &rest };
            if self.now() < s.writes
                || FOLLOW.starts(&tongues::plain(rest))
                || re!(r"\b(?:start|begin) (?:the )?dictat", "i").has(&plain)
            {
                s.writes = self.now() + WRITES;
            }
        }
        let ms = round((self.now() - phrase.spoke) * 1000.0);
        let mut told = json!({"event": "final", "text": phrase.text, "ms": ms});
        if !phrase.latin.is_empty() {
            told["letters"] = phrase.latin.into();
        }
        self.tell(told);
    }

    fn drop(&self, s: &mut State, n: usize) {
        s.todo.remove(n);
        self.tell(json!({"event": "nothing"}));
    }

    /// Whether there is nothing to read right now.
    pub fn rests_now(&self) -> bool {
        let state = self.state();
        !state.busy && self.job(&state).is_none()
    }

    /// The microphone is off: what was being said is forgotten.
    pub fn close(&self) {
        let mut state = self.state();
        state.over = true;
        if let Some(n) = state.now.and_then(|id| state.at(id)) {
            state.todo.remove(n);
        }
        self.news.notify_all();
    }

    /// Until when every word is written down.
    pub fn write_until(&self, when: f64) {
        self.state().writes = when;
    }

    /// The user said nothing for so long.
    pub fn silence(&self, seconds: f64) {
        for one in &mut self.state().usual {
            one.0 -= seconds;
        }
    }
}
