//! How the app writes: in which language, in which letters, and in which tone. Many people write their own language with
//! English letters on a phone: Tanglish, Hinglish.
//!
//! A style is a language code, "ta", or one with English letters, "ta-latn". "" is: as they speak.

use std::sync::LazyLock;

use xenode_py::{Re, Str, re, unique};

use crate::tongues;

pub const LATIN: &str = "-latn";

/// What people call it, and one sentence as they really write it
pub const MIXED: &[(&str, &[&str])] = &[
    ("ta", &["Tanglish", "Asha-ku message anuppitten"]),
    ("hi", &["Hinglish", "Asha ko message bhej diya"]),
    ("te", &["Tenglish", "Asha ki message pampinchanu"]),
    ("kn", &["Kanglish", "Asha ge message kaluhisidde"]),
    ("ml", &["Manglish", "Asha-kku message ayachu"]),
    ("bn", &["Benglish", "Asha ke message pathiye diyechi"]),
    ("mr", &["Minglish", "Asha la message pathavla"]),
    ("gu", &["Gujlish", "Asha ne message mokli didho"]),
    ("pa", &["Punglish", "Asha nu message bhej ditta"]),
    ("ur", &["Roman Urdu", "Asha ko message bhej diya"]),
];

pub const ASKS: &[(&str, &[&str])] = &[
    ("ta-latn", &["எப்போ வருவ அப்படின்னு கேளு", "Eppo varuva?"]),
    ("hi-latn", &["उससे पूछो कि कब आओगे", "Kab aaoge?"]),
    ("te-latn", &["ఎప్పుడు వస్తావు అని అడుగు", "Eppudu vastavu?"]),
    ("ml-latn", &["എപ്പോ വരും എന്ന് ചോദിക്ക്", "Eppo varum?"]),
    ("kn-latn", &["ಯಾವಾಗ ಬರ್ತೀಯ ಅಂತ ಕೇಳು", "Yavaga bartiya?"]),
];

pub const FIRST: &[&str] = &["hi", "ta", "te", "kn", "ml", "bn", "mr", "gu", "pa", "ur"];

pub static NAMED: LazyLock<Re> = LazyLock::new(|| {
    Re::new(
        r"(?i)(?<![a-z])(english|t(?:h)?anglish|hinglish|assamese|bengali|bhili|bhojpuri|bodo|chhattisgarhi|dogri|gujarati|haryanvi|hindi|kannada|kashmiri|konkani|maithili|malayalam|manipuri|marathi|nepali|odia|punjabi|sanskrit|santali|sindhi|tamil|telugu|urdu)(?=la\b|le\b|lo\b|il\b|[^a-z]|$)",
        "i",
    )
});

pub const TIRED: &str = "a moment ago as well";

/// How it talks to the user: (what it is called in the settings, what the model is told)
pub const TONES: &[(&str, &[&str])] = &[
    ("", &["Normal", ""]),
    (
        "friendly",
        &[
            "Friendly",
            "Sound like a good friend and not like a program: react first, then say the fact, relaxed and in everyday words, with an emoji that fits. “All set, your mail is open 👍” and not “The mail is open.”, “Go for the second one, it's a steal at 40 euros 🙌” and not “The second one is the cheapest at 40 euros.”, “Oh no, that one is sold out 😕” and not “It is sold out.” One or two short sentences",
        ],
    ),
    (
        "professional",
        &[
            "Professional",
            "Talk to the user like a good assistant in an office: polite, clear and factual, in whole sentences such as “Your mail is now open.”, without emojis, jokes and small talk",
        ],
    ),
    (
        "short",
        &[
            "Very short",
            "Answer the user as short as it goes: a few words, such as “Sent.”, “Edge is open.” or “3 buses, the first at 9:10 pm.”. Nothing that they did not ask",
        ],
    ),
    (
        "playful",
        &[
            "Playful",
            "Sound like somebody in a good mood and with wit: a small joke or a friendly tease, in one short sentence with the fact in it. Not about money, health, something sad or a mistake: there be plain and kind",
        ],
    ),
];

/// before what the user has written themselves
pub const MINE: &str = "own:";

pub const LONGEST: i64 = 200;

pub const ALWAYS: &str = "(?:from now on|always|every time|in future|by default)";

pub static ANSWERS: LazyLock<Re> = LazyLock::new(|| {
    Re::new(
        &format!(
            "(?:please )?(?:{ALWAYS} )?(?:(?:reply|respond|write|talk) to me|answer me|(?:give|write|show) (?:me )?(?:your |the )?(?:answers|replies)) (?:{ALWAYS} )?(?:in|with) (.{{2,40}}?)(?: {ALWAYS})?"
        ),
        "i",
    )
});

pub static TYPES: LazyLock<Re> = LazyLock::new(|| {
    Re::new(
        &format!(
            "(?:please )?(?:{ALWAYS} )?(?:type|write|send) (?:all )?(?:my|the) (?:messages|replies|chats|texts)(?: {ALWAYS})? (?:in|with) (.{{2,40}}?)(?: {ALWAYS})?"
        ),
        "i",
    )
});

pub static GOOD: LazyLock<Re> = LazyLock::new(|| {
    Re::new(
        &format!(
            "(?:please )?(?:({ALWAYS}) )?(answer|reply|respond|type|write|write messages|type messages|send messages)(?: (?:in|with)) (.{{2,40}}?)(?: ({ALWAYS}))?"
        ),
        "i",
    )
});

pub static MINE_: LazyLock<Re> = LazyLock::new(|| {
    Re::new(
        "(?:my (?:own )?language|the language (?:that )?i speak|the same language)",
        "i",
    )
});

/// How people name a tone
pub static SOUNDS: LazyLock<Vec<(Re, &str)>> = LazyLock::new(|| {
    vec![
        (
            Re::new(
                "(?:more |very |really |a (?:bit|little) )*(?:friendl(?:y|ier)|nice(?:r)?|warm(?:er|ly)?|casual(?:ly)?|relaxed|informal(?:ly)?|like (?:a|my) (?:good |best )?friend|like friends)",
                "i",
            ),
            "friendly",
        ),
        (
            Re::new(
                "(?:more |very |really |a (?:bit|little) )*(?:professional(?:ly)?|formal(?:ly)?|polite(?:ly)?|serious(?:ly)?|business ?like|like (?:a|an) (?:assistant|secretary|butler))",
                "i",
            ),
            "professional",
        ),
        (
            Re::new(
                "(?:more |very |really |a (?:bit|little) )*(?:short(?:er|ly)?|brief(?:ly|er)?|concise(?:ly)?|to the point|less wordy|in (?:a )?few words)",
                "i",
            ),
            "short",
        ),
        (
            Re::new(
                "(?:more |very |really |a (?:bit|little) )*(?:funn(?:y|ier)|playful(?:ly)?|witty|cheerful(?:ly)?|cheeky|with (?:some )?(?:humou?r|jokes))",
                "i",
            ),
            "playful",
        ),
        (
            Re::new(
                "(?:as )?(?:normal(?:ly)?|usual(?:ly)?|before|like before|as always)(?: again)?",
                "i",
            ),
            "",
        ),
    ]
});

pub const POLITELY: &str = r"(?:(?:please|can you|could you|i want you to|you should|you can|from now on|always|now|okay|ok|and)\W+)*";

pub const LATER: &str =
    r"(?:\W+(?:from now on|always|every time|in future|again|please|okay|ok|with me|to me))*\W*";

pub static TONE: LazyLock<Vec<Re>> = LazyLock::new(|| {
    vec![
        Re::new(
            &format!(
                "{POLITELY}(?:talk|speak|answer|reply|respond|be|sound) (?:to|with) me (?:in )?(?:a |an )?(?P<way>.{{3,40}}?)(?: (?:tone|voice|way|manner|style))?{LATER}"
            ),
            "i",
        ),
        Re::new(
            &format!("{POLITELY}(?:talk|speak|answer|sound|be) (?P<way>.{{3,40}}?){LATER}"),
            "i",
        ),
        Re::new(
            &format!(
                "{POLITELY}answer me (?:in )?(?:a |an )?(?P<way>.{{3,40}}?)(?: (?:tone|voice|way|manner|style))?{LATER}"
            ),
            "i",
        ),
        Re::new(
            &format!(
                "{POLITELY}(?:keep|make|write|give me) (?:all )?(?:your|the) (?:answers|replies|responses) (?P<way>.{{3,40}}?){LATER}"
            ),
            "i",
        ),
        Re::new(
            &format!(
                "{POLITELY}(?:your|the) (?:answers|replies|responses) (?:should|shall|must|have to|need to) be (?P<way>.{{3,40}}?){LATER}"
            ),
            "i",
        ),
        Re::new(
            &format!(
                "{POLITELY}(?:use|take|have) (?:a|an) (?P<way>.{{3,30}}?) (?:tone|voice|way|manner|style)(?: (?:with me|when you (?:talk|speak|answer|reply)(?: to me)?|for (?:your|the) (?:answers|replies)|in (?:your|the) (?:answers|replies))){LATER}"
            ),
            "i",
        ),
    ]
});

pub static TOO_LONG: LazyLock<Re> = LazyLock::new(|| {
    Re::new(
        &format!(
            "{POLITELY}(?:your|the) (?:answers|replies) are (?:much |way |far )?too long{LATER}|{POLITELY}(?:talk|say|write) less{LATER}"
        ),
        "i",
    )
});

type Pair = (&'static str, &'static str);

fn mixed(code: &str) -> Option<Pair> {
    MIXED
        .iter()
        .find(|(one, _)| *one == code)
        .map(|(_, own)| (own[0], own[1]))
}

fn asks(style: &str) -> Option<Pair> {
    ASKS.iter()
        .find(|(one, _)| *one == style)
        .map(|(_, own)| (own[0], own[1]))
}

/// (the language, whether it is written in English letters)
pub fn parts(style: &str) -> (&str, bool) {
    (style.without_end(LATIN), style.ends_with(LATIN))
}

pub fn known(style: &str) -> bool {
    let (code, latin) = parts(style);
    style.is_empty() || tongues::names(code).is_some() && !(latin && code == "en")
}

/// What it is called, for the user.
pub fn name(style: &str) -> String {
    let (code, latin) = parts(style);
    if style.is_empty() {
        return "As I speak".into();
    }
    let title = tongues::names(code).map_or(code, |names| names.0);
    match mixed(code) {
        _ if !latin => title.into(),
        Some((own, _)) => own.into(),
        None => format!("{title} in English letters"),
    }
}

/// The same with what it means, for the list in the settings.
pub fn label(style: &str) -> String {
    let (code, latin) = parts(style);
    if style.is_empty() || style == "en" {
        return name(style);
    }
    let (title, own) = tongues::names(code).unwrap_or((code, code));
    match (latin, mixed(code)) {
        (true, Some(_)) => format!("{} · {title}", name(style)),
        (true, None) => name(style),
        (false, _) => format!("{title} · {own}"),
    }
}

/// [(style, label)] for the list: as they speak, English, their own language both ways, and then the others.
pub fn choices(spoken: &str) -> Vec<(String, String)> {
    let own = (spoken != "en").then_some(spoken);
    let order = own
        .into_iter()
        .chain(FIRST.iter().copied())
        .chain(tongues::LANGUAGES.iter().map(|(code, _)| *code));
    let order: Vec<&str> = unique(order.filter(|code| *code != "en"));
    let latin = |code: &str| format!("{code}{LATIN}");
    let mut all = vec![String::new(), "en".into()];
    if own.is_some() {
        all.extend([latin(order[0]), order[0].into()]);
    }
    all.extend(order.iter().map(|code| latin(code)));
    all.extend(order.iter().map(|code| (*code).to_owned()));
    unique(all)
        .into_iter()
        .map(|style| (style.clone(), label(&style)))
        .collect()
}

/// The style that somebody names: "Tanglish", "Tamil in English letters", "Tamil". None for anything else.
pub fn called(words: &str) -> Option<String> {
    let text = words.squash();
    let text = text.strip(" .!?");
    let only = |text: &str| re!("[^a-z]").sub("", &text.casefold());
    let mut plain = only(text);
    if plain.starts_with("thang") {
        plain = format!("tang{}", &plain[5..]); // it is heard and written with an h as well
    }
    if let Some((code, _)) = MIXED
        .iter()
        .find(|(_, own)| !plain.is_empty() && plain == only(own[0]))
    {
        return Some(format!("{code}{LATIN}"));
    }
    if let Some(m) = re!(r"(?:roman(?:i[sz]ed)? )?(\w+?)(?: (?:in|with|using) (?:english|roman|latin) (?:letters?|script|alphabet))?", "i").full(text) {
        let code = tongues::called(&m[1]);
        if !code.is_empty() && code != "en" && re!(r"(?i)^roman|letters?$|script$|alphabet$").has(text) {
            return Some(format!("{code}{LATIN}"));
        }
    }
    let code = tongues::called(&re!(r"(?i)^(?:pure|proper|real|only|plain)\s+").sub("", text));
    (!code.is_empty()).then(|| code.into())
}

/// The style that the model has named for good: “Tanglish”, “English”, “as they speak”. None when that is no language.
pub fn chosen(words: &str) -> Option<String> {
    let text = words.squash();
    let text = text.strip(" .!?\"“”");
    if re!(r"(?i)as (?:they|the user|i) speaks?|(?:the )?usual(?: way)?|normal").is(text) {
        return Some(String::new());
    }
    called(text)
}

/// A line for the model when they name a language now that they have named a moment ago as well: they may be tired of
/// asking for it. `before`: what they said then.
pub fn again(words: &str, before: &[String], answers: &str) -> String {
    let named = |text: &str| unique(NAMED.all(text).into_iter().map(|one| one.low()));
    for name in named(words) {
        if called(&name).as_deref() != Some(answers)
            && before.iter().any(|said| named(said).contains(&name))
        {
            let title = name.title();
            return format!(
                "They have named {title} {TIRED}. When they ask now for your ANSWER in {title}, it is the second time: then your first line is \"always answers: {title}\". When it is about a text for somebody else, or about something else, do not write it"
            );
        }
    }
    String::new()
}

fn how(style: &str) -> String {
    let (code, latin) = parts(style);
    if style == "en" {
        return "in plain English, whatever language they speak and whatever language you have just typed for them".into();
    }
    let (title, own) = tongues::names(code).unwrap_or((code, code));
    if !latin {
        return format!("in {title}, in its own letters ({own}). Usual English words may stay");
    }
    let example = mixed(code).map_or(String::new(), |(_, example)| {
        format!(", such as “{example}”")
    });
    format!(
        "in {}: {title} as people write it to friends on a phone, in English letters only and mixed with the usual English words{example}. Never in the letters of {title}",
        name(style)
    )
}

/// What the model is told about how to talk to the user. "" for the normal way.
pub fn tone(value: &str) -> String {
    let line = if let Some(own) = value.strip_prefix(MINE) {
        let text = own
            .squash()
            .head(LONGEST as isize)
            .replace(['“', '”'], "\"");
        if text.is_empty() {
            text
        } else {
            format!("This is how the user wants you to talk to them, in their own words: “{text}”")
        }
    } else {
        TONES
            .iter()
            .find(|(key, _)| *key == value)
            .map_or("", |(_, tone)| tone[1])
            .to_owned()
    };
    if line.is_empty() {
        return line;
    }
    line + ". That is only about the wording of what you say to them (done, ask, say, stuck): the facts stay complete and true, what you do stays the same, and what you write to other people is not meant."
}

/// What the model has to know about it. "" when nothing was chosen. `way`: the tone.
pub fn told(answers: &str, typed: &str, way: &str) -> String {
    let mut lines = vec![tone(way)];
    lines.retain(|line| !line.is_empty());
    if !answers.is_empty() && known(answers) {
        lines.push(format!(
            "What you say to the user (done, ask, say, stuck) you write {}.",
            how(answers)
        ));
    }
    if !typed.is_empty() && known(typed) {
        let ask = asks(typed).map_or(String::new(), |(said, read)| {
            format!(" Only what the other person reads: “{said}” becomes “{read}”.")
        });
        lines.push(format!(
            "What you type for them to other people, such as messages, replies and comments, you write {}.{ask} Not when they name another language for it or give the exact words. Names, addresses, searches and code stay as they are.",
            how(typed)
        ));
    }
    lines.join(" ")
}

fn tone_wish(text: &str) -> Option<&'static str> {
    if TOO_LONG.is(text) {
        return Some("short");
    }
    TONE.iter()
        .filter_map(|pattern| pattern.full(text))
        .find_map(|m| {
            let way = m.n("way").strip(" ,.");
            SOUNDS
                .iter()
                .find(|(words, _)| words.is(way))
                .map(|(_, key)| *key)
        })
}

/// (setting, style) when somebody wants that from now on. None when it is only about the message in front: “reply in Tanglish”.
pub fn wish(text: &str) -> Option<(&'static str, String)> {
    let text = text.squash();
    let text = text.strip(" .!?");
    if let Some(sounds) = tone_wish(text) {
        return Some(("tone", sounds.into()));
    }
    let (key, said) = if let Some(m) = ANSWERS.full(text) {
        ("answers_in", m[1].to_owned())
    } else if let Some(m) = TYPES.full(text) {
        ("types_in", m[1].to_owned())
    } else {
        let m = GOOD
            .full(text)
            .filter(|m| !m[1].is_empty() || !m[4].is_empty())?;
        let answers = ["answer", "reply", "respond"].contains(&m[2].low().as_str());
        (
            if answers { "answers_in" } else { "types_in" },
            m[3].to_owned(),
        )
    };
    let style = if MINE_.is(&said) {
        String::new()
    } else {
        called(&said)?
    };
    Some((key, style))
}
