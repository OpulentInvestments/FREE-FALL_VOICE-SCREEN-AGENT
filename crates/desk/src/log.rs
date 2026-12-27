//! The log of what the app does, in plain lines, so that mistakes can be found afterwards: what the user said, which window was in front, what
//! the model answered and how long it thought, what came of every line, and how it ended.
//!
//! There is one file for each day, in logs/activity. It stays on this PC. Every line goes through `safe` first: a password or a code is never in
//! it, also when somebody has said one by mistake. Sound, pictures, the text of pages and what is dictated are not in it either. The user can
//! switch it off in the settings, and delete all of it there.

use crate::Desk;
use chrono::{Local, Timelike};
use serde_json::Value;
use std::{
    fs::{self, OpenOptions},
    io::Write,
    path::PathBuf,
};
use xenode_mind::{privacy::masked, spoken::wants, tongues, withheld::withheld};
use xenode_py::{
    difflib::{Matcher, Tag},
    re,
    text::Str,
};

/// So many files are kept.
const DAYS: usize = 45;
/// Characters of one line.
pub const MOST: usize = 1600;
/// Seconds between two notes that something was heard and not understood.
const QUIET: f64 = 10.0;
/// Seconds after a question for a secret in which nothing that is typed is noted.
const HUSH: f64 = 180.0;
const HIDDEN: &str = "[kept private]";

pub fn folder() -> PathBuf {
    xenode_home::folder().join("logs").join("activity")
}

/// One line without what is secret in it.
pub fn cover(line: &str) -> String {
    let typed = re!(r"\W*(?:type|add|pick|here)\b", "i").starts(line);
    let looks = re!(
        r#"(?<![\w@.#/])(?=[^\s\"“”]*[^\W_][@#$%^&*!][^\W_])(?![\w.+-]+@[\w-]+(?:\.[\w-]+)+(?![\w@]))(?!https?:)[^\s\"“”,;:/()]{5,}"#
    );
    let line = if typed {
        looks.sub(HIDDEN, line)
    } else {
        line.to_owned()
    };
    let line = re!(
        r"(\W*(?:type|add|pick|keep)\b(?=[^:]*(?:pass|pin\b|otp|code|cvv|card|secur|secret|token))[^:]*:\s*)\S.*",
        "i"
    )
    .sub_with(&line, 0, |found| format!("{}{HIDDEN}", found.g(1)));
    if !withheld(&tongues::secret(&line), "").is_empty() {
        return HIDDEN.into();
    }
    // What speaks of a secret, also in the letters of another language. Here it is better to hide too much than too little
    let secret = re!(
        r"pass ?(?:word|code|phrase)|\bpwd\b|\bpin\b|\botp\b|one[- ]time|\bcodes?\b|\bcv[vc]\b|card number|security|\btoken\b|\bkey\b(?=\W+(?:is|:))",
        "i"
    );
    if !secret.has(&line) {
        return masked(&line, false);
    }
    if tongues::OTHER.has(&line) {
        return HIDDEN.into(); // who says what about it in another language cannot be told for sure
    }
    masked(
        &re!(r#"(?<![#\w])[^\s\"“”'/:,;()#]*\d[^\s\"“”'/:,;()]*"#).sub("••••", &line),
        false,
    )
}

/// The text as one line, without what nobody may find in a file.
pub fn safe(text: &str, most: usize) -> String {
    let text = text.head(4 * MOST as isize);
    let lines: Vec<String> = text
        .splitlines()
        .into_iter()
        .map(|line| line.squash().head(MOST as isize).to_owned())
        .filter(|line| !line.is_empty())
        .map(|line| cover(&line))
        .collect();
    let line = lines.join(" / ");
    if line.size() <= most {
        line
    } else {
        format!("{} …", line.head(most as isize))
    }
}

/// The window that a question of the task process is about, from its text: the app, and the beginning of its title.
pub fn front(question: &str) -> String {
    match re!(r"(?m)^In front: (.{0,140})").search(question) {
        Some(found) => safe(found.g(1), 140)
            .trim_end_matches([' ', '.', ','])
            .to_owned(),
        None => "nothing that it may see".into(),
    }
}

/// Somebody who reads the lines instead of a file.
pub type Paper = Box<dyn Fn(&str)>;

#[derive(Default)]
pub struct Log {
    /// Only the real app writes, not a test.
    pub live: bool,
    /// For tests: the lines go there, and into no file.
    pub paper: Option<Paper>,
    /// What was noted of the running task already.
    story: Vec<String>,
    /// The phrase that was noted last, and when.
    last: (String, f64),
    quiet: f64,
    /// Until then nothing that is typed is noted.
    hush: f64,
    day: String,
}

impl Log {
    fn put(&mut self, line: &str) -> std::io::Result<()> {
        if let Some(paper) = &self.paper {
            paper(line);
            return Ok(());
        }
        let now = Local::now();
        let (day, clock) = (now.format("%Y-%m-%d").to_string(), now.format("%H:%M:%S"));
        let folder = folder();
        let file = folder.join(format!("{day}.log"));
        if day != self.day {
            fs::create_dir_all(&folder)?;
            OpenOptions::new().create(true).append(true).open(&file)?;
            let mut all: Vec<PathBuf> = fs::read_dir(&folder)?
                .filter_map(|one| Some(one.ok()?.path()))
                .filter(|one| one.extension().is_some_and(|end| end == "log"))
                .collect();
            all.sort();
            for old in all.iter().rev().skip(DAYS) {
                _ = fs::remove_file(old);
            }
            self.day = day;
        }
        let tenth = now.nanosecond() / 100_000_000 % 10;
        let mut file = OpenOptions::new().create(true).append(true).open(file)?;
        writeln!(file, "{clock}.{tenth}  {line}")
    }
}

impl Desk {
    pub(crate) fn logs(&self) -> bool {
        // In private mode nothing is noted
        self.log.live
            && self.s.get("activity_log").as_bool() != Some(false)
            && !self.s.on("private")
    }

    /// `about`: what the app itself puts before the text, such as times and numbers.
    pub fn write_log(&mut self, kind: &str, text: &str, about: &str) {
        if !self.logs() {
            return;
        }
        let mut text = self.veil.cover(text);
        if self.now < self.log.hush && matches!(kind, "MODEL" | "DID") {
            // What the AI types: all of it is hidden after a question for a secret
            text = re!(r"(?m)^(\W*(?:type|add|pick|here)\b[^:\n]*:).*$", "i").sub_with(
                &text,
                0,
                |found| format!("{} {HIDDEN}", found.g(1)),
            );
            text = re!(r#"(\btype ")[^"]*("? where)"#).sub_with(&text, 0, |found| {
                format!("{}{HIDDEN}{}", found.g(1), found.g(2))
            });
        }
        // No log is worth that something else stops
        _ = self
            .log
            .put(&format!("{kind:<7} {about}{}", safe(&text, MOST)));
    }

    /// Something was heard, and nobody could make anything of it.
    pub fn log_noise(&mut self, what: &str) {
        if self.now - self.log.quiet > QUIET {
            self.log.quiet = self.now;
            self.write_log("NOISE", what, "");
        }
    }

    /// The app has started.
    pub fn begin_log(&mut self) {
        let gone = xenode_memory::tidy();
        self.log.live = true;
        let s_eyes = self.s.get("eyes") == &Value::Bool(false);
        let s = &self.s;
        let ear = if self.any_language() {
            "Sarvam, any language".to_owned()
        } else {
            let (name, _) =
                tongues::names(tongues::code(s.text("speech"))).unwrap_or(("English", ""));
            let far = match self.far().as_str() {
                "" => "",
                "sarvam" => ", Sarvam",
                "freefall" => ", Freefall plan",
                _ => ", server",
            };
            format!("{name}{far}")
        };
        let provider = match s.text("cloud_provider") {
            "" => "local",
            one => one,
        };
        let agent = if s.has("agent") {
            s.text("agent")
        } else {
            "codex"
        };
        let about = format!(
            "Freefall · {provider} · {} · ear: {ear} · agent: {agent}",
            s.of("cloud_models", provider)
        );
        self.write_log("START", "", &about);
        if s_eyes {
            self.s.put("eyes", true);
            self.write_log(
                "LOG",
                "",
                "the setting “eyes: false” is not there any more: the AI sees the screen",
            );
        }
        if !gone.is_empty() {
            self.write_log(
                "NOTED",
                "",
                "a note about the language of messages is out of the memory: that is a setting now",
            );
        }
    }

    /// `by`: the part of the app that took it. Of what is dictated only the number of words is noted.
    pub fn log_heard(&mut self, text: &str, spoken: bool, by: &str) {
        let kind = if spoken { "HEARD" } else { "TYPED" };
        if by == "Dictation" {
            let about = format!(
                "({} words, for the text that is being written)",
                text.words().len()
            );
            return self.write_log(kind, "", &about);
        }
        if text == self.log.last.0 && self.now - self.log.last.1 < 1.0 {
            return; // one part of the app has passed it on to the next
        }
        self.log.last = (text.to_owned(), self.now);
        let mut about = String::new();
        if !by.is_empty() {
            about += &format!("({by}) ");
        }
        if spoken && self.listener.cleaning() {
            about += "(with sound) "; // it may come from the loudspeaker
        }
        if spoken && self.listener.took > 0 {
            about += &format!("({} ms) ", self.listener.took); // from the last sound to the words
        }
        self.write_log(kind, text, &about);
    }

    /// Something from the task process.
    pub fn log_event(&mut self, e: &Value) {
        let text = |name: &str| e[name].as_str().unwrap_or("").to_owned();
        match e["ev"].as_str().unwrap_or("") {
            "start" => self.log.story.clear(),
            "progress" => {
                let story: Vec<String> = e["story"]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .map(|one| one.as_str().map_or(one.to_string(), str::to_owned))
                    .collect();
                // The story may have lost older lines, and its last one may say it in another way by now. Only what is new is noted
                let before = std::mem::take(&mut self.log.story);
                for (what, _, _, a, b) in
                    Matcher::new(before.clone(), story.clone(), false).opcodes()
                {
                    if matches!(what, Tag::Insert | Tag::Replace) {
                        for line in &story[a..b] {
                            self.write_log("DID", line.head(500), "");
                        }
                    }
                }
                self.log.story = if story.is_empty() { before } else { story };
            }
            "result" => {
                let (status, summary) = (text("status"), text("summary"));
                if status == "asked" && !wants(&summary).is_empty() {
                    self.log.hush = self.now + HUSH;
                }
                let calls = e["calls"].as_i64().unwrap_or(0);
                let about = format!(
                    "{} after {:.1} s, {calls} question{}: ",
                    if status.is_empty() { "?" } else { &status },
                    e["total_ms"].as_f64().unwrap_or(0.0) / 1000.0,
                    if calls == 1 { "" } else { "s" }
                );
                self.write_log("END", &summary, &about);
            }
            "failure" => {
                let what = format!("{} in {}", text("failure"), text("path"));
                self.write_log("ERROR", &what, "");
            }
            "confirm" => {
                let what = format!("{} {}", text("summary"), text("reason"));
                self.write_log("ASKS", &what, "");
            }
            "noted" => self.write_log("NOTED", "something about the user", ""),
            "log" | "stderr" => self.write_log("LOG", text("msg").head(300), ""),
            _ => {}
        }
    }

    /// One question to the model, and what came back: its answer with what was used, or why there is none.
    pub fn log_answered(
        &mut self,
        e: &Value,
        result: Result<(&str, &Value), (&str, &str)>,
        took: f64,
    ) {
        let text = |name: &str| e[name].as_str().unwrap_or("");
        let what = if text("use").is_empty() {
            "act"
        } else {
            text("use")
        };
        let how = if text("effort").is_empty() {
            "none"
        } else {
            text("effort")
        };
        let place = if what == "see" {
            format!("{} · ", front(text("text")))
        } else {
            String::new()
        };
        let picture = if e["image"].is_null() || e["image"] == "" || e["image"] == false {
            "without"
        } else {
            "with"
        };
        let about = format!("{what} · {place}{picture} a picture · may think: {how}");
        self.write_log("LOOKS", "", &about);
        match result {
            Err((why, code)) => {
                let about = format!("the model after {took:.1} s: CloudError {code} ");
                self.write_log("ERROR", why.head(200), &about);
            }
            Ok((answer, used)) => {
                let told: Vec<String> = [
                    ("input", "in"),
                    ("cached", "of it read again"),
                    ("stored", "stored"),
                    ("reasoning", "thought"),
                    ("output", "out"),
                ]
                .into_iter()
                .filter_map(|(key, name)| {
                    Some((name, used[key].as_i64().filter(|many| *many != 0)?))
                })
                .map(|(name, many)| format!("{name} {many}"))
                .collect();
                let about = format!("{took:.1} s ({}): ", told.join(", "));
                let shown = match what {
                    "read" | "page" => format!("{} …", answer.head(240)),
                    _ => answer.to_owned(),
                };
                self.write_log("MODEL", &shown, &about);
            }
        }
    }

    /// A step that needs no model, such as scrolling or opening an app.
    pub fn log_step(&mut self, label: &str, note: &str, state: &str, took: f64) {
        let what = if note.is_empty() {
            label.to_owned()
        } else {
            format!("{label}. {note}")
        };
        self.write_log("STEP", &what, &format!("{state}, {took:.1} s: "));
    }

    /// All of it is deleted, also what the task process has noted.
    pub fn clear_log(&mut self) -> usize {
        let mut many = 0;
        // What the task processes note for themselves: places, times and kinds, no words
        for (folder, end) in [(folder(), "log"), (xenode_task::runs::folder(), "jsonl")] {
            for one in fs::read_dir(folder).into_iter().flatten().flatten() {
                let file = one.path();
                if file.extension().is_some_and(|one| one == end) {
                    many += 1;
                    _ = fs::remove_file(file);
                }
            }
        }
        self.log.day.clear();
        many
    }
}
