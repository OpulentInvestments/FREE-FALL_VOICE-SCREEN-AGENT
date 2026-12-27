//! What the app keeps for good: what the user told it (facts), what it has noticed by itself (learned), own commands and own words. In plain
//! files of this Windows user, to be read, changed and emptied in the settings and by voice.
//!
//! Facts go to the model with each request (`known`), so that it knows whom it works for. Secrets are refused, because the files are not
//! encrypted.

pub mod habits;

use serde_json::{Map, Value, json};
use std::{
    collections::BTreeSet,
    fs, io,
    path::{Path, PathBuf},
    sync::LazyLock,
};
use xenode_mind::{
    mind::{AGAIN, GO, HOLD, QUIET, SKIP, STOP, agreed, bare, nod, quick, refused},
    withheld::withheld,
};
use xenode_py::{Re, re, text::Str};

const MOST: usize = 200;
const MOST_LEARNED: usize = 60;
const MOST_WORDS: usize = 60;
const LONGEST: usize = 200;
pub const SECRET: &str = "I don't keep passwords, codes, bank details or long numbers.";
pub const LOCKED: &str = "I can't open my memory right now. Please try again in a moment.";
pub const FULL: &str = "My memory is full. Say “forget”, and what is not needed any more.";
pub const SETTING: &str = "In which language I write is a setting: say “reply to me in English” or “always type my messages in Tanglish”, and it stays like that. For one message just say it.";

static CODE: LazyLock<Re> = LazyLock::new(|| {
    Re::new(
        r"\b(?:codes?|pin|combination|passwords?|passcode|key|login)\b.*\b(?:\d|zero|oh|one|two|three|four|five|six|seven|eight|nine)(?:[\s,.-]*(?:\d|zero|oh|one|two|three|four|five|six|seven|eight|nine)){2}|\b(?:\d|zero|oh|one|two|three|four|five|six|seven|eight|nine)(?:[\s,.-]+(?:\d|zero|oh|one|two|three|four|five|six|seven|eight|nine)){5}\b",
        "i",
    )
});

/// “No, reply it in English” was about one message. The model kept it for good, and from then on turned every Tamil message into English. The
/// language has its own setting.
static WAY: LazyLock<Re> = LazyLock::new(|| {
    const LANGUAGES: &str = "(?:tanglish|hinglish|tenglish|kanglish|manglish|english|tamil|hindi|telugu|kannada|malayalam|bengali|marathi|gujarati|punjabi|urdu)";
    Re::new(
        &format!(
            r"(?:they|the user|user|i)\s+(?:want|wants|prefer|prefers|like|likes)\s+(?:me to (?:write|type|send|reply with)\s+)?(?:their |my |the |all |all their )?(?:repl(?:y|ies)|messages?|answers?|responses?|chats?)?(?: (?:to be |should be )?(?:written|typed|sent|in))*\s*(?:in\s+)?{LANGUAGES}(?:\s*\([^)]*\))?(?:\s*(?:letters|script))?(?:,?\s*(?:and )?not (?:in )?{LANGUAGES})?"
        ),
        "i",
    )
});

const SMALL: &[&str] = &[
    "a", "an", "the", "my", "your", "our", "his", "her", "its", "their", "i", "im", "you", "we",
    "he", "she", "they", "it", "is", "are", "am", "was", "were", "be", "that", "this", "these",
    "those", "of", "to", "in", "on", "at", "for", "from", "with", "and", "or", "about", "me", "us",
    "what", "when", "who", "which", "how", "do", "does", "did", "have", "has", "had", "not",
    "please", "s", "t", "open", "close", "call", "say",
];

/// What is remembered.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Data {
    pub facts: Vec<String>,
    /// What the user says, and what is to be done then.
    pub commands: Vec<(String, String)>,
    pub learned: Vec<String>,
}

/// What can be forgotten.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Kind {
    Fact,
    Learned,
    Command,
    Word,
}

impl Kind {
    pub fn name(self) -> &'static str {
        match self {
            Kind::Fact => "fact",
            Kind::Learned => "learned",
            Kind::Command => "command",
            Kind::Word => "word",
        }
    }
}

fn file() -> PathBuf {
    xenode_home::file("memory.json")
}

/// One word on each line: the ear reads it.
pub fn words_file() -> PathBuf {
    xenode_home::file("words.txt")
}

/// What is in a file, and whether it may be written again. A file in use must not be replaced by an empty one.
fn read<T: Default>(file: PathBuf, check: impl Fn(&str) -> Option<T>) -> (T, bool) {
    let mut free = true;
    for one in [file.clone(), file.with_extension("bak")] {
        match fs::read_to_string(one) {
            Ok(text) => {
                if let Some(data) = check(&text) {
                    return (data, free);
                }
            }
            Err(error)
                if matches!(
                    error.kind(),
                    io::ErrorKind::NotFound | io::ErrorKind::InvalidData
                ) => {}
            Err(_) => free = false,
        }
    }
    (T::default(), free)
}

/// What lies in another folder: the file, or its copy when that is broken. None: there is no such file. An error: it is there, and nobody can
/// read it.
pub(crate) fn elsewhere<T>(
    file: PathBuf,
    check: impl Fn(&str) -> Option<T>,
) -> io::Result<Option<T>> {
    let mut why = None;
    for one in [file.clone(), file.with_extension("bak")] {
        match fs::read_to_string(one) {
            Ok(text) => match check(&text) {
                Some(data) => return Ok(Some(data)),
                None => why = Some(io::ErrorKind::InvalidData.into()),
            },
            Err(error) if error.kind() == io::ErrorKind::NotFound => {}
            Err(error) => why = Some(error),
        }
    }
    why.map_or(Ok(None), Err)
}

/// Both copies get the new text, so nothing that was forgotten stays on the disk.
pub(crate) fn write(file: PathBuf, text: &str) -> io::Result<()> {
    xenode_home::write(&file, text.as_bytes())?;
    xenode_home::write(&file.with_extension("bak"), text.as_bytes())
}

fn facts(text: &str) -> Option<Data> {
    let all: Value = serde_json::from_str(text).ok()?;
    let texts = |value: &Value| -> Option<Vec<String>> {
        value
            .as_array()?
            .iter()
            .map(|one| one.as_str().map(str::to_owned))
            .collect()
    };
    let learned = match &all["learned"] {
        Value::Null => Vec::new(),
        some => texts(some)?,
    };
    let commands: Option<Vec<(String, String)>> = all["commands"]
        .as_object()?
        .iter()
        .map(|(phrase, request)| Some((phrase.clone(), request.as_str()?.to_owned())))
        .collect();
    Some(Data {
        facts: texts(&all["facts"])?,
        commands: commands?,
        learned,
    })
}

fn rows(text: &str) -> Option<Vec<String>> {
    Some(
        text.splitlines()
            .into_iter()
            .map(|line| line.bare().to_owned())
            .filter(|line| !line.is_empty())
            .collect(),
    )
}

pub fn load() -> Data {
    read(file(), facts).0
}

pub fn words() -> Vec<String> {
    read(words_file(), rows).0
}

/// What the app from before remembers, in this folder.
pub fn of(folder: &Path) -> io::Result<Option<Data>> {
    elsewhere(folder.join("memory.json"), facts)
}

/// Its words.
pub fn words_of(folder: &Path) -> io::Result<Option<Vec<String>>> {
    elsewhere(folder.join("words.txt"), rows)
}

/// The same thing said in the same way.
fn key(text: &str) -> String {
    let key = bare(text);
    if key.is_empty() { text.to_owned() } else { key }
}

/// The last ones of `old` for which there is room beside so many others.
fn room<T>(old: &mut Vec<T>, others: usize, most: usize) {
    let many = (old.len() + others).saturating_sub(most);
    old.drain(..many.min(old.len()));
}

/// Put what was remembered elsewhere to what is remembered here. What is here stays as it is, and counts as the newer one. Gives how many are
/// new, or the reason why not.
pub fn join(old: &Data) -> Result<usize, String> {
    let here = load();
    let known: BTreeSet<String> = here
        .facts
        .iter()
        .chain(&here.learned)
        .map(|one| key(one))
        .collect();
    let fresh = |all: &[String]| -> Vec<String> {
        all.iter()
            .filter(|one| !known.contains(&key(one)))
            .cloned()
            .collect()
    };
    let (mut facts, mut learned) = (fresh(&old.facts), fresh(&old.learned));
    // A command never calls another one of the user's
    let calls = |request: &str| here.commands.iter().any(|one| one.0 == bare(request));
    let called = |phrase: &str| here.commands.iter().any(|one| bare(&one.1) == phrase);
    let mut commands: Vec<(String, String)> = old
        .commands
        .iter()
        .filter(|(phrase, request)| !(calls(phrase) || calls(request) || called(phrase)))
        .cloned()
        .collect();
    room(&mut facts, here.facts.len(), MOST);
    room(&mut learned, here.learned.len(), MOST_LEARNED);
    room(&mut commands, here.commands.len(), MOST);
    let many = facts.len() + learned.len() + commands.len();
    if many == 0 {
        return Ok(0);
    }
    let why = change(|data| {
        facts.append(&mut data.facts);
        learned.append(&mut data.learned);
        commands.append(&mut data.commands);
        *data = Data {
            facts,
            commands,
            learned,
        };
        String::new()
    });
    if why.is_empty() { Ok(many) } else { Err(why) }
}

/// The same for words and names.
pub fn join_words(old: &[String]) -> Result<usize, String> {
    let here = words();
    let known: BTreeSet<String> = here.iter().map(|one| one.casefold()).collect();
    let mut fresh: Vec<String> = old
        .iter()
        .filter(|one| !known.contains(&one.casefold()))
        .cloned()
        .collect();
    room(&mut fresh, here.len(), MOST_WORDS);
    let many = fresh.len();
    if many == 0 {
        return Ok(0);
    }
    let why = change_words(|known| {
        fresh.append(known);
        *known = fresh;
        String::new()
    });
    if why.is_empty() { Ok(many) } else { Err(why) }
}

/// Change something, and write it down. "" or the reason why not, as it is spoken.
fn change(then: impl FnOnce(&mut Data) -> String) -> String {
    let (mut data, free) = read(file(), facts);
    if !free {
        return LOCKED.into();
    }
    let reason = then(&mut data);
    if !reason.is_empty() {
        return reason;
    }
    let commands: Map<String, Value> = data
        .commands
        .into_iter()
        .map(|(phrase, request)| (phrase, request.into()))
        .collect();
    let all = json!({"facts": data.facts, "commands": commands, "learned": data.learned});
    saved(
        serde_json::to_string_pretty(&all)
            .map_err(io::Error::other)
            .and_then(|text| write(file(), &text)),
    )
}

fn change_words(then: impl FnOnce(&mut Vec<String>) -> String) -> String {
    let (mut known, free) = read(words_file(), rows);
    if !free {
        return LOCKED.into();
    }
    let reason = then(&mut known);
    if !reason.is_empty() {
        return reason;
    }
    saved(write(words_file(), &known.join("\n")))
}

fn saved(done: io::Result<()>) -> String {
    if done.is_ok() {
        String::new()
    } else {
        "I could not save that.".into()
    }
}

pub fn secret(text: &str) -> bool {
    !withheld(text, "").is_empty() || CODE.has(text)
}

/// Whether a phrase already does something for everybody.
pub fn meaning(phrase: &str) -> bool {
    let key = bare(phrase);
    [STOP, HOLD, GO, SKIP, AGAIN, QUIET]
        .iter()
        .any(|all| all.contains(&key.as_str()))
        || agreed(&key)
        || refused(&key)
        || nod(&key)
        || quick(phrase).is_some_and(|steps| !steps.is_empty())
}

/// Takes away what was kept like that before. What is gone now.
pub fn tidy() -> Vec<String> {
    let data = load();
    let gone: Vec<String> = data
        .facts
        .iter()
        .chain(&data.learned)
        .filter(|one| WAY.is(one.strip(" .")))
        .cloned()
        .collect();
    let named: Vec<(Kind, String)> = gone.iter().map(|one| (Kind::Fact, one.clone())).collect();
    if !gone.is_empty() && clear(&named).is_some() {
        gone
    } else {
        Vec::new()
    }
}

/// Keep a fact, something learned, a command (phrase, request) or a word. "" or the reason why not, as it is spoken.
pub fn add(kind: Kind, values: &[&str]) -> String {
    let values: Vec<String> = values
        .iter()
        .map(|one| one.squash().strip(" .!?,").to_owned())
        .collect();
    if !values.iter().all(|one| re!(r"[^\W_]").has(one)) {
        return "I did not get that. Please say it in one go.".into();
    }
    if values.iter().any(|one| secret(one)) {
        return SECRET.into();
    }
    if matches!(kind, Kind::Fact | Kind::Learned) && WAY.is(&values[0]) {
        return SETTING.into();
    }
    if values.iter().any(|one| one.size() > LONGEST) {
        return "That is too long for me to keep. Please say it in one short sentence.".into();
    }
    let first = values[0].clone();
    if kind == Kind::Word {
        if first.size() > 40 || first.words().len() > 4 || re!(r"\d{4}").has(&first) {
            return "That is no single word or name.".into();
        }
        return change_words(|known| {
            known.retain(|one| one.casefold() != first.casefold());
            if known.len() >= MOST_WORDS {
                return format!(
                    "I can keep {MOST_WORDS} words. Say “forget the word”, and one that is not needed any more."
                );
            }
            known.push(first);
            String::new()
        });
    }
    let (phrase, request) = (bare(&first), values.get(1).cloned().unwrap_or_default());
    if kind == Kind::Command {
        if phrase.size() < 2 || meaning(&first) {
            return format!("“{first}” already means something. Please take other words.");
        }
        if phrase.words().len() > 6 {
            return "Please take a shorter phrase, up to six words.".into();
        }
        let wanted = bare(&request);
        if agreed(&wanted) || refused(&wanted) && !STOP.contains(&wanted.as_str()) {
            return "An answer to my questions has to come from you each time.".into();
        }
    }
    let key = bare(&first);
    let same = |one: &String| bare(one) == key;
    change(|data| {
        match kind {
            Kind::Command => {
                let wanted = bare(&request);
                if wanted == phrase || data.commands.iter().any(|one| one.0 == wanted) {
                    return "A command can't call another one of yours. Please say what I should do.".into();
                }
                data.commands.retain(|one| one.0 != phrase);
                data.commands.push((phrase, request));
            }
            Kind::Learned => {
                if data.facts.iter().any(same) {
                    return String::new(); // the user has said so themselves
                }
                data.learned.retain(|one| !same(one));
                data.learned.push(first.clone());
                let many = data.learned.len().saturating_sub(MOST_LEARNED);
                data.learned.drain(..many);
            }
            _ => {
                data.facts.retain(|one| !same(one));
                data.facts.push(first.clone());
                data.learned.retain(|one| !same(one));
            }
        }
        if data.facts.len() > MOST || data.commands.len() > MOST {
            FULL.into()
        } else {
            String::new()
        }
    })
}

/// The words that say what a sentence is about: "my doctor's office" -> doctor, office.
pub fn content(text: &str) -> BTreeSet<String> {
    let low = text.casefold();
    let plain = re!(r"['’]s?\b").sub("", &low);
    re!(r"[^\W_]+")
        .all(&plain)
        .into_iter()
        .map(|word| {
            if word.size() > 3 && word.ends_with('s') {
                word[..word.len() - 1].to_owned()
            } else {
                word.to_owned()
            }
        })
        .filter(|word| !SMALL.contains(&word.as_str()))
        .collect()
}

/// What `asked` names: each with its text as the user would say it. Every word of it has to be there.
pub fn matches(asked: &str) -> Vec<(Kind, String)> {
    let data = load();
    let only = re!(
        r"\W*(?:the |my own )?(word|name|command|phrase)\s+(\S.*)",
        "i"
    )
    .matches(asked);
    let kind = only
        .as_ref()
        .map(|found| match found[1].to_lowercase().as_str() {
            "word" | "name" => Kind::Word,
            _ => Kind::Command,
        });
    let key = bare(only.as_ref().map_or(asked, |found| &found[2]));
    let wanted = content(asked);
    let mut found = Vec::new();
    if kind.is_none() {
        for fact in data.facts.iter().chain(&data.learned) {
            if key == bare(fact) || !wanted.is_empty() && wanted.is_subset(&content(fact)) {
                found.push((Kind::Fact, fact.clone()));
            }
        }
    }
    if kind != Some(Kind::Word) {
        let phrase = re!(r"^when i say ").sub("", &key);
        found.extend(
            data.commands
                .iter()
                .filter(|one| one.0 == phrase)
                .map(|one| (Kind::Command, one.0.clone())),
        );
    }
    if kind != Some(Kind::Command) {
        found.extend(
            words()
                .into_iter()
                .filter(|one| bare(one) == key)
                .map(|one| (Kind::Word, one)),
        );
    }
    found
}

/// Forget what `asked` names, or "everything". What was forgotten, or None when it could not be.
pub fn drop(asked: &str) -> Option<Vec<String>> {
    if bare(asked) != "everything" {
        return clear(&matches(asked));
    }
    let data = load();
    let facts = data
        .facts
        .into_iter()
        .chain(data.learned)
        .map(|one| (Kind::Fact, one));
    let commands = data.commands.into_iter().map(|one| (Kind::Command, one.0));
    let own = words().into_iter().map(|one| (Kind::Word, one));
    clear(&facts.chain(commands).chain(own).collect::<Vec<_>>())
}

/// Forget these.
pub fn clear(gone: &[(Kind, String)]) -> Option<Vec<String>> {
    let named = |kind: Kind, text: &String| gone.iter().any(|one| one.0 == kind && one.1 == *text);
    let some = |kind: Kind| gone.iter().any(|one| one.0 == kind);
    if some(Kind::Fact) || some(Kind::Command) {
        let why = change(|data| {
            data.facts.retain(|one| !named(Kind::Fact, one));
            data.learned.retain(|one| !named(Kind::Fact, one));
            data.commands.retain(|one| !named(Kind::Command, &one.0));
            String::new()
        });
        if !why.is_empty() {
            return None;
        }
    }
    if some(Kind::Word) {
        let why = change_words(|known| {
            known.retain(|one| !named(Kind::Word, one));
            String::new()
        });
        if !why.is_empty() {
            return None;
        }
    }
    let told = |(kind, text): &(Kind, String)| match kind {
        Kind::Fact | Kind::Learned => text.clone(),
        _ => format!("the {} {text}", kind.name()),
    };
    Some(gone.iter().map(told).collect())
}

/// What is known about the user, for whoever works for them: everything, or when that is a lot, what fits this request and what is newest.
pub fn known(request: &str, most: usize, size: usize) -> Vec<String> {
    let data = load();
    let facts = data.facts.len();
    let every: Vec<String> = data.facts.into_iter().chain(data.learned).collect();
    if every.len() <= most && every.iter().map(|one| one.size()).sum::<usize>() <= size {
        return every;
    }
    let fitting = content(request);
    let mut order: Vec<usize> = (0..every.len()).collect();
    let worth = |n: usize| {
        (
            fitting.intersection(&content(&every[n])).count(),
            n < facts,
            n,
        )
    };
    order.sort_by_key(|n| std::cmp::Reverse(worth(*n)));
    let (mut kept, mut room) = (BTreeSet::new(), size as i64);
    for n in order.into_iter().take(most) {
        room -= every[n].size() as i64;
        if room < 0 {
            break;
        }
        kept.insert(n);
    }
    kept.into_iter().map(|n| every[n].clone()).collect()
}

/// The facts that share a word with a request, best first, newest before older: at most 8, and 600 characters.
pub fn lines(request: &str) -> Vec<String> {
    let wanted = content(request);
    let mut fits: Vec<(usize, usize, String)> = load()
        .facts
        .into_iter()
        .enumerate()
        .map(|(n, fact)| (wanted.intersection(&content(&fact)).count(), n, fact))
        .filter(|one| one.0 > 0)
        .collect();
    fits.sort_by(|a, b| b.cmp(a));
    let (mut out, mut long) = (Vec::new(), 0);
    for (.., fact) in fits.into_iter().take(8) {
        long += fact.size();
        if long > 600 {
            break;
        }
        out.push(fact);
    }
    out
}
