//! The ear for English and 26 languages of India, each with English in the same sentence, run by transcribe.cpp on this PC. No sound leaves the
//! computer.
//!
//! Built with Indic-Transcribe-Flex from Bodhan AI / AI4Bharat (Indic Open Model License 1.0).
//!
//! It writes Tamil words in Tamil, Hindi ones in Hindi and English ones in Latin letters. In the original this is a mode; transcribe.cpp does not
//! know it, so in our copy of the model file the mark for "as it is spoken" (stt.canary.special.noitn_id) is the one for "mixed" (8 instead of 9).
//! Nothing else in it was changed. It takes no hints and does not say how sure it is. When nobody spoke it writes "ம்" in Tamil, "REDACTED" in most
//! other languages, "100%" or "10000" in a few. It is the ear for English as well: of 19 clips all were right. Asked for English it writes only
//! English letters, but “Okay” for a short noise, so what is that short is read once more as Tamil.
//!
//! `read` makes words of a phrase, whoever listens: the model on this PC, or the same one on a server.

use crate::{
    Problem, part, samples,
    transcribe::{Backend, Session, Trouble},
};
use std::{
    collections::HashSet,
    path::{Path, PathBuf},
    sync::LazyLock,
};
use xenode_mind::{
    called::FREEFALL,
    launcher::{APPS, SITES, normalize},
    likeness::{self, FRAME, Heard, alike, nearly, same},
    numerals::{addresses, numerals},
    tongues,
};
use xenode_py::{
    Re, Str, re,
    text::{Kind, normal},
};

/// The program that runs the model, and the model.
pub const PROGRAM: &str = "indic/transcribe.dll";
pub const MODEL: &str = "models/Indic-Transcribe-flex-mixed-Q8_0.gguf";
const RATE: usize = crate::microphone::RATE;
/// Seconds: it was trained with at most 30.
const LONGEST: usize = 28;
/// What is told for words, as it does not say it itself.
pub const SURE: f64 = 0.9;
/// What it writes when nobody spoke.
static NOBODY: LazyLock<Re> = LazyLock::new(|| {
    Re::new(
        r"[\s.,!?…]*(?:(?:ம்+|ஹ்ம்+|ம்ஹ்ம்|h?mm+|ஆ|அ|অঁ|uh|um|\[?REDACTED\]?)[\s.,!?…]*)*",
        "i",
    )
});
/// what noise is in Gujarati, Kannada and Kashmiri. Nobody is known to say just this
static NUMBER: LazyLock<Re> = LazyLock::new(|| Re::new(r"\W*10+\W*", ""));
static GONE: LazyLock<Re> = LazyLock::new(|| Re::new(r"\s*\[?\bREDACTED\b\]?", ""));
/// Said in these languages they are the same secrets: what keeps them on this PC knows the English words.
static SECRETS: LazyLock<Vec<(Re, &str)>> = LazyLock::new(|| {
    vec![
        (
            Re::new("கடவு ?ச்?சொல்|பாஸ் ?வ[ேொோ]ர்[டட்]+|பாஸ்வர்ட்", ""),
            "password",
        ),
        (
            Re::new(
                "पास ?व[रऱ]्ड|పాస్\u{200c}?వర్డ్|ಪಾಸ್\u{200c}?ವರ್ಡ್|പാസ്\u{200c}?വേഡ്|പാസ്\u{200c}?വേർഡ്|পাস ?ওয়ার্ড|পাছৱৰ্ড|પાસવર્ડ|ਪਾਸਵਰਡ|پاس ?ورڈ|ପାସ ?ୱାର୍ଡ",
                "",
            ),
            "password",
        ),
        (
            Re::new(
                "ஓ ?டி ?பி|ओ ?टी ?पी|ఓ ?టీ ?పీ|ಒ ?ಟಿ ?ಪಿ|ഒ ?ടി ?പി|ও ?টি ?পি|ઓ ?ટી ?પી|ਓ ?ਟੀ ?ਪੀ|او ?ٹی ?پی|ଓ ?ଟି ?ପି",
                "",
            ),
            "OTP",
        ),
        (Re::new("பின் ?நம்பர்", ""), "PIN number"),
    ]
});
/// The name of the app in all these languages.
static FREE: LazyLock<Re> = LazyLock::new(|| {
    Re::new(
        r"\b(?:free[ -]?fall|ஃப்ரீ ?ஃபால்|ப்ரீ ?ஃபால்|ஃப்ரீஃபால்|फ्री ?फॉल|फ्रीफॉल|ఫ్రీ ?ఫాల్|ಫ್ರೀ ?ಫಾಲ್|ഫ്രീ ?ഫാൾ|ফ্রি ?ফল|ફ્રી ?ફોલ|ਫ੍ਰੀ ?ਫਾਲ|فری ?فال)",
        "i",
    )
});

/// Words everybody uses. They stay as they were heard, though a name on the screen sounds the same: with a Mani among the chats “how many days” is no “how Mani days”.
static ORDINARY: LazyLock<HashSet<&str>> = LazyLock::new(|| {
    HashSet::from([
        "a",
        "able",
        "about",
        "above",
        "across",
        "ad",
        "add",
        "after",
        "again",
        "against",
        "ago",
        "all",
        "almost",
        "alone",
        "along",
        "already",
        "also",
        "always",
        "am",
        "among",
        "an",
        "and",
        "another",
        "answer",
        "any",
        "anyone",
        "anything",
        "app",
        "are",
        "area",
        "around",
        "as",
        "ask",
        "at",
        "away",
        "back",
        "bad",
        "bag",
        "bank",
        "bar",
        "be",
        "beach",
        "because",
        "bed",
        "been",
        "before",
        "begin",
        "behind",
        "being",
        "below",
        "best",
        "better",
        "between",
        "big",
        "bill",
        "bit",
        "black",
        "blue",
        "board",
        "boat",
        "book",
        "both",
        "bottom",
        "box",
        "boy",
        "bread",
        "bring",
        "brother",
        "brown",
        "build",
        "bus",
        "business",
        "busy",
        "but",
        "button",
        "buy",
        "by",
        "cake",
        "call",
        "came",
        "can",
        "car",
        "card",
        "care",
        "case",
        "cat",
        "change",
        "chat",
        "check",
        "child",
        "choose",
        "city",
        "class",
        "clean",
        "clear",
        "click",
        "close",
        "cloud",
        "code",
        "coffee",
        "cold",
        "color",
        "come",
        "copy",
        "cost",
        "could",
        "country",
        "course",
        "cup",
        "cut",
        "dark",
        "date",
        "dawn",
        "day",
        "dear",
        "deep",
        "delete",
        "did",
        "different",
        "dinner",
        "do",
        "doctor",
        "does",
        "dog",
        "done",
        "door",
        "down",
        "draft",
        "draw",
        "drive",
        "drop",
        "due",
        "during",
        "each",
        "early",
        "easy",
        "eat",
        "edit",
        "eight",
        "eighteen",
        "eighty",
        "either",
        "eleven",
        "else",
        "empty",
        "end",
        "enough",
        "enter",
        "even",
        "evening",
        "event",
        "ever",
        "every",
        "everyone",
        "everything",
        "eye",
        "face",
        "fact",
        "fall",
        "family",
        "far",
        "fast",
        "father",
        "few",
        "field",
        "fifteen",
        "fifty",
        "file",
        "fill",
        "find",
        "fine",
        "finish",
        "fire",
        "first",
        "fish",
        "five",
        "fix",
        "floor",
        "follow",
        "food",
        "foot",
        "for",
        "form",
        "forty",
        "found",
        "four",
        "free",
        "friend",
        "from",
        "front",
        "full",
        "fun",
        "game",
        "gave",
        "get",
        "girl",
        "give",
        "glass",
        "go",
        "goes",
        "going",
        "gold",
        "gone",
        "good",
        "got",
        "grace",
        "great",
        "green",
        "grey",
        "group",
        "grow",
        "had",
        "hair",
        "half",
        "hand",
        "happen",
        "happy",
        "hard",
        "has",
        "have",
        "he",
        "head",
        "hear",
        "heard",
        "heart",
        "heavy",
        "held",
        "hello",
        "help",
        "her",
        "here",
        "hey",
        "high",
        "him",
        "his",
        "hit",
        "hold",
        "holiday",
        "home",
        "hope",
        "hot",
        "hour",
        "house",
        "how",
        "hundred",
        "i",
        "idea",
        "if",
        "image",
        "important",
        "in",
        "inside",
        "instead",
        "into",
        "is",
        "it",
        "item",
        "its",
        "job",
        "join",
        "joy",
        "just",
        "keep",
        "key",
        "kind",
        "kitchen",
        "know",
        "land",
        "language",
        "large",
        "last",
        "late",
        "later",
        "laugh",
        "lead",
        "learn",
        "leave",
        "left",
        "less",
        "let",
        "letter",
        "life",
        "light",
        "like",
        "line",
        "link",
        "list",
        "listen",
        "little",
        "live",
        "lock",
        "long",
        "look",
        "lost",
        "lot",
        "love",
        "low",
        "lunch",
        "machine",
        "made",
        "mail",
        "main",
        "make",
        "man",
        "many",
        "map",
        "mark",
        "market",
        "matter",
        "may",
        "maybe",
        "me",
        "mean",
        "meet",
        "meeting",
        "men",
        "menu",
        "message",
        "middle",
        "might",
        "milk",
        "mind",
        "mine",
        "minute",
        "miss",
        "money",
        "month",
        "more",
        "morning",
        "most",
        "mother",
        "mouse",
        "move",
        "movie",
        "much",
        "music",
        "must",
        "my",
        "name",
        "near",
        "need",
        "never",
        "new",
        "news",
        "next",
        "nice",
        "night",
        "nine",
        "nineteen",
        "ninety",
        "no",
        "none",
        "noon",
        "not",
        "note",
        "nothing",
        "now",
        "number",
        "of",
        "off",
        "office",
        "often",
        "oh",
        "ok",
        "okay",
        "old",
        "on",
        "once",
        "one",
        "only",
        "open",
        "or",
        "order",
        "other",
        "our",
        "out",
        "outside",
        "over",
        "own",
        "page",
        "paid",
        "paint",
        "paper",
        "park",
        "part",
        "party",
        "pass",
        "past",
        "pay",
        "pen",
        "people",
        "person",
        "phone",
        "photo",
        "pick",
        "picture",
        "piece",
        "place",
        "plan",
        "play",
        "please",
        "point",
        "post",
        "power",
        "present",
        "press",
        "price",
        "print",
        "problem",
        "program",
        "project",
        "put",
        "question",
        "quick",
        "quiet",
        "quite",
        "rain",
        "ran",
        "read",
        "ready",
        "real",
        "really",
        "reason",
        "red",
        "remember",
        "remind",
        "remove",
        "reply",
        "report",
        "rest",
        "right",
        "ring",
        "river",
        "road",
        "room",
        "rose",
        "round",
        "row",
        "run",
        "said",
        "sale",
        "same",
        "sat",
        "save",
        "saw",
        "say",
        "school",
        "screen",
        "scroll",
        "sea",
        "search",
        "seat",
        "second",
        "see",
        "seem",
        "seen",
        "select",
        "sell",
        "send",
        "sent",
        "set",
        "seven",
        "several",
        "shall",
        "share",
        "she",
        "ship",
        "shop",
        "short",
        "should",
        "show",
        "side",
        "sign",
        "simple",
        "since",
        "sing",
        "sister",
        "sit",
        "six",
        "sleep",
        "slow",
        "small",
        "so",
        "some",
        "someone",
        "something",
        "sometimes",
        "song",
        "soon",
        "sorry",
        "sort",
        "sound",
        "speak",
        "spend",
        "stand",
        "star",
        "start",
        "stay",
        "still",
        "stop",
        "store",
        "story",
        "street",
        "strong",
        "such",
        "sue",
        "sun",
        "sure",
        "table",
        "tail",
        "take",
        "talk",
        "tall",
        "tea",
        "team",
        "tell",
        "ten",
        "test",
        "text",
        "than",
        "thank",
        "thanks",
        "that",
        "the",
        "their",
        "them",
        "then",
        "there",
        "these",
        "they",
        "thing",
        "think",
        "third",
        "thirteen",
        "thirty",
        "this",
        "those",
        "though",
        "three",
        "through",
        "ticket",
        "till",
        "time",
        "times",
        "tired",
        "title",
        "to",
        "today",
        "together",
        "told",
        "tomorrow",
        "tonight",
        "too",
        "took",
        "top",
        "touch",
        "town",
        "train",
        "tree",
        "trip",
        "true",
        "try",
        "turn",
        "twelve",
        "twenty",
        "two",
        "type",
        "under",
        "undo",
        "until",
        "up",
        "upon",
        "us",
        "use",
        "user",
        "usual",
        "very",
        "video",
        "view",
        "visit",
        "voice",
        "wait",
        "walk",
        "wall",
        "want",
        "war",
        "warm",
        "was",
        "wash",
        "watch",
        "water",
        "way",
        "we",
        "weather",
        "week",
        "weekend",
        "well",
        "went",
        "were",
        "what",
        "when",
        "where",
        "whether",
        "which",
        "while",
        "white",
        "who",
        "whole",
        "why",
        "wide",
        "will",
        "win",
        "wind",
        "window",
        "wish",
        "with",
        "within",
        "without",
        "woman",
        "word",
        "work",
        "world",
        "worry",
        "would",
        "write",
        "wrong",
        "yeah",
        "year",
        "yellow",
        "yes",
        "yesterday",
        "yet",
        "you",
        "young",
        "your",
    ])
});

const WHO: &str = "(?:i|you|we|they|he|she|it|this|that|these|those|the|there|my|your|our|his|her|their|any|anyone|anybody|someone|somebody|people)";
/// A sentence that begins like this is a question.
static ASKS: LazyLock<Re> = LazyLock::new(|| {
    Re::new(
        &format!(
            r"(?:(?:and|so|but|ok|okay|hey|well|then),? )*(?:(?:what|who|whose|where|why|how|which)\b(?! (?:to|i|you|we|they|he|she|it)\b)|do (?:i|you|we|they|people)\b|ha(?:ve|d) (?:i|you|we|they)\b|(?:when )?(?:is|are|am|was|were|does|did|can|could|will|would|should|shall|may|has) {WHO}\b)"
        ),
        "i",
    )
});
/// Words that it tears apart.
static TORN: LazyLock<Vec<(Re, &str)>> = LazyLock::new(|| {
    vec![
        (
            Re::new(
                r"\b(let|it|that|what|he|she|there|here|where|who|how) s\b",
                "i",
            ),
            r"\1's",
        ),
        (
            Re::new(
                r"\b(do|does|did|is|are|was|were|wo|ca|could|should|would|has|have|had|must|need)n t\b",
                "i",
            ),
            r"\1n't",
        ),
        (Re::new(r"\bi m\b", "i"), "I'm"),
        (
            Re::new(r"\b(i|you|we|they|it|he|she|that) (ll|ve|re)\b", "i"),
            r"\1'\2",
        ),
    ]
});

/// English as it is written: “Let s” is “Let's”, and “i” is “I”. `all_of_it`: also a large letter first and a mark at the end, which this model
/// leaves out in half of the sentences.
pub fn written(text: &str, all_of_it: bool) -> String {
    let whole = |text: String, (torn, whole): &(Re, &str)| torn.sub(whole, &text);
    let text = TORN.iter().fold(text.to_owned(), whole);
    let alone = re!(r"(?<![\w'’@./-])i(?=['’](?:m|ll|ve|d)\b|[\s,!?;:]|\.?$)");
    let mut text = alone.sub("I", &text);
    if !all_of_it || text.is_empty() || tongues::OTHER.has(&text) {
        return text;
    }
    if !re!(r"\S*[@/]|\S+\.\w").starts(&text) {
        text = format!("{}{}", text.head(1).up(), text.cut(1, isize::MAX));
    }
    let ends = text.last().is_some_and(|c| c.is_alnum());
    let address = re!(r"(?:^|\s)\S*(?:@|/|\w\.\w)\S*$");
    if ends && re!(r"[^\W\d_]").has(&text) && !address.has(&text) {
        text.push(if ASKS.starts(&text) { '?' } else { '.' });
    }
    text
}

/// Whether the program and the model are on this PC.
pub fn there() -> bool {
    part(PROGRAM).exists() && part(MODEL).exists()
}

/// The user's own words, the newest last. They are read again for every phrase, so a new one counts at once.
pub fn own_words(file: &Path) -> Vec<String> {
    const MOST: usize = 60;
    let text = std::fs::read_to_string(file).unwrap_or_default();
    let words = text.splitlines().into_iter().map(Str::bare);
    let mut all: Vec<String> = words
        .filter(|word| !word.is_empty())
        .map(str::to_owned)
        .collect();
    all.split_off(all.len().saturating_sub(MOST))
}

/// English names as they stand on the screen, and apps as they are called: "Spatify" is Spotify. Words of the other language are left alone, and so
/// is what stands there just like that, and what everybody says. `apps`: what this PC can open, by small names.
pub fn named(text: &str, names: &[String], apps: &[String]) -> String {
    let plain = |text: &str| -> Vec<String> {
        let words = text.words().into_iter();
        words.map(likeness::plain).collect()
    };
    let points = re!(r"\W*(?:open|play|search|click|go to|close|start)\b", "i")
        .starts(&tongues::plain(text));
    // “open many” can only be somebody's name
    let mut whole = plain(text);
    whole.retain(|word| !FRAME.contains(&word.as_str()));
    let whole = whole.join(" ");
    let shown: Vec<String> = names
        .iter()
        .map(|name| format!(" {} ", plain(name).join(" ")))
        .collect();
    let fits = |heard: &str, name: &str, _: f64| {
        let own = plain(heard);
        let all = own.join(" ");
        let stands = format!(" {all} ");
        let everybody = own.iter().all(|word| ORDINARY.contains(word.as_str()));
        if shown.iter().any(|one| one.contains(&stands)) || everybody && !(points && all == whole) {
            return false;
        }
        same(heard, name) || points && nearly(heard, name)
    };
    let (words, mut out) = (text.words(), vec![]);
    let mut run: Vec<Heard> = vec![];
    let settle = |run: &mut Vec<Heard>, out: &mut Vec<String>| {
        if run.is_empty() {
            return;
        }
        let mut now = std::mem::take(run);
        for name in alike(names, &now) {
            if let Some(better) = likeness::with(&now, &name, fits).filter(|one| !one.is_empty()) {
                now = better;
            }
        }
        out.extend(now.into_iter().map(|(word, _)| word));
    };
    for word in words {
        if tongues::OTHER.has(word) {
            settle(&mut run, &mut out);
            out.push(word.to_owned());
        } else {
            run.push((word.to_owned(), 0.5));
        }
    }
    settle(&mut run, &mut out);
    let text = out.join(" ");
    let opens = re!(r"open (.+?)(?: and\b.*)?$", "is");
    let said = opens
        .matches(&tongues::plain(&text))
        .map(|found| found[1].strip(" .,!?").to_owned());
    let Some(said) = said.filter(|said| text.contains(said.as_str())) else {
        return text;
    };
    let fixed = APPS
        .iter()
        .map(|one| one.0)
        .chain(SITES.iter().map(|one| one.0));
    let known: HashSet<&str> = fixed.chain(apps.iter().map(String::as_str)).collect();
    if known.contains(normalize(&said).as_str()) {
        return text;
    }
    let near: Vec<&str> = known.into_iter().filter(|one| nearly(&said, one)).collect();
    match near[..] {
        [one] if one.is_lower() => text.replace_some(&said, &one.title(), 1),
        [one] => text.replace_some(&said, one, 1),
        _ => text,
    }
}

/// What is known when a phrase is read.
pub struct How<'a> {
    /// The code of the language that is spoken, such as "ta".
    pub language: &'a str,
    /// The names on the screen.
    pub names: &'a [String],
    /// The file with the user's own words.
    pub words: &'a Path,
    /// What this PC can open, by small names.
    pub apps: &'a dyn Fn() -> Vec<String>,
    /// Whether something secret is asked for right now.
    pub asked: &'a dyn Fn() -> bool,
}

/// A piece of a phrase for whoever listens to it.
pub struct Part<'a> {
    /// Which samples of the phrase these are: from, to.
    pub span: (usize, usize),
    /// The same as numbers from -1 to 1, for at least one second.
    pub sound: &'a [f32],
    pub language: &'a str,
}

/// What was said.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Read {
    /// "" when nobody spoke.
    pub text: String,
    /// How sure that is, from 0 to 1.
    pub sure: f64,
    /// The same in English letters, when something secret was asked for and other letters came.
    pub latin: String,
}

/// Where a phrase is cut that is too long for the model: where it is quietest.
fn parts(sound: &[i16]) -> Vec<(usize, usize)> {
    let (mut all, mut at, step) = (vec![], 0, RATE / 10);
    while sound.len() - at > LONGEST * RATE {
        let loud = |from: &usize| -> i64 {
            let some = &sound[at + from..(at + from + step).min(sound.len())];
            some.iter().map(|v| i64::from(*v).abs()).sum()
        };
        let cut = (20 * RATE..LONGEST * RATE).step_by(step).min_by_key(loud);
        let cut = cut.unwrap_or(20 * RATE);
        all.push((at, at + cut));
        at += cut;
    }
    all.push((at, sound.len()));
    all
}

/// The words of one phrase. `ask` gives what the model writes for a piece of it.
pub fn read<E>(
    pcm: &[u8],
    how: &How,
    mut ask: impl FnMut(&Part) -> Result<String, E>,
) -> Result<Read, E> {
    let ints: Vec<i16> = samples(pcm).collect();
    let mut heard = |span: (usize, usize), language: &str| -> Result<String, E> {
        let ints = &ints[span.0..span.1];
        let mut sound: Vec<f32> = ints.iter().map(|v| f32::from(*v) / 32768.0).collect();
        sound.resize(sound.len().max(RATE), 0.0);
        let text = ask(&Part {
            span,
            sound: &sound,
            language,
        })?;
        Ok(normal::nfc(&text).squash())
    };
    let (mut said, spans) = (vec![], parts(&ints));
    for span in &spans {
        let text = heard(*span, how.language)?;
        if how.language == "en"
            && (1..3).contains(&text.words().len())
            && NOBODY.is(&heard(*span, "ta")?)
        {
            continue; // a noise. An “Okay” out of nothing would be a yes to the next question
        }
        let noise = ["gu", "kn", "ks"].contains(&how.language) && NUMBER.is(&text);
        if !NOBODY.is(&text) && !noise {
            let rest = GONE.sub("", &text);
            said.push(match rest.bare() {
                "" => text,
                rest => rest.to_owned(),
            });
        }
    }
    if said.is_empty() {
        return Ok(Read::default());
    }
    let (said, mut latin) = (said.join(" "), String::new());
    if tongues::OTHER.has(&said) && (how.asked)() {
        // Somebody reads out a password, and its letters came out as Tamil ones: “எஸ்” for S. Asked for English, the same ear writes English letters
        let mut all = vec![];
        for span in &spans {
            all.push(heard(*span, "en")?);
        }
        let all = all.join(" ");
        if !tongues::OTHER.has(&all) && !NOBODY.is(&all) {
            latin = addresses(&numerals(&all));
        }
    }
    let secret = |text: String, (said, plain): &(Re, &str)| said.sub(plain, &text);
    let text = SECRETS.iter().fold(FREE.sub(FREEFALL, &said), secret);
    let kept = tongues::secret(&text);
    let text = if kept != text {
        addresses(&numerals(&kept))
    } else {
        let names: Vec<String> = how
            .names
            .iter()
            .cloned()
            .chain(own_words(how.words))
            .collect();
        let text = addresses(&numerals(&named(&text, &names, &(how.apps)())));
        if (how.asked)() {
            text
        } else {
            written(&text, how.language == "en")
        }
    };
    Ok(Read {
        text,
        sure: SURE,
        latin,
    })
}

/// The ear with the model on this PC. It is unloaded when nobody has it any more.
pub struct Indic {
    session: Session,
    language: String,
    /// The file with the user's own words.
    pub words: PathBuf,
    /// What this PC can open, by small names.
    pub apps: Box<dyn Fn() -> Vec<String> + Send>,
    /// Whether something secret is asked for right now.
    pub asked: Box<dyn Fn() -> bool + Send>,
}

impl Indic {
    /// `slow`: with the processor, when the graphics card cannot do it. `language`: the code of what is spoken.
    pub fn new(slow: bool, language: &str) -> Result<Indic, Problem> {
        if !there() {
            return Err(Problem::new("The speech model is missing on this PC."));
        }
        let backend = if slow {
            Backend::Processor
        } else {
            Backend::Vulkan
        };
        let load = || -> Result<Session, Trouble> {
            let broken = |_| Trouble::Other(-1);
            let session = Session::new(&part(PROGRAM), &part(MODEL), backend);
            let mut session = session.map_err(broken)?;
            // The first look takes longer than all others
            match session.run(&vec![0.0; RATE], language) {
                Ok(_) | Err(Trouble::Endless) => Ok(session),
                Err(other) => Err(other),
            }
        };
        let session = load().map_err(|_| Problem::new("The speech model could not be loaded"))?;
        Ok(Indic {
            session,
            language: language.to_owned(),
            words: PathBuf::new(),
            apps: Box::new(Vec::new),
            asked: Box::new(|| false),
        })
    }

    /// One phrase: 16-bit samples, 16,000 for each second.
    pub fn read(&mut self, pcm: &[u8], names: &[String]) -> Result<Read, Problem> {
        let how = How {
            language: &self.language,
            names,
            words: &self.words,
            apps: &*self.apps,
            asked: &*self.asked,
        };
        read(pcm, &how, |part| {
            match self.session.run(part.sound, part.language) {
                Err(Trouble::Endless) => Ok(String::new()),
                Err(Trouble::Other(_)) => Err(Problem::new("The speech model stopped working")),
                Ok(text) => Ok(text),
            }
        })
    }
}
