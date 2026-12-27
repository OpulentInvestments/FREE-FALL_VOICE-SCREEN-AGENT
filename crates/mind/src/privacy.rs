//! What stands on the screen and must not be told: passwords, codes and keys are cut out of the text, and their places
//! are covered in the picture.
//!
//! From cloud_drive.py. The word for a secret alone is none: “Forgot password?” and “New API key” tell nothing.

use std::sync::LazyLock;

use xenode_py::{Re, Str, re, text::combining, text::normal};

use crate::{
    launcher,
    rows::Rect,
    withheld::{VALUE, luhn, valued},
};

pub const NAMES: &str = r"password|passcode|passphrase|\w*passwor(?:t|te|ts|tes)|\w*kennw[oö]rt\w*|mots? de passe|contrase[nñ]as?|one[- ]time (?:code|password)|api[- ]?key|secret key|account number|card number|routing number|cvv|recovery codes?|authorization code|bearer token";

pub static NAMED: LazyLock<Re> = LazyLock::new(|| Re::new(&format!(r"(?i)\b(?:{NAMES})\b"), ""));

pub static SENSITIVE_LINE: LazyLock<Re> = LazyLock::new(|| {
    Re::new(
        &format!(r"(?i)\b(?:{NAMES})\b|\b\d{{3}}-\d{{2}}-\d{{4}}\b|\b(?:sk-|AIza)[\w-]{{12,}}"),
        "",
    )
});

/// Card shapes only. A phone number followed by a time also has 13 digits, and is in every chat list.
pub static CARD: LazyLock<Re> = LazyLock::new(|| {
    Re::new(
        r"(?<!\d)(?:\d{4}([ -])\d{4}\1\d{4}\1\d{1,7}|3[47]\d\d[ -]\d{6}[ -]\d{5})(?!\d)",
        "",
    )
});

pub static LONG_NUMBER: LazyLock<Re> = LazyLock::new(|| Re::new(r"(?<!\d)\d{13,19}(?!\d)", ""));

/// What a field is called that only the person fills in: sign-in, codes, cards, bank. English, German, French, Spanish,
/// written without accents, see `bare`. The same list decides what may be typed and what may be told to a model.
pub static THEIRS: LazyLock<Re> = LazyLock::new(|| {
    Re::new(
        r"\bpass ?(?:words?|phrases?|codes?|keys?)\b|passwor[dt]|kennwort|\bmots? de passe\b|\bcontrasenas?\b|\bclave\b|\b(?:pin|otp|totp|[2m]fa|one ?time|einmal\w*|(?:(?:sms|push|chip|photo|m|i) ?)?tan)\b(?! tan\b)|\b(?:verification|security|authenticat\w+|auth|log ?in|sign ?in|access|confirmation|recovery|backup|activation|sms|reset|unlock|secret|private|api|two factor|2 step|two step|bearer|refresh) (?:codes?|keys?|tokens?|phrases?|pin)\b|\b(?:\d|four|six|eight)[ -]?digit (?:code|number)|\bdigit \d|\b(?:enter|type) (?:the |your )*code\b|^\W*(?:your|the) code\b|^\W*code\W*(?:required|pflichtfeld)?\W*$|(?:sicherheits|bestatigungs|verifizierungs|anmelde|zugangs|aktivierungs|freischalt|wiederherstellungs|bestatigungs) ?(?:code|schlussel|pin)|pruf(?:ziffer|nummer|code)|\bcode (?:de |d.|du )?(?:verification|securite|confirmation|validation|acces|secret|recuperation|activation|sms|authentification|a (?:\d|quatre|six) chiffres)|cryptogramme|\bcodigo (?:de |por )?(?:verificacion|seguridad|confirmacion|acceso|activacion|recuperacion|sms|autenticacion|\d digitos)|^\W*codigo\W*$|\b(?:security|secret) (?:question|answer)|maiden name|(?:sicherheits|geheim)\w* ?(?:frage|antwort)|\b(?:question|reponse) (?:de securite|secrete)|\b(?:pregunta|respuesta) (?:de seguridad|secreta)|\bcard ?(?:number|holder|no\b)|\b(?:credit|debit) card|\bname on (?:the )?card|\b(?:cvv|cvc)2?\b|\bcsc\b|\bexpiry|\bexpiration (?:date|month|year)|\bvalid thru|\bmm ?/ ?(?:yy|jj|aa)|kartennummer|karteninhaber|name auf der karte|ablaufdatum|gultig bis|\bnumero de (?:la |votre |su )?(?:carte|tarjeta|compte|cuenta)|\b(?:titulaire|nom|titular|nombre) (?:de|sur|en) (?:la )?(?:carte|tarjeta)|\bdate d.expiration|\bfecha de (?:caducidad|vencimiento|expiracion)|\biban\b|\bbic\b|\bswift code|\baccount (?:number|no\b)|\brouting\b|\bsort code|kontonummer|bankleitzahl|\bssn\b|\bsocial security|\bseed phrase",
        "",
    )
});

pub static PLAIN: LazyLock<Re> = LazyLock::new(|| {
    Re::new(
        r"\b(?:post(?:al)?|zip|country|area|discount|promo\w*|coupon|voucher|product|item|error|source|qr|bar|colou?r|dial\w*|dress|project|course|airport|language|currency|tax|short|invite|invitation|referral|class|room|meeting|status) ?codes?\b|\bcod(?:e|igo) (?:postal|promo\w*)",
        "",
    )
});

/// A code beside words that speak of one. Times, prices and plain years are none.
pub static SPEAKS: LazyLock<Re> = LazyLock::new(|| {
    Re::new(
        r"\b(?:\w*codes?|codigos?|verif\w+|recovery|otp|pins?|tan|[2m]fa|two[- ]factor|authenticat\w+|authentif\w+|autentic\w+|einmal\w+|clave)\b",
        "",
    )
});

pub static SHAPES: LazyLock<Re> = LazyLock::new(|| {
    Re::new(
        r"(?<![\w:.,/#+$€£-])(?:\d{3,4}[ -]\d{3,4}|\d{4,8}|[A-Z]{1,3}-\d{4,8}|(?=[A-Z-]*\d)[A-Z\d]{3,8}(?:-[A-Z\d]{3,8})+|(?=[a-z-]*\d)[a-z\d]{4,8}(?:-[a-z\d]{4,8})+|(?=[A-Z]*\d)(?=\d*[A-Z])[A-Z\d]{5,64}|(?:[a-z2-7]{4} ){3,}[a-z2-7]{4})(?![\w%€]|[:.,/-]\d)",
        "",
    )
});

pub static YEAR: LazyLock<Re> = LazyLock::new(|| Re::new(r"(?:19|20)\d\d", ""));

pub static TOLD: LazyLock<Re> = LazyLock::new(|| {
    Re::new(
        r#"(?i)(\b(?:password|passphrase|passcode|passwort|kennwort|mot de passe|contrase[nñ]a|pin)\s*(?:[:=]\s*(?=\S)|\b(?:is|ist|lautet|est|es)\b\s*(?!(?:not|too|the|a|an|in|required|needed|missing|wrong|incorrect|invalid|correct|weak|strong|very|case|nicht|falsch|zu|incorrecta?|trop|obligat\w+)\b)))((?<=[:=])[^#\"|•]+|(?<=[:=] )[^#\"|•]+|(?!#\d+(?:\s|$))[^\s•]+)"#,
        "",
    )
});

pub const HIDDEN: &str = "••••";

pub const BESIDE: &[&str] = &[
    "AXStaticText",
    "AXTextField",
    "AXTextArea",
    "AXComboBox",
    "AXCell",
    "AXGroup",
];

/// The programs that the words of an approved request name.
pub fn named_apps(text: &str) -> Vec<String> {
    let words = format!(" {} ", re!("[^a-z0-9.+ ]").sub(" ", &text.low()));
    let there = |name: &str| words.contains(&format!(" {name} "));
    let mut apps: Vec<String> = launcher::APPS
        .iter()
        .filter(|(name, _)| there(name))
        .map(|(_, app)| app[1].to_owned())
        .collect();
    if launcher::SITES.iter().any(|(name, _)| there(name))
        || re!(r"https?://|\.(?:com|org|net)\b", "i").has(text)
        || re!(r"\b(?:website|web page|tab)\b").has(&words)
    {
        apps.push("msedge.exe".into());
    }
    apps.extend(
        ["claude", "chatgpt"]
            .iter()
            .filter(|name| there(name))
            .map(|name| format!("{name}.exe")),
    );
    if apps.iter().any(|app| app == "calculatorapp.exe") {
        apps.push("applicationframehost.exe".into());
    }
    apps.sort();
    apps.dedup();
    apps
}

/// A credential, or a label that usually stands beside one.
pub fn secret(text: &str) -> bool {
    SENSITIVE_LINE.has(text) || LONG_NUMBER.has(text) || CARD.iter(text).any(|m| luhn(&m[0]))
}

/// Whether a secret itself stands here, and not only the word for one: “Forgot password?”, “Card number” and “New API
/// key” tell nothing.
pub fn tells(text: &str) -> bool {
    if !secret(text) {
        return false;
    }
    let rest = NAMED.sub(" ", text);
    rest == text
        || secret(&rest)
        || valued(&rest)
        || TOLD.has(text)
        || re!(r"(?i)\bcvv\b\W{0,3}\d{3,4}\b").has(text)
}

fn told_hidden(text: &str) -> String {
    TOLD.sub_with(text, 0, |m| format!("{}{HIDDEN}", &m[1]))
}

/// The same words without the secret that they tell.
pub fn veiled(text: &str) -> String {
    if !tells(text) {
        return text.into();
    }
    let shown = VALUE.sub(
        HIDDEN,
        &LONG_NUMBER.sub(HIDDEN, &CARD.sub(HIDDEN, &told_hidden(text))),
    );
    if !tells(&shown) {
        return shown;
    }
    match NAMED.search(text) {
        Some(first) => format!("{} {HIDDEN}", &text[..first.end()]),
        None => HIDDEN.into(),
    }
}

/// Small letters without accents, words apart: "Contraseña" and "one_time-code" as the lists above know them.
pub fn bare(text: &str) -> String {
    let text: String = normal::nfkd(text)
        .chars()
        .filter(|c| !combining(*c))
        .collect();
    re!(r"[_\-‐-―]+").sub(" ", &text.low()).squash()
}

/// Whether only the person may fill in a field of this name. Its content is told to nobody.
pub fn theirs(name: &str) -> bool {
    THEIRS.has(&PLAIN.sub(" ", &bare(name)))
}

/// Whether a line speaks of a code or a password.
pub fn speaks(line: &str) -> bool {
    SPEAKS.has(&PLAIN.sub(" ", &bare(line)))
}

/// A line without the code or password that it tells. `near`: the lines around it speak of one.
pub fn masked(line: &str, near: bool) -> String {
    if !near && !speaks(line) {
        return told_hidden(line);
    }
    let covered = SHAPES.sub_with(line, 0, |m| {
        let year = YEAR.is(&m[0])
            && !re!(r"(?i)(?:code|pin|otp|tan)\W{0,3}(?:is |ist |est |es )?$").has(m.before());
        let words = m[0].contains(' ') && !re!(r"\d").has(&m[0]);
        if year || words {
            m[0].to_owned()
        } else {
            HIDDEN.to_owned()
        }
    });
    told_hidden(&covered)
}

/// Lines of a screen or text with codes masked. One that stands alone counts when a line close to it speaks of a code.
pub fn without_codes(lines: &[String]) -> Vec<String> {
    static ALONE: LazyLock<Re> = LazyLock::new(|| {
        Re::new(
            &format!(
                r"\W*(?:(?:text|item|button|group|column|link|field|document|option)\s+)?(?:{})\W*(?:#\d+.*)?",
                SHAPES.pattern()
            ),
            "",
        )
    });
    let talk: Vec<bool> = lines.iter().map(|line| speaks(line)).collect();
    lines
        .iter()
        .enumerate()
        .map(|(n, line)| {
            let near = talk[n.saturating_sub(3)..(n + 3).min(talk.len())].contains(&true);
            masked(line, near && ALONE.is(line))
        })
        .collect()
}

/// Something on the screen, as the covers need to know it.
#[derive(Clone, Debug, Default)]
pub struct Shown {
    pub title: String,
    pub rect: Option<Rect>,
    pub role: String,
    pub locked: bool,
    /// The name of a field, when `title` is what stands in it.
    pub name: Option<String>,
}

const FIELDS: [&str; 4] = ["AXTextField", "AXTextArea", "AXComboBox", "AXIncrementor"];

/// Rectangles to cover in a picture beside those of `hidden`: codes, and fields that only the person fills in.
pub fn codes(entries: &[Shown]) -> Vec<Rect> {
    let said: Vec<String> = entries.iter().map(|e| e.title.clone()).collect();
    let safe = without_codes(&said);
    entries
        .iter()
        .enumerate()
        .filter(|(n, e)| {
            safe[*n] != said[*n]
                || FIELDS.contains(&e.role.as_str())
                    && (e.locked || theirs(e.name.as_ref().unwrap_or(&e.title)))
        })
        .filter_map(|(_, e)| e.rect)
        .collect()
}

/// Screen rectangles to cover before sharing. None marks a secret whose place is unknown. `words`: also what is only the
/// word for a secret, such as “Forgot password?”. What can be the secret beside such a word is covered in any case.
pub fn hidden(entries: &[Shown], words: bool) -> Vec<Option<Rect>> {
    let mut covers = vec![];
    for (n, entry) in entries.iter().enumerate() {
        let title = &entry.title;
        if !secret(title) {
            continue;
        }
        if words || tells(title) {
            covers.push(entry.rect);
        } else if !["AXStaticText", "AXCell", "AXGroup"].contains(&entry.role.as_str()) {
            continue; // a button or a field: what stands beside it has nothing to do with it
        }
        let Some([x, y, w, h]) = entry
            .rect
            .filter(|_| title.size() <= 40 && title.words().len() <= 4)
        else {
            continue;
        };
        // "API key" is only a label. The value is the text or field to its right, or just below it.
        for (k, other) in entries.iter().enumerate() {
            let Some([ox, oy, ow, oh]) = other
                .rect
                .filter(|_| k != n && BESIDE.contains(&other.role.as_str()))
            else {
                continue;
            };
            let right = 0 <= ox - x && ox - x <= w + 500 && oy < y + h && y < oy + oh;
            let below =
                0 <= oy - y && f64::from(oy - y) <= 2.5 * f64::from(h) && ox < x + w && x < ox + ow;
            let said = &other.title;
            if (right || below)
                && i64::from(ow) * i64::from(oh) <= 40 * (i64::from(w) * i64::from(h)).max(1)
                && (words
                    || !(secret(said) && !tells(said)) && (said.words().len() <= 4 || valued(said)))
            {
                covers.push(other.rect);
            }
        }
    }
    covers
}

/// Drops only the part of a line that holds a secret, so one control does not hide the others.
pub fn safe_context(text: &str) -> String {
    let clean = |line: &str| -> String {
        // The name of a password field and whether it is empty, never what is in it
        if !tells(line)
            || re!(r"password field .{0,110}#\d+(?: \[[^\]]*\])?(?: \([a-z, ]+\))?").is(line)
        {
            return line.into();
        }
        let parts: Vec<&str> = line.split(" | ").collect();
        let kept: Vec<&str> = parts.iter().copied().filter(|part| !tells(part)).collect();
        // A secret that shows only when the parts are joined: drop the whole line.
        if kept.len() < parts.len() && !kept.is_empty() {
            kept.join(" | ")
        } else {
            "[sensitive observation omitted]".into()
        }
    };
    let lines: Vec<String> = text.splitlines().into_iter().map(clean).collect();
    without_codes(&lines).join("\n").head(24000).into()
}
