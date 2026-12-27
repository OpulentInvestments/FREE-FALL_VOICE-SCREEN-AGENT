//! What listens, as the desk knows it: whether the microphone is on, who understands the voice, whether only its name counts right now, and
//! what of all that is shown. The session itself is in ear.rs.

use crate::{
    Desk,
    world::{Ear, Heard, Microphone},
};
use std::collections::VecDeque;
use xenode_cloud::office;
use xenode_glass::look::Mood;
use xenode_mind::{spoken::wants, tongues, withheld::withheld};
use xenode_py::text::Str;

/// So many phrases in a row that were not for the app, and it is the television or a talk in the room.
const STRANGERS: u32 = 4;
/// Seconds in which what was heard just before still belongs to the next words.
const FRESH: f64 = 30.0;

/// An ear process, by its number. What a waiting one has told is kept until it is its turn.
pub struct Process {
    pub number: u64,
    pub ear: Box<dyn Ear>,
    pub told: Vec<Heard>,
}

#[derive(Default)]
pub struct Listener {
    /// The microphone is on.
    pub active: bool,
    /// It is meant to be on.
    pub wanted: bool,
    pub asleep: bool,
    pub muted: bool,
    /// Nobody has wanted anything for a while: only its name counts.
    pub resting: bool,
    /// "Listening", "No microphone", "Getting ready…"
    pub state: String,
    /// Who thinks, since it began to listen.
    pub provider: String,
    /// The process that listens is there.
    pub up: bool,
    /// The processor listens, after the graphics card has failed.
    pub slow: bool,
    /// Since when it is off although it is wanted. 0: it is on.
    pub lost: f64,
    /// Since when the PC is locked, or shows a screen of Windows itself.
    pub away: f64,
    /// That was told.
    pub announced: bool,

    pub mic: Option<Box<dyn Microphone>>,
    pub process: Option<Process>,
    /// One that is loaded before it is needed.
    pub spare: Option<Process>,
    pub keep: bool,
    pub count: u64,
    /// After the welcome it goes on with this.
    pub later: bool,
    /// The pause that the ear was started with.
    pub paced: f64,
    pub failures: u32,
    pub garbled: u32,
    /// Heard, and not handed on yet.
    pub sound: Vec<u8>,
    /// When the microphone gave something the last time.
    pub last_sound: f64,

    /// When the phrase began that is being dealt with.
    pub began: f64,
    /// Milliseconds from the last sound of that phrase to its words.
    pub took: i64,
    /// The same phrase in English letters, when a password or a code was asked for.
    pub letters: String,
    /// Of each phrase: when it began, and how long after the last word of the app.
    pub starts: VecDeque<(f64, f64)>,
    pub talking_since: f64,
    pub quiet_since: f64,
    /// So often the voice of the app came back through the microphone, and so often it did not.
    pub echoes: u32,
    pub clean: u32,
    /// The screen was looked at once more, as they paused.
    pub fresh: bool,
    /// When something was not understood lately, and when that was told.
    pub unheard: Vec<f64>,
    pub unheard_told: f64,
    pub faint: f64,
    pub late: u32,
    /// Without a plan: what comes next, and what was asked before.
    pub pending: String,
    pub previous: String,

    /// The last time that something was meant for the app, and how many phrases since then were not.
    pub wanted_at: f64,
    pub strangers: u32,
    /// What the ear process sees without a line: letters count now, and nothing may leave this PC.
    pub signs: Option<(bool, bool)>,
}

/// The name of a sign that the ear process looks at. `what`: "letters", "here" or "own".
pub fn sign(what: &str) -> String {
    format!(
        r"Local\{}-{what}-{}",
        xenode_home::name(),
        std::process::id()
    )
}

impl Listener {
    /// The sound of this PC is being taken out of what the microphone hears.
    pub(crate) fn cleaning(&self) -> bool {
        self.mic.as_ref().is_some_and(|mic| mic.cleaning())
    }
}

impl Desk {
    /// The address of the speech server, when that listens. Else "": the speech model of this PC does.
    pub fn far(&self) -> String {
        let server = self.s.text("ear_server");
        if !server.is_empty() && (self.s.on("ear_far") || !self.world.speech_model()) {
            server.to_owned()
        } else {
            String::new()
        }
    }

    /// Whether every second of listening costs something: Sarvam, with a key of one's own or with the credits of the plan.
    pub fn pays_for_the_ear(&self) -> bool {
        matches!(self.far().as_str(), "sarvam" | office::NAME)
    }

    /// Whether it is found out in every phrase which language it is. Only Sarvam can do that.
    pub fn any_language(&self) -> bool {
        self.pays_for_the_ear() && self.s.on_or("speech_auto", true)
    }

    /// Seconds of silence that end a phrase, by the settings. 0: as the ear thinks best.
    pub(crate) fn pace(&self) -> f64 {
        self.s.number("pause")
    }

    /// What the ear process is told when it starts.
    pub fn how(&self) -> Vec<String> {
        let mut all = vec![
            std::process::id().to_string(),
            "--asked".into(),
            sign("letters"),
            "--called".into(),
            self.called.name().into(),
            "--words".into(),
            xenode_home::file("words.txt").display().to_string(),
            "--pause".into(),
            match self.s.get("pause") {
                pause if self.pace() > 0.0 => pause.to_string(),
                _ => "0".into(),
            },
            "--language".into(),
            tongues::code(self.s.text("speech")).into(),
        ];
        if self.listener.slow {
            all.push("--processor".into());
        }
        let far = self.far();
        if !far.is_empty() {
            for one in [
                "--server",
                &far,
                "--here",
                &sign("here"),
                "--own",
                &sign("own"),
            ] {
                all.push(one.into());
            }
        }
        if self.any_language() {
            all.push("--auto".into());
        }
        all
    }

    // ---- what is shown

    /// What goes on with the ear: the pill and the tray show it.
    pub(crate) fn status(&mut self, text: &str) {
        self.listener.state = text.to_owned();
        let text = if self.listener.asleep { "Asleep" } else { text };
        let mut mood = match text {
            "Asleep" | "Getting ready…" | "Reconnecting…" => Mood::Asleep,
            _ => Mood::Listening,
        };
        let mut text = text.to_owned();
        if text == "Listening" {
            if self.listener.resting {
                (text, mood) = (format!("Say “Hey {}”", self.called.now()), Mood::Asleep);
            } else if self.account_on() {
                text = "Say the code".into();
            } else if self.dictation_on() {
                text = crate::dictation::LABEL.into();
            }
        }
        self.tip = format!("Freefall · {text}");
        self.tray();
        let (text, now) = (self.named(&text), self.now);
        self.float.say(&text, Some(mood), now);
        self.controls();
    }

    /// The pill shows again what goes on: nothing came of the voice.
    pub(crate) fn rest(&mut self) {
        if self.works() || self.pending.is_some() {
            return self.remark("");
        }
        let state = match self.listener.state.as_str() {
            known @ ("Listening" | "Asleep" | "Getting ready…" | "Reconnecting…") => {
                known.to_owned()
            }
            _ => "Listening".into(),
        };
        self.status(&state);
    }

    /// What the pill may show of a phrase: a password or a code never, as somebody else may be looking. Then it only goes on listening.
    pub(crate) fn fit(&self, text: &str) -> String {
        let (then, last) = &self.plan.heard;
        let last = if self.now - then < FRESH {
            last.as_str()
        } else {
            ""
        };
        if self.private_about_to() || text.size() < 4000 && !withheld(text, last).is_empty() {
            "Listening".into()
        } else {
            text.to_owned()
        }
    }

    // ---- asleep, and awake

    /// It listens on, but only for its name and for “wake up”.
    pub(crate) fn sleep(&mut self) {
        self.listener.asleep = true;
        self.listener.pending.clear();
        let told = format!(
            "Okay, I am asleep. Say “Hey {}” or “wake up” when you need me.",
            self.called.now()
        );
        self.show(&told, 300);
        self.status("Asleep");
    }

    pub(crate) fn wake(&mut self) {
        self.listener.asleep = false;
        (self.listener.wanted_at, self.listener.strangers) = (self.now, 0);
        self.status("Listening");
    }

    // ---- who is meant

    /// Whether the last phrase was for the app. The plan knows that when it has understood it.
    pub fn meant(&mut self, ok: bool) {
        if ok {
            (self.listener.wanted_at, self.listener.strangers) = (self.now, 0);
            self.world.owned();
        } else {
            self.listener.strangers += 1;
        }
    }

    /// Every sentence that goes to a server costs something, also one from the television. So after a while without a request only the name of
    /// the app counts, and that is found out on this PC. It changes only while nobody talks: a sentence is not cut in two.
    pub fn calm_down(&mut self) {
        if self.talking() || self.writing() {
            return;
        }
        let enough = self.over_the_day(); // for today: only what it is called for
        let minutes = if enough {
            0.4
        } else {
            self.s.number_or("rest_after", 3.0)
        };
        let mut gone = self.now - self.listener.wanted_at;
        let asleep = self.listener.asleep;
        let busy = asleep
            || self.setup.on
            || self.tasks.job.is_some()
            || !self.idle()
            || self.mode_is_on();
        if busy && !asleep {
            (self.listener.wanted_at, gone) = (self.now, 0.0); // the time counts from when the last thing is over
        }
        let strange = self.listener.strangers >= STRANGERS && gone > 20.0;
        let rest =
            minutes != 0.0 && !self.far().is_empty() && !busy && (gone > minutes * 60.0 || strange);
        if rest == self.listener.resting {
            return;
        }
        self.listener.resting = rest;
        if rest {
            let about = format!(
                "after {gone:.0} s, {} phrases were not for Freefall",
                self.listener.strangers
            );
            let about = self.named(&about);
            self.write_log("RESTS", "", &about);
            let (today, name) = (self.world.day(), self.called.now().to_owned());
            let told = self.s.number("rest_told");
            if enough && self.s.text("limit_told") != today {
                self.s.put("limit_told", today);
                self.show(&format!("You have used what you allow for one day. Until midnight I only react to “Hey {name}”. You can change this in Settings, Plan."), 300);
            } else if !enough && told < 2.0 {
                self.s.put("rest_told", told as i64 + 1);
                self.show(&format!("I only listen for my name now, so that a television or other people cost you nothing. Say “Hey {name}” and what you want. You can change this in Settings, Voice."), 300);
            }
        }
        self.status("Listening");
    }

    /// Somebody has called it: everything counts again.
    pub fn attend(&mut self) {
        (self.listener.wanted_at, self.listener.strangers) = (self.now, 0);
        self.listener.resting = false;
        self.status("Listening");
    }

    /// The ear learns whether the next words are a password or a code. Then letters count, and not the language around them. It is told before
    /// somebody begins to talk: a server, when it listens, gets the sound at once.
    pub fn spell(&mut self) {
        let question = match &self.pending {
            Some(one) => one.1.as_str(),
            None => &self.plan.asked,
        };
        let on = self.private_on();
        let secret = !on && self.private_about_to() || !wants(question).is_empty();
        let l = &self.listener;
        let here = l.asleep || l.resting || secret || on && self.private_hidden();
        let signs = (on || secret, here);
        if self.listener.signs != Some(signs) {
            self.listener.signs = Some(signs);
            self.world.signs(signs.0, signs.1);
        }
    }

    /// The user is speaking right now.
    pub fn talking(&self) -> bool {
        let since = self.listener.talking_since;
        since > 0.0 && self.now - since < 60.0
    }

    /// They have paused, and the words are on their way.
    pub fn writing(&self) -> bool {
        let since = self.listener.quiet_since;
        since > 0.0 && self.now - since < 2.5
    }
}
