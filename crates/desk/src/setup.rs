//! The app is set up and changed by voice, from the first start on. Nothing here needs a model or the internet.
//!
//! The first start listens at once, on this PC, before anything is allowed. Its three pages are in welcome.rs.

use crate::{
    Desk,
    own::exact,
    signin::{self, How, Point},
};
use serde_json::{Value, json};
use xenode_glass::colours;
use xenode_mind::{
    called,
    mind::{STOP, agreed, bare, refused},
    styles, tongues,
};
use xenode_py::{Re, re, text::Str};

/// Seconds until a changed voice or ear goes back without an answer.
const BACK: f64 = 20.0;
const KEEP: &[&str] = &[
    "keep it",
    "keep that",
    "keep it like this",
    "keep it like that",
    "leave it",
    "leave it like this",
    "leave it like that",
    "thats better",
    "that is better",
    "better",
    "much better",
];
const UNDO: &[&str] = &["change it back", "put it back", "as it was", "as before"];
const SETTINGS: &[&str] = &[
    "freefall settings",
    "open freefall settings",
    "open the freefall settings",
    "show freefall settings",
    "open settings of freefall",
    "open your settings",
    "show your settings",
    "your settings",
];
const ALL: &[&str] = &[
    "show all commands",
    "all commands",
    "show the whole list",
    "show the list",
    "list all commands",
    "show everything i can say",
];
pub const LIST: &[&str] = &[
    "What you can say. Your own words work as well.",
    "Apps: open Notepad, switch to Edge, close this window, show the desktop",
    "Web: search the web for …, open a new tab, go back, read this page",
    "On the screen: click Save, scroll down, press Enter, zoom in",
    "Text: type …, undo that, select everything, copy that, save it",
    "Much text: start dictation, scratch that, correct …, replace … with …, stop dictation",
    "Things without a name: show numbers, show grid, start scrolling, hold shift, drag … to …",
    "Signing in: log me in, save a login, make a new password, read in the code",
    "Memory: remember that …, what do you know about me, forget …, when I say …, open …",
    "Sound: louder, quieter, mute, volume 40, pause the music",
    "While I work: stop, wait, continue, skip that, try again",
    "About me: what are you doing, what did you do, say that again, read on",
    "My ear: go to sleep, wake up, wait longer, wait less",
    "My answers: I write them. Voice on, voice off, speak slower, speak louder",
    "Credits: my credits, buy credits, redeem code …, connect my account",
    "Captions: larger captions, smaller captions, captions at the top, at the bottom",
    "Settings: Freefall settings, set up hands-free, start with Windows, check my sign-in",
    "Help: what can I say, show all commands",
    "Freefall: drive mode, view mode, restart Freefall, close Freefall",
];

/// Something that is changed step by step: every step that there is, the first value, and what is said about up, down and no further.
struct Steps {
    key: &'static str,
    steps: &'static [f64],
    first: f64,
    more: &'static str,
    less: &'static str,
    end: &'static str,
    /// Without it nobody may be understood any more: it needs an answer.
    proves: bool,
}

const STEPS: [Steps; 5] = [
    Steps {
        key: "voice_rate",
        steps: &[-9.0, -7.0, -5.0, -3.0, -1.0, 1.0, 3.0, 5.0, 7.0, 9.0],
        first: 1.0,
        more: "I speak faster now.",
        less: "I speak slower now.",
        end: "I am already as fast or slow as I can be.",
        proves: true,
    },
    Steps {
        key: "voice_volume",
        steps: &[20.0, 40.0, 60.0, 80.0, 100.0],
        first: 100.0,
        more: "My voice is louder now.",
        less: "My voice is softer now.",
        end: "My voice is already at its end. Say “louder” to turn up the whole PC.",
        proves: true,
    },
    Steps {
        key: "pause",
        steps: &[0.0, 1.0, 1.5, 2.0, 2.5, 3.0],
        first: 0.0,
        more: "I wait longer now when you pause.",
        less: "I answer sooner now when you pause.",
        end: "That is already as far as it goes.",
        proves: true,
    },
    Steps {
        key: "voice_replies",
        steps: &[0.0, 1.0],
        first: 0.0,
        more: "I speak from now on.",
        less: "From now on I only show what I say, my questions too.",
        end: "That is how it is already.",
        proves: false,
    },
    Steps {
        key: "caption_size",
        steps: &[15.0, 19.0, 24.0, 30.0, 38.0],
        first: 15.0,
        more: "The captions are larger.",
        less: "The captions are smaller.",
        end: "That is already the last size.",
        proves: false,
    },
];

/// “Set up hands-free”, or the welcome once more.
fn begins() -> &'static Re {
    re!(
        r"(?:show |open )?(?:me )?(?:the )?welcome(?: page| again)?|(?:(?:start|run|begin|do) )?(?:the )?(?:hands ?free )?set ?up(?: (?:for )?hands ?free)?(?: mode)?|(?:turn on )?hands ?free(?: mode)?|turn on automatic drive"
    )
}

fn with_windows() -> &'static Re {
    re!(
        r"(?:start|open)(?: yourself| by yourself| automatically)? (?:with windows|with the (?:pc|computer)|when i sign in|at (?:login|sign ?in)|when windows starts)|start (?:by yourself|automatically)"
    )
}

fn signs_in() -> &'static Re {
    re!(
        r"check (?:my |the )?(?:sign ?in|login|log in)|can i (?:sign|log) in (?:by voice|without (?:my )?hands)"
    )
}

/// Whether one of these phrases is meant, so that nobody else gets it.
pub(crate) fn takes(key: &str) -> bool {
    KEEP.contains(&key)
        || ALL.contains(&key)
        || begins().is(key)
        || with_windows().is(key)
        || signs_in().is(key)
        || tune(key).is_some()
}

/// What is wanted of the voice, the ear or the captions: the setting, and a step or a place.
fn tune(key: &str) -> Option<(&'static str, &'static str)> {
    const SAY: &str = r"(?:speak|talk)s?(?: to me)?(?: a (?:bit|little))?";
    const CAPTION: &str = r"(?:the |your )?(?:captions?|subtitles?)";
    let all: [(String, &str, &str); 13] = [
        (
            format!(r"{SAY} (?:faster|quicker|more quickly)|(?:faster|quicker) voice|voice faster"),
            "voice_rate",
            "+",
        ),
        (
            // “speaks lower” is how it is heard
            format!(r"{SAY} (?:slower|more slowly|slowly)|(?:speak|talk)s (?:lower|lowly)|slower voice|voice slower"),
            "voice_rate",
            "-",
        ),
        (
            format!(r"{SAY} (?:louder|up|more loudly)|louder voice|voice louder"),
            "voice_volume",
            "+",
        ),
        (
            format!(r"{SAY} (?:softer|quieter|more quietly|more softly)|(?:softer|quieter) voice|voice (?:softer|quieter)"),
            "voice_volume",
            "-",
        ),
        (
            r"wait (?:a (?:bit|little) )?longer(?: for me)?|(?:give me|i need) more time|let me finish".into(),
            "pause",
            "+",
        ),
        (
            r"wait (?:a (?:bit|little) )?(?:less|shorter)|dont wait so long|react faster".into(),
            "pause",
            "-",
        ),
        (
            r"speak less|talk less|dont speak|stop reading (?:aloud|out loud)|voice off".into(),
            "voice_replies",
            "-",
        ),
        (
            r"speak more|talk more|speak (?:to me )?again|read aloud|voice on".into(),
            "voice_replies",
            "+",
        ),
        (
            format!(r"(?:larger|bigger) {CAPTION}|(?:make )?{CAPTION} (?:larger|bigger)"),
            "caption_size",
            "+",
        ),
        (
            format!(r"smaller {CAPTION}|(?:make )?{CAPTION} smaller"),
            "caption_size",
            "-",
        ),
        (
            format!(r"(?:put |move )?{CAPTION} (?:at |to |on )?(?:the )?top"),
            "caption_place",
            "top",
        ),
        (
            format!(r"(?:put |move )?{CAPTION} (?:at |to |on )?(?:the )?bottom"),
            "caption_place",
            "bottom",
        ),
        (
            format!(r"(?:put |move )?{CAPTION} (?:at |to |near |next to )?(?:the )?(?:mouse|pointer|cursor)"),
            "caption_place",
            "pointer",
        ),
    ];
    all.iter()
        .find(|one| Re::of(&one.0, "").is(key))
        .map(|one| (one.1, one.2))
}

#[derive(Default)]
pub struct Setup {
    /// The first start: listen on this PC although nothing is set up yet, and send nothing.
    pub on: bool,
    /// What was changed and has not proved itself, as it was before.
    old: Vec<(&'static str, Value)>,
    until: f64,
    hinted: f64,
    /// It listened before the welcome was opened, and it was set up before.
    heard: bool,
    before: bool,
}

impl Desk {
    // ---- the first start

    fn all_is_set(&self) -> bool {
        self.allowed()
            && self.mode() == "drive"
            && self.s.on("gemini_live_start")
            && self.s.on_or("gemini_continuous", true)
    }

    /// The welcome. When somebody closes it and nothing is set up yet, the app ends.
    pub fn begin_setup(&mut self) {
        if self.welcome_is_open() {
            return;
        }
        self.setup.before = self.s.on("onboarded");
        self.setup.heard = self.listener.wanted || self.listener.active;
        if !self.all_is_set() {
            self.setup.on = true;
            if !self.setup.heard {
                self.toggle_listening(); // it hears on this PC, and tells nobody
            }
        }
        self.open_welcome();
        self.arrange(); // nothing else is shown meanwhile
    }

    /// The welcome is closed. `done`: it was gone through.
    pub(crate) fn setup_over(&mut self, done: bool) {
        let (before, heard) = (self.setup.before, self.setup.heard);
        if !done && self.allowed() && !before {
            // Closed by somebody for whom all is set up already: it does not come back at each start
            self.s.put("onboarded", true);
            self.save();
        }
        self.setup.on = false;
        let wanted = heard || done && self.s.on("gemini_live_start");
        if (self.listener.wanted || self.listener.active) != wanted {
            self.toggle_listening();
        }
        self.arrange();
        if done {
            let told = if self.listener.wanted {
                "That was all. Now try it: say “open Notepad”, for example."
            } else {
                "That was all. Click on the blossom, and type what you want."
            };
            self.tell(told, 700);
        }
        if !(done || before || self.allowed()) {
            self.quit();
        } else if std::mem::take(&mut self.listener.later) {
            self.listen_from_now(false);
        }
    }

    fn with_windows(&mut self, on: bool) {
        self.update("startup", on);
        let told = if self.world.starts().ok() != Some(on) {
            "Windows did not let me do that. Somebody can switch it on in the Windows settings, under startup apps."
        } else if on {
            "Okay. I start by myself when you sign in."
        } else {
            "Okay. After a restart somebody has to start me."
        };
        self.tell(told, 700);
    }

    // ---- what is said to it

    /// `free`: nothing else asks for a yes, so it can only be meant for the change.
    pub(crate) fn setup_hear(&mut self, text: &str) -> bool {
        let key = bare(text);
        let key = key.as_str();
        let has = |all: &[&str]| all.contains(&key);
        if has(STOP) {
            return true; // only during the first start
        }
        let free = !(self.own.question.is_some() || self.pending.is_some() || self.asked());
        if !self.setup.old.is_empty() && (has(KEEP) || free && agreed(key)) {
            self.setup.old.clear();
            self.tell("Good, I leave it like this.", 700);
            return true;
        }
        if !self.setup.old.is_empty() && (has(UNDO) || free && refused(key)) {
            self.setup_undo("Okay, it is as it was before.");
            return true;
        }
        let far = !self.far().is_empty();
        if far && let Some(keeps) = re!(r"(?:please )?(?:always|keep) listen(?:ing)?(?: to me)?(?: without (?:your|the|my) name)?|(?:please )?(?:only listen|listen only|only react|react only) (?:to|for|when i (?:say|call)) (your name|the name|you|it)").full(key) {
            let named = keeps.has(1);
            self.update("rest_after", if named { 3 } else { 0 });
            let told = if named {
                "After three minutes without a request I only react to my name."
            } else {
                "I keep listening without my name now. Then a television or other people cost something as well."
            };
            self.tell(told, 700);
            return true;
        }
        if self.pays_for_the_ear() && re!(r"(?:please )?(?:(?:switch to|use|turn on|change to) )?(?:auto(?:matic)?|automatically)(?: (?:detect|detection|language)(?: (?:the |my )?(?:language|detection))?)?|(?:please )?detect (?:the |my )?language(?: automatically)?|(?:understand|listen to|i speak) (?:all|every|any) languages?").is(key) {
            self.speak("auto");
            self.tell(
                "I find out by myself now which language you speak: every Indian language and English, also mixed.",
                700,
            );
            return true;
        }
        // Changing the language of the ear by voice. English is understood in each of them, so this always works
        let said = re!(r"(?:please )?(?:switch to|change to|change (?:the |my )?language to|use|speak|listen (?:to|in)|understand|i (?:want to )?speak|(?:the |my )?language is) (?:only )?([^\d]{2,24}?)(?: and english| only| mode| language)?|([^\d]{2,24}?) (?:mode|language)", "i").full(key);
        let speech = said.map_or("", |said| {
            tongues::called(if said.has(1) { said.g(1) } else { said.g(2) })
        });
        if !speech.is_empty() {
            let (name, own) = tongues::names(speech).unwrap_or(("English", "English"));
            if speech != "en" && !self.world.speech_model() && !far {
                self.tell(
                    &format!("The speech model for {name} is not on this PC yet. Somebody has to run tools\\get_languages.py once."),
                    700,
                );
                return true;
            }
            self.speak(speech);
            let told = if speech == "en" {
                "I listen to English now.".to_owned()
            } else {
                format!("I understand {name} and English now. {own}")
            };
            self.tell(&told, 700);
            return true;
        }
        // Who understands the voice: the speech model of this PC, or the one on the server
        let ear = re!(r"(?:please )?(?:listen(?: to me)?|hear me|understand me|use the ear|use the speech model|(?:switch|change|go)(?: back)?) (?:on|to|with|through|from) (?:the |your |my |this )?(?:speech )?(server|cloud|internet|sar[vw]am|pc|computer)(?: again| instead)?").full(key);
        if let Some(ear) = ear.filter(|_| self.s.on("ear_server")) {
            let server = !matches!(ear.g(1), "pc" | "computer");
            if !server && !self.world.speech_model() {
                self.tell(
                    "This PC has no speech model, so the server has to understand you.",
                    700,
                );
                return true;
            }
            self.update("ear_far", server);
            let told = match (server, self.pays_for_the_ear()) {
                (false, _) => "This PC understands you by itself again.",
                (true, true) => {
                    "Sarvam understands you now. Your voice goes there while you talk. Passwords are still understood on this PC."
                }
                (true, false) => {
                    "The server understands you now. Your voice goes there while you talk, and nothing is kept. Passwords are still understood on this PC."
                }
            };
            self.tell(told, 700);
            return true;
        }
        if let Some(name) = called::wish(text) {
            let why = called::problem(&name);
            if why.is_empty() {
                self.update("called", name.as_str());
                let told = if name.is_empty() {
                    "Okay, just call me Freefall again.".to_owned()
                } else {
                    format!(
                        "Good, call me {name} from now on: “Hey {name}, open my mail”. Freefall still works too."
                    )
                };
                self.tell(&told, 700);
            } else {
                self.tell(&why, 700);
            }
            return true;
        }
        if let Some((what, value)) = styles::wish(text) {
            self.update(what, value.as_str());
            let told = match (what, value.as_str()) {
                ("tone", "friendly") => "Sure! From now on I talk to you like a friend.".to_owned(),
                ("tone", "professional") => {
                    "Certainly. From now on I answer in a professional tone.".into()
                }
                ("tone", "short") => "Okay. Short from now on.".into(),
                ("tone", "playful") => "Deal. From now on with a wink.".into(),
                ("tone", _) => "Okay, I talk the normal way again.".into(),
                _ => {
                    let what = if what == "answers_in" {
                        "I answer"
                    } else {
                        "I type your messages"
                    };
                    if value.is_empty() {
                        format!("{what} in the language that you speak.")
                    } else {
                        format!("{what} in {} from now on.", styles::name(&value))
                    }
                }
            };
            self.tell(&told, 700);
            return true;
        }
        if self.tuned(key) || self.old_hears(key) {
            return true;
        }
        if begins().is(key) {
            self.setup_opens(Desk::begin_setup);
            return true;
        }
        if with_windows().is(key) {
            self.question(
                "I would start by myself each time you sign in to Windows, and listen. Shall I?",
                "",
                |desk, yes| {
                    if yes {
                        desk.with_windows(true);
                    } else {
                        desk.tell("Okay, I won't.", 700);
                    }
                },
            );
            return true;
        }
        let rest = re!(r"^(?:dont|do not|stop|never) ").sub("", key);
        if rest != key && with_windows().is(&rest.replace("starting", "start")) {
            self.question(
                "After a restart of the PC somebody then has to start me by hand. Shall I stay away until then?",
                "",
                |desk, yes| {
                    if yes {
                        desk.with_windows(false);
                    } else {
                        desk.tell("Okay, I still start by myself.", 700);
                    }
                },
            );
            return true;
        }
        if SETTINGS.contains(&exact(text, &self.called).as_str()) {
            // “open settings” alone is about those of Windows
            self.setup_opens(|desk| desk.open_settings(""));
        } else if signs_in().is(key) {
            self.sign_in();
        } else if has(ALL) {
            self.tell("Here is the whole list. It stays for a minute.", 700);
            self.show_list();
        } else {
            self.unused(key);
            return false;
        }
        true
    }

    /// A window of the app. It opens after this phrase is done with, or nothing more is heard behind it.
    fn setup_opens(&mut self, show: fn(&mut Desk)) {
        if self.welcome_is_open() {
            self.tell("Please say “close” first.", 700);
        } else {
            self.after(0.0, show);
        }
    }

    /// Heard, but the app may not act: say so instead of doing nothing.
    fn unused(&mut self, key: &str) {
        let works = self.allowed() && self.mode() == "drive";
        if works
            || !self.listener.active
            || self.mode() == "view" && !self.setup.on
            || self.welcome_is_open()
        {
            return;
        }
        if key.words().len() > 1
            && (self.setup.hinted == 0.0 || self.now - self.setup.hinted > 20.0)
        {
            self.setup.hinted = self.now;
            self.tell(
                "I heard you, but I may not work by myself yet. Say “set up hands-free” to change that.",
                700,
            );
        }
    }

    // ---- voice, ear and captions

    fn put(&mut self, key: &str, value: Value) {
        self.update(key, value);
        self.tune();
    }

    /// One of the phrases that change how the app talks, listens, writes or looks.
    fn tuned(&mut self, key: &str) -> bool {
        if let Some(wanted) = colours::asked(key, &self.theme.set) {
            if wanted.is_empty() {
                let all: Vec<&str> = colours::SETS.iter().map(|one| one.label).collect();
                self.tell(&format!("I have these colours: {}.", all.join(", ")), 700);
            } else {
                self.put("colors", wanted.into());
                self.tell(
                    &format!("My colour is {} now.", colours::get(wanted).label),
                    700,
                );
            }
            return true;
        }
        let Some((name, step)) = tune(key) else {
            return false;
        };
        if name == "caption_place" {
            self.put(name, step.into());
            self.tell("The captions are here now.", 700);
            return true;
        }
        let Some(one) = STEPS.iter().find(|one| one.key == name) else {
            return false;
        };
        let now = match self.s.get(name) {
            Value::Bool(on) => *on as u8 as f64,
            value => value.as_f64().unwrap_or(one.first),
        };
        let up = step == "+";
        let next = if up {
            one.steps.iter().copied().find(|n| *n > now)
        } else {
            one.steps.iter().rev().copied().find(|n| *n < now)
        };
        let Some(value) = next else {
            self.tell(one.end, 700);
            return true;
        };
        let as_value = |number: f64| match name {
            "voice_replies" => json!(number != 0.0),
            "pause" if number != 0.0 => json!(number),
            _ if number.fract() == 0.0 => json!(number as i64),
            _ => json!(number),
        };
        let mut told = if up { one.more } else { one.less }.to_owned();
        if one.proves && value != one.first {
            if !self.setup.old.iter().any(|old| old.0 == name) {
                self.setup.old.push((one.key, as_value(now)));
            }
            self.setup.until = self.now + BACK;
            self.alarm("setup.proof", BACK, Desk::setup_late);
            told +=
                " Do you still understand me? Then say “keep it”. Without that I change it back.";
        } else {
            self.setup.old.retain(|old| old.0 != name); // as it was at first: that has proved itself
        }
        let last = name == "voice_replies" && !up;
        if last {
            self.tell(&told, 700); // the last words that are heard
        }
        self.put(name, as_value(value));
        if !last {
            self.tell(&told, 700);
        }
        true
    }

    fn setup_undo(&mut self, text: &str) {
        for (key, value) in std::mem::take(&mut self.setup.old) {
            self.put(key, value);
        }
        self.tell(text, 700);
    }

    /// Nobody said that the change is good. Whoever is just talking, or waits for the ear to load, gets some more time.
    fn setup_late(&mut self) {
        if self.setup.old.is_empty() {
            return;
        }
        let ear = &self.listener;
        let busy = self.speaks()
            || self.talking()
            || ear.quiet_since > 0.0 && self.now - ear.quiet_since < 2.5
            || !ear.up;
        if self.now < self.setup.until || self.now < self.setup.until + 40.0 && busy {
            self.alarm("setup.proof", 2.0, Desk::setup_late);
        } else {
            self.setup_undo("I changed it back, because I heard no answer.");
        }
    }

    // ---- help

    pub(crate) fn show_list(&mut self) {
        let now = self.now;
        let list: Vec<String> = LIST.iter().map(|one| self.named(one)).collect();
        let list: Vec<&str> = list.iter().map(String::as_str).collect();
        self.float.present_list(&list, now);
    }

    /// At most five examples that fit what is in front, and the whole list to read.
    pub(crate) fn help(&mut self) {
        if self.welcome_is_open() {
            let intro = self.window_intro();
            return self.tell(&intro, 600);
        }
        let front = self.world.screen().info(self.float.front);
        let exe = front.map_or(String::new(), |win| win.exe.low());
        let examples = match exe.as_str() {
            "msedge.exe" | "chrome.exe" | "firefox.exe" | "brave.exe" => {
                "Search the web for train times. Read this page. Scroll down. Go back. Open a new tab"
            }
            "explorer.exe" => {
                "Open the newest file. Go to Downloads. Sort by date. Rename this file. Close this window"
            }
            "notepad.exe" | "winword.exe" | "wordpad.exe" => {
                "Write hello. Undo that. Save it. Read this out. Open my mail"
            }
            "outlook.exe" | "olk.exe" => {
                "Read the newest mail. Answer it. Write a mail. Scroll down. Search my mail for the invoice"
            }
            _ => {
                "Open my mail. Search the web for train times. Click Save. Scroll down. Write a note"
            }
        };
        self.tell(
            &format!(
                "Just say what you want, in your own words. For example: {examples}. Say “stop” to stop me, and “go to sleep” when I should not listen. The whole list is on the screen."
            ),
            700,
        );
        self.show_list();
    }

    // ---- signing in to Windows

    fn sign_in(&mut self) {
        let found = signin::check(self.world.starts().ok());
        let told: Vec<String> = found
            .iter()
            .map(|(point, how)| format!("{}: {how}.", point.name()))
            .collect();
        let told = told.join(" ");
        let missing = found.iter().find(|one| one.1 == How::Off).map(|one| one.0);
        match missing {
            None => {
                let ready = if found.iter().all(|one| one.1 == How::On) { " You are ready." } else { "" };
                self.tell(&format!("{told}{ready}"), 700);
            }
            Some(Point::Start) => self.question(
                &format!("{told} I can start by myself after you sign in. Shall I?"),
                "",
                |desk, yes| {
                    if yes {
                        desk.with_windows(true);
                    } else {
                        desk.tell("Okay, I won't.", 700);
                    }
                },
            ),
            Some(point) => self.question(
                &format!(
                    "{told} {} I can open that page of the Windows settings, and change nothing there. Shall I?",
                    point.why()
                ),
                "",
                move |desk, yes| {
                    if yes {
                        desk.world.open(point.page());
                    } else {
                        desk.tell("Okay, I won't.", 700);
                    }
                },
            ),
        }
    }
}
