//! Writing what the user says: a sentence with “type …”, or everything until they say “stop dictation”. And changing or spelling words that
//! stand there already.
//!
//! The words go to the task process as the order of a step of its own (see `Desk::local`), and it writes them. What is shown and kept of that is
//! only “Dictation” or “Editing”: no text reaches the log, the memory of the plan or an AI.

pub mod words;

use crate::Desk;
use serde_json::{Map, Value, json};
use std::collections::VecDeque;
use words::{COMMANDS, END, ENDS, GONE, HOW, INTO, LEAVE, PLACES, SPELL, START, TASK, TYPE, Wish};
use xenode_memory::{self as memory, Kind};
use xenode_mind::{
    mind::{FOLLOW, GO, NUMBERS, State, after_opening, bare},
    spelling, tongues,
    writing::written,
};
use xenode_py::{Str, re, text::Kind as _};

/// What the plan calls these steps.
pub const LABEL: &str = "Dictation";
const EDIT: &str = "Editing";
/// Seconds that a question stands.
const OPEN: f64 = 60.0;
/// Seconds in which more letters belong to the word that is being spelled.
const LETTERS: f64 = 15.0;
/// Seconds in which “that” means what was written last.
const RECENT: f64 = 120.0;
/// So many phrases can be taken back.
const KEPT: usize = 20;

/// What comes after the running step.
enum Next {
    /// Dictation begins: is there a field to write in?
    Start {
        place: String,
        opened: bool,
    },
    /// `opened`: the whole sentence, when it goes into something that it has opened itself.
    Write {
        texts: Vec<String>,
        how: &'static str,
        opened: String,
    },
    Edit(Edit),
}

#[derive(Clone)]
struct Edit {
    act: &'static str,
    words: String,
    other: String,
    /// The first, the last, all, or the one with this number.
    which: Value,
    /// It was said without dictation, so it means something else when the text does not have these words.
    phrase: String,
}

/// Who wants to know what came of a step.
enum Asks {
    Start,
    Flow,
    /// The whole sentence, when something was opened for it.
    Write(String),
    Edit(Edit),
}

/// What the next phrase answers.
enum Question {
    /// The words that are selected are said once more.
    Again,
    Spell,
    /// One of these words is meant.
    Word(Vec<String>),
    /// It stands there so many times.
    Place(Edit, i64),
}

/// How to know a phrase again that was written.
struct Mark {
    n: Value,
    sum: Value,
    at: f64,
}

/// A phrase that is being written while it is said.
struct Flow {
    /// It goes into something that was opened just now.
    opened: bool,
    /// The last words are there.
    ended: bool,
    /// It came to an end before that, with this.
    lost: Option<Value>,
    step: Option<u64>,
    /// The whole sentence, when something was opened for it.
    said: String,
}

#[derive(Default)]
pub struct Dictation {
    on: bool,
    waiting: VecDeque<Next>,
    /// The running step.
    step: Option<u64>,
    /// The phrases that were written, the newest at the end.
    last: Vec<Mark>,
    question: Option<Question>,
    asked: f64,
    /// Words are selected, and writing goes on at the end after that.
    picked: bool,
    back: bool,
    /// A word that was spelled, and when, as long as more letters may come. 0: nothing.
    word: String,
    spelled: f64,
    flow: Option<Flow>,
    /// The user knows that this field cannot be checked.
    unsure: bool,
}

fn text<'a>(value: &'a Value, name: &str) -> &'a str {
    value[name].as_str().unwrap_or("")
}

fn yes(value: &Value) -> bool {
    value.as_bool() == Some(true)
}

impl Desk {
    // ---- hearing

    /// Every word is written down now.
    pub fn dictation_on(&self) -> bool {
        self.dictation.on
    }

    /// How far it is, for whoever compares it.
    pub fn dictation_state(&self) -> Value {
        let one = &self.dictation;
        let flow = one.flow.as_ref();
        json!({
            "on": one.on,
            "waiting": one.waiting.len(),
            "works": one.step.is_some_and(|id| self.step_lives(id)),
            "last": one.last.iter().map(|mark| json!([mark.n, mark.sum])).collect::<Vec<_>>(),
            "question": one.question.as_ref().map(|question| match question {
                Question::Again => "again",
                Question::Spell => "spell",
                Question::Word(_) => "word",
                Question::Place(..) => "place",
            }),
            "picked": one.picked,
            "back": one.back,
            "word": one.word,
            "spells": one.spelled > 0.0,
            "flow": flow.map(|flow| json!([flow.opened, flow.ended, flow.lost.is_some(), flow.said])),
            "unsure": one.unsure,
        })
    }

    /// Whether this phrase is written, or changes what was written.
    pub fn dictation_hear(&mut self, text: &str) -> bool {
        if self.dictation_heard(text) {
            return true;
        }
        (self.dictation.picked, self.dictation.back) = (false, false); // something else happens now
        false
    }

    fn dictation_heard(&mut self, text: &str) -> bool {
        let called = words::called(text);
        let mut text = called.clone().unwrap_or_else(|| text.to_owned());
        let called = called.is_some();
        let order = tongues::plain(&text);
        if order != text
            && (!self.dictation.on
                || called
                || END.is(&order)
                || START.is(&order)
                || words::wish(&order, &bare(&order)).is_some())
        {
            text = order; // the English command. What is only written down stays as it was said
        }
        let (on, key) = (self.dictation.on && !called, bare(&text));
        let goes = GO.contains(&key.as_str());
        if !self.plan.hold.is_empty() && self.dictation_step(State::Todo) {
            // Somebody used the keyboard meanwhile. Nothing is written twice
            let id = self.dictation.step.take();
            if let Some(step) = self.plan.steps.iter_mut().find(|one| Some(one.id) == id) {
                step.what.state = State::Skipped;
            }
            let begun = self.dictation.flow.take().is_some();
            if !self.plan.steps.iter().any(|one| one.state() == State::Todo) {
                self.plan.hold.clear();
            }
            if goes && self.plan.hold.is_empty() {
                self.say(if self.dictation.on {
                    "Go on."
                } else {
                    "Please say it once more."
                });
                self.dictation_next();
                return true;
            }
            if begun {
                return true; // a part of this phrase stands there already
            }
        }
        if let Some(Flow {
            lost: Some(lost),
            opened,
            ..
        }) = self.dictation.flow.take_if(|flow| flow.lost.is_some())
        {
            if lost["status"] == "done" {
                return true; // it stands there already
            }
            if lost["reason"] != "no_field" && lost["reason"] != "secret" {
                self.not_written(&lost);
                return true;
            }
            if opened {
                return false; // there is no page to write on: somebody has to look at it
            }
        }
        if text.is_empty() || goes && !self.plan.hold.is_empty() {
            return false;
        }
        if let Some(begin) = START.full(&text) {
            return self.dictation_start(&begin[1], "", false);
        }
        if !self.dictation.on && self.enabled() && self.pending.is_none() {
            let rest = after_opening(&text);
            let follow = FOLLOW.full(if rest.is_empty() { &text } else { &rest });
            let typed = TYPE.full(&rest);
            let writes = typed.as_ref().is_some_and(|typed| !TASK.starts(&typed[1]));
            if !rest.is_empty() && (follow.is_some() || writes) {
                self.begin_early(&text, true, false); // it is open already, or is opened now
                if self.plan.opening.is_empty() && follow.is_some() {
                    // Nothing that is known by name: the AI finds it, and writing begins after that
                    let first = text.head(text.size() as isize - rest.size() as isize);
                    let first = first.rstrip(" ,.;").without_end("then").rbare();
                    let first = first.without_end("and").rstrip(" ,.;").to_owned();
                    self.see(&first, "");
                }
                if !self.plan.opening.is_empty()
                    && follow.is_none()
                    && let Some(typed) = &typed
                {
                    let words = words::said(&typed[1]);
                    return self.dictation_write(&words, "typed", &text);
                }
            }
            if let Some(follow) = &follow {
                let opened = !rest.is_empty() && !self.plan.opening.is_empty();
                return self.dictation_start(&follow[1], "", opened);
            }
        }
        if !self.dictation.on
            && let Some(into) = INTO.full(&text)
            && re!(r"\W*(?:\w+ ){0,3}write|.*\bdown\b", "i").starts(&text)
            && self.enabled()
        {
            return self.dictation_start("", into.n("place"), false);
        }
        if self.pending.is_some() || on && self.asked() {
            return false; // a task waits for this answer
        }
        if !self.enabled() {
            self.dictation_stop();
            return false;
        }
        if let Some(end) = END.full(&text).filter(|end| on || end[1].is_empty()) {
            return self.dictation_finish(&end[1]);
        }
        if self.dictation.on && crate::own::SLEEP.contains(&key.as_str()) {
            self.dictation_stop();
            return false;
        }
        if self.dictation_answered(&text, &key) {
            return true;
        }
        if self.spells() {
            let chars = words::spelled(&text);
            if !chars.is_empty() {
                self.dictation.word += &chars; // a long word is spelled with pauses
                return self.dictation_write(&chars, "glue", "");
            }
        }
        if on && GONE.is(&text) {
            return true;
        }
        // With a task or a question, not with a word in the text
        let agrees =
            !on && re!("correct,", "i").starts(&text) && (self.plan.busy() || self.asked());
        if let Some(ask) = words::wish(&text, &key).filter(|_| !agrees) {
            let scratch = ask.act == "scratch";
            if on
                || !ask.words.is_empty()
                || scratch
                || self.wrote_lately() && !["undo", "redo", "all"].contains(&ask.act)
            {
                let phrase = if on || scratch { "" } else { &text };
                return self.dictation_change(ask, phrase);
            }
        }
        if let Some(m) = re!(r"\W*spell (.+)", "is").full(&text) {
            let chars = words::spelled(&m[1]);
            if !chars.is_empty() {
                return self.write_spelled(chars);
            }
        }
        if !self.dictation.on
            && let Some(typed) = TYPE.full(&text)
            && !TASK.starts(&typed[1])
        {
            return self.dictation_write(&words::said(&typed[1]), "typed", "");
        }
        on && self.dictation_write(&text, "heard", "")
    }

    /// There is something of ours that “that” can mean.
    fn wrote_lately(&self) -> bool {
        let last = self.dictation.last.last();
        self.dictation.picked || last.is_some_and(|last| self.now - last.at < RECENT)
    }

    /// More letters may come.
    fn spells(&self) -> bool {
        self.dictation.spelled > 0.0 && self.now - self.dictation.spelled < LETTERS
    }

    /// Whether the running step is that far.
    fn dictation_step(&self, state: State) -> bool {
        self.dictation
            .step
            .is_some_and(|id| self.step_is(id, state))
    }

    fn step_is(&self, id: u64, state: State) -> bool {
        let step = self.plan.steps.iter().find(|one| one.id == id);
        step.is_some_and(|step| step.state() == state)
    }

    /// Not over yet.
    fn step_lives(&self, id: u64) -> bool {
        self.step_is(id, State::Todo) || self.step_is(id, State::Active)
    }

    // ---- while it is being said

    /// The first words of a phrase are there, and more will come. What is to be written appears already.
    pub fn dictation_partial(&mut self, text: &str, paused: bool) {
        let gone =
            |flow: &Flow| flow.lost.is_none() && flow.step.is_some_and(|id| !self.step_lives(id));
        if self.dictation.flow.as_ref().is_some_and(gone) {
            self.dictation.flow = None;
        }
        if let Some(flow) = &self.dictation.flow
            && (flow.ended || flow.lost.is_some())
        {
            return;
        }
        let Some((words, how, opened)) = self.dictation_typing(text) else {
            return;
        };
        if self.dictation.flow.is_none() {
            if !self.s.on_or("head_start", true)
                || self.dictation.step.is_some()
                || !self.dictation.waiting.is_empty()
                || !self.enabled()
                || self.plan.busy()
                || self.tasks.job.is_some()
                || self.tasks.confirmation.is_some()
                || self.own.question.is_some()
                || self.private_on()
                || self.private_about_to()
            {
                return;
            }
            self.dictation.flow = Some(Flow {
                opened,
                ended: false,
                lost: None,
                step: None,
                said: String::new(),
            });
            let end = std::mem::take(&mut self.dictation.back);
            let look = how == "typed" && !opened;
            self.dictation_order(
                "dictate",
                json!({"text": [], "how": how, "live": true, "look": look, "opened": opened, "end": end}),
                Asks::Flow,
            );
            let step = self.dictation.step;
            if let Some(flow) = &mut self.dictation.flow {
                flow.step = step;
            }
        }
        if self
            .dictation
            .flow
            .as_ref()
            .is_some_and(|flow| flow.lost.is_none())
        {
            self.send_task(json!({"cmd": "reply", "id": "words", "text": words, "paused": paused}));
        }
    }

    /// The words to write, how, and whether into what was opened just now. None: this is something else, or not clear yet.
    fn dictation_typing(&self, text: &str) -> Option<(String, &'static str, bool)> {
        let plan = &self.plan;
        if self.dictation.question.is_some()
            || self.dictation.picked
            || self.spells()
            || words::called(text).is_some()
            || !plan.hold.is_empty()
            || self.asked()
            || plan.more.is_some()
            || self.pending.is_some()
        {
            return None;
        }
        let order = tongues::plain(text);
        if self.dictation.on {
            if order != text {
                return None; // a short phrase in another language that may be a command
            }
            let key = bare(text);
            let all = key.words();
            let begins = all.first().is_some_and(|first| COMMANDS.contains(first));
            if begins && all.len() < 6 || words::wish(text, &key).is_some() {
                return None;
            }
            let words = ENDS.sub("", text);
            return (!words.bare().is_empty()).then_some((words, "heard", false));
        }
        let rest = if plan.opening.is_empty() {
            String::new()
        } else {
            after_opening(text)
        };
        let opened = !rest.is_empty();
        let order = if opened { tongues::plain(&rest) } else { order };
        let words = words::said(&TYPE.full(&order)?[1]);
        (!words::undecided(&words)).then_some((words, "typed", opened))
    }

    /// The phrase is over: now exactly this is to stand there. "": nothing of it.
    fn dictation_close(&mut self, text: &str) {
        if let Some(flow) = &mut self.dictation.flow {
            flow.ended = true;
        }
        self.send_task(json!({"cmd": "reply", "id": "words", "text": text, "final": true}));
    }

    /// The phrase is over, and it was no text after all: what was begun is taken back.
    pub fn dictation_settle(&mut self) {
        match &self.dictation.flow {
            Some(flow) if flow.lost.is_some() => self.dictation.flow = None,
            Some(flow) if !flow.ended => self.dictation_close(""),
            _ => {}
        }
    }

    fn flowed(&mut self, outcome: &Value) {
        match &mut self.dictation.flow {
            Some(flow) if !flow.ended => flow.lost = Some(outcome.clone()), // the last words come later
            _ => self.dictation.flow = None,
        }
        if !yes(&outcome["empty"]) {
            self.wrote(outcome);
        }
    }

    fn dried(&mut self, outcome: &Value) {
        match &mut self.dictation.flow {
            Some(flow) if !flow.ended => flow.lost = Some(outcome.clone()),
            _ => {
                let said = self.dictation.flow.take().map(|flow| flow.said);
                self.unopened(outcome, said.unwrap_or_default());
            }
        }
    }

    /// `said`: the whole sentence, when something was opened for it. Without a page to write on, somebody has to look at the screen.
    fn unopened(&mut self, outcome: &Value, said: String) {
        if !said.is_empty() && outcome["reason"] == "no_field" {
            self.after(0.0, move |desk| desk.see(&said, ""));
        } else {
            self.not_written(outcome);
        }
    }

    // ---- the mode

    fn dictation_start(&mut self, words: &str, place: &str, opened: bool) -> bool {
        if !self.enabled() {
            self.say("I can only write in drive mode. Say “drive mode” first.");
            return true;
        }
        if self.task_waits() {
            return true;
        }
        if !self.dictation.on {
            self.dictation.on = true;
            (self.dictation.question, self.dictation.unsure) = (None, false);
            self.plan.asked.clear();
            self.reach_hide(true); // else “two” would be a click
            self.dictation.waiting.push_back(Next::Start {
                place: place.to_owned(),
                opened,
            });
            if self.plan.busy() && self.dictation.step.is_none() {
                self.say("I will write as soon as the other task is done.");
            }
            self.dictation_show();
            self.dictation_next();
        }
        if !words.bare().is_empty() && self.dictation.on {
            self.dictation_write(words, "heard", "");
        }
        true
    }

    fn dictation_ready(&mut self) {
        if self.dictation.waiting.is_empty() && !self.talking() && !self.writing() {
            self.say("I write down what you say now. Say “stop dictation” when you are done.");
        }
    }

    fn dictation_finish(&mut self, words: &str) -> bool {
        if !words.bare().is_empty() {
            self.dictation_write(words, "heard", "");
        }
        (self.dictation.on, self.dictation.question) = (false, None);
        self.dictation_show();
        self.say("Dictation is off.");
        self.offer_later(3.0);
        true
    }

    /// “Stop”, or something went wrong: what was not written yet is dropped.
    pub(crate) fn dictation_stop(&mut self) {
        let one = &mut self.dictation;
        let was = std::mem::take(&mut one.on);
        (one.question, one.step, one.flow, one.spelled) = (None, None, None, 0.0);
        one.word.clear();
        one.waiting.clear();
        if was {
            self.dictation_show();
        }
    }

    /// The pill says whether every word is written down.
    fn dictation_show(&mut self) {
        if self.listener.active && !self.listener.asleep {
            let on = self.dictation.on;
            self.status(if on { LABEL } else { "Listening" });
        }
    }

    /// A paused task would go on after the next step, and nobody has asked for that.
    fn task_waits(&mut self) -> bool {
        let waits = !self.plan.hold.is_empty() || self.pending.is_some();
        if waits {
            self.say("A task is paused. Say “continue” or “stop” first.");
        }
        waits
    }

    // ---- one step after the other

    /// One step for the task process. What came of it goes to whoever `asks`.
    fn dictation_order(&mut self, kind: &str, order: Value, asks: Asks) {
        // The short memory of the plan is for the user's requests
        while let Some((said, _)) = self.plan.before.back()
            && [LABEL, EDIT].contains(&said.as_str())
        {
            self.plan.before.pop_back();
        }
        let label = if kind == "dictate" { LABEL } else { EDIT };
        let order: Map<String, Value> = match order {
            Value::Object(all) => all,
            _ => Map::new(),
        };
        let over = move |desk: &mut Desk, outcome: &Value| {
            desk.dictation.step = None;
            desk.dictation_over(asks, outcome);
            desk.dictation_next();
        };
        let id = self.local(kind, label, order, false, Some(Box::new(over)));
        if self.step_lives(id) {
            self.dictation.step = Some(id);
        }
    }

    fn dictation_over(&mut self, asks: Asks, outcome: &Value) {
        let done = outcome["status"] == "done";
        match asks {
            Asks::Start if done => self.dictation_ready(),
            Asks::Start => self.not_written(outcome),
            Asks::Flow if done => self.flowed(outcome),
            Asks::Flow => self.dried(outcome),
            Asks::Write(_) if done => self.wrote(outcome),
            Asks::Write(opened) => self.unopened(outcome, opened),
            Asks::Edit(edit) if done => self.changed(outcome, edit.act, &edit.words),
            Asks::Edit(edit) => self.not_changed(outcome, edit),
        }
    }

    /// What comes next, when nothing runs.
    fn dictation_next(&mut self) {
        if self.dictation.step.is_some_and(|id| self.step_lives(id)) {
            return;
        }
        match self.dictation.waiting.pop_front() {
            None => {}
            Some(Next::Start { place, opened }) => {
                let mut order = json!({"text": []});
                if !place.is_empty() {
                    order["place"] = place.into();
                } else if opened {
                    order["opened"] = true.into();
                }
                self.dictation_order("dictate", order, Asks::Start);
            }
            Some(Next::Write { texts, how, opened }) => {
                let picked = std::mem::take(&mut self.dictation.picked);
                let end = self.dictation.back && !picked && how != "glue";
                self.dictation.back &= !end;
                let look = how == "typed" && opened.is_empty();
                let mut order =
                    json!({"text": texts, "how": how, "look": look, "like": picked, "end": end});
                if !opened.is_empty() {
                    order["opened"] = true.into();
                }
                self.dictation_order("dictate", order, Asks::Write(opened));
            }
            Some(Next::Edit(edit)) => self.dictation_edit(edit),
        }
    }

    /// Write it now, or together with what waits already. `opened`: the whole sentence, when it goes into what it has opened itself.
    fn dictation_write(&mut self, text: &str, how: &'static str, opened: &str) -> bool {
        let phrase = how == "heard" || how == "typed";
        if phrase && let Some(flow) = self.dictation.flow.as_mut().filter(|flow| !flow.ended) {
            opened.clone_into(&mut flow.said);
            self.dictation.spelled = 0.0;
            self.dictation_close(text);
            return true;
        }
        if self.dictation.waiting.is_empty() && self.task_waits() {
            return true;
        }
        if phrase {
            self.dictation.spelled = 0.0;
        }
        if how == "heard"
            && let Some(Next::Write {
                texts,
                how: "heard",
                ..
            }) = self.dictation.waiting.back_mut()
        {
            texts.push(text.to_owned());
            return true;
        }
        self.dictation.waiting.push_back(Next::Write {
            texts: vec![text.to_owned()],
            how,
            opened: opened.to_owned(),
        });
        self.dictation_next();
        true
    }

    fn write_spelled(&mut self, chars: String) -> bool {
        self.dictation.spelled = self.now;
        self.dictation.word.clone_from(&chars);
        self.dictation_write(&chars, "spelled", "")
    }

    fn wrote(&mut self, outcome: &Value) {
        let (n, sum) = (outcome["n"].clone(), outcome["sum"].clone());
        let last = &mut self.dictation.last;
        if sum.as_str().is_some_and(|sum| !sum.is_empty()) {
            let many = (last.len() + 1).saturating_sub(KEPT);
            last.drain(..many);
            last.push(Mark {
                n,
                sum,
                at: self.now,
            });
        } else {
            last.clear();
        }
        if self.dictation.spelled > 0.0 {
            self.dictation.spelled = self.now;
            if yes(&outcome["big"]) {
                let word = &self.dictation.word;
                self.dictation.word = format!("{}{}", word.head(1).up(), word.tail(1));
            }
            if !self.dictation.on {
                self.offer_later(8.0);
            }
        }
    }

    fn not_written(&mut self, outcome: &Value) {
        let (on, known) = (self.dictation.on, self.dictation.unsure);
        if outcome["status"] == "unverified" {
            self.dictation.unsure = true;
            self.dictation.last.clear();
            if on && known {
                return; // it was said once
            }
        } else if outcome["reason"] != "one_line" {
            self.dictation_stop(); // what is said now would go nowhere
        }
        self.trouble(outcome, on);
    }

    /// Why it did not work, and that it does not write any more when that is so. `on`: whether it did until now.
    fn trouble(&mut self, outcome: &Value, on: bool) {
        let mut told = text(outcome, "summary").to_owned();
        if told.is_empty() {
            told = "That did not work.".into();
        }
        if on && !self.dictation.on {
            told += " Dictation is off.";
        }
        self.say(&told);
    }

    /// Change words in the text.
    fn dictation_change(&mut self, ask: Wish, phrase: &str) -> bool {
        if !self.dictation.waiting.is_empty() || !self.task_waits() {
            let which = match ask.which {
                "" => Value::Null,
                which => which.into(),
            };
            self.dictation.waiting.push_back(Next::Edit(Edit {
                act: ask.act,
                other: if ask.act == "replace" {
                    written(&ask.other, "", &[], true)
                } else {
                    ask.other
                },
                words: ask.words,
                which,
                phrase: phrase.to_owned(),
            }));
        }
        self.dictation_next();
        true
    }

    fn dictation_edit(&mut self, edit: Edit) {
        let mark = self.dictation.last.last();
        if edit.act == "scratch" && mark.is_none() {
            self.say("There is nothing of mine to take back.");
            return self.dictation_next();
        }
        let whole = edit.words.is_empty();
        if self.dictation.picked && whole && ["correct", "spell"].contains(&edit.act) {
            self.changed(&json!({}), edit.act, "");
            return self.dictation_next();
        }
        let act = match edit.act {
            "correct" if whole => "phrase",
            "correct" => "select",
            "spell" => "word",
            act => act,
        };
        let mut order = json!({"act": act, "a": edit.words, "b": edit.other, "which": edit.which});
        if let Some(mark) = mark {
            (order["n"], order["sum"]) = (mark.n.clone(), mark.sum.clone());
        }
        self.dictation_order("edit", order, Asks::Edit(edit));
    }

    fn changed(&mut self, outcome: &Value, act: &'static str, words: &str) {
        let picks = ["select", "range", "correct", "spell"].contains(&act);
        self.dictation.picked = picks;
        self.dictation.back |= picks && yes(&outcome["end"]);
        if ["scratch", "undo"].contains(&act) || act == "correct" && words.is_empty() {
            self.dictation.last.pop();
        }
        match act {
            "correct" if !words.is_empty() => self.other_spellings(words),
            "correct" => {
                let told = if self.dictation.on {
                    "Say it again, or say “spell it”."
                } else {
                    "Say “type” and the right words, or say “spell it”."
                };
                self.dictation_ask(Question::Again, told);
            }
            "spell" => self.dictation_ask(Question::Spell, &format!("Spell it now. {HOW}")),
            "undo" | "redo" => {}
            _ => {
                let mut told = match act {
                    "select" | "range" | "all" => "Selected.",
                    "replace" => "Replaced.",
                    _ => "Removed.",
                }
                .to_owned();
                if yes(&outcome["alike"]) && act != "select" {
                    told += " It was a similar word. Say “undo that” if you meant another.";
                }
                self.say(&told);
            }
        }
    }

    fn not_changed(&mut self, outcome: &Value, edit: Edit) {
        let (reason, on) = (text(outcome, "reason"), self.dictation.on);
        self.dictation.picked = false;
        if reason == "many" {
            let count = outcome["count"].as_i64().unwrap_or(0);
            let ask = if ["replace", "delete"].contains(&edit.act) {
                "First, last or all?"
            } else {
                "First or last?"
            };
            let told = format!("I found it {count} times. {ask}");
            self.dictation_ask(Question::Place(edit, count), &told);
        } else if !edit.phrase.is_empty()
            && ["none", "no_field", "unreadable", "moved"].contains(&reason)
        {
            let phrase = edit.phrase;
            self.after(0.0, move |desk| desk.hear(&phrase, true)); // something else on the screen is meant
        } else if reason == "none" && !edit.words.is_empty() {
            self.say(&format!("I can't find “{}”.", edit.words));
        } else {
            if ["secret", "no_field"].contains(&reason) {
                self.dictation_stop();
            }
            self.trouble(outcome, on);
        }
    }

    // ---- questions, and what the next phrase answers

    fn dictation_ask(&mut self, question: Question, told: &str) {
        (self.dictation.question, self.dictation.asked) = (Some(question), self.now);
        self.tell(told, 400);
    }

    fn other_spellings(&mut self, word: &str) {
        let (word, on) = (word.casefold(), self.dictation.on);
        let kept = memory::words();
        let mut known: Vec<(String, &str)> = vec![];
        for one in &kept {
            let low = one.casefold();
            match known.iter_mut().find(|other| other.0 == low) {
                Some(other) => other.1 = one, // the one that came last counts
                None if low != word => known.push((low, one)),
                None => {}
            }
        }
        let keys: Vec<&str> = known.iter().map(|one| one.0.as_str()).collect();
        let found: Vec<String> = words::close_ones(&word, &keys, 4, 0.5)
            .into_iter()
            .filter_map(|low| known.iter().find(|one| one.0 == low))
            .map(|one| one.1.to_owned())
            .collect();
        let told = if found.is_empty() {
            if on {
                "Say it again, or say “spell it”.".to_owned()
            } else {
                format!("Spell it now. {HOW}")
            }
        } else {
            let all: Vec<String> = found
                .iter()
                .enumerate()
                .map(|(n, one)| format!("{}: {one}.", n + 1))
                .collect();
            let how = if on {
                " Say the number, say it again, or spell it."
            } else {
                " Say the number, or spell it."
            };
            all.join(" ") + how
        };
        self.dictation_ask(Question::Word(found), &told);
    }

    /// Whether this phrase was the answer to a question of ours.
    fn dictation_answered(&mut self, text: &str, key: &str) -> bool {
        let Some(question) = &self.dictation.question else {
            return false;
        };
        if self.now - self.dictation.asked > OPEN {
            self.dictation.question = None;
            return false;
        }
        if LEAVE.contains(&key) {
            (self.dictation.question, self.dictation.picked) = (None, false);
            self.say("Okay, I left it.");
            return true;
        }
        let word = re!(r"^(?:(?:take|use|the|number) )+|(?<=\w) (?:one|ones|of them|please)$")
            .sub("", key);
        let known = |all: &[(&str, i64)]| all.iter().find(|one| one.0 == word).map(|one| one.1);
        let n = known(PLACES)
            .or_else(|| known(NUMBERS).filter(|n| *n != 0))
            .or_else(|| word.is_decimal().then(|| xenode_py::re::number(&word))?)
            .unwrap_or(0);
        if let Question::Place(edit, count) = question {
            let which: Value = if word == "last" {
                "last".into()
            } else if ["all", "both", "every"].contains(&word.as_str())
                && ["replace", "delete"].contains(&edit.act)
            {
                "all".into()
            } else if 0 < n && n <= *count {
                n.into()
            } else {
                Value::Null
            };
            let edit = Edit {
                which,
                phrase: String::new(),
                ..edit.clone()
            };
            self.dictation.question = None;
            if edit.which.is_null() {
                return false;
            }
            self.dictation.waiting.push_back(Next::Edit(edit));
            self.dictation_next();
            return true;
        }
        if SPELL.contains(&key) {
            self.dictation_ask(Question::Spell, &format!("Spell it now. {HOW}"));
            return true;
        }
        if let Question::Word(all) = question
            && 0 < n
            && n <= all.len() as i64
        {
            let word = all[n as usize - 1].clone();
            (self.dictation.question, self.dictation.spelled) = (None, 0.0);
            return self.dictation_write(&word, "spelled", "");
        }
        let spells = matches!(question, Question::Spell);
        let (chars, unknown) = spelling::characters(text);
        if words::spelled(text).size() > 1 || spells && !chars.is_empty() && unknown.is_empty() {
            self.dictation.question = None;
            return self.write_spelled(chars);
        }
        if spells && key.words().iter().any(|part| spelling::is_word(part)) {
            let told = format!("I did not get all of it. Please spell it once more. {HOW}");
            self.dictation_ask(Question::Spell, &told);
            return true;
        }
        self.dictation.question = None;
        false // words again are written over the selection, everything else is a new request
    }

    // ---- words worth keeping

    /// Not while more letters may come.
    fn offer_later(&mut self, seconds: f64) {
        self.after(seconds, move |desk| {
            let now = desk.now;
            if !desk.dictation.on && now - desk.dictation.spelled >= seconds - 1.0 {
                desk.offer_word();
            }
        });
    }

    /// A word that had to be spelled is one that the ear does not know.
    fn offer_word(&mut self) {
        let word = &self.dictation.word;
        if !(word.is_alpha() && word.size() > 2 && self.listener.active)
            || self.own.question.is_some()
            || self.tasks.confirmation.is_some()
            || self.plan.busy()
        {
            return;
        }
        let word = std::mem::take(&mut self.dictation.word);
        let low = word.casefold();
        if memory::words().iter().any(|one| one.casefold() == low) {
            return;
        }
        self.question(
            "I can keep the word that you spelled, so that I hear it right next time. Shall I?",
            "",
            move |desk, yes| {
                let told = if yes {
                    memory::add(Kind::Word, &[&word])
                } else {
                    "Okay, I won't.".into()
                };
                desk.say(if told.is_empty() {
                    "Okay, I will know that word."
                } else {
                    &told
                });
            },
        );
    }
}
