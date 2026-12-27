//! What the model is shown and what it may answer when a task is carried out inside apps.
//!
//! Windows knows the name, kind and state of everything on screen. The model gets that list as text and answers with all
//! the actions that are possible there, so most tasks need one or two short answers.
//!
//! The model is tuned to these texts, and the provider's cache depends on them: what was sent before in the same order
//! costs a fiftieth. So nothing here is changed for its looks.

use std::{collections::HashMap, sync::LazyLock};

use serde::{Deserialize, Serialize};
use xenode_mind::{
    mind::keys as shortcut,
    names::{alike, joined, norm, sound, sounds_like},
    privacy::{self, HIDDEN, Shown, safe_context, tells, theirs, veiled},
    rows::{
        BUTTON, CELL, CHECK, COMBO, CUSTOM, DOC, EDIT, GROUP, HEAD, IMAGE, LINK, LIST, MENU,
        OPTION, ROW, Rect, Row, SLIDER, SPIN, SPLIT, TAB, TABLE, TEXT, TREE, inside, role,
    },
    tongues,
    window::Area,
};
use xenode_py::{Kind, Re, Str, difflib, number::round, re, re::escape, unique};

/// What helps in one app only. It is told when that app is in front.
pub const TIPS: &[(&str, &str)] = &[
    (
        "terminal",
        r#"Commands are typed here: "type: COMMAND", then "press enter" runs it. “command line” in the list shows the last lines of what came out, so no picture is needed. "wait" waits until a command is finished. Read what it says before you write done: an error is no success, and what it asks you answer the same way."#,
    ),
    (
        "explorer.exe",
        r#"New folder: "press ctrl+shift+n", "type: NAME", "press enter". Rename: click the file, "press f2", "type: NAME", "press enter"."#,
    ),
    (
        "calculator",
        r#"Never click digits. Write "type: 12+15*3" and "press enter", then read the result from the next list."#,
    ),
];

pub const BROWSERS: &[&str] = &["msedge.exe", "chrome.exe", "firefox.exe", "brave.exe"];

/// invisible signs around dates
pub static MARKS: LazyLock<Re> = LazyLock::new(|| Re::new(r"[\u200e\u200f\u202a-\u202e]", ""));

pub static SAYS: LazyLock<Re> = LazyLock::new(|| {
    Re::new(
        r"\b(?:error|fail\w*|wrong|invalid|required|cannot|can['’]t|could ?n['’]t|unable|denied|not (?:found|allowed|saved|sent|available)|please|must|success\w*|warning|expired)\b",
        "i",
    )
});

pub static CLOCK: LazyLock<Re> =
    LazyLock::new(|| Re::new(r"\d{1,2}[:.]\d\d(?:[:.]\d\d)?(?: ?[ap]\.?m\.?)?", "i"));

/// also “0:04 / 2:15” of a song or a film
pub static RUNS: LazyLock<Re> = LazyLock::new(|| {
    Re::new(
        &format!(
            r"-?{CLOCK}(?:\s*(?:/|of|\||–|-)\s*-?{CLOCK})?",
            CLOCK = CLOCK.pattern()
        ),
        "i",
    )
});

pub static WRITING: LazyLock<Re> = LazyLock::new(|| {
    Re::new(
        r"\b(?:message|reply|comment|chat|write|type|nachricht|antwort\w*|r[ée]pon\w+|mensaje|responder)\b",
        "i",
    )
});

pub static TOWARDS: LazyLock<Re> = LazyLock::new(|| {
    Re::new(
        r"(?:message|type|reply|write|chat|nachricht)\b.*?\b(?:to|with|an)\s+(.+)",
        "i",
    )
});

pub static ONLINE: LazyLock<Re> = LazyLock::new(|| {
    Re::new(
        "(?:online|offline|typing|last|active|away|busy|unread|muted|pinned|you|today|yesterday|now|am|pm|mon|tue|wed|thu|fri|sat|sun)(?:day|sday|nesday|rsday|urday)?",
        "i",
    )
});

pub const LINKING: &[&str] = &["from", "at", "in", "called", "named"];

pub static TO_WHOM: LazyLock<Re> = LazyLock::new(|| {
    Re::new(
        r"\b(?:chat|conversation|message|tell|text|write|call|send|reply|ask|inform|ping|let|share|forward|remind|answer|invite|thank)\b",
        "i",
    )
});

pub static MAILS: LazyLock<Re> =
    LazyLock::new(|| Re::new(r"\b(?:e-?)?mails?\s+(?:from|by|of|about)\b", "i"));

pub static NOTHING: LazyLock<Re> = LazyLock::new(|| {
    Re::new(
        r": (?:refused|not done|nothing\b|that did not|this is the end|it does not show|you had no)|not there any more|had come up$",
        "",
    )
});

pub static RECIPIENT: LazyLock<Re> = LazyLock::new(|| {
    Re::new(
        r"\b(?:[Tt]o|[Tt]ell|[Mm]essage|[Tt]ext|[Aa]sk|[Ii]nform|[Rr]emind|[Aa]nswer)\s+((?:[A-Z][\w'’-]*)(?:\s+[A-Z][\w'’-]*)*)",
        "",
    )
});

pub static NOBODY: LazyLock<Re> = LazyLock::new(|| {
    Re::new(
        r"(?:I|Chrome|Edge|Firefox|Google|YouTube|Microsoft|WhatsApp|Teams|Telegram|Signal|Slack|Discord|Messenger|Outlook|Gmail|Monday|Tuesday|Wednesday|Thursday|Friday|Saturday|Sunday)\b",
        "",
    )
});

pub const NTH: &[(&str, i64)] = &[
    ("first", 1),
    ("1st", 1),
    ("முதல்", 1),
    ("second", 2),
    ("2nd", 2),
    ("ரெண்டாவது", 2),
    ("இரண்டாவது", 2),
    ("third", 3),
    ("3rd", 3),
    ("மூணாவது", 3),
    ("மூன்றாவது", 3),
    ("fourth", 4),
    ("4th", 4),
    ("நாலாவது", 4),
    ("நான்காவது", 4),
    ("fifth", 5),
    ("5th", 5),
    ("அஞ்சாவது", 5),
    ("ஐந்தாவது", 5),
    ("sixth", 6),
    ("6th", 6),
    ("seventh", 7),
    ("7th", 7),
    ("eighth", 8),
    ("8th", 8),
];

pub static LINES: LazyLock<Re> = LazyLock::new(|| {
    Re::new(
        &format!(
            r"({})\s+(?:\S+\s+)?(?:chats?|charts?|groups?|messages?|mails?|e-?mails?|files?|folders?|items?|rows?|lines?|songs?|results?|entr(?:y|ies)|contacts?|conversations?)\b",
            keys(NTH).join("|")
        ),
        "i",
    )
});

/// Everyday words of a screen that the ear mixes up. Only a hint, and only when the word itself is nowhere to be seen
pub const SLIPS: &[(&str, &str)] = &[
    ("chart", "chat"),
    ("charts", "chats"),
    ("test", "tab"),
    ("tests", "tabs"),
    ("tap", "tab"),
    ("taps", "tabs"),
    ("roll", "scroll"),
    ("sheet", "chat"),
    ("pass", "pause"),
    ("cable", "table"),
    ("male", "mail"),
    ("whats up", "WhatsApp"),
    ("cloud", "Claude"),
    ("clouds", "Claude"),
];

pub static WISHES: LazyLock<Re> = LazyLock::new(|| {
    Re::new(
        r"\b(?:open|close|click|go|scroll|search|find|play|pause|type|write|send|reply|message|switch|press|copy|paste|delete|mute|volume|what|who|how|when|where|why|which|can you|could you|please|i want|i need|chat|tab|page|window)\b",
        "i",
    )
});

pub static SOUND_: LazyLock<Re> = LazyLock::new(|| {
    Re::new(
        r"\b(?:music|songs?|videos?|sound|volume|play\w*|paus\w*|pass|resume|continue|stop|next|previous|again|track|listen\w*|artist|singer|lyrics)\b|பாட்டு|பாட்ட|गाना|गाने|పాట|ಹಾಡು|പാട്ട്",
        "i",
    )
});

pub static SOUND: LazyLock<Re> = LazyLock::new(|| {
    Re::new(
        r"(?:volume\s*:?\s*(up|down|mute|unmute|\d{1,3})\s*%?|(mute|unmute))[.]?",
        "i",
    )
});

pub const N: &str = r"-?\d+(?:\.\d+)?";

pub static AT: LazyLock<String> = LazyLock::new(|| format!(r"\(?\s*({N})\s*,\s*({N})\s*\)?"));

pub const INKS: &str = "red|green|blue|yellow|orange|purple|pink|white|black|gr[ae]y|cyan|teal|brown|gold|silver|navy|lime|turquoise|violet|magenta|beige";

pub static WRITE: LazyLock<Re> = LazyLock::new(|| {
    Re::new(
        &format!(
            r"write(?:\s+(?!at\b)([\w-]{{1,40}}))?(?:\s+at\s+{AT})?\s*([^:]{{0,160}}?)\s*:\s*(.*)",
            AT = *AT
        ),
        "i",
    )
});

pub static DRAW: LazyLock<Re> = LazyLock::new(|| {
    Re::new(
        r"draw(?:\s+(?!(?:line|arrow|circle|box)\b)([\w-]{1,40}))?([^:]{0,120}?)\s+(line|arrow|circle|box|rectangle)\b\s*([^:]{0,160}?)\s*:\s*(.+)",
        "i",
    )
});

/// a control of the list, in place of X,Y
pub static ITS: LazyLock<Re> = LazyLock::new(|| Re::new(r"#(\d{1,4})\b", ""));

pub static MARKS_: LazyLock<Re> = LazyLock::new(|| {
    Re::new(
        r"draw(?:\s+(?!(?:line|arrow|circle|box|rectangle)\b)([\w-]{1,40}))?\s+(line|arrow|circle|box|rectangle)\b([^:#]*)(?:#(\d{1,4}))[^:]*",
        "i",
    )
});

pub static NEXT: LazyLock<Re> =
    LazyLock::new(|| Re::new(&format!(r"\s*(?:to\s+)?(?:at\s+)?{AT}", AT = *AT), "i"));

pub static FAST_: LazyLock<Re> = LazyLock::new(|| {
    Re::new(
        r"\s*fast(?:\s+(\d{1,3})(?:\s*s(?:ec(?:onds?)?)?)?)?\s*:\s*(.*)",
        "i",
    )
});

pub static AFTER: LazyLock<Re> = LazyLock::new(|| {
    Re::new(
        r"(?:done|ask|stuck|say|now|keep|note|wait|fast|more|none)\s*:|end[.;]?\s*$",
        "i",
    )
});

pub const FIELDS: &[i32] = &[EDIT, COMBO, SPIN, DOC];
pub const PRESS: &[i32] = &[
    BUTTON, SPLIT, CHECK, COMBO, EDIT, SPIN, LINK, ROW, TREE, CELL, MENU, OPTION, TAB, SLIDER,
];
/// Lines and characters of a list.
const MOST: usize = 170;
const LETTERS: usize = 9000;
/// The lines of a list, a table or a tree.
const LINES_OF: &[i32] = &[ROW, CELL, TREE, OPTION];

fn keys(table: &[(&'static str, i64)]) -> Vec<&'static str> {
    table.iter().map(|(key, _)| *key).collect()
}

/// What a kind of control is called in the list. None: it is not shown.
pub fn kind_name(kind: i32) -> Option<&'static str> {
    Some(match kind {
        BUTTON | SPLIT => "button",
        CHECK => "checkbox",
        COMBO => "dropdown",
        EDIT | SPIN => "field",
        DOC => "document",
        LINK => "link",
        IMAGE => "image",
        ROW | TREE | CELL | CUSTOM => "item",
        MENU => "menu item",
        OPTION => "option",
        SLIDER => "slider",
        TAB => "tab",
        TEXT => "text",
        GROUP => "group",
        LIST => "list",
        TABLE => "table",
        HEAD => "column",
        _ => return None,
    })
}

// ---- the list

/// What an app calls a button that shows no name: its hint, or the name in its code. "CloseButton" is better than nothing.
fn called_by(e: &Row) -> String {
    let hint = e.help.squash();
    if !hint.is_empty() {
        return hint.head(80).into();
    }
    let words = re!(r"(?<=[a-z])(?=[A-Z])|[_.-]+").sub(" ", &e.id);
    let words = words.words();
    let plain =
        !words.is_empty() && words.len() <= 5 && words.iter().all(|w| re!("[A-Za-z]{2,20}").is(w));
    if plain {
        words.join(" ")
    } else {
        String::new()
    }
}

/// The controls worth showing to the model, in reading order. `area` is the window. Of a browser only the page and its
/// tabs, unless `whole`.
pub fn shortlist(entries: &[Row], area: Area, browser: bool, whole: bool) -> Vec<Row> {
    let area: Rect = [area[0], area[1], area[2] - area[0], area[3] - area[1]];
    let size = |rect: Rect| i64::from(rect[2]) * i64::from(rect[3]);
    let mut page: Option<Rect> = None;
    for e in entries.iter().filter(|e| browser && e.kind == DOC) {
        if page.is_none_or(|best| size(e.rect) > size(best)) {
            page = Some(e.rect);
        }
    }
    let mut rows: Vec<Row> = vec![];
    for e in entries {
        let (kind, rect) = (e.kind, e.rect);
        let mut name = e.title.squash();
        if kind_name(kind).is_none() || !inside(rect, area) || browser && kind == DOC {
            continue;
        }
        if page.is_some_and(|page| !whole && kind != TAB && !inside(rect, page)) {
            continue; // the browser's own buttons
        }
        if kind == TAB {
            name = re!(r" - (?:Memory usage - .*|Sleeping.*|Part of group .*)$").sub("", &name);
        }
        if name.is_empty() && PRESS.contains(&kind) && !FIELDS.contains(&kind) {
            name = called_by(e);
        }
        if name.is_empty() && !FIELDS.contains(&kind) {
            continue;
        }
        let near = rows.len().saturating_sub(14);
        if kind == EDIT
            && e.readonly
            && !browser
            && let Some(line) = rows[near..]
                .iter_mut()
                .rev()
                .find(|r| r.is(&[ROW, CELL, TREE]) && inside(rect, r.rect))
        {
            // The columns of a list: they say something about their line and nothing can be typed there.
            let value = if private(e) {
                String::new()
            } else {
                MARKS.sub("", e.value()).bare().to_owned()
            };
            let more = line.more.get_or_insert_default();
            if !value.is_empty() && !line.title.contains(&value) && !more.contains(&value) {
                more.push(value.head(60).into());
            }
            continue;
        }
        let mut e = e.clone();
        // A line of a page may be called like the button in it. When something else is in it too, the line is not what is meant.
        // The name of a chat is often a link in its line. There the line stays: it says whether it is the open one.
        if e.is(&[BUTTON, MENU]) {
            let last = &rows[near..];
            let line = last.iter().find(|r| {
                r.is(&[ROW, CELL])
                    && r.title == name
                    && inside(rect, r.rect)
                    && last
                        .iter()
                        .any(|o| !std::ptr::eq(o, *r) && o.title != name && inside(o.rect, r.rect))
            });
            if let Some(line) = line.cloned() {
                if let Some(at) = rows.iter().position(|r| *r == line) {
                    rows.remove(at);
                }
                if called(&name, "").len() > 1 {
                    e.line = true;
                    e.selected |= line.selected;
                }
            }
        }
        // A row reads out everything in it, and a button its own label.
        if !FIELDS.contains(&kind) {
            let small = name.casefold();
            let near = rows.len().saturating_sub(14);
            let mut there = false;
            for r in &mut rows[near..] {
                let title = r.title.casefold();
                if !(title.contains(&small)
                    && inside(rect, r.rect)
                    && (kind == TEXT || title == small))
                {
                    continue;
                }
                there = true;
                if kind == TEXT
                    && r.kind != TEXT
                    && r.head.is_none()
                    && r.title.starts_with(&format!("{name} "))
                {
                    r.head = Some(name.clone()); // the first text in it: the name of the person or thing
                }
            }
            if there {
                continue;
            }
        }
        e.title = name;
        e.above = Some(rows.last().map_or(String::new(), |r| r.title.clone()));
        e.more = Some(vec![]);
        rows.push(e);
    }
    let mut counted: HashMap<(i32, String), usize> = HashMap::new();
    for r in &rows {
        *counted.entry((r.kind, r.title.clone())).or_default() += 1;
    }
    for n in 0..rows.len() {
        let r = &rows[n];
        if PRESS.contains(&r.kind)
            && !FIELDS.contains(&r.kind)
            && !r.title.is_empty()
            && counted[&(r.kind, r.title.clone())] > 1
        {
            let near = beside(n, &rows);
            if !near.is_empty() {
                rows[n].above = Some(near.clone());
                rows[n].beside = Some(near);
            }
        }
    }
    if rows.len() > MOST {
        let left = rows.len() - MOST;
        let (mut some, others): (Vec<Row>, Vec<Row>) =
            rows.into_iter().partition(|r| PRESS.contains(&r.kind));
        let room = MOST.saturating_sub(some.len());
        some.extend(others.into_iter().take(room));
        some.truncate(MOST);
        some.sort_by_key(|r| (r.rect[1].div_euclid(8), r.rect[0]));
        if let Some(last) = some.last_mut() {
            last.left = left;
        }
        rows = some;
    }
    rows
}

/// A window's controls after those of a menu or small window that lies on top of it.
pub fn together(rows: Vec<Row>, above: &[Row]) -> Vec<Row> {
    let there = |a: &Row, b: &Row| a.title == b.title && a.kind == b.kind && a.rect == b.rect;
    let mut out: Vec<Row> = above
        .iter()
        .filter(|r| !rows.iter().any(|o| there(o, r)))
        .map(|r| Row {
            top: true,
            ..r.clone()
        })
        .collect();
    out.extend(rows);
    out
}

/// Whether only the person may fill in this field. One without a name is known by its hint, its name in the code, or the
/// label before it.
pub fn private(row: &Row) -> bool {
    if !row.title.is_empty() {
        return theirs(&row.title);
    }
    [&row.help, &row.id, row.above()]
        .into_iter()
        .any(|text| theirs(&re!(r"(?<=[a-z])(?=[A-Z])").sub(" ", text)))
}

/// Every control, but no secret: `shown` is what may be told of a name that tells one, or that stands beside the word
/// "password". Of a field that only the person fills in, and of every field on a page with a password field, it says no
/// more than whether something is in it.
pub fn public(rows: &[Row]) -> Vec<Row> {
    let entries: Vec<Shown> = rows
        .iter()
        .filter(|r| !r.sealed)
        .map(|r| {
            let mut parts = vec![r.title.as_str(), r.value()];
            parts.extend(r.more.iter().flatten().map(String::as_str));
            Shown {
                title: parts.join(" ").bare().into(),
                rect: Some(r.rect),
                role: role(r.kind).unwrap_or("AXGroup").into(),
                ..Shown::default()
            }
        })
        .collect();
    let covers = privacy::hidden(&entries, false);
    let safe = |r: &Row| {
        let mut r = r.clone();
        if r.sealed {
            return r;
        }
        let covered = covers.contains(&Some(r.rect));
        let field = FIELDS.contains(&r.kind);
        if covered && (tells(&r.title) || !field) {
            r.shown = Some(if tells(&r.title) {
                veiled(&r.title)
            } else if r.title.is_empty() {
                String::new()
            } else {
                HIDDEN.into()
            });
            r.more = Some(vec![]);
        }
        if !r.above().is_empty() && tells(r.above()) {
            r.above = Some(veiled(r.above()));
        }
        if !field {
            return r;
        }
        // a long text with a password somewhere in it
        if covered && r.kind == DOC && !(r.locked || private(&r)) {
            let lines: Vec<String> = r.value().splitlines().into_iter().map(veiled).collect();
            r.value = Some(lines.join("\n"));
            return r;
        }
        if covered || r.locked || private(&r) {
            r.filled = Some(!r.value().is_empty());
            r.value = Some(String::new());
        }
        r
    };
    rows.iter().map(safe).collect()
}

/// One line for each control: its kind, name, number, content and state.
pub fn written(rows: &[Row]) -> String {
    let mut twins: HashMap<(i32, &str), usize> = HashMap::new();
    for r in rows.iter().filter(|r| !r.title.is_empty()) {
        *twins.entry((r.kind, &r.title)).or_default() += 1;
    }
    let mut left: usize = rows.iter().map(|r| r.left).sum(); // what is not in the list
    let (mut lines, mut size) = (vec![], 0);
    for (n, r) in rows.iter().enumerate() {
        let kind = r.kind;
        let title = match (&r.shown, r.head()) {
            (Some(shown), _) => shown.clone(),
            (None, "") => r.title.clone(),
            (None, head) => format!("{head} |{}", r.title.tail(head.size() as isize)),
        };
        let most = if kind == TEXT { 300 } else { 100 };
        let mut line = if r.sealed {
            "password field"
        } else {
            kind_name(kind).unwrap_or("item")
        }
        .to_owned();
        if title.is_empty() {
            line += " without a name";
        } else {
            line += &format!(
                " {}{}",
                title.head(most),
                if title.size() > most as usize {
                    "…"
                } else {
                    ""
                }
            );
        }
        line += &format!(" #{}", n + 1);
        if let Some(more) = r.more.as_ref().filter(|more| !more.is_empty()) {
            line += &format!(" [{}]", more.join(", "));
        } else if twins.get(&(kind, r.title.as_str())).is_some_and(|n| *n > 1)
            && !r.above().is_empty()
        {
            let how = if r.beside.as_ref().is_some_and(|b| !b.is_empty()) {
                "beside"
            } else {
                "after"
            };
            line += &format!(" [{how} \"{}\"]", r.above().head(40));
        }
        let field = FIELDS.contains(&kind);
        if field {
            let value: Vec<String> = r
                .value()
                .bare()
                .splitlines()
                .into_iter()
                .map(|part| part.squash())
                .collect();
            let (value, room) = (value.join("\\n"), if kind == DOC { 900 } else { 120 });
            if !value.is_empty() {
                line += &format!(
                    " = \"{}{}\"",
                    value.head(room),
                    if value.size() > room as usize {
                        "…"
                    } else {
                        ""
                    }
                );
            }
        }
        let mut states: Vec<&str> = vec![];
        if kind == CHECK || r.togglable {
            match r.toggle {
                Some(0) => states.push("off"),
                Some(1) => states.push("on"),
                _ => {}
            }
        } else if r.selected {
            states.push("selected");
        }
        match r.filled {
            Some(true) => states.push("filled"),
            Some(false) => states.push("empty"),
            None => {}
        }
        for (on, state) in [
            (r.expanded == Some(1), "open"),
            (r.focused && field, "cursor here"),
            (!r.enabled, "disabled"),
            (r.top, "on top"),
            (r.small, "in the small window"),
        ] {
            if on {
                states.push(state);
            }
        }
        if !states.is_empty() {
            line += &format!(" ({})", states.join(", "));
        }
        size += line.size() + 1;
        if size > LETTERS && !PRESS.contains(&kind) {
            left += 1;
            continue;
        }
        lines.push(line);
    }
    if left > 0 {
        lines.push(format!(
            "({left} more lines are not in this list. read has the whole text)"
        ));
    }
    lines.join("\n")
}

/// What a control holds or how it is set, for telling what has changed.
fn state(r: &Row) -> String {
    if r.console {
        let lines: Vec<&str> = r
            .value()
            .splitlines()
            .into_iter()
            .filter(|line| !line.bare().is_empty())
            .collect();
        return format!("ends with “{}”", lines.join(" ⏎ ").tail(-110));
    }
    if let Some(filled) = r.filled {
        return if filled { "filled" } else { "empty" }.into();
    }
    if !r.value().is_empty() {
        return format!("= \"{}\"", r.value().head(40));
    }
    if r.togglable {
        return match r.toggle {
            Some(0) => "off",
            Some(1) => "on",
            _ => "",
        }
        .into();
    }
    if r.selected {
        "selected".into()
    } else {
        String::new()
    }
}

type Named = (&'static str, String);

/// What is different on the screen, in a few words. "" when nothing is.
pub fn news(old: &[Row], new: &[Row]) -> String {
    let all = |rows: &[Row]| {
        let mut out: Vec<(Named, String)> = vec![];
        let mut places: HashMap<Named, usize> = HashMap::new();
        for r in rows.iter().filter(|r| !r.title.is_empty()) {
            let name = r
                .shown
                .as_ref()
                .filter(|s| !s.is_empty())
                .unwrap_or(&r.title);
            let key = (kind_name(r.kind).unwrap_or("item"), name.clone());
            match places.get(&key) {
                Some(&at) => out[at].1 = state(r),
                None => {
                    places.insert(key.clone(), out.len());
                    out.push((key, state(r)));
                }
            }
        }
        (out, places)
    };
    let ((was, was_at), (now, now_at)) = (all(old), all(new));
    let mut came: Vec<&Named> = now
        .iter()
        .map(|(k, _)| k)
        .filter(|k| !was_at.contains_key(k))
        .collect();
    let gone: Vec<&Named> = was
        .iter()
        .map(|(k, _)| k)
        .filter(|k| !now_at.contains_key(k))
        .collect();
    if gone.len() as f64 > was.len() as f64 * 0.6 && gone.len() > 3 {
        return "another page or view is there now".into();
    }
    // messages first, and what they say about an error before all
    came.sort_by_key(|k| (!(k.0 == "text" && SAYS.has(&k.1)), k.0 != "text"));
    let changed = now.iter().filter_map(|(k, state)| {
        let before = &was[*was_at.get(k)?].1;
        (before != state).then(|| {
            format!(
                "{} {}",
                k.1.head(40),
                if state.is_empty() {
                    format!("not {before}")
                } else {
                    state.clone()
                }
            )
        })
    });
    let parts: [(&str, Vec<String>); 3] = [
        (
            "new: ",
            came.iter()
                .map(|(kind, title)| format!("{kind} \"{}\"", title.head(70)))
                .collect(),
        ),
        (
            "gone: ",
            gone.iter()
                .map(|(kind, title)| format!("{kind} \"{}\"", title.head(40)))
                .collect(),
        ),
        ("now: ", changed.collect()),
    ];
    let told = |(head, some): &(&str, Vec<String>)| {
        let more = if some.len() > 4 {
            format!(" and {} more", some.len() - 4)
        } else {
            String::new()
        };
        format!("{head}{}{more}", some[..some.len().min(4)].join(", "))
    };
    parts
        .iter()
        .filter(|(_, some)| !some.is_empty())
        .map(told)
        .collect::<Vec<_>>()
        .join("; ")
}

/// Whether this text is a clock, or how far a song is.
pub fn runs(row: &Row) -> bool {
    row.kind == TEXT && RUNS.is(row.title.bare())
}

/// The list without what goes on by itself: clocks, and beside one the slider that shows how far a song is.
pub fn unclocked(rows: &[Row]) -> Vec<Row> {
    let ticks = rows.iter().any(runs);
    rows.iter()
        .map(|r| {
            let mut r = r.clone();
            if runs(&r) {
                r.title = "clock".into();
            } else if ticks && r.kind == SLIDER {
                r.value = Some(String::new());
            }
            r
        })
        .collect()
}

/// Whether nothing differs but a clock that went on. It says nothing about what a click did.
pub fn only_a_clock(old: &[Row], new: &[Row]) -> bool {
    let clocks = |rows: &[Row]| -> Vec<(String, [i32; 2])> {
        rows.iter()
            .filter(|r| runs(r))
            .map(|r| (r.title.clone(), [r.rect[0], r.rect[1]]))
            .collect()
    };
    let (was, now) = (clocks(old), clocks(new));
    let moved = was.len() != now.len() || was.iter().zip(&now).any(|(a, b)| a.1 != b.1);
    let ticked = was.iter().zip(&now).filter(|(a, b)| a != b).count();
    if moved || !(1..=2).contains(&ticked) {
        return false; // a calendar that was scrolled has many
    }
    let rest = |rows: &[Row]| -> Vec<_> {
        unclocked(rows)
            .into_iter()
            .map(|r| {
                (
                    r.kind,
                    (!runs(&r)).then_some(r.rect),
                    r.title,
                    r.value,
                    r.selected,
                    r.toggle,
                    r.expanded,
                )
            })
            .collect()
    };
    rest(old) == rest(new)
}

/// What a number of the claim has become: “59 dollars” went and “159 dollars” came with the click. `saw`: the lines of news().
pub fn overtaken(claim: &str, saw: &[String], rows: &[Row]) -> String {
    let numbers = re!(r"\d+(?:[.,]\d+)*");
    let said = numbers.all(claim);
    let plain = |text: &str| numbers.sub("#", text);
    for line in saw {
        let (came, _, gone) = line.partition("; gone: ");
        let quoted = |part: &str| -> Vec<String> {
            re!(r#""([^"]+)""#)
                .all(part)
                .into_iter()
                .map(Into::into)
                .collect()
        };
        let (came, gone) = (quoted(came), quoted(gone.partition("; now: ").0));
        for old in &gone {
            for new in &came {
                let (a, b) = (plain(old), plain(new));
                if CLOCK.is(new)
                    || a.head(36) != b.head(a.size() as isize).head(36)
                    || !rows.iter().any(|r| r.title.starts_with(new.head(60)))
                {
                    continue;
                }
                if numbers
                    .all(old)
                    .iter()
                    .zip(numbers.all(new))
                    .any(|(a, b)| *a != b && said.contains(a) && !said.contains(&b))
                {
                    return format!("\"{old}\" has become \"{new}\"");
                }
            }
        }
    }
    String::new()
}

// ---- who gets a message

/// The words of a name at the start of a title: "Asha Rao Work 9:58 PM the slides" is Asha Rao Work. `head`: the name, when
/// the app tells it.
pub fn called(title: &str, head: &str) -> Vec<String> {
    let bare = |word: &str| word.strip(".,:;()·|").to_owned();
    if !head.is_empty() && head.words().len() < 7 {
        return head
            .words()
            .into_iter()
            .map(bare)
            .filter(|word| !word.is_empty())
            .collect();
    }
    let mut name = vec![];
    for word in title.words().into_iter().take(6) {
        let plain = word.strip(".,:;()·|-–");
        let Some(first) = plain.first() else { break };
        if !first.is_alpha() || first.is_lower() || ONLINE.is(plain) {
            break;
        }
        name.push(plain.to_owned());
        if word.ends_with([',', ':', ';', ')', '|']) {
            break;
        }
    }
    name
}

fn name_of(r: &Row) -> Vec<String> {
    called(&r.title, r.head())
}

/// It is a line of a list, or stands for one.
fn is_line(r: &Row) -> bool {
    r.is(LINES_OF) || r.line
}

fn heard<'a>(words: impl IntoIterator<Item = &'a str>) -> Vec<String> {
    words
        .into_iter()
        .flat_map(|word| {
            norm(word)
                .words()
                .into_iter()
                .map(sound)
                .collect::<Vec<_>>()
        })
        .collect()
}

fn strs(words: &[String]) -> impl Iterator<Item = &str> {
    words.iter().map(String::as_str)
}

fn unquoted(text: &str) -> String {
    re!(r#""[^"]*"|“[^”]*”"#).sub(" ", text)
}

fn begins_at(words: &[String], part: &[String]) -> bool {
    part.is_empty() || words.windows(part.len()).any(|w| w == part)
}

/// (how sure, whose chat is open, who is meant). "same": they fit. "other": a longer or shorter name that the task means is
/// in the list. "near": the open name goes on after what the task says. "": the open chat does not say a name of the task.
pub fn addressed(task: &str, rows: &[Row], field: Option<&Row>) -> (&'static str, String, String) {
    let (first, _, own) = task.partition("\nIn the user's own words");
    let texts = [heard([unquoted(first).as_str()]), heard([own])];
    let outside = unquoted(task);
    // How many words of this name the task says, from the first one on.
    let said = |name: &[String]| -> usize {
        let want = heard(strs(name));
        if want.len() > 1
            && outside
                .words()
                .iter()
                .any(|word| joined(word, &name.join(" "), false) >= 0.86)
        {
            return 2; // heard as one word
        }
        for words in &texts {
            for size in (1..=want.len()).rev() {
                let single = || {
                    let letter = name[0]
                        .first()
                        .map_or(String::new(), |c| escape(&c.to_string()));
                    name[0].size() > 2 && Re::of(&format!(r"(?<!^)\b{letter}"), "").has(first)
                };
                if begins_at(words, &want[..size]) && (size > 1 || single()) {
                    return size;
                }
            }
        }
        0
    };
    let people: Vec<(usize, usize, Vec<String>)> = rows
        .iter()
        .filter(|r| is_line(r))
        .map(name_of)
        .filter(|name| !name.is_empty())
        .map(|name| (said(&name), name.len(), name))
        .collect();
    let mut top: Vec<Vec<String>> = vec![];
    if let Some(field) = field {
        if let Some(towards) = TOWARDS.search(&field.title) {
            top.push(called(&towards[1], ""));
        }
        let [x, y, w, _] = field.rect;
        static AND_MORE: LazyLock<Re> =
            LazyLock::new(|| Re::new(&format!(r",\s*(?!{})[A-Z]", ONLINE.pattern()), ""));
        let mut above: Vec<&Row> = rows.iter().collect();
        above.sort_by_key(|r| r.rect[1]);
        let above = above.into_iter().filter(|r| {
            let middle = r.rect[0] + r.rect[2].div_euclid(2);
            !r.is(LINES_OF)
                && !r.is(FIELDS)
                && !r.is(&[TAB, LIST, TABLE])
                && !r.title.is_empty()
                && r.rect[1] < y
                && x - 40 <= middle
                && middle <= x + w + 40
        });
        top.extend(above.take(3).map(|r| {
            if AND_MORE.has(&r.title) {
                vec![]
            } else {
                called(&r.title, "")
            }
        }));
    }
    let open = top
        .into_iter()
        .find(|name| !name.is_empty() && said(name) > 0)
        .or_else(|| {
            rows.iter()
                .filter(|r| is_line(r) && r.selected)
                .map(name_of)
                .find(|name| !name.is_empty() && said(name) > 0)
        });
    let Some(open) = open else {
        let mut best: Option<&(usize, usize, Vec<String>)> = None;
        for p in &people {
            if best.is_none_or(|b| (p.0, -(p.1 as i64)) > (b.0, -(b.1 as i64))) {
                best = Some(p);
            }
        }
        let who = best
            .filter(|(n, whole, _)| *n > 1 || *n > 0 && n == whole)
            .map_or(String::new(), |(n, _, name)| {
                name[..(*n).min(name.len())].join(" ")
            });
        return ("", String::new(), who);
    };
    let size = said(&open);
    let plain = |name: &[String]| -> Vec<String> { name.iter().map(|w| sound(&norm(w))).collect() };
    let own = plain(&open);
    let cut = |all: &[String], n: usize| all[..n.min(all.len())].to_vec();
    let alike: Vec<&(usize, usize, Vec<String>)> = people
        .iter()
        .filter(|(n, _, name)| *n >= size && plain(&cut(name, size)) == cut(&own, size))
        .collect();
    let longer = alike
        .iter()
        .find(|(n, ..)| *n > size)
        .map(|(n, _, name)| cut(name, *n))
        .filter(|name| !name.is_empty());
    let shorter = || {
        alike
            .iter()
            .find(|(_, whole, _)| size < open.len() && *whole == size)
            .map(|(_, _, name)| name.clone())
    };
    if let Some(longer) = longer.or_else(shorter) {
        return ("other", open.join(" "), longer.join(" "));
    }
    (
        if 1 < size && size < open.len() {
            "near"
        } else {
            "same"
        },
        open.join(" "),
        cut(&open, size).join(" "),
    )
}

/// The names of all who are meant as much as this one: the task says “Asha”, and there are Asha Rao and Asha Rao Work. []
/// when it is clear.
pub fn rivals(task: &str, row: &Row, rows: &[Row]) -> Vec<String> {
    let mine = name_of(row);
    if !is_line(row)
        || mine.len() < 2
        || ["new", "all"].contains(&mine[0].casefold().as_str())
        || !TO_WHOM.has(task)
        || MAILS.has(task)
    {
        return vec![];
    }
    let words = heard(task.words());
    let slice = |at: usize, n: usize| words.get(at..(at + n).min(words.len())).unwrap_or(&[]);
    // How many words of the name the task says, and whether it tells it apart: “Asha from work”.
    let said = |name: &[String]| -> (usize, bool) {
        for n in (1..=name.len()).rev() {
            for at in 0..(words.len() + 1).saturating_sub(n) {
                if slice(at, n) != &name[..n] {
                    continue;
                }
                let mut after = at + n;
                while after < words.len()
                    && after < at + n + 2
                    && LINKING.contains(&words[after].as_str())
                {
                    after += 1;
                }
                if after > at + n
                    && words
                        .get(after)
                        .is_some_and(|word| name[n..].contains(word))
                {
                    return (n, true);
                }
            }
        }
        (
            (1..=name.len())
                .rev()
                .find(|&n| (0..words.len()).any(|at| slice(at, n) == &name[..n]))
                .unwrap_or(0),
            false,
        )
    };
    let plain = heard(strs(&mine));
    let (size, apart) = said(&plain);
    if size == 0
        && let Some(last) = plain[1.min(plain.len())..]
            .iter()
            .find(|w| w.size() > 2 && words.contains(w))
    {
        // “Rao's chat”
        let mut same: Vec<(Vec<String>, Vec<String>)> = vec![];
        for r in rows.iter().filter(|r| is_line(r)) {
            let name = name_of(r);
            let key = heard(strs(&name));
            if name.is_empty() || !key.iter().skip(1).any(|w| w == last) {
                continue;
            }
            match same.iter_mut().find(|(k, _)| *k == key) {
                Some(one) => one.1 = name,
                None => same.push((key, name)),
            }
        }
        let clear = same.len() <= 1 || same.iter().any(|(key, _)| words.contains(&key[0]));
        return if clear {
            vec![]
        } else {
            same.into_iter().map(|(_, name)| name.join(" ")).collect()
        };
    }
    if size == 0 || size == plain.len() || plain[0].size() < 3 || apart {
        return vec![];
    }
    let mut others: Vec<(Vec<String>, String)> = vec![];
    for r in rows {
        let name = if is_line(r) { name_of(r) } else { vec![] };
        let key = heard(strs(&name));
        if key.get(..size) == Some(&plain[..size]) && key != plain {
            let (longer, apart) = said(&key);
            if longer > size || apart {
                return vec![]; // that one is told apart, so the model has read more than this does
            }
            match others.iter_mut().find(|(k, _)| *k == key) {
                Some(one) => one.1 = name.join(" "),
                None => others.push((key, name.join(" "))),
            }
        }
    }
    if others.is_empty() {
        return vec![];
    }
    let mut out = vec![mine.join(" ")];
    out.extend(others.into_iter().map(|(_, name)| name));
    out
}

/// The latest lines, and of the older ones what worked. Once “Add to cart” had dropped out, and the person heard that
/// nothing was in the cart.
pub fn brief(story: &[String], last: usize, first: usize) -> Vec<String> {
    let (old, new) = story.split_at(story.len().saturating_sub(last));
    let kept: Vec<&String> = old
        .iter()
        .enumerate()
        .filter(|(n, line)| {
            !old[n + 1..].contains(line) && !new.contains(line) && !NOTHING.has(line)
        })
        .map(|(_, line)| line)
        .collect();
    kept[kept.len().saturating_sub(first)..]
        .iter()
        .copied()
        .chain(new)
        .cloned()
        .collect()
}

/// Whom the task writes to, by its words alone. The list may have that name in another spelling.
pub fn recipient(task: &str) -> String {
    let text = unquoted(task.partition("\nIn the user's own words").0);
    // “that I spoke to Tom” is not to Tom, “that photo to Tom” is
    let text = re!(r"\bthat\b(?!\s+(?:[a-z][\w'’-]*\s+)?to\b)").split(&text)[0];
    RECIPIENT
        .iter(text)
        .find(|name| !NOBODY.starts(&name[1]))
        .map_or(String::new(), |name| name[1].into())
}

/// Whether these can be the same name, one of them misheard: NOR and Noor, Ashurao and Asha Rao.
pub fn fits(name: &str, head: &str) -> bool {
    let (said, there) = (heard([name]), heard([head]));
    said.iter().any(|a| {
        there
            .iter()
            .any(|b| difflib::Matcher::exact(a, b).ratio() >= 0.6)
    }) || joined(name, head, false) >= 0.7
}

/// The name above a message box, for a chat that no name of the task fits.
pub fn heading(rows: &[Row], field: &Row) -> String {
    let [x, y, w, _] = field.rect;
    // Some apps make the name a button. It counts when the list has a line with that name.
    let people: Vec<String> = rows
        .iter()
        .filter(|r| is_line(r))
        .map(|r| name_of(r).join(" "))
        .filter(|name| !name.is_empty())
        .collect();
    let near = rows.iter().filter(|r| {
        let middle = r.rect[0] + r.rect[2].div_euclid(2);
        let named = r.kind == TEXT && !NOBODY.starts(&r.title)
            || r.is(&[BUTTON, HEAD, LINK]) && people.contains(&called(&r.title, "").join(" "));
        named && r.rect[1] < y && x - 40 <= middle && middle <= x + w + 40
    });
    near.min_by_key(|r| r.rect[1])
        .map_or(String::new(), |first| called(&first.title, "").join(" "))
}

/// The consonants of a word as they sound: “Sev” and “Save” have the same.
pub fn bones(word: &str) -> String {
    let word = re!("[aeiouyhw]").sub("", &sound(&word.casefold()));
    let word: String = word
        .chars()
        .map(|c| match c {
            'd' => 't',
            'b' => 'p',
            'g' => 'k',
            'z' | 'j' => 's',
            'v' => 'f',
            c => c,
        })
        .collect();
    re!(r"(.)\1+").sub(r"\1", &word)
}

/// “Mute the third chat”: which line that is. Models look for it in the picture and miscount. "" when nobody asked, or when
/// it is not clear which list is meant.
pub fn nth(said: &str, rows: &[Row]) -> String {
    let Some(m) = LINES.search(said) else {
        return String::new();
    };
    let lines: Vec<(usize, &Row)> = rows
        .iter()
        .enumerate()
        .map(|(n, r)| (n + 1, r))
        .filter(|(_, r)| r.is(&[ROW, TREE]) && !r.title.is_empty())
        .collect();
    // lines of one list stand below each other and are equally wide
    let place = |r: &Row| (r.rect[0].div_euclid(12), r.rect[2].div_euclid(24));
    let mut lists: Vec<((i32, i32), usize)> = vec![];
    for (_, r) in &lines {
        match lists.iter_mut().find(|(key, _)| *key == place(r)) {
            Some(one) => one.1 += 1,
            None => lists.push((place(r), 1)),
        }
    }
    lists.sort_by_key(|(_, many)| std::cmp::Reverse(*many));
    let (key, many) = lists.first().copied().unwrap_or_default();
    if many < 3 || lists.get(1).is_some_and(|(_, other)| other * 2 > many) {
        return String::new();
    }
    let mut some: Vec<&(usize, &Row)> = lines.iter().filter(|(_, r)| place(r) == key).collect();
    some.sort_by_key(|(_, r)| r.rect[1]);
    let word = m[1].casefold();
    let want = NTH
        .iter()
        .find(|(one, _)| *one == word)
        .map_or(0, |(_, n)| *n) as usize;
    let Some((n, r)) = some.get(want.wrapping_sub(1)) else {
        return String::new();
    };
    let name = if r.head().is_empty() {
        &r.title
    } else {
        r.head()
    };
    format!(
        "the {} line of the list is \"{}\" #{n}",
        &m[1],
        name.head(60)
    )
}

/// The last thing that was said, of a task that has grown.
fn last_said(task: &str) -> String {
    let all = re!(r#"(?m)^(?:Then the user said|The user answered): *"?(.+?)"?$"#).all(task);
    all.last().copied().unwrap_or(task.partition("\n").0).into()
}

/// Names in the task that are not on the screen as they were written down, but sound like one that is.
pub fn misheard(task: &str, rows: &[Row]) -> Vec<String> {
    let there = rows
        .iter()
        .map(|r| r.title.as_str())
        .collect::<Vec<_>>()
        .join(" ")
        .casefold();
    let last = last_said(task);
    let mut hints = vec![];
    static WORDS: LazyLock<Vec<(&str, &str, Re)>> = LazyLock::new(|| {
        SLIPS
            .iter()
            .map(|(word, meant)| (*word, *meant, Re::new(&format!(r"\b{word}\b"), "i")))
            .collect()
    });
    for (word, meant, pattern) in &*WORDS {
        if pattern.has(&last)
            && !pattern.has(&there)
            && (*meant != "Claude"
                || re!(r"cloud (?:code|port|desktop|app|-|க்கு|கொடு)", "i").has(&last))
        {
            hints.push(format!("\"{word}\" is probably \"{meant}\""));
        }
    }
    let one = nth(&last, rows);
    if !one.is_empty() {
        hints.push(one);
    }
    // “Sev”, with a button “Save” there
    if let [alone] = re!(r"[^\W\d_][\w'’-]*").all(&last)[..]
        && alone.size() > 2
        && !there.contains(&alone.casefold())
    {
        let mut near: Vec<(String, usize, &str)> = vec![];
        for (n, r) in rows.iter().enumerate() {
            let title = r.title.bare();
            let same = || {
                sounds_like(alone, &r.title)
                    || bones(alone).size() > 1 && bones(alone) == bones(&r.title)
            };
            if PRESS.contains(&r.kind)
                && r.title.size() > 2
                && !title.contains(' ')
                && title.size().abs_diff(alone.size()) < 3
                && same()
            {
                let key = r.title.casefold();
                match near.iter_mut().find(|(k, ..)| *k == key) {
                    Some(one) => (one.1, one.2) = (n + 1, &r.title),
                    None => near.push((key, n + 1, &r.title)),
                }
            }
        }
        if let [(_, n, title)] = &near[..] {
            hints.push(format!("\"{alone}\" is probably \"{title}\" #{n}"));
        }
    }
    for run in re!(r"\b[A-Z][\w'’-]*(?:\s+[A-Z][\w'’-]*)*").iter(task) {
        let words = run[0].words();
        let parts = (1..=words.len())
            .rev()
            .flat_map(|size| (0..=words.len() - size).map(move |a| (a, a + size)));
        for (a, b) in parts {
            let said = words[a..b].join(" ");
            if b - a == 1 && (said.size() < 4 || run.start() == 0 && a == 0) {
                continue; // the first word of the task is its verb
            }
            if there.contains(&said.casefold()) {
                break;
            }
            // (how close, it can be pressed, the name ends there, its number, the name)
            let mut near: Vec<(f64, bool, bool, usize, String)> = vec![];
            for (n, r) in rows.iter().enumerate() {
                let title = r.title.words();
                let many = b - a + (joined(&said, &r.title, true) >= 0.86) as usize;
                let name = title[..many.min(title.len())].join(" ");
                let score = if sounds_like(&said, &r.title) {
                    1.0
                } else {
                    alike(&said, &r.title, true)
                };
                if score >= 0.86 && !name.is_empty() {
                    let more = r
                        .title
                        .tail(name.size() as isize)
                        .lbare()
                        .first()
                        .is_some_and(|c| c.is_alpha());
                    near.push((score, PRESS.contains(&r.kind), !more, n + 1, name));
                }
            }
            let better = |x: &(f64, bool, bool, usize, String),
                          y: &(f64, bool, bool, usize, String)| {
                x.0.total_cmp(&y.0)
                    .then(x.1.cmp(&y.1))
                    .then(x.2.cmp(&y.2))
                    .then(y.3.cmp(&x.3))
                    .then(x.4.cmp(&y.4))
            };
            if let Some(best) = near.iter().max_by(|x, y| better(x, y)) {
                // never between two people
                if near
                    .iter()
                    .filter(|x| x.0 >= best.0 - 0.02)
                    .all(|x| x.4.casefold() == best.4.casefold())
                {
                    hints.push(format!("\"{said}\" is probably \"{}\" #{}", best.4, best.3));
                }
                break;
            }
        }
    }
    hints
}

// ---- what the model is told

/// Everything that a look at the screen has found, besides the words of the user.
#[derive(Clone, Debug, Default)]
pub struct View<'a> {
    pub app: &'a str,
    pub rows: &'a [Row],
    pub story: &'a [String],
    pub others: &'a [String],
    pub kept: &'a [String],
    pub title: &'a str,
    pub context: &'a str,
    pub playing: &'a str,
    pub tips: &'a str,
    /// (name, list) of the page before this one.
    pub before: Option<(&'a str, &'a str)>,
    pub hint: &'a str,
    /// Of the picture that comes with it.
    pub size: Option<(i32, i32)>,
    /// What is in front may neither be seen nor used.
    pub why: &'a str,
    /// What is written and drawn over the apps.
    pub drawn: &'a [String],
    /// How far that can go.
    pub screen: &'a str,
    /// It could have a picture, and gets it when it asks.
    pub spared: bool,
    /// The small windows that lie on top.
    pub small: &'a [String],
}

fn lined(lines: &[String]) -> String {
    lines
        .iter()
        .map(|line| format!("- {line}"))
        .collect::<Vec<_>>()
        .join("\n")
}

/// Everything the model is told for one answer, without the user's own words first. For the questions that somebody asks
/// who did not do the work.
#[derive(Clone, Debug, Default)]
pub struct Question<'a> {
    pub app: &'a str,
    pub rows: &'a [Row],
    pub story: &'a [String],
    pub others: &'a [String],
    pub kept: &'a [String],
    pub title: &'a str,
    pub tips: &'a str,
    pub before: Option<(&'a str, &'a str)>,
    /// (name, list) of the other pages of this task.
    pub seen: &'a [(String, String)],
    pub claim: &'a str,
    pub hint: &'a str,
    pub picture: bool,
}

pub fn question(task: &str, q: &Question) -> String {
    let rows = public(q.rows);
    let mut parts = vec![format!(
        "In front: {}{}",
        q.app,
        if q.title.is_empty() {
            String::new()
        } else {
            format!(", window \"{}\"", q.title.head(100))
        }
    )];
    if !q.others.is_empty() {
        parts.push(format!("Also open: {}", q.others.join(", ")));
    }
    if !q.story.is_empty() {
        parts.push(format!("Done so far:\n{}", lined(&brief(q.story, 20, 20))));
    }
    if !q.claim.is_empty() {
        parts.push(format!("The assistant claims: {}", q.claim));
    }
    if !q.kept.is_empty() {
        parts.push(format!("You kept: {}", q.kept.join("; ")));
    }
    if !q.tips.is_empty() {
        parts.push(format!("Good to know here: {}", q.tips));
    }
    if !q.hint.is_empty() {
        parts.push(q.hint.into());
    }
    if let Some((name, text)) = q.before {
        parts.push(format!(
            "The page before this one ({name}), only to read:\n{text}\nOn the screen now:"
        ));
    }
    if !q.seen.is_empty() {
        parts.extend(
            q.seen
                .iter()
                .map(|(name, text)| format!("Seen before in {name}:\n{text}")),
        );
        parts.push("On the screen now:".into());
    }
    let hints = misheard(task, &rows);
    if !hints.is_empty() {
        parts.push(format!("Names: {}", hints.join(", ")));
    }
    parts.push(if rows.is_empty() {
        format!(
            "Nothing on this window has a name.{}",
            if q.picture {
                ""
            } else {
                " Reply look to get a picture."
            }
        )
    } else {
        written(&rows)
    });
    if q.picture {
        parts.push("The picture shows this window.".into());
    }
    format!("Task: {task}\n{}", safe_context(&parts.join("\n")))
}

pub const UNSEEN: &str = include_str!("../guides/unseen.txt");

/// Everything the model is told when it sees the screen itself: the user's words first, then how things are.
pub fn sight(task: &str, view: &View) -> String {
    let told: Vec<String> = told(task, view).into_iter().map(|(_, text)| text).collect();
    format!("{}\n{}", head_of(task), told.join("\n"))
}

pub fn head_of(task: &str) -> String {
    let (said, _, more) = task.partition("\n");
    format!(
        "The user says: \"{said}\"{}{more}",
        if more.is_empty() { "" } else { "\n" }
    )
}

/// Whether what was said last can be a line of a song: many words, and nothing in them that is a wish. A short word is
/// always meant for somebody.
pub fn sings(task: &str) -> bool {
    let last = last_said(task);
    last.words().len() > 5 && !WISHES.has(&last) && !tongues::WANTS.has(&last)
}

/// Where a part belongs. "context" is about the user and the day, "story" is what was done, and "screen" is over once a
/// newer one is there.
pub type Part = (&'static str, String);

pub fn told(task: &str, view: &View) -> Vec<Part> {
    let rows = public(view.rows);
    let mut parts: Vec<Part> = vec![];
    let mut put = |place, text: String| parts.push((place, safe_context(&text)));
    if !view.context.is_empty() {
        put("context", view.context.into());
    }
    let why = view.why;
    put(
        "screen",
        if why.is_empty() {
            format!(
                "In front: {}{}",
                view.app,
                if view.title.is_empty() {
                    String::new()
                } else {
                    format!(", window \"{}\"", view.title.head(120))
                }
            )
        } else {
            format!(
                "In front: nothing that you may see or use, because {why}. Only open, search, note, write, draw, say, ask, allow, volume, media, done, more and none work from here. You do not know what stands there: when they mean something in it, say so, and never make it up"
            )
        },
    );
    if !view.others.is_empty() {
        put("screen", format!("Also open: {}", view.others.join(", ")));
    }
    // what is paused says nothing, unless they speak of it
    let plays = view.playing.contains("is playing");
    if !view.playing.is_empty() && (plays || SOUND_.has(task.rpartition("\n").2)) {
        let song = if plays && sings(task) {
            ". What you were told now may be lines of that song, or sung along with it. If it is, write none"
        } else {
            ""
        };
        put("screen", format!("Sound: {}{song}", view.playing));
    }
    if !view.story.is_empty() {
        put(
            "story",
            format!("Done so far:\n{}", lined(&brief(view.story, 20, 20))),
        );
    }
    if !view.kept.is_empty() {
        put("screen", format!("You kept: {}", view.kept.join("; ")));
    }
    if !view.tips.is_empty() {
        put("screen", format!("Good to know here: {}", view.tips));
    }
    if !view.hint.is_empty() {
        put("screen", view.hint.into());
    }
    if let Some((name, text)) = view.before {
        put(
            "screen",
            format!("The page before this one ({name}), only to read:\n{text}\nOn the screen now:"),
        );
    }
    let hints = misheard(task, &rows);
    if !hints.is_empty() {
        put("screen", format!("Names: {}", hints.join(", ")));
    }
    if why.is_empty() {
        put(
            "screen",
            if rows.is_empty() {
                format!(
                    "Nothing on this window has a name.{}",
                    if view.size.is_some() {
                        " Use places in the picture."
                    } else {
                        ""
                    }
                )
            } else {
                written(&rows)
            },
        );
        put(
            "screen",
            match view.size {
                Some((wide, high)) => {
                    format!("The picture shows this window, {wide} x {high} pixels.")
                }
                None if view.spared => UNSEEN.into(),
                None => "There is no picture of this window this time.".into(),
            },
        );
    }
    if !view.screen.is_empty() {
        put("screen", view.screen.into());
    }
    if !view.small.is_empty() {
        put(
            "screen",
            format!("Lies on top of it: {}", view.small.join("; ")),
        );
    }
    if !view.drawn.is_empty() {
        put(
            "screen",
            format!(
                "Drawn by you, not to be seen in the picture:\n{}",
                lined(view.drawn)
            ),
        );
    }
    parts
}

/// The same control in a newer list. None when it is gone or cannot be told from others like it.
pub fn again(old: &Row, now: &[Row]) -> Option<usize> {
    let far = |n: &usize| {
        (now[*n].rect[0] - old.rect[0])
            .abs()
            .max((now[*n].rect[1] - old.rect[1]).abs())
    };
    let mut same: Vec<usize> = (0..now.len())
        .filter(|&n| now[n].kind == old.kind && now[n].title == old.title)
        .collect();
    if same.len() > 1 && !old.above().is_empty() {
        let close: Vec<usize> = same
            .iter()
            .copied()
            .filter(|&n| now[n].above == old.above)
            .collect();
        same = if close.is_empty() { same } else { close };
    }
    if let [one] = same[..]
        && (!old.title.is_empty() || far(&one) < 60)
    {
        return Some(one);
    }
    same.into_iter().min_by_key(far).filter(|n| far(n) <= 12)
}

// ---- the answer

/// A place in the picture.
pub type Point = (f64, f64);

/// How something is drawn or done.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Look {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub size: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub width: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub radius: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub color: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub filled: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub capsule: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub bold: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub italic: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub font: Option<String>,
    /// line, arrow, circle or box
    #[serde(skip_serializing_if = "Option::is_none")]
    pub kind: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub w: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub h: Option<f64>,
    /// Of a program: its end has come.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub closed: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub seconds: Option<i64>,
    /// Of a program: which one of those that are known by heart.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub again: Option<i64>,
    /// Of a program that is known by heart: how large the picture was for which it was written.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub scale: Option<(f64, f64)>,
    /// Of scrolling: up to the end.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub all: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub notches: Option<i64>,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Order {
    pub verb: String,
    pub n: usize,
    pub text: String,
    pub name: String,
    /// A place in the picture.
    pub at: Option<Point>,
    /// Where something is dragged to.
    pub to: Option<Box<Order>>,
    pub look: Option<Look>,
    /// Of a drawn line.
    pub points: Option<Vec<Point>>,
}

impl Order {
    pub fn new(verb: &str) -> Order {
        Order {
            verb: verb.into(),
            ..Order::default()
        }
    }

    pub fn text(verb: &str, text: impl Into<String>) -> Order {
        Order {
            text: text.into(),
            ..Order::new(verb)
        }
    }

    fn on(verb: &str, n: &str, name: &str) -> Order {
        Order {
            n: digits(n),
            name: name.into(),
            ..Order::new(verb)
        }
    }

    fn at(verb: &str, at: Option<Point>) -> Order {
        Order {
            at,
            ..Order::new(verb)
        }
    }
}

fn digits(text: &str) -> usize {
    xenode_py::re::number(text)
        .and_then(|n| usize::try_from(n).ok())
        .unwrap_or(0)
}

fn float(text: &str) -> f64 {
    let plain: String = text
        .chars()
        .map(|c| {
            xenode_py::text::decimal(c)
                .and_then(|d| char::from_digit(d, 10))
                .unwrap_or(c)
        })
        .collect();
    plain.parse().unwrap_or(0.0)
}

/// Two numbers of a match as whole pixels, None when they are not there.
fn pixel(x: &str, y: &str) -> Option<Point> {
    (!x.is_empty()).then(|| (round(float(x)) as f64, round(float(y)) as f64))
}

/// All X,Y in a text.
pub fn places(text: &str) -> Vec<Point> {
    static ALL: LazyLock<Re> = LazyLock::new(|| Re::new(&AT, ""));
    ALL.iter(text)
        .map(|m| (float(&m[1]), float(&m[2])))
        .collect()
}

fn without_places(text: &str) -> String {
    static ALL: LazyLock<Re> = LazyLock::new(|| Re::new(&AT, ""));
    ALL.sub(" ", text)
}

/// The places that a text begins with, joined by “to”, and what stands behind them.
pub fn route(text: &str) -> (Vec<Point>, String) {
    let (mut found, mut at) = (vec![], 0);
    while let Some(m) = NEXT.matches_from(text, at) {
        found.push((float(&m[1]), float(&m[2])));
        at = m.end();
    }
    (found, text[at..].strip(" :=").into())
}

/// How something is drawn: “size 40, color red, width 3, filled”.
pub fn look(words: &str) -> Look {
    let mut found = Look::default();
    let number = |key: &str| {
        Re::of(&format!(r"\b{key}\s*[:=]?\s*({N})"), "i")
            .search(words)
            .map(|m| float(&m[1]))
    };
    (found.size, found.width, found.radius) = (number("size"), number("width"), number("radius"));
    static COLOUR: LazyLock<Re> = LazyLock::new(|| {
        Re::new(
            &format!(
                r"\bcolou?r\s*[:=]?\s*(#[0-9a-f]{{3,8}}|[a-z]+)|(#[0-9a-f]{{6}})|\b({INKS})\b"
            ),
            "i",
        )
    });
    if let Some(m) = COLOUR.search(words) {
        found.color = [&m[1], &m[2], &m[3]]
            .into_iter()
            .find(|one| !one.is_empty())
            .map(|one| one.low());
    }
    if let Some(m) = re!(r"\b(not? |un)?(filled|capsule)\b", "i").search(words) {
        let on = Some(m[1].is_empty());
        if m[2].low() == "filled" {
            found.filled = on
        } else {
            found.capsule = on
        }
    } else if re!(r"\bplain\b", "i").has(words) {
        found.capsule = Some(false);
    }
    let switched = |key: &str| {
        Re::of(&format!(r"\b(not? |un|non-?)?{key}\b"), "i")
            .search(words)
            .map(|m| m[1].is_empty())
    };
    (found.bold, found.italic) = (switched("bold"), switched("italic"));
    if re!(r"\b(?:normal|regular)\b", "i").has(words) {
        (found.bold, found.italic, found.font) = (Some(false), Some(false), Some(String::new()));
    }
    let font = re!(
        r"\bfont\s*[:=]?\s*([A-Za-z][A-Za-z ]{2,30}?)\s*(?=,|$|\b(?:size|colou?r|bold|italic|capsule|plain)\b)",
        "i"
    );
    if let Some(m) = font.search(words) {
        let name = m[1].bare();
        if name.size() > 2
            && ![
                "bold", "italic", "normal", "regular", "size", "color", "colour",
            ]
            .contains(&name.low().as_str())
        {
            found.font = Some(name.into());
        }
    }
    found
}

/// An order to write or draw on the screen itself, or None.
pub fn drawing(plain: &str) -> Option<Order> {
    let boxed = |kind: &str| Some(kind.low().replace("rectangle", "box"));
    if let Some(m) = WRITE.full(plain) {
        let its = if m[2].is_empty() {
            ITS.search(m.g(4))
        } else {
            None
        };
        return Some(Order {
            n: its.map_or(0, |its| digits(&its[1])),
            text: text_of(&m[5]),
            name: m[1].into(),
            at: (!m[2].is_empty()).then(|| (float(&m[2]), float(&m[3]))),
            look: Some(look(&m[4])),
            ..Order::new("write")
        });
    }
    if let Some(m) = DRAW.full(plain) {
        let (kind, found) = (boxed(&m[3]), places(&m[5]));
        let shape = Look {
            kind: kind.clone(),
            ..look(&format!("{} {} {}", &m[2], &m[4], without_places(&m[5])))
        };
        let order = Order {
            name: m[1].into(),
            ..Order::new("draw")
        };
        // “draw box1 box: #34”: around that control, wherever it is
        if let Some(its) = ITS
            .search(m.g(5))
            .or_else(|| ITS.search(m.g(4)))
            .filter(|_| found.len() < 2)
        {
            return Some(Order {
                n: digits(&its[1]),
                look: Some(shape),
                points: (!found.is_empty()).then_some(found),
                ..order
            });
        }
        let (first, many) = (*found.first()?, found.len());
        return match kind.as_deref() {
            Some("line" | "arrow") => (many > 1).then(|| Order {
                look: Some(shape),
                points: Some(found.into_iter().take(120).collect()),
                ..order
            }),
            Some("box") => {
                let ((a, b), (c, d)) = (first, *found.get(1)?);
                Some(Order {
                    look: Some(Look {
                        w: Some((c - a).abs()),
                        h: Some((d - b).abs()),
                        ..shape
                    }),
                    at: Some(((a + c) / 2.0, (b + d) / 2.0)),
                    ..order
                })
            }
            _ => Some(Order {
                look: Some(Look {
                    radius: shape.radius.filter(|r| *r != 0.0).or(Some(30.0)),
                    ..shape
                }),
                at: Some(first),
                ..order
            }),
        };
    }
    if let Some(m) = MARKS_.full(plain) {
        return Some(Order {
            look: Some(Look {
                kind: boxed(&m[2]),
                ..look(&m[3])
            }),
            ..Order::on("draw", &m[4], &m[1])
        });
    }
    if let Some(m) = re!(r"change\s+([\w-]{1,40})\s*[:=]?\s*(.+)", "i").full(plain) {
        return Some(Order {
            name: m[1].into(),
            at: places(&m[2]).first().copied(),
            look: Some(look(&without_places(&m[2]))),
            ..Order::new("change")
        });
    }
    if let Some(m) = re!(r"erase\s+([\w-]{1,40})[.]?(?:\s.*)?", "i").full(plain) {
        return Some(Order::on("erase", "", &m[1]));
    }
    re!(r"watch\b\s*[:=]?\s*(.*)", "i")
        .full(plain)
        .map(|m| Order::text("watch", m[1].head(200)))
}

/// A shortcut of Windows that opens a command line or locks the PC. It is only pressed after a yes.
pub fn risky_keys(text: &str) -> Option<String> {
    let text = re!(r"\b(?:windows|meta|super)\b").sub("win", text.low().strip(" ."));
    let text = re!(r"\s*\+\s*").sub("+", &text);
    ["win+r", "win+x", "win+l"]
        .contains(&text.as_str())
        .then_some(text)
}

/// The shortcut for a tab or a page that the model has named in words.
fn tab_keys(word: &str) -> &'static str {
    match word.low().as_str() {
        "new" => "ctrl+t",
        "next" => "ctrl+tab",
        "previous" => "ctrl+shift+tab",
        "reopen" => "ctrl+shift+t",
        "back" => "alt+left",
        "forward" => "alt+right",
        _ => "f5",
    }
}

const GROWS: &[&str] = &["type", "add", "here", "keep", "note", "noteadd", "write"];

/// The model's lines as orders. Everything that is not one of the known forms is dropped. `see`: also those of SEE.
pub fn parse(reply: &str, see: bool) -> Vec<Order> {
    let mut out: Vec<Order> = vec![];
    let mut program = false; // the last order is a program that is still being written
    let text = re!(r"(?m)^\s*```.*$").sub("", reply);
    for line in text.bare().splitlines() {
        if program && let Some(last) = out.last_mut() {
            // everything up to “end” belongs to it, with its indents
            if !AFTER.starts(line) {
                last.text += line.rbare();
                last.text.push('\n');
                continue;
            }
            last.look.get_or_insert_default().closed = Some(true);
            program = false;
            if re!(r"end\b", "i").starts(line) {
                continue;
            }
        }
        if see {
            if let Some(m) = re!(r"\s*fast\s+again\b[\s:#]*(\d?).*", "i").full(line) {
                out.push(Order {
                    name: "again".into(),
                    look: Some(Look {
                        closed: Some(true),
                        seconds: Some(0),
                        again: Some(if m[1].is_empty() {
                            1
                        } else {
                            digits(&m[1]) as i64
                        }),
                        ..Look::default()
                    }),
                    ..Order::new("fast")
                });
                continue;
            }
            if let Some(m) = FAST_.full(line) {
                out.push(Order {
                    name: m[2].bare().head(120).into(),
                    look: Some(Look {
                        closed: Some(false),
                        seconds: Some(digits(&m[1]) as i64),
                        ..Look::default()
                    }),
                    ..Order::new("fast")
                });
                program = true;
                continue;
            }
        }
        let line = line.bare();
        let plain = re!(r"^(?:[-*•–]\s+|\d+[.)]\s+)").sub("", line);
        let grows = out
            .last()
            .is_some_and(|last| GROWS.contains(&last.verb.as_str()));
        if see && plain != line && grows {
            // a point of the text that is being written, such as “2. Open the settings”
            if let Some(last) = out.last_mut() {
                last.text += &format!("\n{}", text_of(line));
            }
            continue;
        }
        let plain = if see { in_words(plain) } else { plain };
        match order(&plain, see, &out) {
            Some(order) if order.verb.is_empty() => {}
            Some(order) => {
                let over = matches!(
                    order.verb.as_str(),
                    "done" | "ask" | "stuck" | "more" | "none"
                );
                out.push(order);
                if over {
                    break;
                }
            }
            None if grows && !line.is_empty() => {
                if let Some(last) = out.last_mut() {
                    last.text += &format!("\n{}", text_of(line));
                }
            }
            None if see && !line.is_empty() => out.push(Order::text("odd", line.head(160))),
            None => {}
        }
    }
    out
}

/// What the model has said in its own words, as one of the forms that it was given.
fn in_words(plain: String) -> String {
    let mut plain = plain;
    if let Some(m) = re!(r"(?:switch|go|change)\s+(?:back\s+)?to\s+(\S.{0,80})|focus\s+(\S.{0,80})", "i").full(&plain) {
        plain = format!("open {}", if m[1].is_empty() { &m[2] } else { &m[1] });
    } else if let Some(m) = re!(
        r"(?:open\s+(?:a\s+)?)?(new|next|previous|reopen)\s+tab[.]?|(?:go\s+)?(back|forward)[.]?|(refresh|reload)(?:\s+(?:the\s+)?page)?[.]?",
        "i"
    )
    .full(&plain)
    {
        let word = [&m[1], &m[2], &m[3]].into_iter().find(|word| !word.is_empty()).unwrap_or("reload");
        plain = format!("press {}", tab_keys(word));
    }
    if re!(r"press\s+ctrl\s*\+\s*(?:w|f4)[.]?", "i").is(&plain) {
        return "close tab".into(); // with its own checks
    }
    if re!(r"press\s+alt\s*\+\s*f4[.]?", "i").is(&plain) {
        return "close".into();
    }
    if re!(
        r"write\b(?!(?:\s+[\w-]+)?\s+(?:at|beside|next to|near|by|above|below)\b)[^:]*#\d+\s*:",
        "i"
    )
    .starts(&plain)
    {
        return format!("type{}", plain.tail(5)); // a field of the list
    }
    plain
}

/// One line as an order. The forms are tried in the order in which Python tries them.
fn order(plain: &str, see: bool, out: &[Order]) -> Option<Order> {
    if see {
        if let Some(made) = drawing(plain) {
            return Some(made);
        }
        if let Some(order) = with_places(plain) {
            return Some(order);
        }
    }
    if let Some(m) = re!(
        r"drag\s+at\s+(\d+)\s*,\s*(\d+)\s+to\s+(?:at\s+)?(\d+)\s*,\s*(\d+)\s*[:=]?\s*(.*)",
        "i"
    )
    .matches(plain)
    {
        return Some(Order {
            name: m[5].into(),
            to: Some(Box::new(Order::at("drag", pixel(&m[3], &m[4])))),
            ..Order::at("drag", pixel(&m[1], &m[2]))
        });
    }
    if let Some(m) = re!(
        r"drag\s+(\S.*?)\s*#(\d{1,4})\s+(?:to|onto|into)\s+(\S.*?)\s*#(\d{1,4})",
        "i"
    )
    .matches(plain)
    {
        return Some(Order {
            to: Some(Box::new(Order::on("drag", &m[4], &m[3]))),
            ..Order::on("drag", &m[2], &m[1])
        });
    }
    if let Some(m) = re!(
        r"(click|double|right)\s+at\s+\(?(\d+)\s*,\s*(\d+)\)?\s*[:=]?\s*(.*)",
        "i"
    )
    .matches(plain)
    {
        return Some(Order {
            name: m[4].into(),
            ..Order::at(&m[1].low(), pixel(&m[2], &m[3]))
        });
    }
    if let Some(m) = re!(r"(click|double|right)\s+(\S.*?)\s*#([1-9]\d{0,3})\b", "i").matches(plain)
    {
        return Some(Order::on(&m[1].low(), &m[3], &m[2]));
    }
    if let Some(m) = re!(r"(click|double|right)\s+(\S.*)", "i").matches(plain) {
        return Some(Order::on(&m[1].low(), "", &m[2]));
    }
    if let Some(m) = re!(r"(now|select|find|read)\s*:\s*(\S.*)", "i").matches(plain) {
        return Some(Order::text(&m[1].low(), text_of(&m[2]).head(400)));
    }
    if see
        && let Some(m) = re!(
            r"close\s+(?:all\s+)?(?:the\s+)?other\s+tabs\s*[:=]?\s*(.{0,120}?)[.]?",
            "i"
        )
        .full(plain)
    {
        return Some(Order::text(
            "others",
            re!(r"\s*#\d+$").sub("", &m[1]).strip(" \"“”"),
        ));
    }
    if re!(r"close(?: (?:the |this )?window)?[.]?", "i").is(plain) {
        return Some(Order::new("close"));
    }
    if see && let Some(order) = only_seen(plain, out) {
        return Some(order);
    }
    if let Some(m) = re!(
        r"(type|add|pick)\s+(\S.*?)\s*#([1-9]\d{0,3})\s*[:=]\s*(.*)",
        "i"
    )
    .matches(plain)
    {
        return Some(Order {
            text: text_of(&m[4]),
            ..Order::on(&m[1].low(), &m[3], &m[2])
        });
    }
    if let Some(m) = re!(r"(type|add|pick)\s+([^:]{1,120}?)\s*:\s*(.*)", "i").matches(plain) {
        return Some(Order {
            text: text_of(&m[3]),
            ..Order::on(&m[1].low(), "", &m[2])
        });
    }
    if see && let Some(order) = to_keep(plain) {
        return Some(order);
    }
    if let Some(m) = re!(r"(?:keep|remember)\b\s*[:=]?\s*(\S.*)", "i").matches(plain) {
        return Some(Order::text("keep", text_of(&m[1])));
    }
    if let Some(m) = re!(r"type\s*[:=]\s*(\S.*)", "i").matches(plain) {
        return Some(Order::text("here", text_of(&m[1])));
    }
    if let Some(m) = re!(r"press\s+(.+)", "i").matches(plain) {
        if let Some(combo) = shortcut(&m[1], false) {
            return Some(Order::text("press", combo));
        }
        return match shortcut(&m[1], true).or_else(|| risky_keys(&m[1])) {
            Some(combo) if see => Some(Order {
                name: "ask".into(),
                ..Order::text("press", combo)
            }),
            None if see => Some(Order::text("odd", plain)), // a key that only the user may press
            _ => Some(Order::new("")),                      // nothing else is tried with this line
        };
    }
    if let Some(m) = re!(r"scroll\s+(?:(.*?)\s*#?(\d+)\s+)?(down|up)\b", "i").matches(plain) {
        return Some(Order {
            text: m[3].low(),
            ..Order::on("scroll", &m[2], &m[1])
        });
    }
    let open = if see {
        re!(r"open\s+(\S.{0,600})", "i")
    } else {
        re!(r"open\s+(\S.{0,120})", "i")
    };
    if let Some(m) = open.matches(plain) {
        return Some(Order::text("open", m[1].strip(" .\"'")));
    }
    if let Some(m) = re!(r"(wait|look)[.: ]*.*", "i").full(plain) {
        return Some(Order::new(&m[1].low()));
    }
    let end = re!(r"(done|ask|stuck)\b[:=\s]*(.*)", "i").matches(plain)?;
    Some(Order::text(&end[1].low(), end[2].bare().head(1500)))
}

/// The forms with places in the picture, for a model that sees it.
fn with_places(plain: &str) -> Option<Order> {
    static PRESSED: LazyLock<Re> = LazyLock::new(|| {
        let at = &*AT;
        Re::new(
            &format!(
                r"(click|double|right|hover)\s+(?:over\s+)?(?:at\s+{at}|(\S.*?)\s*#([1-9]\d{{0,3}}))(?:\s*\b(?:holding|with)\s+((?:ctrl|shift|alt)(?:\s*\+\s*(?:ctrl|shift|alt))*)\b)?\s*[:=]?\s*(.*)"
            ),
            "i",
        )
    });
    static TO_END: LazyLock<Re> = LazyLock::new(|| {
        let at = &*AT;
        Re::new(
            &format!(
                r"scroll\s+(?:at\s+{at}\s+|(\S.*?)\s*#(\d{{1,4}})\s+)?(?:(?:up|down|all the way)\s+)*(?:to\s+)?(?:the\s+)?(?:very\s+)?(top|bottom|end|beginning)\b"
            ),
            "i",
        )
    });
    static ROLLED: LazyLock<Re> = LazyLock::new(|| {
        Re::new(
            &format!(
                r"scroll\s+(?:at\s+{}\s+)?(down|up|left|right)\b\s*(\d+)?",
                *AT
            ),
            "i",
        )
    });
    static NAMED_SPOT: LazyLock<Re> = LazyLock::new(|| {
        Re::new(
            &format!(
                r"scroll\s+at\s+{}\s*:\s*([^:]{{1,100}}?)\s+(down|up|left|right)[.!]?",
                *AT
            ),
            "i",
        )
    });
    if let Some(m) = re!(r"drag\s+at\s+(.*)", "i").matches(plain) {
        let (path, name) = route(&m[1]);
        if path.len() > 2 {
            return Some(Order {
                name,
                to: Some(Box::new(Order::at("drag", path.last().copied()))),
                at: path.first().copied(),
                points: Some(path.into_iter().take(400).collect()),
                ..Order::new("drag")
            });
        }
    }
    if let Some(m) = PRESSED.matches(plain) {
        return Some(Order {
            text: re!(r"\s").sub("", &m[6]).low(),
            at: pixel(&m[2], &m[3]),
            ..Order::on(
                &m[1].low(),
                &m[5],
                if m[4].is_empty() { &m[7] } else { &m[4] },
            )
        });
    }
    if let Some(m) = TO_END.matches(plain) {
        let up = ["top", "beginning"].contains(&m[5].low().as_str());
        return Some(Order {
            text: if up { "up" } else { "down" }.into(),
            at: pixel(&m[1], &m[2]),
            look: Some(Look {
                all: Some(true),
                ..Look::default()
            }),
            ..Order::on("scroll", &m[4], &m[3])
        });
    }
    if let Some(m) = NAMED_SPOT.full(plain) {
        return Some(Order {
            name: m[3].to_owned(),
            text: m[4].low(),
            ..Order::at("scroll", pixel(&m[1], &m[2]))
        });
    }
    let m = ROLLED.matches(plain)?;
    Some(Order {
        text: m[3].low(),
        look: m.get(4).map(|n| Look {
            notches: Some(digits(n).min(30) as i64),
            ..Look::default()
        }),
        ..Order::at("scroll", pixel(&m[1], &m[2]))
    })
}

/// The forms of SEE that are tried before a field is filled.
fn only_seen(plain: &str, out: &[Order]) -> Option<Order> {
    if let Some(m) = re!(r"(search|note|say)\s*:\s*(\S.*)", "i").matches(plain) {
        return Some(Order::text(&m[1].low(), text_of(&m[2])));
    }
    if let Some(m) = re!(r"(take|enter|fill in|type)\s+(?:the\s+)?code[.]?", "i").full(plain) {
        return Some(Order::new(if m[1].low() == "take" {
            "takecode"
        } else {
            "entercode"
        }));
    }
    if let Some(m) = re!(r"minimi[sz]e\b\s*:?\s*(.{0,80}?)[.]?", "i").full(plain) {
        return Some(Order::text("minimize", &m[1]));
    }
    if re!(r"allow\b.*", "i").is(plain) {
        return Some(Order::new("allow"));
    }
    let small = re!(
        r"small window\s*[:=]?\s*(?:to (?:the )?)?((?:top|bottom|upper|lower)?\s*(?:left|right)?|close|bigger|larger|smaller|away)[.]?",
        "i"
    );
    if let Some(m) = small.full(plain).filter(|m| !m[1].bare().is_empty()) {
        return Some(Order::text(
            "small",
            m[1].low()
                .replace("upper", "top")
                .replace("lower", "bottom")
                .replace("larger", "bigger")
                .squash(),
        ));
    }
    if re!(r"close (?:the |this )?(?:browser )?tab[.]?", "i").is(plain) {
        return Some(Order::new("tab"));
    }
    if let Some(m) = SOUND.full(plain) {
        return Some(Order::text(
            "volume",
            if m[1].is_empty() { &m[2] } else { &m[1] }.low(),
        ));
    }
    if let Some(m) = re!(r"media\s*:?\s*(pause|play|next|previous)[.]?", "i").full(plain) {
        return Some(Order::text("media", m[1].low()));
    }
    let m = re!(r"(more|none)\b[.:]?(?:\s.*)?", "i").full(plain)?;
    let text = out
        .last()
        .is_some_and(|last| ["type", "add", "here", "keep", "note"].contains(&last.verb.as_str()));
    (!text).then(|| Order::new(&m[1].low()))
}

/// The forms of SEE that keep something.
fn to_keep(plain: &str) -> Option<Order> {
    if let Some(m) = re!(
        r"keep\s+link\s+(\S.*?)\s*#([1-9]\d{0,3})\s*[:=]?\s*(.*)",
        "i"
    )
    .matches(plain)
    {
        return Some(Order {
            text: text_of(&m[3]),
            ..Order::on("keeplink", &m[2], &m[1])
        });
    }
    if let Some(m) = re!(r"keep\s+(?:this\s+|the\s+)?page\s*[:=]?\s*(.*)", "i").matches(plain) {
        return Some(Order::text("keeplink", text_of(&m[1])));
    }
    if let Some(m) = re!(r"note\s+add\s*[:=]\s*(\S.*)", "i").matches(plain) {
        return Some(Order::text("noteadd", text_of(&m[1])));
    }
    if let Some(m) = re!(
        r"chess\s*:?\s+((?:play|move|show|best|hint|look|read|tell)\b.*)",
        "i"
    )
    .matches(plain)
    {
        return Some(Order::text("chess", m[1].bare().head(120)));
    }
    if let Some(m) = re!(r"(remember|learn)\s*[:=]\s*(\S.*)", "i").matches(plain) {
        return Some(Order::text(&m[1].low(), text_of(&m[2]).head(300)));
    }
    if let Some(m) = re!(r"always\s+(messages|answers)\s*[:=]\s*(\S.*)", "i").matches(plain) {
        return Some(Order {
            name: m[1].low(),
            ..Order::text("always", text_of(&m[2]).head(60))
        });
    }
    re!(r"forget\s*:?\s*(?:number\s*)?#?(\d{1,3})[.]?", "i")
        .full(plain)
        .map(|m| Order::text("forget", &m[1]))
}

/// What a button like “Remove” belongs to, when there are several: the line it is in, or what stands to the left of it.
pub fn beside(at: usize, rows: &[Row]) -> String {
    let row = &rows[at];
    let [x, y, w, h] = row.rect;
    let others = || {
        rows.iter()
            .enumerate()
            .filter(move |(n, _)| *n != at)
            .map(|(_, r)| r)
    };
    let size = |r: &Row| i64::from(r.rect[2]) * i64::from(r.rect[3]);
    if let Some(r) = others()
        .filter(|r| r.is(LINES_OF) && inside(row.rect, r.rect) && r.rect[2] > w)
        .min_by_key(|r| size(r))
    {
        return if r.head().is_empty() {
            &r.title
        } else {
            r.head()
        }
        .bare()
        .into();
    }
    if others().any(|r| r.title == row.title && r.kind == row.kind && (r.rect[1] - y).abs() < h) {
        return String::new(); // cards side by side: what stands to the left belongs to the neighbour
    }
    let mut line: Vec<&Row> = others()
        .filter(|r| {
            let (across, down) = (
                r.rect[0] + r.rect[2].div_euclid(2),
                r.rect[1] + r.rect[3].div_euclid(2),
            );
            !r.title.is_empty()
                && r.is(&[TEXT, CHECK, LINK, IMAGE, EDIT, ROW, CELL])
                && across < x
                && y - 4 <= down
                && down <= y + h + 4
        })
        .collect();
    line.sort_by_key(|r| -r.rect[0]);
    let Some(nearest) = line.first() else {
        return String::new();
    };
    // Two things may cost the same. What names only this line says more than what is nearest.
    let own = unique(
        line.iter()
            .filter(|r| {
                re!(r"[^\W\d_]").has(&r.title)
                    && rows.iter().filter(|o| o.title == r.title).count() == 1
            })
            .map(|r| r.title.head(40).to_owned()),
    );
    if own.is_empty() {
        return nearest.title.clone();
    }
    own.into_iter().take(3).rev().collect::<Vec<_>>().join(", ")
}

/// Whether a name stands in a longer one, word for word: “Asha” in “2 unread messages Asha 4:45 pm See you”.
pub fn holds(title: &str, name: &str) -> bool {
    let (title, name) = (title.casefold(), name.casefold());
    let words = re!(r"[^\W_]+");
    let (long, short) = (words.all(&title), words.all(&name));
    short.concat().size() > 3 && long.windows(short.len()).any(|w| w == short)
}

/// The control an answer means, as its place in the list. The name decides, the number only between controls of one name:
/// models copy names well and miscount.
pub fn meant(order: &Order, rows: &[Row]) -> Option<usize> {
    static KIND_FIRST: LazyLock<Re> = LazyLock::new(|| {
        Re::new(
            r"^(menu item|checkbox|dropdown|document|button|option|slider|column|field|image|group|table|link|item|text|list|tab)\s+(?=\S)",
            "i",
        )
    });
    let plain = |text: &str| re!(r"[\W_]+").sub("", &text.casefold());
    let numbered = |n: usize| (1..=rows.len()).contains(&n).then(|| n - 1);
    let mut row = numbered(order.n);
    // A fully masked name still identifies the numbered control by its role.
    let name = order.name.strip(" \"'");
    if let Some(role) = name.strip_suffix(HIDDEN).map(str::trim_end)
        && KIND_FIRST.search(name).is_some_and(|m| &m[1] == role)
    {
        return row.filter(|&n| {
            !rows[n].sealed
                && kind_name(rows[n].kind).is_some_and(|kind| kind.eq_ignore_ascii_case(role))
        });
    }
    let mut given = order.name.partition("•").0.strip(" \"'."); // a code in the name was not shown
    if order.n == 0 && given.is_digit() && !rows.iter().any(|r| plain(&r.title) == plain(given)) {
        (row, given) = (numbered(digits(given)), "");
    }
    let short = KIND_FIRST.sub("", given);
    if given.is_empty()
        || row.is_some_and(|n| plain(&rows[n].title).is_empty()) && given.contains("without a name")
    {
        return row;
    }
    let near = |found: Vec<usize>| {
        if row.is_some_and(|row| found.contains(&row)) {
            return row;
        }
        found.into_iter().min_by_key(|n| (n + 1).abs_diff(order.n))
    };
    let fits = |title: &str, name: &str| {
        title.size().min(name.size()) > 2 && (title.starts_with(name) || name.starts_with(title))
    };
    let titles: Vec<String> = rows.iter().map(|r| plain(&r.title)).collect();
    let all = |check: &dyn Fn(&str) -> bool| -> Vec<usize> {
        (0..rows.len()).filter(|&n| check(&titles[n])).collect()
    };
    let names = unique([
        plain(given),
        plain(&short),
        plain(&re!(r"^#?\d+\s+").sub("", &short)),
    ]);
    for name in names.iter().filter(|name| !name.is_empty()) {
        let found = all(&|title| title == name);
        if !found.is_empty() {
            return near(found);
        }
    }
    for name in names {
        let found = all(&|title| fits(title, &name));
        if !found.is_empty() {
            return near(found);
        }
    }
    // The line of a list says more than the name of what it stands for. A button does not: “Save” is not “Don't save”.
    let lines: Vec<usize> = (0..rows.len())
        .filter(|&n| {
            rows[n].is(&[ROW, CELL, TREE, OPTION, TAB, LINK])
                && (holds(&rows[n].title, given) || holds(&rows[n].title, &short))
        })
        .collect();
    if lines.len() == 1 || row.is_some_and(|row| lines.contains(&row)) {
        return near(lines);
    }
    if plain(given).is_empty() { row } else { None }
}

pub fn text_of(raw: &str) -> String {
    let mut raw = raw.bare();
    if raw.size() > 1 && raw.starts_with('"') && raw.ends_with('"') {
        raw = raw.cut(1, -1);
    }
    raw.replace("\\n", "\n")
        .replace("\\\"", "\"")
        .head(4000)
        .into()
}

/// The numbers of two and more digits in a text, without the commas in them.
pub fn numbers(text: &str) -> Vec<String> {
    re!(r"\d{2,}")
        .all(&re!(r"(?<=\d)[,.\u00a0](?=\d{3})").sub("", text))
        .into_iter()
        .map(Into::into)
        .collect()
}

/// The task itself speaks of this app or site.
pub fn named(name: &str, task: &str) -> bool {
    let (name, task) = (name.casefold(), task.casefold());
    let words = re!(r"[^\W_]{3,}");
    let there = words.all(&task);
    words.all(&name).iter().any(|word| {
        ![
            "www", "com", "org", "net", "web", "app", "http", "https", "the", "open",
        ]
        .contains(word)
            && there.contains(word)
    })
}
