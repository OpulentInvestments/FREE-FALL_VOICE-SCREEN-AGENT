//! Signing in by voice: the conversation about logins, new passwords and codes. And characters that are read out without any conversation.
//!
//! What is said here stays on this PC. While something secret is said, the phrases come to `private_take`, and are shown, kept and planned
//! nowhere. The filling itself is done by the task process. It gets the number of the login, not what is in it.
//!
//! One rule for everything said here: a new sentence cuts off the one before, so what belongs together is said together.

mod keep;
mod sign;
pub mod words;

use crate::{
    Desk,
    own::{HELP, REPEAT, SLEEP},
};
use keep::{After, Finish, Named};
use serde_json::{Map, Value, json};
use std::{
    collections::VecDeque,
    panic::{AssertUnwindSafe, catch_unwind},
    path::PathBuf,
};
use words::{anew, request, shorter, shows, spaced};
use xenode_mind::{
    mind::{AGAIN, GO, HOLD, STOP, bare, refused},
    spoken::{self, Told},
    window::Window,
    withheld::withheld,
};
use xenode_py::{Str, re};
use xenode_secrets::{Login, Look, OPEN, Secret, Zeroizing};

/// All that the plan, the pill and the AI learn about a step.
const LABEL: &str = "sign in";
/// Seconds in which more characters belong to the ones before.
const GOES_ON: f64 = 45.0;
/// Seconds after “My password is …” in which the next words are the password.
const BREATH: f64 = 25.0;
/// Seconds of silence after which all of it is forgotten, and those after which it asks whether they still spell.
const SILENCE: f64 = 60.0;
const SPELLS: f64 = 10.0;
/// Seconds for which a code out of a message is kept for the page.
const MAIL: f64 = 600.0;
/// These work in a window.
const WORKING: [&str; 4] = ["login", "code", "make", "change"];
pub(crate) const VIEW: &str = "I only answer questions now. Say “drive mode” first.";

type Hears = Box<dyn FnOnce(&mut Desk, &str) + Send>;

/// Who gets the next phrase.
struct Stage {
    hears: Hears,
    /// Characters are spelled there. That may take a while.
    spells: bool,
}

/// Something that was read out, and what it is for.
#[derive(Clone)]
struct Piece {
    what: String,
    place: String,
    text: Secret,
    /// This, once it is written: “log me in”.
    then: String,
}

impl From<Told> for Piece {
    fn from(told: Told) -> Piece {
        Piece {
            what: told.what,
            place: told.place,
            text: told.text.into(),
            then: told.then,
        }
    }
}

/// Everything that belongs to one conversation.
struct Talk {
    /// Secret words may come.
    on: bool,
    /// They are a secret. A user name is none.
    hidden: bool,
    /// A conversation is going on.
    goes: bool,
    /// None: it is working.
    stage: Option<Stage>,
    since: f64,
    reminded: bool,
    /// What was asked last, and what is said before the next sentence.
    prompt: String,
    lead: String,
    logins: Vec<Login>,
    /// The place of the one that it is about.
    login: Option<usize>,
    /// What the page wants, where that is, and in which window.
    seen: Look,
    place: String,
    win: Option<Window>,
    user: Secret,
    /// The user name is not said aloud, and is said letter by letter.
    silent: bool,
    letters: bool,
    /// It is understood on this PC only.
    local: bool,
    /// The characters so far, group by group.
    groups: Vec<Secret>,
    /// The passphrase that was said once.
    first: Secret,
    tries: u32,
    /// How long a new password is, and out of how many sets.
    size: usize,
    sets: usize,
    finish: Finish,
    named: Named,
    after: After,
}

impl Default for Talk {
    fn default() -> Talk {
        Talk {
            on: false,
            hidden: true,
            goes: false,
            stage: None,
            since: 0.0,
            reminded: false,
            prompt: String::new(),
            lead: String::new(),
            logins: vec![],
            login: None,
            seen: Look::default(),
            place: String::new(),
            win: None,
            user: Secret::default(),
            silent: false,
            letters: false,
            local: true,
            groups: vec![],
            first: Secret::default(),
            tries: 0,
            size: 20,
            sets: xenode_secrets::SETS.len(),
            finish: Finish::Password,
            named: Named::Password,
            after: After::Sent,
        }
    }
}

pub struct Private {
    /// What was read out last, when, and which attempt to write it that is.
    piece: Option<Piece>,
    fresh: f64,
    wrote: u64,
    /// The task had asked for it, and goes on afterwards.
    for_task: bool,
    /// “My password is …”, and then a breath.
    begun: (Secret, f64),
    /// “My user name is … and my password is …”: what comes after the first.
    queue: VecDeque<Piece>,
    /// What comes back for an earlier conversation is dropped.
    turn: u64,
    /// What came of the passphrase, until the screen is locked.
    key: Zeroizing<Vec<u8>>,
    salt: [u8; 16],
    /// What was asked for last, and the file that was written.
    last: Option<(&'static str, String)>,
    exported: Option<PathBuf>,
    /// A code from a message, and when.
    mail: (Secret, f64),
    talk: Talk,
}

impl Default for Private {
    fn default() -> Private {
        Private {
            piece: None,
            fresh: 0.0,
            wrote: 0,
            for_task: false,
            begun: Default::default(),
            queue: VecDeque::new(),
            turn: 0,
            key: Zeroizing::default(),
            salt: OPEN,
            last: None,
            exported: None,
            mail: Default::default(),
            talk: Talk::default(),
        }
    }
}

impl Private {
    /// A conversation about logins goes on.
    pub fn talks(&self) -> bool {
        self.talk.goes
    }

    /// The sentence that is said again when somebody says “what?”.
    pub fn prompt(&self) -> &str {
        &self.talk.prompt
    }

    /// A passphrase was said, and is not forgotten yet.
    pub fn is_open(&self) -> bool {
        !self.key.is_empty()
    }

    /// Everything that is kept, as somebody with this passphrase sees it.
    #[doc(hidden)]
    pub fn kept(&self) -> std::io::Result<Vec<Login>> {
        xenode_secrets::load(&xenode_secrets::file(), &self.key)
    }
}

fn text<'a>(outcome: &'a Value, name: &str) -> &'a str {
    outcome[name].as_str().unwrap_or("")
}

/// The words of an outcome about what went wrong.
fn summary(outcome: &Value) -> &str {
    match text(outcome, "summary") {
        "" => "That did not work.",
        why => why,
    }
}

impl Desk {
    // ---- what the desk calls

    /// Something secret may be said now. Every phrase is for this.
    pub fn private_on(&self) -> bool {
        self.private.talk.on
    }

    /// What is said then is a secret. A user name is none.
    pub fn private_hidden(&self) -> bool {
        self.private.talk.hidden
    }

    /// Whether the next words are a password or a code: they have said “My password is …” and took a breath.
    pub fn private_about_to(&self) -> bool {
        let (begun, when) = &self.private.begun;
        !begun.is_empty() && self.now - when < BREATH
    }

    /// Whether this phrase asks for something about logins.
    pub(crate) fn private_hear(&mut self, said: &str) -> bool {
        let key = Zeroizing::new(bare(said));
        let private = &self.private;
        let fresh = private.piece.is_some() && self.now - private.fresh < GOES_ON;
        if fresh && self.private_about_it(&key) {
            return true;
        }
        let last = self.plan.steps.last();
        let again =
            AGAIN.contains(&key.as_str()) && last.is_some_and(|step| step.kind() == "login");
        let want = self.private.last.clone().filter(|_| again);
        let Some((kind, place)) = want.or_else(|| request(said)) else {
            return false;
        };
        self.private_begin(kind, place);
        true
    }

    pub(crate) fn private_stop(&mut self) {
        let private = &mut self.private;
        private.begun = Default::default();
        private.queue.clear();
        private.for_task = false;
        self.private_end();
    }

    /// It is over, and everything about it is forgotten.
    pub(crate) fn private_end(&mut self) {
        self.private.turn += 1;
        self.private.talk = Talk {
            since: self.now,
            ..Talk::default()
        };
    }

    /// The same, with a last word.
    fn private_over(&mut self, said: &str) {
        self.private_end();
        self.private_say(said);
    }

    fn private_begin(&mut self, kind: &'static str, place: String) {
        self.private_end();
        self.private.last = Some((kind, place.clone()));
        self.private.talk.goes = true;
        let plan = &self.plan;
        let works = plan.active().is_some() || plan.next_todo().is_some() || plan.thinking;
        if works && plan.hold.is_empty() {
            // It must not work on a half-filled page
            self.pause("The task waits. Say “continue” when I should go on.");
        }
        self.private_watch();
        if WORKING.contains(&kind) && self.mode() != "drive" {
            return self.private_over(VIEW);
        }
        self.private_careful(|desk| match kind {
            "login" => desk.do_login(),
            "message" => desk.do_message(),
            "code" => desk.do_code(),
            "windows" => {
                desk.private_over("I never keep a Windows password, a PIN or a card number.")
            }
            "save" => desk.do_save(),
            "make" => desk.do_make(&place),
            "change" => desk.do_change(),
            "also" => desk.do_also(),
            "unexport" => desk.do_unexport(),
            "export" => desk.do_export(),
            "lock" => desk.do_lock(),
            "passphrase" => desk.do_passphrase(),
            "totp" => desk.do_totp(),
            _ => desk.do_delete(place),
        });
    }

    /// One phrase while something secret is said.
    pub(crate) fn private_take(&mut self, said: &str) {
        let key = Zeroizing::new(bare(said));
        let is = |all: &[&str]| all.contains(&key.as_str());
        self.hush_voice();
        if is(STOP) {
            return self.hear(said, true); // “emergency stop” is more than a stop
        }
        if is(SLEEP) {
            self.private_end();
            return self.sleep();
        }
        let talk = &mut self.private.talk;
        if talk.stage.is_none() {
            return;
        }
        (talk.since, talk.reminded) = (self.now, false);
        if is(REPEAT) || is(HELP) || is(HOLD) {
            // None of them is a user name. It has all the time they need
            let first = if is(HOLD) { "Take your time. " } else { "" };
            let told = format!("{first}{}", talk.prompt);
            return self.private_say(&told);
        }
        if let Some(stage) = talk.stage.take() {
            self.private_careful(|desk| (stage.hears)(desk, said));
        }
    }

    /// From now on it looks once a second for silence and the lock screen.
    fn private_watch(&mut self) {
        self.every("private", 1.0, Desk::private_waits);
    }

    fn private_waits(&mut self) {
        let now = self.now;
        if self.world.screen().shut_out() {
            self.private.key = Zeroizing::default();
            return self.private_end();
        }
        let private = &mut self.private;
        if !private.mail.0.is_empty() && now - private.mail.1 > MAIL {
            private.mail = Default::default();
        }
        if private.piece.is_some() && now - private.fresh > GOES_ON + 15.0 {
            private.piece = None; // it is forgotten as soon as nothing more can belong to it
        }
        let spells = private.talk.stage.as_ref().map(|stage| stage.spells);
        let Some(spells) = spells.filter(|_| private.talk.on) else {
            let nothing = private.key.is_empty()
                && private.mail.0.is_empty()
                && private.piece.is_none()
                && !private.talk.goes;
            if nothing {
                self.calm("private");
            }
            return;
        };
        let gone = now - private.talk.since;
        if self.speaks() || self.talking() {
            self.private.talk.since = now;
        } else if gone > SILENCE {
            self.private_over("I heard nothing more, so I stopped and forgot it.");
        } else if gone > SPELLS && spells && !self.private.talk.reminded {
            self.private.talk.reminded = true;
            self.private_say("Still spelling. Say done or cancel.");
        }
    }

    // ---- what is read out without any conversation: letters, digits, “my password is …”, “the code is …”

    /// Whether it was taken care of here. It goes into the field that it is for, on this PC. Neither the AI nor the log gets it. `last`: what was
    /// heard just before.
    pub(crate) fn private_spoken(&mut self, said: &str, last: &str) -> bool {
        let now = self.now;
        let question = match &self.pending {
            Some(one) => one.1.clone(),
            None => self.plan.asked.clone(),
        };
        let asked = spoken::wants(&question);
        if !spoken::begins(said).is_empty() && (!asked.is_empty() || question.is_empty()) {
            self.private.begun = (said.strip(" .,…-").into(), now);
            self.plan.heard = Default::default();
            self.answer_with("Go on.", 170);
            return true;
        }
        // Another wish, and no secret
        let other = |said: &str| {
            let key = Zeroizing::new(bare(said));
            refused(&key)
                || [GO, HOLD, STOP]
                    .iter()
                    .any(|all| all.contains(&key.as_str()))
        };
        let (begun, when) = std::mem::take(&mut self.private.begun);
        let (mut said, mut last) = (Zeroizing::new(said.to_owned()), last);
        let goes_with = !begun.is_empty() && now - when < BREATH;
        if goes_with && !other(&said) && !re!(r"\bfree ?fall\b", "i").has(&said) {
            let whole = Zeroizing::new(format!("{} {}", &*begun, &*said));
            let number = spoken::DIGITS.contains(&spoken::begins(&begun));
            if !number || re!(r"\d").has(&spoken::told(&whole).text) {
                // Whatever they say now is the password, also when it sounds like a request
                (said, last) = (whole, "");
            }
        }
        let goes_on = self.private.piece.is_some() && now - self.private.fresh < GOES_ON;
        let several = || {
            re!(r"\w+").all(&said).len() > 1 && !re!(r"\W*[aeio]+\W+[aeio]+\W*", "i").is(&said) // “A.I.”
        };
        let looks = said.size() < 4000
            && (!withheld(&said, last).is_empty()
                || spoken::secret(&said)
                || spoken::read_out(&said) && (goes_on || several()));
        let given = if asked.is_empty() || other(&said) {
            None
        } else {
            spoken::answer(&said, asked, &question, &self.listener.letters)
        };
        if !looks && given.is_none() {
            return false;
        }
        let mut all = VecDeque::from(spoken::parts(&said));
        let mut found = all.pop_front().unwrap_or_default();
        let fits = looks
            && found.plain
            && !found.text.is_empty()
            && (found.what == asked || found.what == "user");
        let mut given = VecDeque::from(given.unwrap_or_default());
        let answers = !given.is_empty() && !fits;
        if answers {
            // “Please say your password.” - “Tiger 77”
            found = given.pop_front().unwrap_or_default();
            all = given;
        } else if !asked.is_empty() && found.plain && found.what.is_empty() {
            found.what = asked.into();
        }
        self.private.queue = all.into_iter().map(Piece::from).collect();
        if answers && found.text.is_empty() {
            return self.private_asks_again(asked);
        }
        if !question.is_empty() && asked.is_empty() && found.plain && found.what.is_empty() {
            return false; // “Which name shall I look for?” - “K, X, B, T”: that is an answer for the one who asked
        }
        if !found.plain || found.text.is_empty() {
            let names = re!(
                r"\b(?:pass ?(?:word|code|phrase)|pin|otp|cv[vc]|(?:security|verification) code|card number)\b",
                "i"
            );
            if !names.has(&said) {
                return false; // “search for K, X, B, T”: somebody has to do something with these letters
            }
            self.question(
                "There is a password or a code in that, and the AI needs it for what you want. It would go to the provider of the model. Shall I?",
                "",
                move |desk, yes| {
                    if yes {
                        desk.see(&said, "");
                    } else {
                        desk.answer_with("Okay, it stayed here.", 170);
                    }
                },
            );
            return true;
        }
        if self.mode() != "drive" {
            self.answer_with(VIEW, 170);
            return true;
        }
        let mut found = Piece::from(found);
        if goes_on
            && found.what.is_empty()
            && found.place.is_empty()
            && let Some(mut before) = self.private.piece.clone()
        {
            before.text.push(&found.text); // they went on after a breath
            found = before;
        }
        self.private.for_task = !asked.is_empty() || self.private.for_task && goes_on;
        self.plan.heard = Default::default(); // not even here is it kept
        self.private_write(found, false, false);
        true
    }

    /// It was the answer, and nobody can type it. It is not given to the AI either.
    fn private_asks_again(&mut self, asked: &str) -> bool {
        let name = match asked {
            "password" => "the password",
            "pin" => "the PIN",
            "card" => "the card number",
            "cvv" => "the card code",
            _ => "the code",
        };
        let how = if spoken::DIGITS.contains(&asked) {
            "in digits"
        } else {
            "letter by letter, in English"
        };
        self.plan.heard = Default::default();
        let told =
            format!("I did not get {name}. Please say it once more, {how}. It stays on this PC.");
        self.answer_with(&told, 170);
        true
    }

    /// A few words about what was just read out.
    fn private_about_it(&mut self, key: &str) -> bool {
        let Some(mut piece) = self.private.piece.clone() else {
            return false;
        };
        if shows(key) {
            self.caption(&Zeroizing::new(spaced(&piece.text)));
        } else if let Some(many) = shorter(key) {
            let left = piece.text.size().saturating_sub(many);
            let left = if many == 0 { 0 } else { left };
            piece.text = piece.text.head(left as isize).into();
            self.private_write(piece, false, false);
        } else if anew(key) {
            piece.text = Secret::default();
            (self.private.piece, self.private.fresh) = (Some(piece), self.now);
            self.answer_with("Okay. Please say it again from the start.", 170);
        } else {
            return false;
        }
        true
    }

    /// `sure`: they have heard what speaks against it. `blind`: it goes where the cursor is.
    fn private_write(&mut self, found: Piece, sure: bool, blind: bool) {
        (self.private.piece, self.private.fresh) = (Some(found.clone()), self.now);
        self.private.wrote += 1;
        let turn = self.private.wrote;
        self.private_watch();
        if ["password", "pin", "code", "card", "cvv"].contains(&found.what.as_str()) {
            self.private_hide(&found.text);
        }
        let mut order = Map::new();
        for (name, value) in [
            ("what", json!(found.what)),
            ("place", json!(found.place)),
            ("text", json!(&*found.text)),
            ("sure", json!(sure)),
            ("blind", json!(blind)),
        ] {
            order.insert(name.into(), value);
        }
        if self.seeing() {
            // The AI is at work there. Its own hands do it between two steps, and then it goes on
            order.insert("cmd".into(), "secret".into());
            return self.send_task(Value::Object(order));
        }
        let then = move |desk: &mut Desk, outcome: &Value| {
            if desk.private.wrote == turn {
                desk.private_written(outcome);
            }
        };
        self.local(
            "secret",
            "write what you read out",
            order,
            true,
            Some(Box::new(then)),
        );
    }

    /// From now on this is covered in the log, in every picture and in every question to the AI, also when a page shows it.
    fn private_hide(&mut self, secret: &str) {
        self.veil.hide(secret);
        self.think_as_set();
    }

    /// On the screen only. Aloud it is no more than that it was done, and nothing of it is kept for “say that again”.
    fn private_show(&mut self, shown: &str) {
        self.plan.told = " ".into();
        self.plan.spoke = self.now;
        self.set_result("Freefall", "Written.");
        self.caption(shown);
        if self.listener.active && self.s.on("voice_replies") {
            self.speak_out("Written.", 60);
        }
        self.render();
    }

    /// What became of it. A password shows as dots, letters and codes as they are: no picture of the screen shows these words.
    pub(crate) fn private_written(&mut self, outcome: &Value) {
        let Some(found) = self.private.piece.clone() else {
            return;
        };
        let (seen, name) = (text(outcome, "seen"), text(outcome, "name"));
        if text(outcome, "status") == "done" {
            let sealed = seen == "sealed" || ["password", "pin", "cvv"].contains(&&*found.what);
            if seen == "sealed" {
                self.private_hide(&found.text);
            }
            let shown = Zeroizing::new(if sealed {
                let many = found.text.size();
                format!("{}  {many} characters", "•".repeat(many))
            } else {
                spaced(&found.text)
            });
            let into = match name {
                "" => String::new(),
                name => format!(" into “{name}”"),
            };
            self.private_show(&Zeroizing::new(format!("Written{into}: {}", &*shown)));
            return self.private_next(found, &into);
        }
        if seen != "careful" {
            self.private.queue.clear();
        }
        let number = |name: &str| outcome[name].as_i64().unwrap_or(0);
        match seen {
            "more" => {
                let told = format!("{} of {}. Go on.", number("have"), number("want"));
                self.answer_with(&told, 170);
            }
            "many" => {
                if let Some(piece) = &mut self.private.piece {
                    piece.text = Secret::default();
                }
                let told = format!(
                    "There are {} boxes here, and I heard {} characters. Please say it once more.",
                    number("want"),
                    number("have")
                );
                self.answer_with(&told, 170);
            }
            "careful" => {
                let asks = format!(
                    "{}. Shall I write it there all the same?",
                    text(outcome, "summary")
                );
                self.question(&asks, "", move |desk, yes| {
                    if yes {
                        desk.private_write(found, true, false);
                    } else {
                        desk.answer_with("Okay, I wrote nothing.", 170);
                    }
                });
            }
            "none" | "length" | "closed" => self.question(
                "I see no field for that here. Shall I write it where the cursor is?",
                "",
                move |desk, yes| {
                    if yes {
                        desk.private_write(found, false, true);
                    } else {
                        let told = "Okay. Click into the field, and then say it again.";
                        desk.answer_with(told, 170);
                    }
                },
            ),
            _ => self.answer_with(summary(outcome), 170),
        }
    }

    /// One thing is written. What else have they said, and who waits for it?
    fn private_next(&mut self, found: Piece, into: &str) {
        if let Some(next) = self.private.queue.pop_front() {
            return self.private_write(next, false, false);
        }
        let sees = self.seeing();
        if !found.then.is_empty() && !self.private.for_task && !sees {
            let said = match &*found.what {
                "password" => "my password",
                "pin" => "my PIN",
                "code" => "the code",
                _ => "what goes there",
            };
            let then = format!("{}{}", found.then.head(1).up(), found.then.tail(1));
            if let Some(piece) = &mut self.private.piece {
                piece.then.clear();
            }
            return self.see(
                &format!("{then}. I have said {said} already: it is written{into} on this PC, and you do not see what it is."),
                "",
            );
        }
        if self.private.for_task && !sees {
            self.private.for_task = false;
            let told = format!(
                "I have said it. It is written{into} on this PC, and you do not see what it is. Go on."
            );
            if self.pending.is_some() {
                self.reply(&told);
            } else {
                self.see(&told, "");
            }
        }
    }

    // ---- how a conversation goes on: `listen`, `ask`, `job`, `step` or `over`

    fn private_say(&mut self, said: &str) {
        let lead = std::mem::take(&mut self.private.talk.lead);
        self.tell(&format!("{lead}{said}"), 500);
    }

    /// Said, but not shown. Where nothing is spoken it is the other way round.
    fn private_aloud(&mut self, said: &str, shown: &str) {
        if self.s.on("quiet") || !self.s.on("voice_replies") {
            return self.caption(said);
        }
        self.caption(shown);
        self.speak_out(said, 500);
        shown.clone_into(&mut self.voice.last); // “say that again”
    }

    /// The next phrase is for this, and for nobody else. `hidden`: it is a secret.
    fn private_listen(
        &mut self,
        prompt: &str,
        hidden: bool,
        hears: impl FnOnce(&mut Desk, &str) + Send + 'static,
    ) {
        self.private_waits_for(prompt, hidden, false, Box::new(hears));
        self.private_say(prompt);
    }

    fn private_waits_for(&mut self, prompt: &str, hidden: bool, spells: bool, hears: Hears) {
        let now = self.now;
        let talk = &mut self.private.talk;
        (talk.on, talk.hidden, talk.since) = (true, hidden, now);
        prompt.clone_into(&mut talk.prompt);
        talk.stage = Some(Stage { hears, spells });
    }

    /// A question that a clear yes answers. Anything else that is said meanwhile goes the usual way. `act`: what the answer has to name.
    fn private_ask(&mut self, question: &str, act: &str, then: impl FnOnce(&mut Desk) + 'static) {
        self.private_ask_or(question, act, then, |desk| desk.private_over("Okay."));
    }

    fn private_ask_or(
        &mut self,
        question: &str,
        act: &str,
        then: impl FnOnce(&mut Desk) + 'static,
        otherwise: impl FnOnce(&mut Desk) + 'static,
    ) {
        let talk = &mut self.private.talk;
        (talk.on, talk.stage) = (false, None);
        let question = format!("{}{question}", std::mem::take(&mut talk.lead));
        let turn = self.private.turn;
        self.question(&question, act, move |desk, yes| {
            if turn != desk.private.turn {
                return;
            }
            if yes {
                desk.private_careful(then);
            } else {
                desk.private_careful(otherwise);
            }
        });
    }

    /// Something that may take a moment. What comes of it is dropped when somebody has said “stop” meanwhile. None: it did not work.
    fn private_job<T: Send + 'static>(
        &mut self,
        work: Box<dyn FnOnce() -> Option<T> + Send>,
        then: impl FnOnce(&mut Desk, Option<T>) + Send + 'static,
    ) {
        self.private.talk.stage = None;
        let turn = self.private.turn;
        let work = move || catch_unwind(AssertUnwindSafe(work)).ok().flatten();
        self.aside(Box::new(work), move |desk, found| {
            if turn == desk.private.turn {
                desk.private_careful(|desk| then(desk, found));
            }
        });
    }

    /// One thing in the window in front, done by the task process.
    fn private_step(
        &mut self,
        what: &str,
        more: &[(&str, &str)],
        then: impl FnOnce(&mut Desk, &Value) + 'static,
    ) {
        let talk = &mut self.private.talk;
        talk.stage = None;
        talk.on = talk.on && what != "submit";
        let mut order = Map::new();
        let mut put = |name: &str, value: &str| _ = order.insert(name.into(), value.into());
        put("what", what);
        let key: String = self
            .private
            .key
            .iter()
            .map(|one| format!("{one:02x}"))
            .collect();
        put("key", &Zeroizing::new(key));
        match talk.login.and_then(|n| talk.logins.get(n)) {
            Some(login) => put("id", &login.id),
            None => {
                put("id", "");
                put("place", &talk.place);
            }
        }
        for (name, value) in more {
            put(name, value);
        }
        if what != "submit" {
            // The task process covers it while it fills it in. Later tasks have to know it as well, for a page may show it
            let talk = &self.private.talk;
            let login = talk.login.and_then(|n| talk.logins.get(n));
            let mut secrets: Vec<Secret> = more
                .iter()
                .filter(|(name, _)| *name == "text")
                .map(|(_, text)| (*text).into())
                .collect();
            secrets.extend(
                login
                    .into_iter()
                    .flat_map(|one| [one.password.clone(), one.old.clone()]),
            );
            for secret in secrets {
                self.private_hide(&secret);
            }
        }
        let (turn, paused) = (self.private.turn, self.plan.hold.clone());
        let over = move |desk: &mut Desk, outcome: &Value| {
            if !paused.is_empty() && desk.plan.next_todo().is_some() {
                desk.plan.hold = paused;
            }
            if turn == desk.private.turn {
                desk.private_careful(|desk| then(desk, outcome));
            }
        };
        self.local("login", LABEL, order, true, Some(Box::new(over)));
    }

    /// A mistake in here must neither leave somebody waiting nor tell what it was about.
    fn private_careful(&mut self, act: impl FnOnce(&mut Desk)) {
        if catch_unwind(AssertUnwindSafe(|| act(self))).is_err() {
            self.private_failed();
        }
    }

    fn private_failed(&mut self) {
        self.private_over("Something went wrong, so I stopped. Nothing more will be filled in.");
    }
}
