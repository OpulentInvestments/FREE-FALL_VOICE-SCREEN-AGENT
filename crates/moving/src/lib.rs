//! The app from before, the one in Python: where it is, whether it runs, and how what the user has there comes over.
//!
//! Only copies are made. Nothing of the old app is changed or removed, what is here already stays as it is, and each thing is looked at before it is
//! taken. So all of it can be done again at any time. Everything that is read lies in the folders that `Old` names: a test invents them.
#![cfg(windows)]

pub mod bring;
pub mod find;
pub mod sealed;

use serde_json::{Map, Value};
use std::{
    fs,
    io::{self, ErrorKind},
    path::{Path, PathBuf},
};
use xenode_cloud::keys;
use xenode_memory::{self as memory, habits};
use xenode_py::{re, text::Str};

pub use find::Real;

/// Where the old app is, and where its things are.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Old {
    /// The folder of the program. There lie the settings, two files with keys and addresses, and the large parts.
    pub app: Option<PathBuf>,
    /// The folders with what it keeps about the user, the one that was used last at the front. Windows puts the files of a program aside when
    /// one from the Store has started it, so there can be several.
    pub data: Vec<PathBuf>,
    /// What the names of its keys in the Credential Manager begin with. "": there are none.
    pub keys: String,
}

/// What can come over.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Thing {
    Settings,
    Keys,
    Memory,
    Words,
    Moves,
    Logins,
    Skills,
}

impl Thing {
    /// As the user would call it.
    pub fn name(self) -> &'static str {
        match self {
            Thing::Settings => "your settings",
            Thing::Keys => "your keys",
            Thing::Memory => "what I know about you",
            Thing::Words => "your words",
            Thing::Moves => "what I can do by heart",
            Thing::Logins => "your logins",
            Thing::Skills => "your skills",
        }
    }
}

/// What came over, and what did not.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Taken {
    /// Each with how many are new.
    pub new: Vec<(Thing, usize)>,
    /// Nobody can read them.
    pub broken: Vec<Thing>,
    /// There are some here already, and those of the old app are locked: they cannot be put together.
    pub locked: bool,
    /// The settings of the old app. Whoever has the settings here puts them together.
    pub settings: Map<String, Value>,
}

/// “a, b and c”
fn listed(all: &[Thing]) -> String {
    let names: Vec<&str> = all.iter().map(|one| one.name()).collect();
    match names.split_last() {
        Some((last, [])) => (*last).to_owned(),
        Some((last, first)) => format!("{} and {last}", first.join(", ")),
        None => String::new(),
    }
}

impl Taken {
    pub fn note(&mut self, what: Thing, came: io::Result<usize>) {
        match came {
            Ok(0) => {}
            Ok(many) => {
                match self.new.iter_mut().find(|one| one.0 == what) {
                    Some(one) => one.1 += many,
                    None => self.new.push((what, many)),
                }
                self.new.sort();
            }
            Err(_) => {
                if !self.broken.contains(&what) {
                    self.broken.push(what);
                    self.broken.sort();
                }
            }
        }
    }

    /// Nothing came over, and there is nothing to be told about it.
    pub fn is_empty(&self) -> bool {
        self.new.is_empty() && self.broken.is_empty() && !self.locked
    }

    /// The one line for the user. "": there is nothing to say.
    pub fn told(&self) -> String {
        let mut all = vec![];
        if !self.new.is_empty() {
            let names: Vec<Thing> = self.new.iter().map(|one| one.0).collect();
            all.push(format!("I took over from the old app: {}.", listed(&names)));
        }
        if !self.broken.is_empty() {
            let one = self.broken.len() == 1;
            all.push(format!(
                "I left out {}: {} damaged.",
                listed(&self.broken),
                if one {
                    "that file is"
                } else {
                    "those files are"
                }
            ));
        }
        if self.locked {
            all.push(
                "Its logins stay there: they are locked with your passphrase, and you have some here already."
                    .into(),
            );
        }
        all.join(" ")
    }
}

/// What the desk can do with the old app. Its tests have an invented one.
pub trait Before: Send + Sync {
    /// Look for it. That takes a moment.
    fn find(&self) -> Option<Old>;
    /// It runs right now: then it has the shortcuts and the microphone.
    fn runs(&self) -> bool;
    /// Windows starts it after the sign-in.
    fn starts(&self) -> bool;
    /// Windows does not start it any more. Its entry stays, switched off as in the task manager.
    fn rests(&self) -> io::Result<()>;
    /// Take over its things.
    fn take(&self, old: &Old) -> Taken;
    /// So many bytes of its large parts are used and lie in its folder only.
    fn borrowed(&self, old: &Old) -> u64;
    /// Copy those here.
    fn bring(&self, old: &Old) -> io::Result<()>;
    /// The user shows its folder. None: they did not. `Some(None)`: the old app is not in the one that they have shown.
    fn choose(&self, title: &str) -> Option<Option<PathBuf>>;
}

/// There is no old app.
pub struct Nowhere;

impl Before for Nowhere {
    fn find(&self) -> Option<Old> {
        None
    }
    fn runs(&self) -> bool {
        false
    }
    fn starts(&self) -> bool {
        false
    }
    fn rests(&self) -> io::Result<()> {
        Ok(())
    }
    fn take(&self, _: &Old) -> Taken {
        Taken::default()
    }
    fn borrowed(&self, _: &Old) -> u64 {
        0
    }
    fn bring(&self, _: &Old) -> io::Result<()> {
        Ok(())
    }
    fn choose(&self, _: &str) -> Option<Option<PathBuf>> {
        None
    }
}

fn damaged() -> io::Error {
    ErrorKind::InvalidData.into()
}

/// The text of a file. None: it is not there.
fn text(file: &Path) -> io::Result<Option<String>> {
    match xenode_home::text(file) {
        Ok(text) => Ok(Some(text)),
        Err(error) if error.kind() == ErrorKind::NotFound => Ok(None),
        Err(error) => Err(error),
    }
}

/// Take over everything. `keys`: what the names of our own keys begin with.
pub fn take(old: &Old, keys: &str) -> Taken {
    let mut taken = Taken::default();
    if let Some(app) = &old.app {
        match settings(app) {
            Ok(settings) => taken.settings = settings,
            Err(error) => taken.note(Thing::Settings, Err(error)),
        }
        for name in ["freefall.env", ".env.local"] {
            taken.note(Thing::Keys, notes(app, name));
        }
        taken.note(Thing::Skills, skills(app));
        // The large parts are used from there, until they are copied
        if !xenode_home::elsewhere().contains(app) && bring::borrowed(app) > 0 {
            _ = xenode_home::look_in(app);
        }
    }
    if !old.keys.is_empty() {
        let (new, left) = keys::copy_all(&old.keys, keys);
        taken.note(Thing::Keys, Ok(new));
        if left > 0 {
            taken.note(Thing::Keys, Err(damaged()));
        }
    }
    let unsaved = |_| io::Error::other("not written");
    for data in &old.data {
        let facts = memory::of(data).and_then(|found| match found {
            Some(found) => memory::join(&found).map_err(unsaved),
            None => Ok(0),
        });
        taken.note(Thing::Memory, facts);
        let words = memory::words_of(data).and_then(|found| match found {
            Some(found) => memory::join_words(&found).map_err(unsaved),
            None => Ok(0),
        });
        taken.note(Thing::Words, words);
        let moves = habits::of(data).map(|found| found.map_or(0, habits::join));
        taken.note(Thing::Moves, moves);
        match sealed::take(data) {
            Ok(sealed::Came::New(many)) => taken.note(Thing::Logins, Ok(many)),
            Ok(sealed::Came::Locked) => taken.locked = true,
            Err(error) => taken.note(Thing::Logins, Err(error)),
        }
        _ = route(data); // only a shorter way to a server: it is found again
    }
    taken
}

/// The settings of the old app, or the last good ones when that file is broken.
fn settings(app: &Path) -> io::Result<Map<String, Value>> {
    let mut there = false;
    for name in ["desk-settings.json", "desk-settings.bak"] {
        match text(&app.join(name)) {
            Ok(Some(text)) => {
                if let Ok(Value::Object(mut all)) = serde_json::from_str(&text) {
                    chosen_file(app, &mut all)?;
                    return Ok(all);
                }
                there = true;
            }
            Ok(None) => {}
            Err(_) => there = true,
        }
    }
    if there {
        Err(damaged())
    } else {
        Ok(Map::new())
    }
}

/// A file that the user has chosen in the settings stays where it is, unless it lies in the folder of the old app: that may be gone one day.
fn chosen_file(app: &Path, all: &mut Map<String, Value>) -> io::Result<()> {
    let Some(file) = all.get("foundry_env").and_then(Value::as_str) else {
        return Ok(());
    };
    let file = PathBuf::from(file);
    if let (true, Some(name)) = (file.starts_with(app) && file.is_file(), file.file_name()) {
        let own = xenode_home::file(&format!(
            "foundry-{}",
            name.to_string_lossy().trim_start_matches('.')
        ));
        if !own.exists() {
            xenode_home::write(&own, &fs::read(&file)?)?;
        }
        all.insert("foundry_env".into(), own.to_string_lossy().into());
    }
    Ok(())
}

/// The names of the lines NAME=value and NAME: value.
fn named(line: &str) -> Option<String> {
    re!(r"[ \t]*(?:export[ \t]+)?(\w[\w.-]*)[ \t]*[=:]")
        .matches(line)
        .map(|found| found[1].to_lowercase())
}

/// One of the two files with keys and addresses. When there is one here already, it only gets the names that it does not have.
fn notes(app: &Path, name: &str) -> io::Result<usize> {
    let Some(old) = text(&app.join(name))? else {
        return Ok(0);
    };
    let own = xenode_home::file(name);
    let here = text(&own)?.unwrap_or_default();
    let known: Vec<String> = here.lines().filter_map(named).collect();
    let fresh: Vec<&str> = old
        .lines()
        .filter(|line| named(line).is_some_and(|name| !known.contains(&name)))
        .collect();
    if fresh.is_empty() {
        return Ok(0);
    }
    let all = if here.bare().is_empty() {
        old.clone() // as it is, with every remark
    } else {
        format!(
            "{}\n{}\n",
            here.trim_end_matches(['\r', '\n']),
            fresh.join("\n")
        )
    };
    xenode_home::write(&own, all.as_bytes())?;
    Ok(fresh.len())
}

/// The shorter way to a speech server that was found the last time.
fn route(data: &Path) -> io::Result<()> {
    let own = xenode_home::file("ear.json");
    if let Some(text) = text(&data.join("ear.json"))?
        && !own.exists()
        && let Ok(Value::Object(all)) = serde_json::from_str(&text)
        && all.values().all(Value::is_string)
    {
        xenode_home::write(&own, text.as_bytes())?;
    }
    Ok(())
}

/// What the user has taught Codex: each skill is a folder with a file SKILL.md. One that is here already stays.
fn skills(app: &Path) -> io::Result<usize> {
    let mut many = 0;
    for one in fs::read_dir(app.join("skills"))
        .into_iter()
        .flatten()
        .flatten()
    {
        let (from, to) = (
            one.path(),
            xenode_home::file("skills").join(one.file_name()),
        );
        if from.join("SKILL.md").is_file() && !to.exists() {
            bring::copy(&from, &to, &|_| true)?;
            many += 1;
        }
    }
    Ok(many)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_is_told() {
        let mut taken = Taken::default();
        assert_eq!((taken.is_empty(), taken.told().as_str()), (true, ""));
        taken.note(Thing::Logins, Ok(2));
        assert_eq!(taken.told(), "I took over from the old app: your logins.");
        taken.note(Thing::Settings, Ok(30));
        taken.note(Thing::Keys, Ok(0));
        taken.note(Thing::Keys, Ok(1));
        taken.note(Thing::Keys, Ok(2));
        assert_eq!(
            taken.new,
            [(Thing::Settings, 30), (Thing::Keys, 3), (Thing::Logins, 2)]
        );
        assert_eq!(
            taken.told(),
            "I took over from the old app: your settings, your keys and your logins."
        );
        taken.note(Thing::Memory, Err(damaged()));
        taken.note(Thing::Memory, Err(damaged()));
        assert!(
            taken
                .told()
                .ends_with(" I left out what I know about you: that file is damaged.")
        );
        taken.note(Thing::Words, Err(damaged()));
        assert!(taken.told().ends_with(
            " I left out what I know about you and your words: those files are damaged."
        ));
    }

    #[test]
    fn names_of_lines() {
        for (line, name) in [
            ("ACME_API_KEY=abc", Some("acme_api_key")),
            ("  export Acme_Key : abc", Some("acme_key")),
            ("# ACME=1", None),
            ("", None),
            ("just words", None),
        ] {
            assert_eq!(named(line).as_deref(), name, "{line}");
        }
    }
}
