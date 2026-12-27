//! Tamil, and Tamil with English words in it, for the few commands that need no model: "Notepad open பண்ணு" is
//! "open Notepad".

use std::sync::LazyLock;

use xenode_py::{Re, Str, text::normal};

macro_rules! any {
    ($($way:expr),* $(,)?) => {
        Re::new(&format!("(?:{})", [$($way.to_string()),*].join("|")), "i")
    };
}

pub static TAMIL: LazyLock<Re> = LazyLock::new(|| Re::new(r"[\u0b80-\u0bff]", ""));

/// “Do it”, as an order, in the ways that people say it. “பண்ணாதே” and “பண்ணிட்டியா” are something else, so a word has to end here.
pub const DO: &str = "(?:பண்ணு(?:ங்க|ங்கள்|ங்களேன்|டா|ப்பா|ங்கப்பா)?|பண்ணேன்|பண்ணிடு(?:ங்க|ங்கள்)?|பண்ணிரு(?:ங்க)?|பண்ணிவிடு(?:ங்கள்)?|பண்ணி விடு(?:ங்கள்)?|பண்ணவும்|பண்ணனும்|பண்ணணும்|செய்|செய்யு(?:ங்க|ங்கள்)?|செய்யவும்|செய்ங்க|செஞ்சிடு(?:ங்க)?|செய்து விடு(?:ங்கள்)?)";

/// “YouTube-ஐ”
pub const OBJECT: &str = r"(?:[-\s]?ஐ|[-\s]?யை|[-\s]?அ)?";

pub const END: &str = r"(?=$|[\s,.!?])";

pub static SOFT: LazyLock<Re> = LazyLock::new(|| {
    Re::new(
        r"^(?:(?:hey|ok|okay|ஓகே|please|ப்ளீஸ்|freefall|free fall|ஹே|ஏய்|தயவு ?செய்து|கொஞ்சம்|இப்போ|இப்ப|இப்போது|சும்மா|எனக்கு|நீ|நீங்க|ஒரு தடவை|ஒரு வாட்டி|அப்புறம்|அப்பறம்|பிறகு|and|then)[\s,.!]+)+",
        "i",
    )
});

pub static LAST: LazyLock<Re> = LazyLock::new(|| {
    Re::new(
        r"(?:[\s,]+(?:please|ப்ளீஸ்|ஓகே|ஓகேவா|சரியா|டா|டி|ப்பா|பா|மா|sir|bro|ப்ரோ|உடனே|now|இப்போ|இப்ப|எனக்கு))+$",
        "i",
    )
});

pub const THIS: &str =
    r"(?:(?:இதை|இத|அதை|அத|இந்த (?:window|app|tab|page)[-\s]?(?:ஐ|அ)?|window[-\s]?ஐ?|இந்த ஜன்னலை) )";

pub const SOUND: &str = r"(?:(?:the )?(?:sound|volume|சவுண்ட்|சவுண்டு|வால்யூம்|சத்தம்|சத்தத்தை|ஒலி|ஒலியை)[-\s]?(?:ஐ|அ)?(?: (?:கொஞ்சம்|இன்னும்))*)";

pub const SONG: &str =
    r"(?:(?:இந்த )?(?:பாட்டு|பாட்டை|பாட்ட|பாடல்|பாடலை|song|music|video|வீடியோ|வீடியோவை)[-\s]?(?:ஐ|அ)?)";

pub static FIXED: LazyLock<Vec<(Re, &str)>> = LazyLock::new(|| {
    vec![
        (
            any![
                "நிறுத்து(?:ங்க|ங்கள்)?",
                "நிப்பாட்டு(?:ங்க|ங்கள்)?",
                "நிறுத்திடு(?:ங்க)?",
                format!("stop(?: {DO})?"),
                "போதும்(?: நிறுத்து(?:ங்க)?)?",
                "எல்லாத்தையும் (?:நிறுத்து|நிப்பாட்டு)(?:ங்க)?",
                format!("எல்லாத்தையும் stop {DO}")
            ],
            "stop",
        ),
        (
            any![
                format!("cancel(?: {DO})?"),
                "விட்டுடு(?:ங்க)?",
                "விடு(?:ங்க)?",
                "வேண்டாம் விடு(?:ங்க)?",
                "வேணாம் விடு(?:ங்க)?"
            ],
            "cancel",
        ),
        (
            any![
                "இரு(?:ங்க|ங்கள்)?",
                "(?:கொஞ்சம்|ஒரு நிமிஷம்|ஒரு நிமிடம்|ஒரு செகண்ட்) ?(?:இரு(?:ங்க|ங்கள்)?|பொறு(?:ங்க|ங்கள்)?)?",
                "பொறு(?:ங்க|ங்கள்)?",
                format!("wait(?: {DO})?")
            ],
            "wait",
        ),
        (
            any![
                "தொடர்",
                "தொடரு(?:ங்க|ங்கள்)?",
                "தொடரவும்",
                format!("continue {DO}"),
                "மேல பண்ணு(?:ங்க)?"
            ],
            "continue",
        ),
        (
            any![
                r"(?:ஆமா|ஆமாம்|ஆம்|சரி|yes)[\s,]+அனுப்பு(?:ங்க|ங்கள்)?",
                format!(r"(?:(?:ஆமா|ஆமாம்|சரி|yes)[\s,]+)?send {DO}"),
                "அனுப்பு(?:ங்க|ங்கள்)?",
                "அனுப்பிடு(?:ங்க)?"
            ],
            "yes send it",
        ),
        (
            any![
                "அனுப்ப ?(?:வேண்டாம்|வேணாம்)",
                "அனுப்பாத(?:ே|ீங்க|ீர்கள்)?",
                "send பண்ண ?(?:வேண்டாம்|வேணாம்)",
                "send பண்ணாத(?:ே|ீங்க)?"
            ],
            "dont send it",
        ),
        (
            any![
                r"ஆமா(?:ம்)?(?:[\s,]+(?:ஆமா(?:ம்)?|சரி|பண்ணு(?:ங்க)?|செய்))*",
                "ஆம்",
                r"சரி(?:ங்க)?(?:[\s,]+(?:சரி|பண்ணு(?:ங்க)?|செய்))*",
                r"ஓகே(?:[\s,]+(?:பண்ணு(?:ங்க)?|சரி))?",
                format!(r"(?:yes|ok|okay)[\s,]+{DO}"),
                "பண்ணு(?:ங்க)?",
                "தாராளமா(?: பண்ணு(?:ங்க)?)?"
            ],
            "yes",
        ),
        (
            any![
                r"இல்ல(?:ை)?(?:[\s,]+(?:இல்ல(?:ை)?|வேண்டாம்|வேணாம்))*",
                "வேண்டாம்",
                "வேணாம்",
                "வேண்டா",
                "பண்ணாத(?:ே|ீங்க)?",
                "பண்ண ?(?:வேண்டாம்|வேணாம்)",
                "கூடாது"
            ],
            "no",
        ),
        (
            any![
                format!(
                    "(?:மறுபடி|மறுபடியும்|திரும்ப|திரும்பவும்|திருப்பி|again|இன்னொரு தடவை|இன்னொரு வாட்டி) {DO}"
                ),
                "மறுபடியும்",
                "இன்னொரு (?:தடவை|வாட்டி)"
            ],
            "do it again",
        ),
        (
            any![
                format!("(?:கீழே|கீழ)(?: scroll)?(?: {DO}| போ(?:ங்க)?)"),
                format!("scroll(?: down)? {DO}"),
                "(?:கீழே|கீழ) scroll",
                "இன்னும் கீழே(?: போ(?:ங்க)?)?"
            ],
            "scroll down",
        ),
        (
            any![
                format!("(?:மேலே|மேல)(?: scroll {DO}| scroll| போ(?:ங்க)?)"),
                format!("scroll up {DO}"),
                "இன்னும் மேலே(?: போ(?:ங்க)?)?"
            ],
            "scroll up",
        ),
        (
            any![format!(
                "{SOUND} (?:கூட்டு(?:ங்க)?|ஏத்து(?:ங்க)?|அதிகமாக்கு(?:ங்க)?|அதிகம் {DO}|(?:increase|up) {DO}|ஜாஸ்தி {DO})"
            )],
            "volume up",
        ),
        (
            any![format!(
                "{SOUND} (?:குறை(?:ங்க|க்கவும்)?|குறைச்சிடு(?:ங்க)?|கம்மி {DO}|கம்மியாக்கு(?:ங்க)?|(?:reduce|decrease|low|down) {DO})"
            )],
            "volume down",
        ),
        (
            any![
                format!("(?:{SOUND} )?mute {DO}"),
                format!("{SOUND} (?:நிறுத்து|off {DO})")
            ],
            "mute",
        ),
        (any![format!("(?:{SOUND} )?unmute {DO}")], "unmute"),
        (
            any![
                format!("{SONG} (?:நிறுத்து(?:ங்க)?|நிப்பாட்டு(?:ங்க)?|(?:stop|pause) {DO})"),
                format!("pause {DO}")
            ],
            "pause the music",
        ),
        (
            any![
                format!("{SONG} (?:தொடரு(?:ங்க)?|தொடர்|(?:resume|continue) {DO})"),
                format!("resume {DO}")
            ],
            "resume the music",
        ),
        (
            any![
                format!("அடுத்த (?:பாட்டு|பாடல்|song)(?: (?:போடு(?:ங்க)?|வை|play {DO}))?"),
                format!("next song (?:போடு(?:ங்க)?|play {DO}|{DO})")
            ],
            "next song",
        ),
        (
            any!["(?:முந்தின|முந்தைய|முன்னாடி|பழைய) (?:பாட்டு|பாடல்|song)(?: (?:போடு(?:ங்க)?|வை))?"],
            "previous song",
        ),
        (
            any![format!(
                "{THIS}?(?:மூடு(?:ங்க|ங்கள்)?|மூடிடு(?:ங்க)?|close {DO})"
            )],
            "close this",
        ),
        (any![format!("{THIS}?minimi[sz]e {DO}")], "minimize this"),
        (any![format!("{THIS}?maximi[sz]e {DO}")], "maximize this"),
        (
            any![format!(
                "(?:பின்னாடி|பின்னால்|பின்னாலே|திரும்பி|back|முந்தைய page-?க்கு)(?: (?:போ(?:ங்க|ங்கள்)?|{DO}))"
            )],
            "go back",
        ),
        (
            any![format!("(?:முன்னாடி|forward) (?:போ(?:ங்க)?|{DO})")],
            "go forward",
        ),
        (any![format!("{THIS}?undo {DO}")], "undo"),
        (any![format!("{THIS}?redo {DO}")], "redo"),
        (any![format!("{THIS}?copy {DO}")], "copy this"),
        (any![format!("{THIS}?(?:இங்க |இங்கே )?paste {DO}")], "paste"),
        (any![format!("{THIS}?cut {DO}")], "cut this"),
        (
            any![format!("(?:எல்லாத்தையும் |எல்லாம் )?select(?: all)? {DO}")],
            "select all",
        ),
        (any![format!("{THIS}?(?:refresh|reload) {DO}")], "refresh"),
        (
            any![format!("zoom(?: in)? {DO}"), "பெருசாக்கு(?:ங்க)?"],
            "zoom in",
        ),
        (any![format!("zoom out {DO}")], "zoom out"),
        (
            any![format!(
                "(?:ஒரு )?(?:புது|புதிய|new) tab (?:open {DO}|திற(?:ங்க)?|{DO})"
            )],
            "new tab",
        ),
        (
            any![format!(
                r"(?:இந்த )?tab[-\s]?(?:ஐ|அ)? (?:மூடு(?:ங்க)?|close {DO})"
            )],
            "close this tab",
        ),
        (
            any![
                "(?:அதை|அத|இதை|கடைசியா சொன்னதை|கடைசியா சொன்னத|நான் சொன்னதை) (?:அழி(?:ங்க)?|அழிச்சிடு(?:ங்க)?|எடுத்துடு(?:ங்க)?)",
                format!("(?:அதை|அத) (?:scratch|erase) {DO}")
            ],
            "scratch that",
        ),
        (
            any![
                format!(
                    r"(?:dictation|typing|டைப்பிங்|type பண்றத|type பண்றதை|எழுதுறத|எழுதுறதை|எழுதுவதை)[-\s]?(?:ஐ|அ)? (?:நிறுத்து(?:ங்க|ங்கள்)?|நிப்பாட்டு(?:ங்க)?|(?:stop|end|off|finish) {DO})"
                ),
                format!("stop (?:dictation|typing) {DO}")
            ],
            "stop dictation",
        ),
        (
            any![
                format!(
                    r"dictation[-\s]?(?:ஐ|அ)? (?:ஆரம்பி(?:ங்க)?|தொடங்கு(?:ங்க)?|(?:start|begin|on) {DO})"
                ),
                format!("start dictation {DO}")
            ],
            "start dictation",
        ),
        (
            any![format!(
                r"(?:நான் )?(?:இப்போ |இப்ப |இனிமே )?(?:சொல்றத|சொல்றதை|சொல்றது|சொல்வதை|சொல்லுறத|சொல்லுறதை|சொல்ற எல்லாத்தையும்|பேசுறத|பேசுறதை|பேசுவதை|பேசுற எல்லாத்தையும்|சொல்லச் சொல்ல|சொல்ல சொல்ல|பேசப் பேச|பேச பேச)(?:[-\s]?ஐ)?(?: (?:எல்லாம்|எல்லாத்தையும்|அப்படியே|live-?ஆ|உடனே|கூடவே|அங்க|அங்கே|இங்க|இங்கே|அதுல))* (?:(?:type|write|note|டைப்) {DO}|எழுது(?:ங்க|ங்கள்)?|எழுதிடு(?:ங்க)?)"
            )],
            "type what i am saying",
        ),
    ]
});

pub static OPEN: LazyLock<String> =
    LazyLock::new(|| format!("(?:(?:open|start|launch|ஓபன்) {DO}|திற(?:ங்க|ங்கள்|க்கவும்|ந்திடு)?)"));

/// “open it and …”
pub const OPENED: &str = "(?:(?:open|start|launch|ஓபன்) (?:பண்ணி|பண்ணிட்டு|பண்ணிவிட்டு|பண்ணி விட்டு|செய்து|செஞ்சு)|திறந்து(?:ட்டு|விட்டு)?|போய்|போயி)";

pub const NAME: &str =
    r"(?P<name>[A-Za-z0-9][A-Za-z0-9\u00c0-\u024f .+&'’_-]{0,40}?)(?:-?(?:ல|இல்|க்கு|ல போய்))?";

pub static OPEN_: LazyLock<Re> =
    LazyLock::new(|| Re::new(&format!(r"{NAME}{OBJECT}\s+{OPEN}", OPEN = *OPEN), "i"));

pub static THEN: LazyLock<Re> = LazyLock::new(|| {
    Re::new(
        &format!(
            r"{NAME}{OBJECT}\s+(?:{OPENED}|{OPEN}[\s,.]+(?:அப்புறம்|அப்பறம்|பிறகு|and|then)){END}[\s,]*(?P<rest>.*)",
            OPEN = *OPEN
        ),
        "is",
    )
});

pub static PLAY: LazyLock<Re> = LazyLock::new(|| {
    Re::new(
        &format!(
            r"(?P<song>.+?)(?:[-\s]?ஐ|[-\s](?:பாட்டு|பாட்டை|பாட்ட|பாடல்|பாடலை|song|songs)(?:[-\s]?ஐ)?)?\s+(?:play {DO}|போடு(?:ங்க|ங்கள்)?|வை(?:ங்க)?|ப்ளே {DO})"
        ),
        "is",
    )
});

pub static FIND: LazyLock<Re> = LazyLock::new(|| {
    Re::new(
        &format!(
            r"(?P<what>.+?)(?:[-\s]?ஐ|[-\s]?ன்னு|\s+என்று|\s+பத்தி)?\s+(?:(?:search|தேடி) {DO}|தேடு(?:ங்க|ங்கள்)?)"
        ),
        "is",
    )
});

pub static TYPE: LazyLock<Re> = LazyLock::new(|| {
    Re::new(
        &format!(
            r"(?P<text>\S.*?)(?:[-\s]?(?:ன்னு|னு|னென்று)|\s+(?:என்று|என|அப்படின்னு|அப்படினு))\s+(?:type|டைப்) {DO}"
        ),
        "is",
    )
});

pub static ANY_SONG: LazyLock<Re> = LazyLock::new(|| {
    Re::new(
        r"(?:(?:ஒரு|ஏதாவது|ஏதாவது ஒரு|நல்ல|ஒரு நல்ல|any|some|a)\s*)*(?:பாட்டு|பாடல்|song|music)?",
        "i",
    )
});

/// “The second one”, “this one”, “my songs”: somebody has to look what that is
pub static POINTS_AT: LazyLock<Re> = LazyLock::new(|| {
    Re::new(
        r"(?:முதல்|முதலாவது|ஒன்னாவது|இரண்டாவது|ரெண்டாவது|மூன்றாவது|மூணாவது|நாலாவது|நான்காவது|ஐந்தாவது|அஞ்சாவது|கடைசி|அடுத்த|இந்த|அந்த|இதை|அதை|இத|அத|இது|அது|என்|என்னோட|எனக்கு|அதே|வேற|வேறு|\d+)(?:$|[\s-])",
        "",
    )
});

/// Something is wanted, or asked. For the question whether a phrase is meant for Freefall at all.
pub static WANTS: LazyLock<Re> = LazyLock::new(|| {
    Re::new(
        &format!(
            r"(?:^|[\s,.]){DO}{END}|(?:^|[\s,.])(?:போடு|திற|மூடு|எழுது|தேடு|காட்டு|சொல்லு|அனுப்பு|படி|வாசி|நிறுத்து|கூட்டு|குறை|அழி|எடு|போ|வை|கேளு|பாரு|காமி|மாத்து|வரை|வரைஞ்சிடு|சேரு|நீக்கு|கொடு|குடு|வா|என்ன|எப்படி|எங்க|எங்கே|யார்|யாரு|எப்போ|ஏன்|எவ்வளவு|எத்தனை|எது)(?:ங்க|ங்கள்)?{END}"
        ),
        "i",
    )
});

/// A sentence cannot end here: “open பண்ணி …”, “மற்றும் …”
pub static GOES_ON: LazyLock<Re> = LazyLock::new(|| {
    Re::new(
        r"(?:^|\s)(?:பண்ணி|பண்ணிட்டு|திறந்து|மற்றும்|அப்புறம்|அப்பறம்|பிறகு|ஆனா|ஆனால்|போய்|இந்த|அந்த|ஒரு|என்னோட|என்|நான்|அதோட|இல்லன்னா|அல்லது|ஏன்னா|செய்து|எடுத்து|போட்டு|எழுதி)[\s.,…]*$",
        "",
    )
});

pub static SIGNS: LazyLock<Vec<(Re, &str)>> = LazyLock::new(|| {
    vec![
        (
            Re::new(
                &format!(r"(?:^|(?<=[\s,.]))(?:அடுத்த|புதிய|புது) (?:வரி|லைன்){END}"),
                "",
            ),
            "new line",
        ),
        (
            Re::new(&format!(r"(?:^|(?<=[\s,.]))முற்றுப்புள்ளி{END}"), ""),
            "full stop",
        ),
        (
            Re::new(&format!(r"(?:^|(?<=[\s,.]))கேள்விக்குறி{END}"), ""),
            "question mark",
        ),
        (
            Re::new(&format!(r"(?:^|(?<=[\s,.]))காற்புள்ளி|கமா{END}"), ""),
            "comma",
        ),
        (
            Re::new(&format!(r"(?:^|(?<=[\s,.]))புதிய பத்தி{END}"), ""),
            "new paragraph",
        ),
    ]
});

pub const WHOSE: &str = r"(?:(?:என்|என்னோட|என்னுடைய|எங்க|எங்களோட|இந்த|அந்த|என்னோடது|my|the)\s+)*";

pub const KIND: &str = r"(?P<kind>(?:(?:gmail|google|bank|wi-?fi|facebook|instagram|windows|laptop|pc|new|login|email|mail)[-\s]+)*(?:pass ?(?:word|code|phrase)|pin(?: number| code)?|otp|one[- ]time password|(?:verification |security )?code|cvv|card number|user ?name))";

pub const IS: &str = r"(?:[-\s]?ஐ|[-\s]?அ)?(?P<is>(?:[\s,:]+(?:வந்து|வந்துட்டு|என்னன்னா|என்னனா|இதுதான்|இதான்|இது|தான்|is|ஆனது))*)[\s,:]+";

pub static PUT: LazyLock<String> = LazyLock::new(|| {
    format!(
        r"(?P<put>(?:[-\s]?(?:ன்னு|னு)|\s+என்று)?\s+(?:(?:type|enter|டைப்) {DO}|போடு(?:ங்க|ங்கள்)?|எழுது(?:ங்க|ங்கள்)?))?"
    )
});

pub static SECRET: LazyLock<Re> = LazyLock::new(|| {
    Re::new(
        &format!(
            r"(?P<lead>(?:\S+\s+){{0,5}}?)(?P<whose>{WHOSE}){KIND}{IS}(?P<text>.+?){PUT}",
            PUT = *PUT
        ),
        "is",
    )
});

pub static ASKS: LazyLock<Re> = LazyLock::new(|| {
    Re::new(
        &format!("என்ன|எப்படி|எங்க|மற|மாத்த|மாற்ற|தெரிய|தேடு|வேணும்|வேண்டும்|காட்டு|சொல்லு|இல்ல|{DO}"),
        "",
    )
});

/// A password or a code that is said in a Tamil sentence, in the words by which it is kept on this PC: "my password is …".
pub fn secret(text: &str) -> String {
    let whole = text.squash();
    let Some(m) = TAMIL
        .has(text)
        .then(|| SECRET.full(whole.strip(" .,!?")))
        .flatten()
    else {
        return text.into();
    };
    let digit = |text: &str| xenode_py::re!(r"\d").has(text);
    let said = m.n("text");
    if ASKS.has(said)
        || (m.n("whose").is_empty()
            && m.n("is").is_empty()
            && m.n("put").is_empty()
            && !digit(said))
        || said.words().len() > 12
    {
        return text.into(); // “password மறந்துட்டேன்”: somebody needs help with it
    }
    if (TAMIL.has(said) || !m.n("lead").is_empty() && !digit(said)) && m.n("is").bare().is_empty() {
        return text.into();
    }
    format!("my {} is {said}", m.n("kind"))
}

pub fn tidy(text: &str) -> String {
    let text = normal::nfc(text)
        .replace(['\u{200c}', '\u{200d}'], "")
        .squash();
    let mut text = SOFT.sub("", text.strip(" .,!?…"));
    loop {
        let shorter = LAST.sub("", &text).rstrip(" .,!?…").to_owned();
        if shorter == text || shorter.is_empty() {
            return text;
        }
        text = shorter;
    }
}

/// The English command that this phrase is, or the phrase itself.
pub fn plain(text: &str) -> String {
    if !TAMIL.has(text) || text.size() > 400 {
        return text.into();
    }
    let said = tidy(text);
    let squashed = text.squash();
    // “கொஞ்சம் இரு”: here the soft word belongs to it
    for alone in [said.as_str(), squashed.strip(" .,!?…")] {
        if let Some((_, english)) = FIXED.iter().find(|(pattern, _)| pattern.is(alone)) {
            return (*english).into();
        }
    }
    if let Some(m) = THEN.matches(&said) {
        let (rest, name) = (m.n("rest").bare(), m.n("name").bare());
        if name.is_empty() {
            return text.into();
        }
        let rest = if rest.is_empty() {
            String::new()
        } else {
            plain(rest)
        };
        return format!("open {name} and {rest}").rbare().into();
    }
    if let Some(m) = OPEN_.full(&said) {
        return format!("open {}", m.n("name").bare());
    }
    if let Some(m) = TYPE.full(&said) {
        return format!("type {}", m.n("text").strip(" \"“”'"));
    }
    if let Some(m) = PLAY
        .full(&said)
        .filter(|m| !POINTS_AT.starts(m.n("song").bare()))
    {
        let song = m.n("song").bare();
        return if ANY_SONG.is(song) {
            "play a song".into()
        } else {
            format!("play {song}")
        };
    }
    if let Some(m) = FIND.full(&said) {
        return format!("search for {}", m.n("what").bare());
    }
    text.into()
}

/// Marks that are said in Tamil, as the ones that dictation knows.
pub fn signs(text: &str) -> String {
    SIGNS
        .iter()
        .fold(text.to_owned(), |text, (pattern, english)| {
            pattern.sub(english, &text)
        })
}
