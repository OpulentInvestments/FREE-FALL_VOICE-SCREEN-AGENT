//! What somebody reads out, letter by letter or in one word, and what it is for: a password, a code, a user name, a number.
//!
//! It is only taken apart here. Nothing in this file keeps, logs or sends anything.

use std::sync::LazyLock;

use xenode_py::{Kind, Re, Str, re, re::escape};

use crate::{spelling, tongues, withheld::numbers};

/// What the words before it say about it. The first that fits counts: a one-time password is a code.
pub static WHAT: LazyLock<Vec<(&str, Re)>> = LazyLock::new(|| {
    vec![
        (
            "code",
            Re::new(
                r"\b(?:o\.?\s?t\.?\s?p\.?|one[- ]?time (?:pass ?word|pass ?code|code|pin)|(?:verification|security|login|sign[- ]?in|confirmation|access|authenticat\w+|sms|text|\w+[- ]digit) (?:code|number)|2fa(?: code)?)\b",
                "i",
            ),
        ),
        (
            "card",
            Re::new(
                r"\b(?:(?:(?:credit|debit|bank|visa|master ?card) )?card(?: number)?)\b",
                "i",
            ),
        ),
        (
            "cvv",
            Re::new(r"\b(?:cv[vc](?:2)?(?: (?:code|number))?)\b", "i"),
        ),
        (
            "expiry",
            Re::new(
                r"\b(?:expir(?:y|ation|es|e)(?: date)?|valid (?:till|until|thru|through))\b",
                "i",
            ),
        ),
        (
            "password",
            Re::new(r"\b(?:pass ?(?:word|phrase|code)s?)\b", "i"),
        ),
        ("pin", Re::new(r"\b(?:pin(?: (?:code|number))?)\b", "i")),
        (
            "user",
            Re::new(
                r"\b(?:user ?(?:name|id)|e-?mail(?: (?:address|id))?|login (?:name|id))\b",
                "i",
            ),
        ),
        (
            "phone",
            Re::new(
                r"\b(?:(?:phone|mobile|contact|cell|whatsapp)(?: number)?)\b",
                "i",
            ),
        ),
        ("code", Re::new(r"\b(?:code)\b", "i")),
    ]
});

/// these are numbers, when they can be read as one
pub const DIGITS: &[&str] = &["code", "card", "cvv", "expiry", "pin", "phone"];

/// Names of signs that are no words of a password by accident.
pub const SIGNS: &[(&str, &str)] = &[
    ("at sign", "@"),
    ("at symbol", "@"),
    ("at the rate", "@"),
    ("at the rate of", "@"),
    ("at the rate sign", "@"),
    ("at rate", "@"),
    ("hash sign", "#"),
    ("hash symbol", "#"),
    ("hash", "#"),
    ("hashtag", "#"),
    ("pound sign", "#"),
    ("number sign", "#"),
    ("dollar sign", "$"),
    ("euro sign", "€"),
    ("percent sign", "%"),
    ("percent", "%"),
    ("ampersand", "&"),
    ("and sign", "&"),
    ("asterisk", "*"),
    ("exclamation mark", "!"),
    ("exclamation point", "!"),
    ("question mark", "?"),
    ("full stop", "."),
    ("underscore", "_"),
    ("hyphen", "-"),
    ("dash", "-"),
    ("minus sign", "-"),
    ("plus sign", "+"),
    ("equals sign", "="),
    ("equal sign", "="),
    ("backslash", r"\"),
    ("forward slash", "/"),
    ("slash", "/"),
    ("vertical bar", "|"),
    ("double quote", r#"""#),
    ("quotation mark", r#"""#),
    ("single quote", "'"),
    ("open bracket", "("),
    ("close bracket", ")"),
    ("left bracket", "("),
    ("right bracket", ")"),
    ("open parenthesis", "("),
    ("close parenthesis", ")"),
    ("square bracket open", "["),
    ("square bracket close", "]"),
    ("open square bracket", "["),
    ("close square bracket", "]"),
    ("open curly bracket", "{"),
    ("close curly bracket", "}"),
    ("open curly brace", "{"),
    ("close curly brace", "}"),
    ("less than", "<"),
    ("less than sign", "<"),
    ("greater than", ">"),
    ("greater than sign", ">"),
    ("space bar", " "),
];

pub static START: LazyLock<Re> = LazyLock::new(|| {
    Re::new(
        r"^\W*(?:(?:hey|hi|ok|okay|so|and|now|then|please|freefall|free fall|can you|could you|just|yes|yeah|it'?s|it is|that'?s|that is)\b[\s,.:]*)+",
        "i",
    )
});

pub static DO: LazyLock<Re> = LazyLock::new(|| {
    Re::new(
        r"^(?:enter|type|put|fill|write|use|insert|key|punch|add|give|set)\b(?:\s+(?:in|it|this|that|down|there|here))*[\s,:]*",
        "i",
    )
});

pub static THE: LazyLock<Re> = LazyLock::new(|| {
    Re::new(
        r"^(?:(?:the|my|this|a|an|your|for|as|new|old|current|same)\b\s*)+",
        "i",
    )
});

pub static IS: LazyLock<Re> = LazyLock::new(|| {
    Re::new(
        r"^\W*(?:(?:is|are|was|to|as|it'?s|its|it is|equals?|with|number|here|goes|now)\b\W*)*",
        "i",
    )
});

pub static INTO: LazyLock<Re> = LazyLock::new(|| {
    Re::new(
        r"[\s,]+(?:in|into|in to|for|as|on)\s+(?:the|that|this|my)\s+(.{2,40}?)(?:\s+(?:field|box|line|place))?[\s.!?]*$",
        "i",
    )
});

/// What is to be done once it is written: “my password is …, log me in”.
pub static THEN: LazyLock<Re> = LazyLock::new(|| {
    Re::new(
        r"(?<=\w)[\s,.;!]+(?:(?:and|then|now|so|please)\s+)*(?P<then>(?:log|sign) me in|(?:log|sign) in|(?:press|hit|click|tap)(?: on)?(?: the)? (?:enter|return|sign in|log ?in|continue|next|submit|okay|ok|verify|confirm)(?: button)?|(?:submit|verify|confirm)(?: it| that)?|continue|go on)[\s.!]*$",
        "i",
    )
});

pub static END: LazyLock<Re> = LazyLock::new(|| {
    Re::new(
        r"(?:[\s,.!?]*\b(?:please|thanks|thank you|okay|that'?s it|that is it|done)\b)+[\s,.!?]*$",
        "i",
    )
});

pub const KINDS: &str = r"(?:o\.?\s?t\.?\s?p\.?|one[- ]?time (?:pass ?word|pass ?code|code|pin)|(?:verification|security|login|sign[- ]?in|confirmation|access|authenticat\w+|sms|text|\w+[- ]digit) (?:code|number)|2fa(?: code)?)|(?:(?:(?:credit|debit|bank|visa|master ?card) )?card(?: number)?)|(?:cv[vc](?:2)?(?: (?:code|number))?)|(?:expir(?:y|ation|es|e)(?: date)?|valid (?:till|until|thru|through))|(?:pass ?(?:word|phrase|code)s?)|(?:pin(?: (?:code|number))?)|(?:user ?(?:name|id)|e-?mail(?: (?:address|id))?|login (?:name|id))|(?:(?:phone|mobile|contact|cell|whatsapp)(?: number)?)|(?:code)";

pub static NEXT: LazyLock<Re> = LazyLock::new(|| {
    Re::new(
        &format!(
            r"(?:[,.;]\s*(?:(?:and|then)\s+)?|\s+(?:and|then)\s+)(?:(?:the|my|your)\s+)*(?=(?:{KINDS})(?:\s*(?:is\b|:|=)|\s+\S))"
        ),
        "i",
    )
});

/// What an answer begins with that is no password but another wish, or words about it.
pub static ELSE: LazyLock<Re> = LazyLock::new(|| {
    Re::new(
        r"(?:(?:ok|okay|so|and|now|please|hey|hi|freefall|actually|but|oh|well|just|then)\W+)*(?:(?:sign|log)(?: ?in| on| out| up| me)?|open|close|click|press|tap|go|search|find|look|scroll|stop|cancel|wait|hold|skip|never ?mind|forget|forgot|play|pause|switch|show|read|tell|send|call|delete|remove|clear|erase|retry|retray|try|repeat|undo|use (?:(?:my|the|a|an|another) )?(?:google|saved|different|other|passkey|fingerprint|authenticator|old|same|apple|facebook)|google|facebook|apple|passkey|why|what|which|where|who|when|how|can|could|do|does|did|is|are|will|would|shall|should|i (?:do|don|did|can|could|for|forgot|forget|lost|want|need|will|have|am|m|haven|think|already)|it (?:is |s )?(?:wrong|not|correct|right|already|saved)|no|not|nope|don|yes|yeah|yep|sure|later|there|that|you|let|we|minimi[sz]e|maximi[sz]e|create|generate|change|reset|first|second|third|next|back|the (?:first|second|last|other|saved|same))\b",
        "i",
    )
});

/// tiger77, T@iger
pub static MIXED: LazyLock<Re> = LazyLock::new(|| {
    Re::new(
        r"(?!\d+(?:st|nd|rd|th)\b)(?=[^\s]*[^\W\d_])(?=[^\s]*\d)[^\s,.;]{3,}|[^\W_][@#$%^&*!_][^\W_]",
        "i",
    )
});

pub static MAIL: LazyLock<Re> = LazyLock::new(|| {
    Re::new(
        r"[\w.+-]+@[\w-]+(?:\.[\w-]+)+|[\w.+-]+(?:\s+dot\s+\w+)*\s+at\s+(?!the rate\b)[\w-]+(?:\s+dot\s+\w+)+",
        "i",
    )
});

/// No, I do not want that, I do not know it, I have forgotten it: in the languages that the ear writes in their own letters
pub static NOT: LazyLock<Re> = LazyLock::new(|| {
    Re::new(
        "வேண்டா|வேணா|இல்ல|தெரியா|தெரியல|மறந்து|விடு|அப்புறம்|ஏன்|என்ன|எதுக்கு|नहीं|नही|मत|भूल|पता नह|छोड़|रहने दो|बाद में|क्यों|क्या|వద్దు|లేదు|తెలియ|మర్చి|ఎందుకు|ಬೇಡ|ಇಲ್ಲ|ಗೊತ್ತಿಲ್ಲ|ಮರೆತ|വേണ്ട|ഇല്ല|അറിയില്ല|മറന്നു|না|জানি না|ভুলে|नको|नाही|ના|નથી|ਨਹੀਂ|نہیں",
        "",
    )
});

/// What was read out.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Told {
    /// What it is for: "password", "code" ... "" when the words do not say it.
    pub what: String,
    /// What the field is called, as far as they said it.
    pub place: String,
    /// The characters.
    pub text: String,
    /// It was only read out, and nothing else is wanted but
    pub plain: bool,
    /// this, once it is written: "log me in".
    pub then: String,
}

impl Told {
    fn new(what: &str, place: &str, text: String, plain: bool) -> Told {
        Told {
            what: what.into(),
            place: place.into(),
            text,
            plain,
            then: String::new(),
        }
    }
}

fn what(words: &str) -> &'static str {
    WHAT.iter()
        .find(|(_, pattern)| pattern.has(words))
        .map_or("", |(kind, _)| kind)
}

/// The names of signs, the longest first, each as a pattern.
fn named(table: &'static [(&'static str, &'static str)], least: usize) -> Vec<(Re, &'static str)> {
    let mut all: Vec<_> = table
        .iter()
        .filter(|(name, _)| name.size() > least)
        .collect();
    all.sort_by_key(|(name, _)| std::cmp::Reverse(name.size()));
    all.into_iter()
        .map(|(name, sign)| (Re::new(&format!(r"\b{}\b", escape(name)), "i"), *sign))
        .collect()
}

/// What is to be typed. "" when nothing can be made of it. Letters one by one stay as they were read out, words are put
/// together: no password has a blank in it because somebody took a breath.
pub fn characters(heard: &str, kind: &str) -> String {
    let text = numbers(heard.bare());
    if DIGITS.contains(&kind) && re!(r"\d").has(&text) && !re!(r"[^\W\d_]").has(&text) {
        return re!(r"\D").sub("", &text);
    }
    let (found, unknown) = spelling::characters(&text);
    // “omar at example dot com”
    if kind == "user" && re!(r"\S\s+at\s+\S.*\sdot\s", "i").has(heard) {
        let text = re!(r"[,!?]|\.(?=\s|$)").sub(" ", heard.bare());
        let text = re!(r"\s+dot\s+", "i").sub(".", &re!(r"\s+at\s+", "i").sub("@", &text));
        return re!(r"\s+").sub("", &text).low();
    }
    if !found.is_empty() && unknown.is_empty() {
        return found;
    }
    static NAMES: LazyLock<Vec<(Re, &str)>> = LazyLock::new(|| named(SIGNS, 0));
    let mut heard = heard.to_owned();
    for (name, sign) in &*NAMES {
        heard = name.sub_with(&heard, 0, |_| format!(" {sign} "));
    }
    let (mut parts, mut big, mut capital) = (Vec::<String>::new(), false, false);
    let heard = re!(r"(?<=\w)[.!?]+(?=\s|$)").sub("", &numbers(heard.bare()));
    for word in re!(r#"[^\s,;:\"“”]+"#).all(&heard) {
        if ["capital", "uppercase"].contains(&word.casefold().as_str()) {
            big = true;
            continue;
        }
        let (one, strange) = spelling::characters(&numbers(word));
        let first = word.head(1);
        if capital
            && word.size() > 2
            && let Some(last) = parts.last_mut().filter(|last| {
                last.size() == 1 && last.is_upper() && last.casefold() == first.casefold()
            })
        {
            *last = first.up() + word.tail(1); // “capital H, Harbour”
            capital = false;
            continue;
        }
        let single = word.size() == 1
            || !first.is_upper() && !spelling::is_word(&word.casefold())
            || re!(r"\d").has(&one);
        let part = if !one.is_empty() && strange.is_empty() && single {
            one.as_str()
        } else {
            word
        };
        parts.push(if big {
            part.head(1).up() + part.tail(1)
        } else {
            part.to_owned()
        });
        (big, capital) = (false, big);
    }
    parts.concat()
}

/// Whether these words are nothing but characters, one after the other.
pub fn read_out(text: &str) -> bool {
    let (found, unknown) = spelling::characters(&numbers(text));
    !found.is_empty() && unknown.is_empty()
}

/// What somebody has read out, and what for.
pub fn told(text: &str) -> Told {
    let rest = END.sub("", &START.sub("", text.replace('’', "'").bare()));
    if let Some(after) = THEN.search(&rest) {
        let found = told(after.before());
        let sure = found.plain
            && !found.text.is_empty()
            && (!found.what.is_empty() || found.text.size() > 2);
        return Told {
            then: if sure {
                after.n("then").into()
            } else {
                String::new()
            },
            plain: sure,
            ..found
        };
    }
    let mut rest = DO.sub("", &rest);
    let mut place = String::new();
    if let Some(into) = INTO
        .search(&rest)
        .filter(|into| !into.before().bare().is_empty())
    {
        place = into[1].bare().into();
        rest = into.before().into();
    }
    let kind = what(&place);
    let bare = START.sub("", &THE.sub("", &rest));
    static OTHER: LazyLock<Re> = LazyLock::new(|| Re::new(&format!(r"\s+(?:{KINDS})\b"), "i"));
    // “Netflix password: blue bird 77” has a word or two before it
    for near in [true, false] {
        for (what, pattern) in &*WHAT {
            let Some(m) = (if near {
                pattern.matches(&bare)
            } else {
                pattern.search(&bare)
            }) else {
                continue;
            };
            if near && OTHER.starts(m.after()) {
                continue; // “email password is …” is about the password
            }
            if !near && !(m.before().size() < 32 && re!(r"\s*(?:is\b|:|=|,)").starts(m.after())) {
                continue;
            }
            let after = IS.sub("", m.after());
            if !after.strip(" .,!?").is_empty() {
                let place = if place.is_empty() { &m[0] } else { &place };
                return Told::new(what, place, characters(&after, what), true);
            }
        }
    }
    let plain = !place.is_empty() && !kind.is_empty() || read_out(&rest);
    Told::new(kind, &place, characters(&rest, kind), plain)
}

/// “My user name is omar and my password is tiger 77, log me in”: each of them for itself, in this order.
pub fn parts(text: &str) -> Vec<Told> {
    let (mut found, mut from) = (vec![], 0);
    for m in NEXT.iter(text) {
        found.push(told(&text[from..m.start()]));
        from = m.end();
    }
    found.push(told(&text[from..]));
    let all = found.len() > 1
        && found
            .iter()
            .all(|one| one.plain && !one.text.is_empty() && !one.what.is_empty());
    if all { found } else { vec![told(text)] }
}

/// Whether somebody has said what comes next, and then took a breath: “My password is …”. What it is for, or "".
pub fn begins(text: &str) -> &'static str {
    static BEGINS: LazyLock<Re> = LazyLock::new(|| {
        Re::new(
            &format!(
                r"(?P<my>(?:(?:the|my|your|our|new|old|current)\s+)*)(?P<what>{KINDS})(?P<is>\s*(?:is|equals|:|=|goes)?)[\s.,:!…-]*"
            ),
            "i",
        )
    });
    let words = START.sub("", text.replace('’', "'").bare());
    match BEGINS.full(&words) {
        Some(m) if !m.n("my").is_empty() || !m.n("is").bare().is_empty() => what(m.n("what")),
        _ => "",
    }
}

/// Whether these words hold a password, a code or the number of a card, said with its name. `withheld` knows it by its look.
pub fn secret(text: &str) -> bool {
    let found = told(text);
    if found.text.is_empty() {
        return false;
    }
    ["code", "pin", "card", "cvv"].contains(&found.what.as_str())
        && found.text.is_digit()
        && found.text.size() > 2
        || found.what == "password"
            && re!(
                r"\bpass ?(?:word|phrase|code)s?\b\W+(?:it'?s|it is|that'?s)\b",
                "i"
            )
            .has(&text.replace('’', "'"))
}

/// Whether characters are read out here, whatever word stands between them.
pub fn spelled(text: &str) -> bool {
    static NAMES: LazyLock<Vec<(Re, &str)>> = LazyLock::new(|| named(spelling::SYMBOLS, 3));
    let heard = NAMES
        .iter()
        .fold(numbers(text), |heard, (name, _)| name.sub(" @ ", &heard));
    let words = re!(r"[^\s,.;:]+").all(&heard);
    let single = words
        .iter()
        .filter(|word| word.size() == 1 || word.is_digit())
        .count();
    single >= 3 && 2 * single >= words.len()
}

/// What somebody says to a question for something secret. It belongs to nobody but this PC, so all counts as the answer
/// that is not clearly something else: then None. A Told without text: it was meant as an answer, and cannot be typed.
/// `letters`: the same phrase in English letters, when the ear wrote it in those of another language.
pub fn answer(text: &str, asked: &str, question: &str, letters: &str) -> Option<Vec<Told>> {
    let mut text = text.replace('’', "'").squash();
    if let Some(m) = re!(
        r"(?:(?:no|nope|make(?: it)?|change it to|try)\b[\s,.]*)+(?=\S)",
        "i"
    )
    .matches(&text)
    {
        let rest = m.after();
        if !rest.is_empty()
            && (re!(r"\d").has(&numbers(rest))
                || spelled(rest)
                || re!(r"it'?s\b|it is\b", "i").starts(rest))
        {
            return answer(rest, asked, question, ""); // “No, it's Tiger 78”
        }
    }
    let figures = re!(r"\d").iter(&numbers(&text)).count();
    let tight = spelled(&text) || MIXED.has(&text) || figures >= 3 && text.words().len() <= 8;
    if !tight
        && (ELSE.starts(&text)
            || text.words().len() > 25
            || tongues::WANTS.has(&text)
            || NOT.has(&text))
    {
        return None;
    }
    let nothing = Told::new(asked, "", String::new(), false);
    let mut before = vec![];
    if asked == "password"
        && re!("user|e-?mail|login", "i").has(question)
        && let Some(mail) = MAIL.search(&text)
    {
        before.push(Told::new("user", "", characters(&mail[0], "user"), true));
        let rest = format!("{} {}", mail.before(), mail.after()).squash();
        let rest =
            re!(r"(?i)\bmy (?:e-?mail|user ?name)(?: address)? is\b").sub("", rest.strip(" .,;"));
        text = re!(r"^(?:and|then|with)\b\W*", "i").sub("", rest.strip(" ,."));
        if text.is_empty() {
            return Some(before);
        }
    }
    if tongues::OTHER.has(&text) {
        // a whole sentence would only be a translation
        let plain = !letters.is_empty()
            && !tongues::OTHER.has(letters)
            && (spelled(letters) || MIXED.has(letters) || letters.words().len() < 4);
        if plain
            && let Some(found) =
                answer(letters, asked, question, "").filter(|found| !found.is_empty())
        {
            return Some(found);
        }
        before.push(nothing);
        return Some(before);
    }
    let mut found = told(&text);
    if !(found.what == asked && found.plain) {
        let (mut rest, mut then) = (END.sub("", &START.sub("", &text)), found.then.clone());
        if let Some((start, word)) = THEN
            .search(&rest)
            .map(|after| (after.start(), after.n("then").to_owned()))
        {
            rest.truncate(start);
            then = word;
        }
        let rest = START.sub("", &IS.sub("", &DO.sub("", &rest)));
        found = Told {
            then,
            ..Told::new(asked, "", characters(&rest, asked), true)
        };
    }
    let fits = !found.text.is_empty() && (!DIGITS.contains(&asked) || found.text.is_digit());
    before.push(if fits { found } else { nothing });
    Some(before)
}

/// What a question of the app asks for, when that is nobody else's business: "password", "code", "pin", "card" or "cvv".
/// Else "". “Shall I enter the code?” and “Which card shall I use?” ask for something else.
pub fn wants(question: &str) -> &'static str {
    for sentence in re!(r"(?<=[.?!:\n])\s+").split(&question.replace('’', "'")) {
        if re!(r"\W*(?:(?:shall|should|may|can|could|do|did) (?:i|we|it)|do you|did you|is|are|was|does)\b", "i").starts(sentence) {
            continue;
        }
        for asks in re!(
            r"\b(?:say|tell|spell|enter|type|give|need|read out|what(?:'?s| is| are))\b",
            "i"
        )
        .iter(sentence)
        {
            let rest = asks.after().head(70);
            let hit = WHAT
                .iter()
                .enumerate()
                .filter_map(|(n, (kind, pattern))| {
                    pattern.search(rest).map(|m| (m.start(), n, m.end(), *kind))
                })
                .min();
            let Some((_, _, end, kind)) = hit else {
                continue;
            };
            if kind == "user" && re!(r"\bpass ?(?:word|phrase|code)\b", "i").has(&rest[end..]) {
                return "password"; // “your email address and password”
            }
            if ["password", "code", "pin", "card", "cvv"].contains(&kind)
                && !re!(
                    r"\W*(?:manager|field|page|box|reset|hint|settings?|screen|again\?)\b",
                    "i"
                )
                .starts(&rest[end..])
            {
                return kind;
            }
        }
    }
    ""
}
