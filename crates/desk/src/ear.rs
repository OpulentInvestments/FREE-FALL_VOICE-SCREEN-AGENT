//! One session of listening, whatever tasks and windows do meanwhile.
//!
//! The microphone stays open from the first moment to the last: while the ear process gets ready, while a task runs and while the app talks.
//! What is heard goes to the plan, which decides what to do with it.
//!
//! Nobody has to be able to press a button to be heard: when listening breaks off, it begins again by itself until the user turns it off
//! (`wanted`). “Stop listening” only puts it to sleep, so that it can be woken by voice (`asleep`).

use crate::{
    Desk,
    listener::Process,
    own, signin,
    voice::{interrupts, without_echo},
    world::Heard,
};
use serde_json::Value;
use xenode_glass::look::Mood;
use xenode_mind::{
    intent::{correct, sensitive},
    mind::{STOP, agreed, bare, refused},
    withheld::withheld,
};
use xenode_py::{re, text::Str};

/// Seconds between two looks at the microphone.
const PUMP: f64 = 0.04;
/// 30 s of sound may wait for an ear that is starting.
pub const KEEP: usize = 960_000;
/// Seconds after which it is tried again, as long as it does not work.
const BACK: f64 = 4.0;
/// Seconds without a sign of life after which the ear process hangs.
const HANGS: f64 = 25.0;
const DEAF: &str = "I can't hear you right now. I keep trying.";
const GONE: &str = "Microphone unavailable. Check Windows microphone access.";

/// 0 to 1, for the blossom. A few of the samples are enough.
pub fn loudness(sound: &[u8]) -> f64 {
    let some: Vec<f64> = sound
        .as_chunks::<2>()
        .0
        .iter()
        .step_by(16)
        .map(|two| f64::from(i16::from_le_bytes([two[0], two[1]])).abs())
        .collect();
    if some.is_empty() {
        return 0.0;
    }
    let mean = some.iter().sum::<f64>() / some.len() as f64;
    ((mean - 90.0) / 2400.0).clamp(0.0, 1.0).powf(0.6)
}

/// Words that stop something also without a plan.
pub fn stop_phrase(text: &str) -> bool {
    let key = re!(r"[^\w ]").sub("", &text.casefold());
    [
        "stop",
        "stop now",
        "stop it",
        "cancel",
        "cancel that",
        "never mind",
        "nevermind",
        "wait",
        "freefall stop",
        "free fall stop",
        "stop freefall",
    ]
    .contains(&key.bare())
}

impl Desk {
    // ---- on and off

    /// The button of the microphone and its shortcut.
    pub fn toggle_listening(&mut self) {
        if self.listener.wanted || self.listener.active {
            (self.listener.wanted, self.listener.asleep) = (false, false);
            self.calm("ear.back");
            self.end_listening("");
            self.hush_voice();
            self.world.stay_awake(false);
            return;
        }
        (self.listener.wanted, self.listener.lost) = (true, 0.0);
        self.listen();
    }

    /// The app has started. `again`: after a crash, then it listens as it did before.
    pub fn listen_from_now(&mut self, again: bool) {
        if self.welcome_is_open() {
            self.listener.later = true; // the welcome listens by itself
            return;
        }
        self.listener.keep = true;
        self.after(0.6, Desk::prepare_ear);
        if self.may_listen()
            && self.is_alone() // else both apps listen, and everything is done twice
            && (self.s.on("gemini_live_start") || again)
        {
            self.after(0.25, |desk| {
                let on = desk.listener.active || desk.listener.wanted;
                if !on && desk.may_listen() {
                    desk.toggle_listening();
                }
            });
        }
    }

    /// The user has agreed to it.
    pub(crate) fn may_listen(&self) -> bool {
        self.allowed() && self.s.on_or("gemini_continuous", true)
    }

    /// Turn the microphone on, now or as soon as that is possible.
    fn listen(&mut self) {
        if self.listener.active || !self.listener.wanted || self.closing {
            return;
        }
        let first = self.setup.on;
        let waits = self.tasks.job.is_some() && !self.enabled();
        if !first && (waits || !self.may_listen()) {
            return self.alarm("ear.back", BACK, Desk::listen);
        }
        let Ok(mic) = self.world.microphone() else {
            return self.deaf(GONE);
        };
        let now = self.now;
        let provider = self.s.text("cloud_provider").to_owned();
        let l = &mut self.listener;
        (l.mic, l.active, l.muted) = (Some(mic), true, false);
        (l.wanted_at, l.strangers, l.resting) = (now, 0, false);
        (l.provider, l.last_sound, l.failures) = (provider, now, 0);
        l.sound.clear();
        self.world.stay_awake(true);
        self.every("ear.pump", PUMP, Desk::pump);
        if !first && self.enabled() {
            self.world.warm(false);
        }
        self.connect_ear();
    }

    /// The ear starts anew, with other settings. The microphone goes on.
    pub fn listen_again(&mut self) {
        self.drop_spare();
        if self.listener.active && self.listener.mic.is_some() {
            self.listener.failures = 0;
            self.release_ear();
            self.connect_ear();
        }
    }

    /// The app closes.
    pub fn end_ear(&mut self) {
        (self.listener.keep, self.listener.wanted) = (false, false);
        self.calm("ear.back");
        self.hush_voice();
        self.end_listening("");
        self.drop_spare();
    }

    /// The microphone is off. `error`: why, when nobody has wanted that.
    fn end_listening(&mut self, error: &str) {
        if !self.listener.active {
            return;
        }
        self.calm("ear.retry");
        self.calm("ear.pump");
        let l = &mut self.listener;
        (l.active, l.slow) = (false, false); // the next session tries the graphics card again
        l.pending.clear();
        l.previous.clear();
        self.release_ear();
        self.listener.mic = None;
        self.listener.sound.clear();
        self.tip = "Freefall".into();
        self.tray();
        self.float.hush(self.now);
        if self.tasks.job.is_some() {
            self.float.say("Working", Some(Mood::Working), self.now);
        }
        self.controls();
        if self.listener.wanted {
            self.deaf(error);
        } else if !error.is_empty() {
            self.note(error, "err", true);
        }
    }

    /// Listening broke off. Say so once, and try again until it works.
    fn deaf(&mut self, why: &str) {
        if !why.is_empty() && self.listener.lost == 0.0 {
            self.note(why, "err", false);
            self.show(DEAF, 300);
        }
        if self.listener.lost == 0.0 {
            self.listener.lost = self.now;
        }
        self.listener.state = "No microphone".into();
        self.controls();
        self.alarm("ear.back", BACK, Desk::listen);
    }

    // ---- the process

    fn new_ear(&mut self) -> Option<Process> {
        let how = self.how();
        self.listener.paced = self.pace();
        self.listener.count += 1;
        let number = self.listener.count;
        let ear = self.world.ear(number, &how).ok()?;
        Some(Process {
            number,
            ear,
            told: vec![],
        })
    }

    /// Load an ear, so that the first word is understood at once. Without a microphone it hears nothing.
    pub fn prepare_ear(&mut self) {
        let l = &self.listener;
        if l.keep && !l.active && l.spare.is_none() && !self.closing && self.allowed() {
            self.listener.spare = self.new_ear();
        }
    }

    fn drop_spare(&mut self) {
        if let Some(spare) = self.listener.spare.take() {
            spare.ear.kill();
        }
    }

    fn connect_ear(&mut self) {
        if !self.listener.active {
            return;
        }
        self.status("Getting ready…");
        self.listener.up = false;
        self.watch_ear();
        let made = match self.listener.spare.take() {
            Some(spare) => Some(spare),
            None => self.new_ear(),
        };
        let Some(mut process) = made else {
            return self.reconnect_ear();
        };
        // It may have been ready for a while
        let (number, told) = (process.number, std::mem::take(&mut process.told));
        (self.listener.process, self.listener.up) = (Some(process), true);
        for one in told {
            self.ear_told(number, one);
        }
    }

    /// An ear that hangs never says what it heard. It begins to count anew.
    fn watch_ear(&mut self) {
        self.alarm("ear.watch", HANGS, Desk::reconnect_ear);
    }

    /// Let go of the process. The microphone goes on, so nothing is lost that is said meanwhile.
    fn release_ear(&mut self) {
        self.calm("ear.watch");
        let l = &mut self.listener;
        (l.up, l.talking_since, l.quiet_since) = (false, 0.0, 0.0);
        self.heed(false, false);
        self.listener.starts.clear();
        if let Some(process) = self.listener.process.take() {
            process.ear.kill();
        }
        if self.listener.keep {
            self.after(0.4, Desk::prepare_ear);
        }
    }

    fn reconnect_ear(&mut self) {
        self.release_ear();
        if !self.listener.active {
            return;
        }
        self.listener.failures += 1;
        if self.listener.failures > 3 {
            if !self.use_processor() {
                self.end_listening("Listening stopped working.");
            }
            return;
        }
        self.status("Reconnecting…");
        let wait = 0.8 * f64::from(self.listener.failures);
        self.alarm("ear.retry", wait, Desk::connect_ear);
    }

    /// The speech model needs the graphics card to be fast. When that fails, the same model goes on with the processor alone. A voice that is to
    /// stay on this PC is never sent anywhere instead.
    fn use_processor(&mut self) -> bool {
        if self.listener.slow || !self.far().is_empty() {
            return false;
        }
        self.listener.slow = true;
        self.release_ear();
        self.listener.failures = 0;
        self.caption("The graphics card did not answer, so the processor listens. Each sentence takes about a second longer.");
        self.connect_ear();
        true
    }

    // ---- the sound

    /// What the microphone has heard since the last time goes to the ear.
    fn pump(&mut self) {
        let now = self.now;
        let other = self.listener.provider != self.s.text("cloud_provider");
        if !self.setup.on && (other || !self.allowed()) {
            return self.end_listening("The model settings changed, so listening starts again.");
        }
        let clean = self.s.on_or("clean_sound", true);
        let Some(mic) = &mut self.listener.mic else {
            return;
        };
        mic.clean(clean); // without what the loudspeaker plays
        let (sound, silent) = (mic.read(), mic.silent());
        let Ok(sound) = sound else {
            return self.end_listening(GONE);
        };
        if self.world.screen().shut_out() {
            return self.locked();
        }
        if self.listener.away > 0.0 {
            let gone = now - self.listener.away;
            (self.listener.away, self.listener.announced) = (0.0, false);
            if gone > 5.0 && !self.listener.asleep {
                self.show("I am listening again.", 300);
            }
        }
        if self.listener.paced != self.pace() {
            self.drop_spare();
            self.release_ear();
            self.connect_ear();
        }
        if !self.listener.asleep && self.listener.muted != (silent > 10.0) {
            self.listener.muted = !self.listener.muted;
            let told = if self.listener.muted {
                "Your microphone seems to be muted. There is no sound at all from it."
            } else {
                "I hear you again."
            };
            self.show(told, 300);
        }
        self.calm_down();
        self.spell();
        if !sound.is_empty() {
            self.listener.last_sound = now;
            self.float.pill.loud(loudness(&sound));
            let all = &mut self.listener.sound;
            all.extend(sound);
            all.drain(..all.len().saturating_sub(KEEP));
        } else if now - self.listener.last_sound > 4.0 {
            return self.end_listening("Microphone stopped delivering audio.");
        }
        if self.listener.up && !self.listener.sound.is_empty() {
            let (process, sound) = (self.listener.process.as_ref(), &self.listener.sound);
            if process.is_some_and(|one| one.ear.hear(sound)) {
                self.listener.sound.clear();
            } else {
                self.reconnect_ear(); // the next one gets that sound
            }
        }
    }

    /// Locked, or Windows asks for something itself: nothing that is said there is listened to.
    fn locked(&mut self) {
        let now = self.now;
        if self.listener.away == 0.0 {
            self.private_end();
            self.listener.away = now;
        }
        self.listener.last_sound = now;
        self.listener.sound.clear();
        let l = &mut self.listener;
        if now - l.away > 2.0 && !l.announced && !l.asleep {
            l.announced = true;
            let told = if self.world.prompted() {
                signin::UAC
            } else {
                "Windows shows a screen that I can't touch: a question for permission, or the lock screen. I wait."
            };
            self.show(told, 400);
        }
    }

    // ---- what the ear tells

    /// Something came from the ear process with this number.
    pub fn ear_told(&mut self, number: u64, heard: Heard) {
        let l = &mut self.listener;
        if let Some(spare) = l.spare.as_mut().filter(|one| one.number == number) {
            if heard == Heard::Ended {
                l.spare = None; // it is loaded again when the microphone is turned on
            } else {
                spare.told.push(heard);
            }
            return;
        }
        if !l.process.as_ref().is_some_and(|one| one.number == number) {
            return;
        }
        match heard {
            Heard::Event(event) => self.ear_event(&event),
            Heard::Ended => self.reconnect_ear(),
            Heard::Garbled => {
                l.garbled += 1; // one broken line is no reason to go deaf
                if l.garbled > 20 {
                    l.garbled = 0;
                    self.reconnect_ear();
                }
            }
        }
    }

    fn ear_event(&mut self, event: &Value) {
        if !self.listener.active {
            return;
        }
        let (now, paused) = (self.now, event["paused"] == true);
        let text = event["text"].as_str().unwrap_or("").bare().to_owned();
        match event["event"].as_str().unwrap_or("") {
            "ready" => {
                self.listener.up = true;
                self.calm("ear.watch");
                self.status("Listening");
                if self.listener.lost > 0.0 {
                    self.listener.lost = 0.0;
                    if !self.listener.asleep {
                        self.show("I am listening again.", 300);
                    }
                }
            }
            "hearing" => self.voice_begins(),
            "quiet" => {
                (self.listener.talking_since, self.listener.quiet_since) = (0.0, now);
                self.spell();
                self.watch_ear();
            }
            "nothing" => self.no_words(event["told"] == true),
            "state" if !self.works() => self.status(&text),
            "notice" => {
                self.heed(false, false);
                if self.listener.asleep {
                    return;
                }
                self.show(&text, 300);
                self.listener.late = if text.contains("too long ago") {
                    self.listener.late + 1
                } else {
                    0
                };
                if self.listener.late > 1 {
                    self.listener.late = 0;
                    self.use_processor(); // the graphics card does not keep up on this PC
                }
            }
            "faint" if !self.listener.asleep => {
                self.log_noise("words, but much quieter than the user");
                self.heed(false, false);
                self.rest();
                let name = self.called.now().to_owned();
                self.flash(&format!("Too quiet. Say “{name}” first"), 2.6);
                if now - self.listener.faint < 12.0 {
                    let told = format!("I hear you only faintly. Please start with “{name}”.");
                    self.show(&told, 300);
                    self.listener.faint = 0.0;
                } else {
                    self.listener.faint = now;
                }
            }
            "usage" => self.record_use(&event["meters"]),
            "error" if !self.use_processor() => {
                let why = match text.as_str() {
                    "" => "Listening stopped working.",
                    why => why,
                };
                self.end_listening(why);
            }
            "loading" => self.watch_ear(), // the first time after the PC was started, the model takes long to load
            "retry" => self.reconnect_ear(),
            "partial" if !text.is_empty() && !self.listener.resting => {
                self.words_come(&text, paused);
            }
            "final" if !text.is_empty() => {
                let l = &mut self.listener;
                (l.failures, l.late, l.quiet_since) = (0, 0, 0.0);
                l.unheard.clear();
                if now - l.unheard_told > 60.0 {
                    l.unheard_told = 0.0;
                }
                self.calm("ear.watch");
                self.listener.letters = event["letters"].as_str().unwrap_or("").to_owned();
                self.listener.took = event["ms"].as_i64().unwrap_or(0);
                self.phrase(text);
                let l = &mut self.listener;
                (l.began, l.took) = (0.0, 0);
                l.letters.clear();
                self.heed(false, false);
                self.dictation_settle();
            }
            _ => {}
        }
    }

    /// Somebody begins to speak.
    fn voice_begins(&mut self) {
        let now = self.now;
        self.calm("ear.watch");
        (self.listener.talking_since, self.listener.quiet_since) = (now, 0.0);
        self.spell();
        let gap = if self.speaks() {
            0.0
        } else {
            now - self.voice.ended
        };
        if self.listener.starts.len() == 20 {
            self.listener.starts.pop_front();
        }
        self.listener.starts.push_back((now, gap));
        if self.listener.asleep || self.listener.resting {
            return;
        }
        let words = self.float.pill.words.clone();
        self.float.say(&words, Some(Mood::Hearing), now);
        self.float.caption.linger(now);
        self.heed(true, false);
        self.plan.opening.clear();
        if self.speaks() && self.listener.clean > 1 && self.listener.echoes == 0 {
            self.hush_voice(); // a headset: this can only be the user
        }
        self.listener.fresh = false;
        if self.enabled() {
            // Two at once would take half as long again. So it looks at the window in front itself only when no task process does
            if self.tasks.confirmation.is_some() || !self.prepare_worker(false) {
                self.wake_window();
            }
            self.world.warm(false);
        }
    }

    /// A browser lists its buttons and names only from the first question on.
    fn wake_window(&mut self) {
        let body = self.body();
        let look = move || {
            let front = body.front_window();
            let nobody = Default::default();
            if let Some(win) =
                front.filter(|win| xenode_hands::named::usable(&body, win, &nobody, false))
            {
                _ = xenode_hands::named::visible(&*body.world, &win, &[]);
            }
        };
        self.aside(Box::new(look), |_, ()| {});
    }

    /// It was a voice or a sound, and no words were in it. `told`: the ear has said why.
    fn no_words(&mut self, told: bool) {
        self.log_noise("a voice or a sound, and no words in it");
        self.heed(false, false);
        self.dictation_settle();
        self.rest();
        self.calm("ear.watch");
        let now = self.now;
        let l = &mut self.listener;
        l.quiet_since = 0.0;
        let (_, gap) = l.starts.pop_front().unwrap_or((0.0, 0.0));
        if l.asleep || gap < 0.8 || told || self.private_on() {
            return;
        }
        let l = &mut self.listener;
        l.unheard.retain(|at| now - at < 15.0);
        l.unheard.push(now);
        if l.unheard.len() > 1 && l.unheard_told == 0.0 {
            l.unheard_told = now; // once, until something was understood: the television may be on
            self.show("I did not understand that. Please say it again.", 300);
        }
    }

    /// The words of a sentence so far. `paused`: they have stopped for a moment.
    fn words_come(&mut self, text: &str, paused: bool) {
        let asleep = self.listener.asleep;
        if !asleep {
            self.heed(true, true);
        }
        if !asleep && self.speaks() && interrupts(text, &self.voice.echo(self.now)) {
            self.hush_voice(); // somebody talks into it: no need to wait until they have finished
        }
        if !self.voice.said.is_empty() || asleep || self.private_on() {
            return;
        }
        let shown = self.fit(text);
        self.float.say(&shown, Some(Mood::Hearing), self.now);
        if self.setup.on {
            return;
        }
        let said = self.called.plain(text);
        self.begin_early(&said, false, paused);
        self.dictation_partial(&said, paused);
        if paused && !self.listener.fresh && self.enabled() {
            self.listener.fresh = true;
            if self.tasks.confirmation.is_none() {
                self.prepare_worker(true);
            }
        }
    }

    /// One finished phrase.
    fn phrase(&mut self, text: String) {
        let (began, gap) = self.listener.starts.pop_front().unwrap_or((0.0, 0.0));
        // The app's own words are in the phrase only when it talked then, or a moment before. An answer of a word or two may well repeat its
        // question: “Do you mean Notepad?” – “Notepad.”
        self.listener.began = began;
        let most = if text.words().len() > 2 { 0.8 } else { 0.2 };
        let near = gap < most || self.voice.said.iter().any(|one| one.0 > began);
        let echo = if near {
            self.voice.echo(self.now)
        } else {
            String::new()
        };
        let mut shown = text;
        if !echo.is_empty() {
            let mine = without_echo(&shown, &echo);
            if mine != shown {
                self.listener.echoes += 1;
            } else if self.listener.echoes == 0 {
                self.listener.clean += 1;
            }
            shown = mine;
            if shown.is_empty() {
                return self.advance();
            }
        }
        // “Hey Ada, …” is “Freefall, …” from here on
        let mut text = self.called.plain(&shown);
        if shown != text && !self.private_on() {
            self.write_log("CALLED", &shown, "");
        }
        if bare(&text) == "emergency stop" {
            // Asleep, while something private is said, without a plan: it always works
            if !self.mine(&text) {
                self.hear(&text, true);
            }
            return;
        }
        if self.listener.asleep || self.listener.resting {
            let Some(rest) = own::called(&text) else {
                if STOP.contains(&bare(&text).as_str()) && self.works() {
                    self.stop();
                } else if self.listener.resting {
                    self.status("Listening");
                }
                return;
            };
            if self.listener.asleep {
                self.wake();
            }
            self.attend();
            if rest.is_empty() || own::WAKE.contains(&bare(&rest).as_str()) {
                return self.show("I am listening.", 300);
            }
            (shown, text) = (text, rest);
        }
        if self.private_on() {
            // A password or a code: neither shown nor kept nor sent
            let said = match self.listener.letters.as_str() {
                "" => text,
                letters => letters.to_owned(),
            };
            return self.private_take(&said);
        }
        self.hush_voice(); // the user talks: be quiet
        self.float.caption.linger(self.now);
        let shown = self.fit(&shown);
        self.float.say(&shown, Some(Mood::Working), self.now);
        // During the first start nothing goes any further than this
        if self.setup.on && (self.mine(&text) || self.setup_hear(&text) || self.setup.on) {
            return;
        }
        if self.mine(&text) {
            return self.meant(true);
        }
        if self.enabled() {
            return self.hear(&text, true);
        }
        self.without_plan(text);
    }

    // ---- without a plan: one question at a time

    fn without_plan(&mut self, mut text: String) {
        let key = bare(&text);
        if self.tasks.confirmation.is_some() && (agreed(&key) || refused(&key)) {
            return self.decide(agreed(&key));
        }
        let key = re!(r"[^\w ]").sub("", &text.casefold());
        let key = key.bare();
        let ends = [
            "pause",
            "cancel task",
            "stop the task",
            "stop that",
            "cancel it",
        ];
        if stop_phrase(&text) || ends.contains(&key) {
            if self.tasks.job.is_some() {
                self.stop_by_voice();
            }
            self.end_modes();
            self.listener.previous.clear();
            self.listener.pending.clear();
            self.pending = None;
            return self.status("Listening");
        }
        if key.is_empty()
            || self.tasks.confirmation.is_some()
            || self.welcome_is_open()
            || !withheld(&text, "").is_empty()
        {
            return self.caption("Command skipped. Check the active window or request.");
        }
        let previous = &self.listener.previous;
        if !previous.is_empty() && !sensitive(previous) {
            text = correct(&text, previous);
        }
        if self.tasks.job.is_some() {
            self.stop_by_voice();
        }
        self.listener.pending = text;
        self.ask_next();
    }

    fn ask_next(&mut self) {
        if !self.listener.active || self.tasks.job.is_some() || self.listener.pending.is_empty() {
            return;
        }
        let text = std::mem::take(&mut self.listener.pending);
        if self.closing || !self.allowed() || !self.can_run() {
            return;
        }
        self.listener.previous.clone_from(&text);
        self.start_question(&text);
        if self.tasks.job.is_none() {
            self.tell_result();
        }
    }

    /// A question without a plan is over.
    pub(crate) fn question_told(&mut self) {
        if !self.listener.active {
            return;
        }
        self.status("Listening");
        if self.listener.pending.is_empty() {
            self.tell_result();
        } else {
            self.after(0.0, Desk::ask_next);
        }
    }

    fn tell_result(&mut self) {
        let Some(text) = self.came_of_it() else {
            return;
        };
        self.caption(&text);
        if withheld(&text, "").is_empty() {
            let text = self.named(&text);
            self.speak_out(&text, 160);
        }
    }
}
