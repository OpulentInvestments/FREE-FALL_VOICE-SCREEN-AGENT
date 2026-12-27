//! What the user says that has to stay on this PC: passwords, codes, card numbers, and what is read out letter by letter.
//!
//! From cloud.py. It knows a secret by its look, before anything is sent or logged.

use std::sync::LazyLock;

use xenode_py::{Kind, Re, Str, re};

use crate::{spelling, tongues};

/// Credentials and payment data, not every word that can appear near them: "the World Bank",
/// "the revolt of 1857" and "pin this tab" are ordinary requests.
pub static PROTECTED_TEXT: LazyLock<Re> = LazyLock::new(|| {
    Re::new(
        r"\b(?:password|passphrase|passcode|otp|2fa|mfa|verification code|one[- ]time (?:code|pin)|recovery codes?|authentication (?:code|key)|credentials?|api[- ]?key|private key|secret key|client secret|my secret|secret is|(?:access|api|auth\w*|bearer|login|my|refresh|security|session) token|token is|(?:my|your|our|atm|sim|enter|type|use)(?: the| my| a)? pin|pin (?:number|code|is|\d+)|(?:credit|debit|bank|payment|gift|prepaid|charge|atm|cash|visa|amex|sim|id|identity|insurance|security|store|travel) card|payment (?:details?|methods?|info\w*|page)|(?:make|send|enter|confirm|complete)(?: a| the| my)? payment|(?:my|our|your) bank|bank (?:accounts?|details?|balance|login|transfer|statements?|app)|(?:net|online|internet|mobile) ?banking|(?:open|visit|check|use|go to)(?: \w+){0,3} bank|ssn|social security|(?:sign|log)[- ]?in (?:with|as|using))\b|\b(?:code|pin|otp)\b[^\n]{0,16}\b\d{4,5}\b|\b\d{4,5} (?:to|as) (?:\w+ )?(?:unlock|continue|verify|confirm|log|sign)|(?:\d[ -]?){6}|(?:sk-|AIza|ghp_|github_pat_)[A-Za-z0-9_+/=-]{12,}|(?=[A-Za-z0-9_+/=-]*[0-9])(?=[A-Za-z0-9_+/=-]*[A-Z])[A-Za-z0-9_+/=-]{28,}",
        "i",
    )
});

pub static DATE: LazyLock<Re> = LazyLock::new(|| {
    Re::new(
        r"\b(?:\d{4}[-/.]\d{1,2}[-/.]\d{1,2}|\d{1,2}[-/.]\d{1,2}[-/.]\d{2,4})\b",
        "",
    )
});

/// What can be a password, a key or a number of somebody: there is a digit in it, and it is no year, date, time, price, count or place on the screen.
pub static VALUE: LazyLock<Re> = LazyLock::new(|| {
    Re::new(
        r#"(?<![\w#@/.,:+$€£₹-])(?!(?:19|20)\d\d(?![\w-]))(?!\d{1,4}(?:[-/.:,–]\d{1,4}){1,2}(?!\w))(?=\S*\d)[^\s\"“”()\[\],;|#•]{4,}"#,
        "",
    )
});

/// “ending in 4242” is what everybody may see
pub static LAST: LazyLock<Re> = LazyLock::new(|| {
    Re::new(
        r"(?i)(?:\bend(?:s|ing)?(?: in| with)?|\blast (?:four|4)(?: digits?)?(?: are| is)?|[•*x.…]{2,})\s*\d{2,4}\b",
        "",
    )
});

pub const TRY: &str = " If I got that wrong, please say it another way.";

pub const WITHHELD: &[(&str, &str)] = &[
    ("empty", "I didn't get any words. Please say it again."),
    (
        "long",
        "That was too long for me. Please say it in shorter pieces.",
    ),
    (
        "password",
        "That sounded like a password. It stays on this PC, so I did nothing with it. If I got that wrong, please say it another way.",
    ),
    (
        "code",
        "That sounded like a secret number. It stays on this PC, so I did nothing with it. If I got that wrong, please say it another way.",
    ),
    (
        "spelled",
        "That sounded like something spelled out, maybe a password. It stays on this PC, so I did nothing with it. If I got that wrong, please say it another way.",
    ),
    (
        "card",
        "That sounded like the number of a bank card or an ID. It stays on this PC, so I did nothing with it. If I got that wrong, please say it another way.",
    ),
];

pub const TEENS: &[(&str, &str)] = &[
    ("ten", "10"),
    ("eleven", "11"),
    ("twelve", "12"),
    ("thirteen", "13"),
    ("fourteen", "14"),
    ("fifteen", "15"),
    ("sixteen", "16"),
    ("seventeen", "17"),
    ("eighteen", "18"),
    ("nineteen", "19"),
];

pub const TENS: &[(&str, &str)] = &[
    ("twenty", "2"),
    ("thirty", "3"),
    ("forty", "4"),
    ("fifty", "5"),
    ("sixty", "6"),
    ("seventy", "7"),
    ("eighty", "8"),
    ("ninety", "9"),
];

pub static LEAD: LazyLock<Re> = LazyLock::new(|| {
    Re::new(
        r"^(?:(?:hey|ok|okay|so|and|please|freefall|free fall)\b[\s,.!]*)+",
        "i",
    )
});

pub static TAIL: LazyLock<Re> = LazyLock::new(|| {
    Re::new(
        r"(?:[\s,.!?]*\b(?:please|thanks|thank you|okay))*[\s,.!?]*$",
        "i",
    )
});

pub static SUM: LazyLock<Re> = LazyLock::new(|| {
    Re::new(
        r"\b(?:calculate|solve|what(?:'s| is)|how much|equals?|times|divided)\b",
        "i",
    )
});

/// Numbers with these words before them are no secrets, however they are read out.
pub static HARMLESS: LazyLock<Re> = LazyLock::new(|| {
    Re::new(
        r"\b(?:count|call|dial|ring|phone|mobile|whatsapp|text|message|order|invoice|bill|parcel|track(?:ing)?|ticket|booking|flight|train|bus|room|extension|zip|postal|pages?|rows?|lines?|columns?|chapters?|questions?|numbers|channel|reference|serial|model)\b(?:\W+[\w']+){0,3}\W*$",
        "i",
    )
});

pub const WORD: &str = r"(?:pass[ -]?(?:words?|phrase|code)|passwd|pwd|passwort|kennwort|mot de passe|contrase(?:ñ|n)a|clave|api[ -]?key|(?:secret|private|recovery) key|client secret|secret (?:word|phrase)|security answer|(?:access|api|auth\w*|bearer|login|refresh|security|session) token)";

pub const IS: &str = "(?:is|was|ist|war|lautet|hei(?:ß|ss)t|es|est|equals|(?:should|must|will) be|reads|says|starts with|begins with)";

pub const END: &str = r"(?=\W*$|\s*[,.;!?]|\s+(?:and|but|so|or|in|on|at|for|when|if|because|again|twice|correctly|now|anymore|any more|by|since|und|oder|et|y)\b)";

/// What can be said about a password without saying the password.
pub static STATE: LazyLock<Re> = LazyLock::new(|| {
    Re::new(
        &format!(
            r"\W*(?:(?:already|now|also|still|always|very|not|being|nicht|pas|no)\s+)*(?:(?:too|no longer|at least|the same|supposed|zu|trop|(?:on|in|under|with|from|near) (?:the|my|a|an|his|her|this|that|your))\s+\w|(?:wrong|right|correct|incorrect|expired|safe|secure|weak|strong|saved|stored|kept|written|known|working|long enough|strong enough|longer|shorter|stronger|the problem|lost|empty|missing|needed|required|entered|typed|rejected|accepted|refused|forgotten|hidden|visible|shown|reset|changed|old|new|short|long|good|unique|different|invalid|valid|gone|unknown|falsch|richtig|abgelaufen|weg|vergessen|incorrecta?|incorrecto|faux|oubli(?:é|e)|expir(?:é|e)|caducada|mala|olvidada){END})"
        ),
        "i",
    )
});

/// "password reset", "password on this page": the word belongs to something else.
pub const THING: &str = r"managers?|fields?|box(?:es)?|reset|pages?|prompts?|policy|policies|generators?|hints?|recovery|protect\w*|screen|dialog|window|entry|changed?|length|strength|security|settings?|lists?|files?|links?|vault|app|tab|button|section|safe|hashing|rules?|options?|input|bar|line|import|export";

pub static ABOUT: LazyLock<String> = LazyLock::new(|| {
    format!(
        r"(?:{THING}|vergessen|not|for|in|on|at|of|to|from|with|and|or|again|please|now|here|there|too|that|which|when|where|why|how|if|so|because|but|by|as|than|then|the|a|an|i|you|we|they|is|was|are|ist|es|est|isn't|wasn't|does|doesn't|did|didn't|do|don't|has|hasn't|had|have|won't|will|would|must|should|can|cannot|can't|could|may|might|needs?|keeps?|stopped|works?|worked|expired|expires|failed|twice|correctly|wrong|lost|safely|quickly|first|before|after|until|without|into|yet|sollte|nicht|muss|und)\b"
    )
});

pub const NOBODY: &str = "(?:a|an|the|this|that|it|here|there|what|which|where|who|why|how|when|my|your|not|such|wo|wie|was)";

pub static SPOKEN: LazyLock<Vec<Re>> = LazyLock::new(|| {
    vec![
        Re::new(
            &format!(
                r"(?:^|\b(?:my|the|with|type|enter|use|say|and|user\w*)\s+)(?:new |old |wi-?fi )?{WORD}\s+(?!{ABOUT})[^\W_]",
                ABOUT = *ABOUT
            ),
            "i",
        ),
        Re::new(&format!(r"\b{WORD}\s+(?:with\s+)?(?=[\w-]*\d)[\w-]"), "i"),
        Re::new(
            &format!(
                r"\b(?:log[ -]?in|sign[ -]?in|user ?name|user|fill in)\b.{{1,40}}?\b{WORD}\s+(?:with\s+)?(?!{ABOUT})\w",
                ABOUT = *ABOUT
            ),
            "i",
        ),
        Re::new(
            &format!(
                r"(?<!\w)(?!{NOBODY}\s)[\w'#$!@-]+\s+(?:is|was|ist)\s+(?:my|the|our|your|mein|das)\s+(?:new |old |wi-?fi )?{WORD}(?!\s+{ABOUT}|s)",
                ABOUT = *ABOUT
            ),
            "i",
        ),
        Re::new(
            &format!(
                r"\bis\s+(?!{NOBODY}\s)\S+\s+(?:a |an )?(?:good|strong|safe|secure|weak|bad)\s+{WORD}(?!\s+{ABOUT}|s)",
                ABOUT = *ABOUT
            ),
            "i",
        ),
        Re::new(
            &format!(
                r"\b(?:use|take|set|have|want)\s+(?!(?:it|this|that|something|anything|my \w+|the same)\b)[^,.]{{1,60}}?\s+as\s+(?:my |the |a |our )?(?:new )?{WORD}\b"
            ),
            "i",
        ),
        Re::new(
            &format!(
                r"\b(?:type|enter|put|write|paste|fill in)\s+(?!(?:it|this|that|something|the cursor|my cursor|the focus|(?:my |the )?{WORD}|my name|my e-?mail)\b)[^,.]{{1,60}}?\s+(?:in|into|for|as)\s+(?:my |the |a )?{WORD}\b(?!s)"
            ),
            "i",
        ),
        Re::new(
            &format!(
                r"\b(?:set|change|make|update|reset)\s+(?:my |the |our )?(?:\w+ )?{WORD}\s+(?:(?:for|on|at|of)\s+(?:\w+\s+){{1,3}})?to\s+(?!(?:a|an|the|one|something|anything|be|make|get|new|stronger|another|my|keep|see)\b)\w"
            ),
            "i",
        ),
        Re::new(
            r"\b(?:log|sign)[ -]?in\s+(?:with|as|using)\s+[\w.@-]+(?:\s*,|\s+and|\s+slash)\s+(?!(?:google|microsoft|apple|facebook|github|e-?mail|wait|continue|stop)\b)\S+$",
            "i",
        ),
        Re::new(
            r"\b(?:log|sign)[ -]?in\s+(?:with|as|using)\s+[\w.@-]+\s+(?=\S*\d)\S+$",
            "i",
        ),
        Re::new(r"\bmy secret (?:is|:)\s*\w", "i"),
    ]
});

/// "my password for the bank is"
pub static NAMED: LazyLock<Re> = LazyLock::new(|| {
    Re::new(
        &format!(
            r"(?P<asked>\b(?:what|which|where|how|whether|was|wie|quel\w*|cu(?:á|a)l)\s+)?(?:\b(?:my|the|our|your|mein|das|mon|mi|la)\s+)?(?:[\w-]+\s+)?\b{WORD}(?:\s*[:=]\s*|(?P<gap>(?:\s+(?!(?:when|if|because|and|but|so|while|where|why|how|must|{IS})\b)[\w'-]+){{0,7}}?)\s+{IS}\b\s*:?|'s\b|\s+c'est\b)(?:\s+(?:actually|just|simply|really|currently|going to be)\b)?"
        ),
        "i",
    )
});

pub const CODE: &str = "(?:code|pin|otp|tan|passcode|c(?:ó|o)digo|geheimzahl)";

pub const PLAIN_CODE: &str = r"(?:zip|post(?:al)?|area|country|dial\w*|error|exit|status|promo\w*|discount|coupon|voucher|product|item|order|booking|qr|bar|dress|vs|studio|source|colou?r|http|state|building)[ -]?";

pub const NUMBER: &str = r"(?<![\w.])\d+(?:[ ,.-]{1,2}\d+)*(?!\w)";

pub static CODES: LazyLock<Vec<Re>> = LazyLock::new(|| {
    vec![
        Re::new(
            &format!(
                r"(?P<plain>\b{PLAIN_CODE})?\b{CODE}\b(?:\s+(?:number|now|again)\b)?(?:\s*[:=,]?\s*|'s\s+|\s+(?:to|{IS})\s*:?\s+)(?P<n>{NUMBER})"
            ),
            "i",
        ),
        Re::new(
            &format!(
                r"(?P<plain>\b{PLAIN_CODE})?\b{CODE}\b(?:\s+[\w']+){{1,8}}?\s+{IS}\s+(?P<n>{NUMBER})"
            ),
            "i",
        ),
        Re::new(
            &format!(
                r"(?P<n>{NUMBER})\W+(?:(?:is|was|as|for|in|into|that's|that is|it's|ist|es)\s+)(?:the |my |your |a |der |mein )?(?P<plain>\b{PLAIN_CODE})?(?:\w+ )?{CODE}\b(?! (?:to|that|which|of)\b)"
            ),
            "i",
        ),
        Re::new(
            &format!(
                r"(?P<n>{NUMBER})\s+(?:to|as)\s+(?:\w+ )?(?:unlock|continue|verify|confirm|log|sign)\b"
            ),
            "i",
        ),
        Re::new(
            &format!(
                r"\b(?:unlock|(?:log|sign)[ -]?in)\b(?:\s+[\w']+){{0,3}}?\s+with\s+(?P<n>{NUMBER})"
            ),
            "i",
        ),
    ]
});

pub static TOKENS: LazyLock<Re> = LazyLock::new(|| {
    Re::new(
        r"\b(?:sk-|AIza|ghp_|github_pat_)[\w+/=-]{12,}|(?<![\w+/=-])(?=[\w+/=-]*\d)(?=[\w+/=-]*[A-Z])(?=[\w+/=-]*[a-z])[A-Za-z0-9_+/=-]{28,}|\b(?=[a-f]*\d)[0-9a-f]{32,}\b",
        "",
    )
});

pub static REQUEST: LazyLock<Re> = LazyLock::new(|| {
    Re::new(
        r"(?:open|close|click|scroll|go|stop|cancel|never|switch|show|hide|minimi\w+|maximi\w+|type|write|search|look|find|play|pause|read|tell|send|call|start|what|which|where|when|who|why|how|is|are|can|could|do|does|please|undo|press|select|wait|help|yes|no|not|forget)\b",
        "i",
    )
});

pub static CLOCK: LazyLock<Re> = LazyLock::new(|| {
    Re::new(
        r"\b(?:(?:[01]?\d|2[0-3])(?::[0-5]\d(?:\s*[ap]\.\s?m\b\.?)?|[. ][0-5]\d\s*[ap]\.\s?m\b\.?)|(?:1[0-2]|0?\d)\s*[ap]\.\s?m\b\.?)",
        "i",
    )
});

/// Whether something in these words can be a password or a number of somebody.
pub fn valued(text: &str) -> bool {
    VALUE.has(&LAST.sub(" ", text))
}

/// The check sum of a card number.
pub fn luhn(number: &str) -> bool {
    let digits = number.chars().filter_map(xenode_py::text::decimal);
    let sum: u32 = digits
        .rev()
        .enumerate()
        .map(|(n, d)| {
            if n % 2 == 0 {
                d
            } else {
                d * 2 / 10 + d * 2 % 10
            }
        })
        .sum();
    sum % 10 == 0
}

fn find(table: &[(&'static str, &'static str)], word: &str) -> Option<&'static str> {
    let word = word.low();
    table
        .iter()
        .find(|(one, _)| *one == word)
        .map(|(_, sign)| *sign)
}

/// Number words as digits: "double four eight, twenty-nine" becomes "44 8, 29".
pub fn numbers(text: &str) -> String {
    static ALL: LazyLock<[Re; 3]> = LazyLock::new(|| {
        let any = |table: &[(&str, &str)]| {
            table
                .iter()
                .map(|(word, _)| *word)
                .filter(|word| *word != "null")
                .collect::<Vec<_>>()
                .join("|")
        };
        let digit = any(spelling::DIGITS);
        [
            Re::new(&format!(r"\b({})(?:[ -]({digit}))?\b", any(TENS)), "i"),
            Re::new(&format!(r"\b({})\b", any(TEENS)), "i"),
            Re::new(&format!(r"\b({digit})\b"), "i"),
        ]
    });
    let one = |word: &str| find(spelling::DIGITS, word).map_or(word.to_owned(), str::to_owned);
    let text = ALL[0].sub_with(text, 0, |m| {
        let unit = if m[2].is_empty() {
            "0".into()
        } else {
            one(&m[2])
        };
        find(TENS, &m[1]).unwrap_or_default().to_owned() + &unit
    });
    let text = ALL[1].sub_with(&text, 0, |m| find(TEENS, &m[1]).unwrap_or_default().into());
    let text = ALL[2].sub_with(&text, 0, |m| one(&m[1]));
    let text = re!(r"\b(double|triple) (\d)\b", "i").sub_with(&text, 0, |m| {
        m[2].repeat(if m[1].low() == "double" { 2 } else { 3 })
    });
    re!(r"(?<=\d)([ ,]+)oh?(?=[ ,]+\d)", "i").sub(r"\g<1>0", &text)
}

/// What is read out one after the other: (its kinds, where it begins). A word in Tamil or Hindi is one word, with the
/// signs on its letters. n: "kilo", d: one digit, m: a longer number, s: a sign, l: one letter, t: a time of day
pub fn runs(text: &str) -> Vec<(String, usize)> {
    static PARTS: LazyLock<Re> = LazyLock::new(|| {
        Re::new(
            &format!(r"(?:[\w']|[{}])+|[@#$€%&*+=\\/|~^<>]", tongues::LETTERS),
            "",
        )
    });
    let known = |table: &[(&str, &str)], word: &str| table.iter().any(|(one, _)| *one == word);
    let (mut out, mut run, mut start) = (vec![], String::new(), 0);
    for m in PARTS.iter(text).map(Some).chain([None]) {
        let word = m.as_ref().map_or(String::new(), |m| m[0].low());
        let word = word.as_str();
        let single = word.size() == 1;
        let mut kind = if word == "clocktime" {
            "t"
        } else if spelling::is_word(word) {
            "n"
        } else if known(spelling::DIGITS, word) || word.is_digit() && single {
            "d"
        } else if word.is_digit() {
            "m"
        } else if known(spelling::SYMBOLS, word) && word != "space"
            || word.first().is_some_and(|c| !c.is_alnum())
        {
            "s"
        } else if single && word.is_alpha() && !tongues::OTHER.starts(word) {
            "l"
        } else {
            ""
        };
        if !run.is_empty()
            && [
                "capital",
                "small",
                "uppercase",
                "lowercase",
                "letter",
                "digit",
                "double",
                "triple",
                "oh",
            ]
            .contains(&word)
        {
            continue;
        }
        if kind == "s" && !run.contains('n') && SUM.has(text) {
            kind = "";
        }
        if !kind.is_empty() {
            if run.is_empty() {
                start = m.map_or(0, |m| m.start());
            }
            run += kind;
        } else if !run.is_empty() {
            out.push((std::mem::take(&mut run), start));
        }
    }
    out
}

/// Four or more characters read out one after the other.
pub fn spelled(text: &str) -> bool {
    let text = re!(r"\bx[\s-]*rays?\b", "i").sub("xray", text);
    let text = re!(
        r"\b([a-z])\s+(?:(?:as|is) (?:in|an?)|for|like)\s+\1[a-z]+\b",
        "i"
    )
    .sub(r"\1", &text);
    let mut text = re!(r"\ba (?=\d|\w\w)").sub("", &text); // "a 4 star hotel"
    static NAMES: LazyLock<Vec<Re>> = LazyLock::new(|| {
        let mut names: Vec<&str> = spelling::SYMBOLS.iter().map(|(name, _)| *name).collect();
        names.sort_by_key(|name| std::cmp::Reverse(name.size()));
        names
            .iter()
            .filter(|name| name.contains(' '))
            .map(|name| Re::new(&format!(r"\b{name}\b"), "i"))
            .collect()
    });
    for name in &*NAMES {
        text = name.sub("#", &text);
    }
    // "2:30 p.m." is four characters to the ear, and no password, unless others stand beside it
    let timed = re!(r"(?<=clocktime)\W+I (?=[a-z]{2})").sub(" ", &CLOCK.sub("clocktime", &text));
    if runs(&timed)
        .iter()
        .all(|(run, _)| !run.contains('t') || run.replace('t', "").len() < 2)
    {
        text = timed;
    }
    runs(&text).into_iter().any(|(run, start)| {
        let run = run.replace('t', "");
        let told = run.len() - run.times("s");
        run.times("n") > 1 && run.len() > 3
            || told > 3 && run.contains(['n', 'l'])
            || run.contains("dddd") && !HARMLESS.has(&text[..start])
    })
}

/// What kind of secret this is, a key of WITHHELD, or "".
pub fn secret(text: &str) -> &'static str {
    let text = TAIL.sub("", &LEAD.sub("", text.replace('’', "'").bare()));
    // "S0mmer!24"
    let mixed = text.words().into_iter().any(|t| {
        let inner = t.strip("!?");
        re!(r"\d").has(inner)
            && re!("[A-Za-z]").has(inner)
            && re!("[#$!%&*?^]").has(inner)
            && !re!(r"://|\.").has(t)
    });
    if mixed || TOKENS.has(&text) || SPOKEN.iter().any(|p| p.has(&text)) {
        return "password";
    }
    static THING_: LazyLock<Re> = LazyLock::new(|| Re::new(&format!(r"\s*(?:{THING})\b"), "i"));
    for m in NAMED.iter(&text) {
        let rest = m.after();
        if !(m.name("asked").is_some_and(|a| !a.is_empty()) && rest.bare().is_empty())
            && !STATE.starts(rest)
            && !re!(r"\W*(?:what|where|why|how)\b", "i").starts(rest)
            && !THING_.starts(m.n("gap"))
        {
            return "password";
        }
    }
    let said = re!(r"\b(?:[01]?\d|2[0-3]):[0-5]\d\b").sub(" x ", &DATE.sub(" x ", &numbers(&text)));
    let private = re!(
        r"\b(?:social security|ssn|aadhaar|passport)\b(?:\W+\w+){0,4}?\W+\d(?:[ -]?\d){5,}|\b(?:cvv|cvc|security code)\b(?:\W+\w+){0,2}?\W+\d{3,4}\b",
        "i"
    )
    .has(&said);
    let card = re!(r"\b(?:card|visa|mastercard|american express|amex)\b", "i").has(&said);
    let digits = |text: &str| re!(r"\D").sub("", text);
    for m in re!(NUMBER).iter(&said) {
        let number = digits(&m[0]);
        let first = number.first().is_some_and(|c| "23456".contains(c));
        if re!(r"[2-6]\d{3}([ -])\d{4}\1\d{4}\1\d{4}\b").starts(&m[0])
            || (13..=19).contains(&number.size())
                && (card || first && luhn(&number) && !HARMLESS.has(m.before()))
        {
            return "card";
        }
    }
    if private {
        return "card";
    }
    for (n, pattern) in CODES.iter().enumerate() {
        for m in pattern.iter(&said) {
            let end = m.span(m.number("n")).map_or(m.end(), |(_, end)| end);
            let plural = re!(r" (?!(?:is|was|as|this|thanks|yes|has)\b)[a-z]{2,}s\b", "i")
                .starts(&said[end..]);
            let verb = re!(r"pin (?:19|20)\d\d \w", "i").starts(&said);
            let plain = CODES[n].pattern().contains("?P<plain>") && !m.n("plain").is_empty();
            if (4..=8).contains(&digits(m.n("n")).size()) && !plain && !plural && !verb {
                return "code";
            }
        }
    }
    static ALONE: LazyLock<Re> = LazyLock::new(|| {
        Re::new(
            &format!(
                r"(?:(?:it's|it is|that's|and)\s+|(?P<typed>(?:type|enter|use|(?:the |my )?number is|it says)\s+))?(?P<n>{NUMBER})"
            ),
            "i",
        )
    });
    if let Some(alone) = ALONE.full(&said) {
        let number = digits(alone.n("n"));
        let size = if alone.n("typed").is_empty() {
            (4..=8).contains(&number.size())
        } else {
            number.size() == 6
        };
        if size && !number.ends_with("00") && !re!(r"(?:1[5-9]|20)\d\d").is(&number) {
            return "code";
        }
    }
    if spelled(&text) { "spelled" } else { "" }
}

fn told(kind: &str) -> &'static str {
    find(WITHHELD, kind).unwrap_or("")
}

/// "" when these words may leave this PC, else the sentence that says why they do not.
///
/// `before` is what was heard just before: a pause cuts "my password is … zebra" in two.
pub fn withheld(text: &str, before: &str) -> &'static str {
    let text = text.bare();
    if text.is_empty() || text.size() > 4000 {
        return told(if text.is_empty() { "empty" } else { "long" });
    }
    let mut kind = secret(text);
    if kind.is_empty() && !before.is_empty() {
        static ASKED: LazyLock<Re> = LazyLock::new(|| {
            Re::new(
                &format!(r"\b(?:{WORD}|{CODE})\b(?:\s+[\w']+){{0,7}}?(?:\s+{IS}|\s*:)$"),
                "i",
            )
        });
        let before = before.strip(" .,!?").tail(-300);
        let (sign, unknown) = spelling::characters(&numbers(text));
        let asked_for = ASKED.has(before);
        if !sign.is_empty() && unknown.is_empty() || asked_for && !REQUEST.starts(text) {
            kind = secret(&format!(
                "{before}{}{text}",
                if asked_for { " " } else { ", " }
            ));
        }
    }
    told(kind)
}
