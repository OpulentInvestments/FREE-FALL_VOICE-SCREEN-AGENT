//! Words for the app itself: sleep, wake up, help, say that again. They need no plan, no model and no internet. And the questions that it asks
//! about itself.

use crate::Desk;
use xenode_float::field::Shape;
use xenode_mind::{
    called::Called,
    intent::{differs, only_names},
    mind::{State, agreed, bare, refused},
    product,
};
use xenode_py::{re, text::Str};

pub type Answer = Box<dyn FnOnce(&mut Desk, bool)>;

pub struct Question {
    pub text: String,
    then: Answer,
    /// A no is told to whoever has asked. Else it is only heard.
    minds: bool,
    /// What the answer has to name, like "delete".
    act: String,
}

#[derive(Default)]
pub struct Own {
    pub question: Option<Question>,
    since: f64,
    repeated: bool,
    /// What was heard before the question about it.
    pub(crate) before: String,
}

pub(crate) const SLEEP: &[&str] = &[
    "sleep",
    "stop listening",
    "stop listening to me",
    "you can stop listening",
    "go to sleep",
    "sleep now",
    "stand by",
    "voice sleep",
    "turn off the microphone",
    "turn off the mic",
    "turn off my microphone",
    "turn off my mic",
    "mute microphone",
    "mute the microphone",
    "mute the mic",
    "mute mic",
    "mic off",
    "microphone off",
    "pause listening",
];
pub const WAKE: &[&str] = &[
    "wake up",
    "start listening",
    "listen to me",
    "listen",
    "voice wake up",
    "turn on the microphone",
    "turn on the mic",
    "unmute the microphone",
    "unmute the mic",
    "microphone on",
    "mic on",
    "resume listening",
    "are you there",
    "freefall",
    "free fall",
];
pub(crate) const REPEAT: &[&str] = &[
    "say that again",
    "say it again",
    "what did you say",
    "pardon",
    "come again",
    "repeat what you said",
    "what was that",
    "say again",
    "can you say that again",
    "could you say that again",
    "read it again",
    "read that again",
];
pub(crate) const MORE: &[&str] = &[
    "read on",
    "read more",
    "tell me more",
    "keep reading",
    "go on reading",
    "whats the rest",
    "the rest",
];
pub(crate) const HELP: &[&str] = &[
    "help",
    "help me",
    "what can i say",
    "what can you do",
    "show commands",
    "what are the commands",
    "i need help",
    "how does this work",
    "how do you work",
    "options",
];
pub(crate) const STATE: &[&str] = &[
    "what are you doing",
    "how far are you",
    "whats happening",
    "what is happening",
    "are you done",
    "are you still working",
    "status",
    "are you working",
    "whats going on",
    "what is going on",
    "are you listening",
];
/// These are about the screen, when the app does nothing.
const SCREEN: &[&str] = &[
    "whats happening",
    "what is happening",
    "whats going on",
    "what is going on",
];
pub(crate) const DID: &[&str] = &[
    "what did you do",
    "what have you done",
    "what did you just do",
    "what was the last thing you did",
    "what happened",
    "did it work",
];
pub(crate) const HEARD: &[&str] = &[
    "what did you hear",
    "what did i say",
    "what did you understand",
];

pub(crate) const MODES: &[(&str, &str)] = &[
    ("drive mode", "drive"),
    ("switch to drive mode", "drive"),
    ("use drive mode", "drive"),
    ("view mode", "view"),
    ("switch to view mode", "view"),
    ("use view mode", "view"),
];

/// Asleep, it listens for its name and for “wake up”. The request that came with it, "" for none, or None when it was not called.
pub fn called(text: &str) -> Option<String> {
    if WAKE.contains(&bare(text).as_str()) {
        return Some(String::new());
    }
    let name = re!(
        r"^\W*(?:(?:hey|hi|ok|okay)\W+)?(?:freefall|free fall)\b\W*",
        "i"
    )
    .search(text)?;
    // “Freefall's mail” is about it, and calls nobody
    let called = name[0].low().replace(' ', "");
    let rest = || text[name.end()..].bare().to_owned();
    called.strip(",.!? ").ends_with("freefall").then(rest)
}

/// Like `bare`, with the name left in: “close” and “close Freefall” are not the same.
pub fn exact(text: &str, name: &Called) -> String {
    let text = re!(r"[^\w ]").sub("", &name.by_name(text).casefold());
    let text = text.squash().replace("free fall", "freefall");
    re!(r"^(?:please|can you|could you) | please$").sub("", &text)
}

/// What is asked of the app about itself.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Wish {
    Restart,
    Close,
    Mode(&'static str),
    Sleep,
    Repeat,
    More,
    Help,
    Did,
    Wake,
    State { screen: bool },
    Heard,
}

pub(crate) fn wish(text: &str, name: &Called) -> Option<Wish> {
    let (key, name) = (bare(text), exact(text, name));
    let (key, name) = (key.as_str(), name.as_str());
    let has = |all: &[&str]| all.contains(&key);
    // “Okay bye bye, stop listening”: it stands at the end, and nobody else is told to
    let ends = re!(r"(?:^|\W)(?:stop listening|go to sleep)\W*$", "i").has(text)
        && text.words().len() <= 14
        && !re!(
            r"\b(?:don['’]?t|do not|never|if|when|whether|to stop|to go|why|did|does|you|him|her|them|they|he|she|and)\b",
            "i"
        )
        .has(text);
    Some(match name {
        "restart freefall" | "restart yourself" | "start freefall again" | "freefall restart" => {
            Wish::Restart
        }
        "close freefall" | "quit freefall" | "exit freefall" | "end freefall"
        | "turn off freefall" | "shut down freefall" => Wish::Close,
        _ => match key {
            _ if let Some(mode) = MODES.iter().find(|one| one.0 == key) => Wish::Mode(mode.1),
            _ if has(SLEEP) || ends => Wish::Sleep,
            _ if has(REPEAT) => Wish::Repeat,
            _ if has(MORE) => Wish::More,
            _ if has(HELP) => Wish::Help,
            _ if has(DID) => Wish::Did,
            _ if has(WAKE) && !matches!(key, "listen" | "freefall" | "free fall")
                || matches!(name, "freefall" | "hey freefall") =>
            {
                Wish::Wake
            }
            _ if has(STATE) => Wish::State {
                screen: has(SCREEN),
            },
            _ if has(HEARD) => Wish::Heard,
            _ => return None,
        },
    })
}

impl Desk {
    /// The last steps, and how each of them ended.
    pub(crate) fn did(&self) -> String {
        let how = |state: State| match state {
            State::Done => "done",
            State::Unsure => "not checked",
            State::Failed => "did not work",
            State::Skipped => "left out",
            State::Active => "still at work",
            State::Todo => "still to come",
            State::Waiting => "waiting for you",
        };
        let steps = self.plan.steps.iter();
        let steps: Vec<_> = steps
            .filter(|one| !["say", "ask"].contains(&one.kind()))
            .collect();
        let told: Vec<String> = steps[steps.len().saturating_sub(5)..]
            .iter()
            .map(|one| {
                let label = product::theirs(&one.what.label());
                format!("{label}: {}.", how(one.state()))
            })
            .collect();
        if told.is_empty() {
            "I have not done anything yet.".into()
        } else {
            told.join(" ")
        }
    }

    pub(crate) fn state_told(&self) -> String {
        let plan = &self.plan;
        if let Some(step) = plan.active() {
            let now = match step.what.note.as_str() {
                "" => String::new(),
                note => format!(" Right now: {note}."),
            };
            let label = product::theirs(&step.what.label());
            return format!("I am working on this: {label}.{now}");
        }
        if plan.thinking {
            return "I am thinking about what you said.".into();
        }
        if self.pending.is_some() || !plan.asked.is_empty() {
            let asked = if plan.asked.is_empty() {
                &plan.told
            } else {
                &plan.asked
            };
            return format!("I am waiting for your answer. {asked}");
        }
        match plan.hold.as_str() {
            "" => "Nothing right now. I am listening.".into(),
            hold => hold.to_owned(),
        }
    }

    /// The app itself asks something. `then(true or false)`. `act`: what the answer has to name, like "delete". Only a clear yes does it.
    pub fn question(
        &mut self,
        text: &str,
        act: &str,
        then: impl FnOnce(&mut Desk, bool) + 'static,
    ) {
        self.ask_own(text, act, true, then);
        self.arrange();
    }

    /// The same, when a no needs nobody: it is only acknowledged.
    pub(crate) fn ask_own(
        &mut self,
        text: &str,
        act: &str,
        minds: bool,
        then: impl FnOnce(&mut Desk, bool) + 'static,
    ) {
        self.own.question = Some(Question {
            text: text.to_owned(),
            then: Box::new(then),
            minds,
            act: act.to_owned(),
        });
        (self.own.since, self.own.repeated) = (self.now, false);
        self.every("own.question", 5.0, Desk::question_waits);
        self.every("own.buttons", 0.5, Desk::buttons_go);
        self.tell(text, 400);
    }

    /// It was answered by voice, or is too old: the two buttons go away.
    fn buttons_go(&mut self) {
        if self.own.question.is_none() {
            self.calm("own.buttons");
            if self.tasks.confirmation.is_none() && self.float.field.shape == Shape::Ask {
                self.arrange();
            }
        }
    }

    /// Without an answer it is asked once more after a minute, and after five the answer is no.
    fn question_waits(&mut self) {
        let gone = self.now - self.own.since;
        let Some(question) = &self.own.question else {
            return self.calm("own.question");
        };
        if gone > 300.0 {
            self.question_stops();
        } else if gone > 60.0 && !self.own.repeated && !self.talking() {
            let text = question.text.clone();
            self.own.repeated = true;
            self.tell(&text, 400);
        }
    }

    /// “Stop”: nothing is asked any more, and the answer is no.
    pub(crate) fn question_stops(&mut self) {
        if let Some(asked) = self.own.question.take().filter(|one| one.minds) {
            (asked.then)(self, false);
        }
    }

    /// One of the two buttons.
    pub(crate) fn question_answered(&mut self, yes: bool) {
        if let Some(asked) = self.own.question.take()
            && (yes || asked.minds)
        {
            (asked.then)(self, yes);
        }
    }

    /// Whether these words were an answer.
    pub(crate) fn question_hears(&mut self, key: &str) -> bool {
        let Some(asked) = &self.own.question else {
            return false;
        };
        let (text, act, minds) = (asked.text.clone(), asked.act.clone(), asked.minds);
        if self.now - self.own.since > 300.0 {
            self.question_stops();
            if !agreed(key) {
                return false;
            }
            self.show(
                "That question is too old. Please tell me again what you want.",
                300,
            );
        } else if agreed(key) || !act.is_empty() && only_names(key, &act, &text) && !refused(key) {
            if differs(key, &act, &text) {
                self.tell(&text, 400);
            } else if 0.0 < self.listener.began && self.listener.began < self.own.since {
                self.show("Please say that again.", 300); // it was said before the question
            } else {
                self.question_answered(true);
            }
        } else if refused(key) {
            self.question_answered(false);
            if !minds {
                self.show("Okay, I won't.", 300);
            }
        } else if key.words().len() <= 3 || REPEAT.contains(&key) {
            self.tell(&text, 400);
        } else {
            self.question_stops(); // something else is wanted now
            return false;
        }
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_knows_when_it_is_meant() {
        assert_eq!(called("wake up"), Some(String::new()));
        assert_eq!(
            called("Hey Freefall, open my mail"),
            Some("open my mail".into())
        );
        assert_eq!(called("open my mail"), None);
        assert_eq!(called("Freefall's mail"), None);
        let ada = Called::new("Ada");
        let wish = |text| wish(text, &ada);
        assert_eq!(wish("Please close Freefall."), Some(Wish::Close));
        assert_eq!(wish("Close Ada"), Some(Wish::Close));
        assert_eq!(wish("close"), None);
        assert_eq!(wish("Okay bye bye, stop listening"), Some(Wish::Sleep));
        assert_eq!(wish("Tell him to stop listening"), None);
        assert_eq!(wish("what's going on"), Some(Wish::State { screen: true }));
    }
}
