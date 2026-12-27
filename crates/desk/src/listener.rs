//! What listens, as the desk knows it: whether the microphone is on, who understands the voice, and what is said and shown.

use crate::Desk;
use xenode_cloud::office;
use xenode_glass::look::Mood;
use xenode_mind::withheld::withheld;
use xenode_py::text::Str;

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
    pub(crate) provider: String,
    /// The process that listens is there.
    pub up: bool,
    /// When the phrase began that is being dealt with.
    pub(crate) began: f64,
    /// Milliseconds from the last sound of that phrase to its words.
    pub took: i64,
    /// The sound of this PC is being taken out of what the microphone hears.
    pub cleaning: bool,
    /// The last time that something was meant for the app, and how many phrases since then were not.
    pub(crate) wanted_at: f64,
    pub(crate) strangers: u32,
    pub talking_since: f64,
    pub quiet_since: f64,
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
            }
        }
        self.tip = format!("Freefall · {text}");
        self.tray();
        let (text, now) = (self.named(&text), self.now);
        self.float.say(&text, Some(mood), now);
        self.arrange();
    }

    pub(crate) fn sleep(&mut self) {
        self.listener.asleep = true;
        let told = format!(
            "Okay, I am asleep. Say “Hey {}” or “wake up” when you need me.",
            self.called.now()
        );
        self.show(&told, 300);
        self.status("Asleep");
    }

    pub(crate) fn wake(&mut self) {
        self.listener.asleep = false;
        self.status("Listening");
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

    /// Whether the last phrase was for the app. The plan knows that when it has understood it.
    pub(crate) fn meant(&mut self, ok: bool) {
        if ok {
            (self.listener.wanted_at, self.listener.strangers) = (self.now, 0);
        } else {
            self.listener.strangers += 1;
        }
    }

    /// They have paused, and the words are on their way.
    pub(crate) fn writing(&self) -> bool {
        let since = self.listener.quiet_since;
        since > 0.0 && self.now - since < 2.5
    }

    /// Whether it is found out in every phrase which language it is. Only Sarvam can do that.
    pub fn any_language(&self) -> bool {
        self.pays_for_the_ear() && self.s.on_or("speech_auto", true)
    }

    /// The user is speaking right now.
    pub(crate) fn talking(&self) -> bool {
        let since = self.listener.talking_since;
        since > 0.0 && self.now - since < 60.0
    }

    /// What the pill may show of a phrase: a password or a code never, as somebody else may be looking. Then it only goes on listening.
    pub(crate) fn fit(&self, text: &str) -> String {
        if text.size() < 4000 && !withheld(text, "").is_empty() {
            "Listening".into()
        } else {
            text.to_owned()
        }
    }
}
