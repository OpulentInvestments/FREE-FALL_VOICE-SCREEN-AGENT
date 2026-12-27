//! Whether what is claimed can be seen, and which of several choices is meant. From agent.py and eyes.py: only what
//! needs no window.

use std::{collections::HashSet, sync::LazyLock};

use xenode_mind::{
    rows::{BUTTON, CELL, LINK, MENU, ROW, Row, SPLIT, TAB, TREE},
    window::Area,
};
use xenode_py::{Re, Str, re, re::escape};

use crate::listed::PRESS;

pub static COMMIT: LazyLock<Re> = LazyLock::new(|| {
    Re::new(
        r"(?:save|send|submit|create|add|book|order|buy|pay|post|publish|upload|delete|remove|apply|confirm)\b",
        "i",
    )
});

pub static GOES: LazyLock<Re> = LazyLock::new(|| {
    Re::new(
        r"(?:drafts?|inbox|outbox|sent(?: items| mail)?|all(?: (?:mails?|items|notes|files|tasks|events|lists|photos|messages|chats|products|orders))?|history|(?:my )?(?:orders|bookings|events|tasks|files|notes|lists|cart)|back|next|previous|home|refresh|reload|menu|(?:show|view|see|open)\b.*|today|day|week|month|calendar|downloads|entwürfe|zurück|weiter|posteingang|gesendet.*)",
        "i",
    )
});

pub static CHANGES: LazyLock<Re> = LazyLock::new(|| {
    Re::new(
        r"(?:resend|check ?out|unfollow|rsvp|request|report|block|remind|restore|undo|redo|archive|decline|accept|call|clear|empty|log ?out|sign ?out|log ?in|sign ?in|unsubscribe|subscribe|cancel|follow|join|leave|like|mark|move|speichern|löschen|senden|hinzufügen)\b",
        "i",
    )
});

/// The task as the planner put it, with the user's own words beside it, so that nothing gets lost on the way.
pub fn worded(task: &str, said: &str, whole: bool) -> String {
    let plain = |text: &str| text.strip(" .").casefold();
    if said.is_empty() || plain(said) == plain(task) {
        return task.into();
    }
    if whole {
        format!("{task}\nIn the user's own words, all of it is to be done: \"{said}\"")
    } else {
        format!(
            "{task}\nThis is one part of what the user said, the rest is done by others: \"{said}\""
        )
    }
}

/// Whether these words speak of something that is in the list, or was in what was seen before. `what` has to be proved:
/// “Milk -> checkbox shown” is enough when there is a Milk.
pub fn proof_of(words: &str, rows: &[Row], seen: &str, what: &str) -> bool {
    // the model writes o’clock where the page says o'clock
    let plain = |text: &str| text.replace(['’', '‘'], "'");
    let (mut words, seen, what) = (plain(words), plain(seen), plain(what));
    let rows: Vec<Row> = rows
        .iter()
        .map(|r| Row {
            title: plain(&r.title),
            value: Some(plain(r.value())),
            ..r.clone()
        })
        .collect();
    let there = || {
        let what = what.strip(" \"“”").casefold();
        rows.iter().any(|r| r.title.casefold() == what)
    };
    if re!(r"\b(?:shown|there|listed|visible|on|off|selected)\b", "i").has(&words) && there() {
        words += &format!(" {what}");
    }
    let (words, seen) = (words.casefold(), seen.casefold());
    if re!(r"\b(?:missing|wrong|not shown|not visible|cannot be seen)\b").has(&words) {
        return false;
    }
    if re!(r"\b(?:not there|not listed|no longer|not on)\b").has(&words) && there() {
        return false; // it is there still
    }
    let acts = |r: &Row| r.is(&[BUTTON, SPLIT, MENU]) && COMMIT.starts(&r.title);
    if let Some(number) = re!(r"\W*(\d+)\W*").full(&words) {
        let n = xenode_py::re::number(&number[1]).unwrap_or(0) as usize;
        return (1..=rows.len()).contains(&n) && !acts(&rows[n - 1]);
    }
    // That there is a button "Save" says nothing about whether something was saved.
    let mut names: Vec<String> = rows
        .iter()
        .filter(|r| !acts(r))
        .map(|r| r.title.clone())
        .collect();
    for m in re!(r#"(?m)^(?:- )?(menu item|[a-z]+) (.+?)(?: = \".*| \(.*| \[.*)?$"#).iter(&seen) {
        if !(["button", "menu item"].contains(&&m[1]) && COMMIT.starts(&m[2])) {
            names.push(m[2].into());
        }
    }
    for m in re!(r#"(\w+ )?"([^"\n]+)""#).iter(&seen) {
        if !(["button ", "item "].contains(&&m[1]) && COMMIT.starts(&m[2])) {
            names.push(m[2].into());
        }
    }
    for part in re!(r"gone: ([^;\n]*)").all(&seen) {
        names.extend(re!(r#""([^"]+)""#).all(part).into_iter().map(Into::into));
    }
    let values: Vec<&str> = rows.iter().map(|r| r.value()).collect();
    let held = (seen.clone() + &values.join("\n").casefold()).squash();
    let whole = |name: &str| Re::of(&format!(r"(?<!\w){}(?!\w)", escape(name)), "").has(&words);
    let starts: HashSet<String> = names
        .iter()
        .filter(|name| name.words().len() > 1 && name.size() > 5)
        .map(|name| name.casefold().words()[..2].join(" "))
        .collect();
    names
        .iter()
        .any(|name| name.size() > 2 && whole(&name.casefold()))
        || starts.iter().any(|start| whole(start))
        || re!(r#"[\"“]([^\"”]{3,})[\"”]"#)
            .all(&words)
            .iter()
            .any(|text| held.contains(&text.squash()))
}

/// Whether a click there only shows something: it goes to another page, and nothing is changed.
pub fn looks(row: &Row) -> bool {
    !row.togglable
        && (row.is(&[ROW, CELL, TREE, TAB])
            || row.kind == LINK && !CHANGES.starts(&row.title)
            || row.is(&[BUTTON, SPLIT, MENU]) && GOES.is(row.title.bare()))
}

/// “12:00 PM” and “12:00pm” are the same choice.
pub fn squeezed(text: &str) -> String {
    text.casefold().words().concat()
}

fn amount(text: &str) -> Option<(&str, String)> {
    let m = re!(r"([₹$€£])?(\d+|\d{1,3}(?:,\d{2,3})*,\d{3})(\.\d{1,2})?").full(text)?;
    let digits = m[2].replace(',', "");
    let fraction = m
        .get(3)
        .unwrap_or("")
        .trim_end_matches('0')
        .trim_end_matches('.');
    Some((m.get(1).unwrap_or(""), format!("{digits}{fraction}")))
}

/// Which of these names is meant: the same one, else the only one that begins with it, as “2:30am (1 hr)” for “2:30am”. ""
/// when none is.
pub fn choice(want: &str, offers: &[String]) -> String {
    let want = squeezed(want);
    if let Some(same) = offers.iter().find(|one| squeezed(one) == want) {
        return same.clone();
    }
    if want.is_empty() {
        return String::new();
    }
    if let Some((currency, number)) = amount(&want) {
        let prices: HashSet<_> = offers
            .iter()
            .filter(|offer| {
                let shown = squeezed(offer);
                amount(&shown).is_some_and(|(unit, digits)| {
                    digits == number
                        && (!unit.is_empty() || !currency.is_empty())
                        && (currency == unit || currency.is_empty() || unit.is_empty())
                })
            })
            .collect();
        if prices.len() == 1 {
            return prices.into_iter().next().cloned().unwrap_or_default();
        }
    }
    let begins = Re::of(&format!(r"{}(?!\w)(?![.,:]\d)", escape(&want)), "");
    let longer: HashSet<&String> = offers
        .iter()
        .filter(|one| begins.starts(&squeezed(one)))
        .collect();
    if longer.len() == 1 {
        longer.into_iter().next().cloned().unwrap_or_default()
    } else {
        String::new()
    }
}

/// How many digits this phone number has, when it cannot be a whole one there. 0: it can be right, it is from elsewhere, or
/// it is no number. `country`: (how many digits a number has there, the code of the country)
pub fn wrong_length(text: &str, country: Option<(usize, &str)>) -> usize {
    let Some((size, code)) = country.filter(|_| re!(r"\+?[\d\s().-]+").is(text.bare())) else {
        return 0;
    };
    let mut digits = re!(r"\D").sub("", text);
    let start = digits.starts_with(code);
    if text.bare().starts_with('+') {
        if !start {
            return 0;
        }
        digits = digits.tail(code.len() as isize).into();
    } else if digits.size() == size + code.len() && start {
        digits = digits.tail(code.len() as isize).into();
    } else if digits.size() == size + 1 && digits.starts_with('0') {
        digits = digits.tail(1).into();
    }
    let many = digits.size();
    if many != size && 5 < many && many < 15 {
        many
    } else {
        0
    }
}

/// For how much of a window its list stands: the share of 16 x 9 fields in which something with a name lies.
pub fn told_of(rows: &[Row], rect: Area) -> f64 {
    let [left, top, right, bottom] = rect.map(i64::from);
    let (wide, high) = ((right - left).max(1), (bottom - top).max(1));
    let mut fields = HashSet::new();
    for r in rows {
        let [x, y, w, h] = r.rect.map(i64::from);
        if (w * h) as f64 > 0.4 * wide as f64 * high as f64 || r.title.bare().is_empty() {
            continue; // it holds the others, and says nothing itself
        }
        // Python cuts towards zero here.
        let field = |at: i64, parts: i64, all: i64| at * parts / all;
        for k in field(y - top, 9, high).max(0)..(field(y + h - 1 - top, 9, high) + 1).min(9) {
            for n in
                field(x - left, 16, wide).max(0)..(field(x + w - 1 - left, 16, wide) + 1).min(16)
            {
                fields.insert((n, k));
            }
        }
    }
    fields.len() as f64 / 144.0
}

/// What can be pressed, without numbers. That stays the same while a film plays, a clock runs or somebody counts likes.
pub fn pressable(rows: &[Row]) -> Vec<(i32, String)> {
    rows.iter()
        .filter(|r| PRESS.contains(&r.kind))
        .map(|r| (r.kind, re!(r"\d+").sub("", &r.title)))
        .collect()
}
