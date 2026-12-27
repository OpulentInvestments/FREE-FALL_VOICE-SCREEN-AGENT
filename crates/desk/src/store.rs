//! What the user has set, in one file. The names are those of the Python app, so that its file can be taken over as it is.

use serde_json::{Map, Value, json};
use std::io;

const FILE: &str = "desk-settings.json";

/// What counts as long as nothing else was chosen.
fn defaults() -> Map<String, Value> {
    let all = json!({
        "cloud_mode": "Cloud",
        "cloud_provider": "openai",
        // Who thinks, see plans.rs. It gets nothing before the user has agreed
        "cloud_models": {},
        // Of the windows: "light", "dark", or as Windows is
        "look": "system",
        "mode": "drive",
        "takeover": "pause",
        "strict": true,
        "redact_typing": false,
        "activity_log": true,
        "max_turns": 14,
        "seconds": 240,
        "router": true,
        // Answers are read, not heard
        "voice_replies": false,
        "colors": "lavender",
        // A question before everything that sends, pays or deletes. Off: what the user asked for is done at once
        "ask_first": false,
        // The model may also answer with its own computer tool. What it does with that goes through the same checks
        "computer_tool": true,
        // Questions go over a line that stays open, and the answer comes word by word. false: one HTTPS request for each
        "open_line": true,
        // The language that the ear on this PC writes down, by its code. All of them also understand English in between
        "speech": "en",
        // Minutes without a request after which only its name counts, when a server listens. 0: never
        "rest_after": 3,
        // Credits a day (each is worth 10 paise), after which only its name counts. 0: no limit
        "day_limit": 0,
        // Sarvam finds out by itself which language is spoken. "speech" counts for everything else that listens
        "speech_auto": true,
        // The address of a speech server, "sarvam" for the paid service, or "freefall" for the same with the credits of the plan, for a PC
        // without a speech model. Its key is kept in Windows
        "ear_server": "",
        // true: it listens there although this PC has the model
        "ear_far": false,
        // How it writes its answers: "" as they speak, "en" English, "ta" Tamil, "ta-latn" Tanglish
        "answers_in": "",
        // The same for what it types for them to others: messages, replies, comments
        "types_in": "",
        // How it talks to the user: "" as usual, "friendly", "professional", "short", "playful", or "own:" and their own words
        "tone": "",
        // Another name that it listens to, such as "Ada". "Freefall" always works
        "called": "",
        // For what is quick the model writes a small program, and this PC runs it at the speed of the screen
        "reflexes": true,
        // While this PC plays something, its sound is taken out of what the microphone hears
        "clean_sound": true,
        // “open YouTube and …”: it is opened while the rest of the sentence is still being said
        "head_start": true,
        // Another model on Microsoft Foundry that reads long pages there, such as a cheaper one. "": the same one does it
        "reader": "",
        // The picture of the window goes along when the list of its controls says too little, or the model asks for it. true: each time
        "picture_always": false,
        // The AI sees the screen and decides what is meant. false: the planner that knows words only, and its fixed rules
        "eyes": true,
    });
    match all {
        Value::Object(all) => all,
        _ => Map::new(),
    }
}

/// Whether Python takes a value for a yes.
fn yes(value: &Value) -> bool {
    match value {
        Value::Null => false,
        Value::Bool(on) => *on,
        Value::Number(number) => number.as_f64() != Some(0.0),
        Value::String(text) => !text.is_empty(),
        Value::Array(all) => !all.is_empty(),
        Value::Object(all) => !all.is_empty(),
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Settings(Map<String, Value>);

impl Default for Settings {
    fn default() -> Settings {
        Settings(defaults())
    }
}

impl Settings {
    /// These, and for everything else what counts at first.
    pub fn new(own: &Map<String, Value>) -> Settings {
        let mut all = defaults();
        all.extend(
            own.iter()
                .map(|(name, value)| (name.clone(), value.clone())),
        );
        all.insert("cloud_mode".into(), "Cloud".into());
        Settings(all)
    }

    /// The saved ones, or the last good ones when that file is broken.
    pub fn load() -> Settings {
        match xenode_home::read_json(&xenode_home::file(FILE)) {
            Some(Value::Object(own)) => Settings::new(&own),
            _ => Settings::default(),
        }
    }

    /// Put the settings of the app from before to these. What was changed here stays, and what cannot be right is left out. Gives how many are
    /// different now.
    pub fn join(&mut self, old: &Map<String, Value>) -> usize {
        let (first, mut many) = (defaults(), 0);
        for (name, theirs) in old {
            // Windows decides whether an app starts with it, and that one was about the old app
            if matches!(name.as_str(), "startup" | "cloud_mode") {
                continue;
            }
            let usual = first.get(name);
            let kind = |one: &Value| (one.is_boolean(), one.is_number(), one.is_string());
            if usual.is_some_and(|usual| kind(usual) != kind(theirs)) {
                continue;
            }
            let mine = self.0.get(name);
            let value = match (mine, theirs) {
                // Several under one name, such as a model for each provider
                (Some(Value::Object(mine)), Value::Object(theirs)) => {
                    let mut all = theirs.clone();
                    all.extend(mine.iter().map(|one| (one.0.clone(), one.1.clone())));
                    Value::Object(all)
                }
                (Some(mine), _) if usual != Some(mine) => continue,
                _ => theirs.clone(),
            };
            if mine != Some(&value) {
                self.0.insert(name.clone(), value);
                many += 1;
            }
        }
        many
    }

    pub fn save(&self) -> io::Result<()> {
        xenode_home::write_json(&xenode_home::file(FILE), &Value::Object(self.0.clone()))
    }

    pub fn get(&self, name: &str) -> &Value {
        self.0.get(name).unwrap_or(&Value::Null)
    }

    pub fn has(&self, name: &str) -> bool {
        self.0.contains_key(name)
    }

    pub fn on(&self, name: &str) -> bool {
        yes(self.get(name))
    }

    /// The same, with what counts when nobody has chosen.
    pub fn on_or(&self, name: &str, otherwise: bool) -> bool {
        self.0.get(name).map_or(otherwise, yes)
    }

    pub fn text(&self, name: &str) -> &str {
        self.get(name).as_str().unwrap_or("")
    }

    pub fn number(&self, name: &str) -> f64 {
        self.get(name).as_f64().unwrap_or(0.0)
    }

    pub fn number_or(&self, name: &str, otherwise: f64) -> f64 {
        self.get(name).as_f64().unwrap_or(otherwise)
    }

    /// What stands under a name in one that has many, such as the model of a provider.
    pub fn of(&self, name: &str, one: &str) -> &str {
        self.get(name)[one].as_str().unwrap_or("")
    }

    pub fn many(&self, name: &str) -> impl Iterator<Item = (&String, &Value)> {
        self.get(name).as_object().into_iter().flatten()
    }

    pub fn put(&mut self, name: &str, value: impl Into<Value>) {
        self.0.insert(name.to_owned(), value.into());
    }

    pub fn put_of(&mut self, name: &str, one: &str, value: impl Into<Value>) {
        let all = self.0.entry(name.to_owned()).or_insert_with(|| json!({}));
        if !all.is_object() {
            *all = json!({});
        }
        all[one] = value.into();
    }

    pub fn drop_of(&mut self, name: &str, one: &str) {
        if let Some(Value::Object(all)) = self.0.get_mut(name) {
            all.shift_remove(one);
        }
    }

    pub fn take(&mut self, name: &str) -> Option<Value> {
        self.0.shift_remove(name)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_is_chosen_stays() {
        let own = std::env::temp_dir().join(format!("xenode-store-{}", std::process::id()));
        xenode_home::live_in(&own);
        assert_eq!(Settings::load(), Settings::default());
        let mut s = Settings::default();
        s.put("caption_size", 24);
        s.put_of("cloud_models", "acme", "one");
        s.save().expect("saved");
        let again = Settings::load();
        assert_eq!(again.number("caption_size"), 24.0);
        assert_eq!(again.of("cloud_models", "acme"), "one");
        assert_eq!(again, s);
        std::fs::write(xenode_home::file(FILE), "{").expect("written");
        s.save().expect("saved");
        std::fs::remove_dir_all(&own).expect("removed");
    }

    #[test]
    fn those_of_the_old_app_come_to_ours() {
        let old = json!({
            "colors": "ocean", "look": "dark", "startup": true, "cloud_mode": "Own", "rest_after": "3", "onboarded": true,
            "cloud_models": {"acme": "old", "other": "two"}, "called": "Ada", "pause": 1.5,
        });
        let old = old.as_object().expect("settings");
        let mut s = Settings::default();
        s.put("look", "light"); // chosen here
        s.put("pause", 0); // here as well, and nobody knows what is usual
        s.put_of("cloud_models", "acme", "mine");
        assert_eq!(s.join(old), 4);
        assert_eq!((s.text("colors"), s.text("look")), ("ocean", "light"));
        assert_eq!((s.text("called"), s.on("onboarded")), ("Ada", true));
        assert_eq!(s.of("cloud_models", "acme"), "mine");
        assert_eq!(s.of("cloud_models", "other"), "two");
        assert_eq!((s.number("rest_after"), s.number("pause")), (3.0, 0.0));
        assert_eq!((s.text("cloud_mode"), s.has("startup")), ("Cloud", false));
        assert_eq!(s.join(old), 0, "once is enough");
    }

    #[test]
    fn a_yes_is_what_python_takes_for_one() {
        let mut s = Settings::default();
        for (value, on) in [
            (json!(null), false),
            (json!(0), false),
            (json!(0.5), true),
            (json!(""), false),
            (json!("x"), true),
            (json!({}), false),
            (json!([1]), true),
        ] {
            s.put("x", value);
            assert_eq!(s.on("x"), on);
        }
        assert!(s.on_or("y", true) && !s.on_or("y", false));
    }
}
