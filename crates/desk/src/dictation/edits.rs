//! Changing words that stand there already, spelling them, the questions about that, and words that the ear should know from now on.

use super::{Asks, Edit, Next, Question, text, words, yes};
use crate::Desk;
use serde_json::{Value, json};
use words::{HOW, LEAVE, PLACES, SPELL, Wish};
use xenode_memory::{self as memory, Kind};
use xenode_mind::{mind::NUMBERS, spelling, writing::written};
use xenode_py::{Str, re, text::Kind as _};

/// Seconds that a question stands.
const OPEN: f64 = 60.0;

impl Desk {
    /// Change words in the text.
    pub(super) fn dictation_change(&mut self, ask: Wish, phrase: &str) -> bool {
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

    pub(super) fn dictation_edit(&mut self, edit: Edit) {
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

    pub(super) fn changed(&mut self, outcome: &Value, act: &'static str, words: &str) {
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

    pub(super) fn not_changed(&mut self, outcome: &Value, edit: Edit) {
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
    pub(super) fn dictation_answered(&mut self, text: &str, key: &str) -> bool {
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
    pub(super) fn offer_later(&mut self, seconds: f64) {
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
