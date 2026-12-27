//! Finds something on screen by the name a person says: a chat, a link, a tab, a button.

use std::sync::LazyLock;

use xenode_py::{Kind, Re, Str, difflib, re, re::escape, text::combining, text::normal, unique};

use crate::{
    router::{self, polite_tail},
    rows::{
        BUTTON, CELL as DATA, CHECK, COMBO, CUSTOM, EDIT, GROUP, IMAGE, LINK, MENU,
        OPTION as RADIO, ROW, Rect, Row, SPLIT, TAB, TEXT, TREE, inside,
    },
    window::Area,
    withheld::withheld,
};

pub const VERB: &str = "(?:open(?: up)?|click(?: on)?|tap(?: on)?|press(?: on)?|select|choose|pick|go (?:in)?to|show me|hit)";

pub static POINTING: LazyLock<Re> = LazyLock::new(|| {
    Re::new(
        r"^(?:it|that|this|these|those|here|there|them|everything|something|anything|nothing)\b|\bone$|^(?:first|second|third|fourth|fifth|last|next|previous|top|bottom|\d+(?:st|nd|rd|th))\b",
        "i",
    )
});

/// "Asher" is how "Asha" sounds
pub static SOUNDS: LazyLock<Vec<(Re, &str)>> = LazyLock::new(|| {
    vec![
        (Re::new("mn$", ""), "m"),
        (Re::new("^kn", ""), "n"),
        (Re::new("^wr", ""), "r"),
        (Re::new("ph", ""), "f"),
        (Re::new("sch|sh", ""), "s"),
        (Re::new("ck|q", ""), "k"),
        (Re::new("c(?=[eiy])", ""), "s"),
        (Re::new("c", ""), "k"),
        (Re::new("x", ""), "ks"),
        (Re::new("w", ""), "v"),
        (Re::new("(?<=.)h", ""), ""),
        (Re::new("ee|ea|ie|y", ""), "i"),
        (Re::new("oo|ou", ""), "u"),
        (Re::new(r"(.)\1+", ""), r"\1"),
        (Re::new("(?<=..)(?:er|ar|ur|uh|ah|eh)$", ""), "a"),
    ]
});

/// What a list says about somebody after the name. It is no part of it.
pub static STATUS: LazyLock<Re> = LazyLock::new(|| {
    Re::new(
        r"[\W_]*(?:\d{1,2}[:.]\d\d|\d+ (?:unread|new|messages?)|unread|online|offline|typing|today|yesterday|(?:last )?(?:mon|tues|wednes|thurs|fri|satur|sun)day|(?:mon|tue|wed|thu|fri|sat|sun)\b[ ,.]+\d|(?:jan|feb|mar|apr|may|june?|july?|aug|sept?|oct|nov|dec)\w*\.? \d+|\d{1,2}\.? (?:jan|feb|mar|apr|may|jun|jul|aug|sep|oct|nov|dec)\w*|pinned|muted)\b",
        "i",
    )
});

pub static ANSWERS: LazyLock<Re> = LazyLock::new(|| {
    Re::new(
        r"(?:cancel|discard|stay|keep|save|delete|remove|ok|okay|yes|no|continue|go back|leave|close|replace|skip|allow|block|not now|later|retry|try again|don['’]?t)\b",
        "i",
    )
});

pub const ROWS: &[i32] = &[ROW, TREE, DATA];
pub const PRESSABLE: &[i32] = &[
    BUTTON, CHECK, LINK, MENU, RADIO, TAB, SPLIT, ROW, TREE, DATA,
];
pub const KINDS: &[i32] = &[
    BUTTON, CHECK, LINK, MENU, RADIO, TAB, SPLIT, ROW, TREE, DATA, COMBO, EDIT, IMAGE, TEXT,
    CUSTOM, GROUP,
];
/// What the person called it -> (words, control types). A chat is a row in a list.
pub const WHAT: &[(&str, &str, &[i32])] = &[
    (
        "chat",
        "group chat|chat|conversation|contact|group|dm|thread|messages?",
        &[ROW, TREE, DATA, TEXT, LINK, BUTTON],
    ),
    ("link", "links?|hyperlink", &[LINK]),
    (
        "button",
        "button|icon",
        &[BUTTON, CHECK, MENU, RADIO, SPLIT],
    ),
    (
        "field",
        "(?:search |text |input )?(?:box|bar|field)|input",
        &[COMBO, EDIT],
    ),
    ("tab", "tab", &[TAB]),
    (
        "item",
        "menu item|item|option|entry|row|result|article|video|song|channel|playlist|section|heading",
        &[],
    ),
];

fn wanted(what: &str) -> &'static [i32] {
    WHAT.iter()
        .find(|(one, ..)| *one == what)
        .map_or(&[], |(_, _, kinds)| kinds)
}

/// ("Asha Rao", "chat") for "open Asha Rao's chat". None when the words do not name one visible thing.
pub fn request(text: &str) -> Option<(String, &'static str)> {
    let said = polite_tail(router::POLITE.sub("", text.bare()).bare().rstrip(".!?"));
    static ASKS: LazyLock<Re> = LazyLock::new(|| Re::new(&format!(r"{VERB}\s+(.{{2,80}})"), "i"));
    let m = ASKS.full(&said).filter(|_| !said.contains('\n'))?;
    let mut rest = re!(r"^(?:the|my|a|an|on)\s+", "i").sub("", m[1].strip(" .,!?\"'"));
    if re!(r"\s(?:and|then|in|on|inside|using|from|to)\s|[,;:]", "i").has(&rest) {
        // More than one step, or a place to look: that needs planning. But “Add to cart” may be the very name of a button.
        let exact =
            re!(r"(?:click|tap|press|hit)\b", "i").starts(&said) && !re!("[,;:]").has(&rest);
        return exact.then_some((rest, "exact"));
    }
    let mut what = "";
    for (kind, words, _) in WHAT {
        let tail = Re::of(&format!(r"(.+?)(?:'s|’s|s')?\s+(?:{words})"), "i")
            .full(&rest)
            .map(|m| m[1].to_owned());
        let head = || {
            Re::of(
                &format!(r"(?:{words})\s+(?:(?:with|of|for|named|called)\s+)?(.+)"),
                "i",
            )
            .full(&rest)
            .map(|m| m[1].to_owned())
        };
        if let Some(name) = tail.or_else(head) {
            (what, rest) = (*kind, name);
            break;
        }
    }
    let rest = re!(r"^(?:the|my)\s+", "i").sub("", rest.strip(" \"'"));
    (rest.size() >= 2 && !POINTING.has(&rest)).then_some((rest, what))
}

pub fn norm(text: &str) -> String {
    re!(r"[\W_]+").sub(" ", &text.casefold()).squash()
}

pub fn sound(word: &str) -> String {
    let word: String = normal::nfkd(word)
        .chars()
        .filter(|c| !combining(*c))
        .collect();
    SOUNDS
        .iter()
        .fold(word, |word, (pattern, plain)| pattern.sub(plain, &word))
}

/// Every spoken word is another spelling of the saved name's words, in order: Kavin = Kaveen, not Ravi.
pub fn sounds_like(said: &str, saved: &str) -> bool {
    let (want, have) = (norm(said), norm(saved));
    let (want, have) = (want.words(), have.words());
    !want.is_empty()
        && have.len() >= want.len()
        && want.iter().zip(&have).all(|(a, b)| sound(a) == sound(b))
}

/// How close one spoken word is to the first two words of a name: "Asherau" is Asha Rao. The vowels are what gets lost.
///
/// `guess`: equal consonants count for much. Only for a hint, because Marina is not Mary Ann.
pub fn joined(said: &str, saved: &str, guess: bool) -> f64 {
    let (want, have) = (norm(said), norm(saved));
    let (want, have) = (want.words(), have.words());
    if want.len() != 1 || have.len() < 2 {
        return 0.0;
    }
    let (a, b) = (
        sound(want[0]),
        have[..2].iter().map(|word| sound(word)).collect::<String>(),
    );
    if a.size() < 6 || a.first() != b.first() {
        return 0.0;
    }
    let ratio = difflib::Matcher::exact(&a, &b).ratio();
    let bones = |word: &str| re!("[aeiouy]").sub("", word);
    if guess && bones(&a) == bones(&b) && bones(&a).size() > 1 && ratio > 0.65 {
        ratio.max(0.9)
    } else {
        ratio
    }
}

/// How close two names sound, from 0 to 1. "Kaveen Enna" is .9 like "Kaveen Anna", .7 like "Kaveen Kumar".
pub fn alike(said: &str, saved: &str, guess: bool) -> f64 {
    let (want, have) = (norm(said), norm(saved));
    let (want, have) = (want.words(), have.words());
    let all = |words: &[&str]| {
        words
            .iter()
            .map(|word| sound(word))
            .collect::<Vec<_>>()
            .join(" ")
    };
    let (a, b) = (all(&want), all(&have[..want.len().min(have.len())]));
    if a.size() < 6 || a.first() != b.first() {
        return 0.0;
    }
    difflib::Matcher::exact(&a, &b)
        .ratio()
        .max(joined(said, saved, guess))
}

/// How well a control's title answers to a spoken name. 0 = not at all.
pub fn fit(name: &str, title: &str, kind: i32) -> f64 {
    let (want, have) = (norm(name), norm(title));
    if want.is_empty() || have.is_empty() {
        return 0.0;
    }
    if want == have {
        return 4.0;
    }
    if have.starts_with(&format!("{want} ")) {
        let after = title.bare().tail(name.size() as isize).lbare().first();
        return if after.is_some_and(|c| c.is_alpha()) {
            2.5
        } else {
            3.0
        }; // "Asha Rao, 2 unread" before "Asha Rao Work"
    }
    if kind != TEXT
        && have.size() <= 6 * want.size()
        && Re::of(&format!(r"(?<!\w){}(?!\w)", escape(&want)), "").has(&have)
    {
        return 1.0;
    }
    // Speech can misspell a name. Below 1: used only when nothing fits better.
    let start = have
        .words()
        .into_iter()
        .take(want.words().len())
        .collect::<Vec<_>>()
        .join(" ");
    if want.size() >= 3 && sounds_like(name, title)
        || want.size() >= 10 && difflib::ratio(&want, &start) >= 0.92
    {
        return 0.8 + difflib::ratio(&want, &have) * 0.1;
    }
    0.0
}

/// Something on the screen that answers to a name.
#[derive(Clone, Debug, PartialEq)]
pub struct Hit {
    pub row: Row,
    /// Its place among the entries.
    pub at: usize,
    pub fit: f64,
    /// The line of a list that it lies in.
    pub holder: Option<usize>,
    /// (not of the wanted kind, how well it fits, not in a list, nothing to press)
    pub rank: Option<(bool, f64, bool, bool)>,
}

/// The one visible item a person means by `name`, or None.
///
/// In a list, only the row's own name counts. A message that mentions somebody is not their chat.
pub fn choose(entries: &[Row], name: &str, area: Area, what: &str) -> Option<Hit> {
    answers(entries, name, area, what).into_iter().next()
}

/// The items that carry the very name of the chosen one and are as good as it: "Reply" under each comment.
pub fn equals(entries: &[Row], name: &str, area: Area, what: &str) -> Vec<Hit> {
    let mut found = answers(entries, name, area, what);
    let Some(first) = found.first().cloned() else {
        return vec![];
    };
    // How close a misheard name is decides nothing.
    let rank = |e: &Hit| {
        e.rank
            .map(|(a, fit, b, c)| (a, (e.fit >= 1.0).then_some(fit), b, c))
    };
    if first.fit < 1.0 {
        // a misheard name fits the text in a line as well as the line. The lines are what is meant
        let mut lines: Vec<((bool, usize), Hit)> = vec![];
        for (n, e) in found.iter().enumerate() {
            let (key, row, at) = match e.holder {
                Some(at) => ((true, at), entries[at].clone(), at),
                None => ((false, n), e.row.clone(), e.at),
            };
            if ROWS.contains(&row.kind) {
                let line = Hit {
                    row,
                    at,
                    holder: None,
                    ..e.clone()
                };
                match lines.iter_mut().find(|(k, _)| *k == key) {
                    Some(one) => one.1 = line,
                    None => lines.push((key, line)),
                }
            }
        }
        if lines.len() > 1 {
            found = vec![first.clone()];
            found.extend(
                lines
                    .into_iter()
                    .map(|(_, e)| e)
                    .filter(|e| !inside(first.row.rect, e.row.rect)),
            );
        }
    }
    let like = |e: &Hit| {
        let both = |x: f64, y: f64| e.fit == x && first.fit == y || e.fit == y && first.fit == x;
        let but = |e: &Hit| e.rank.map(|(a, _, b, c)| (a, b, c));
        rank(e) == rank(&first) || both(2.5, 3.0) && but(e) == but(&first)
    };
    let mut apart: Vec<Hit> = vec![];
    for e in &found {
        let other = norm(&e.row.title) != norm(&first.row.title);
        // “Asha” is Asha Rao as much as Asha Rao Work. Of links and buttons that begin alike the first is meant.
        if other && (!ROWS.contains(&e.row.kind) || what == "exact" || !as_good(name, &first, e)) {
            continue;
        }
        let covered = |o: &Hit| {
            inside(e.row.rect, o.row.rect)
                || inside(o.row.rect, e.row.rect)
                || e.holder.is_some() && e.holder == o.holder
        };
        if (e.fit >= 1.0 || other || first.fit < 1.0) && like(e) && !apart.iter().any(covered) {
            apart.push(e.clone());
        }
    }
    apart
}

/// Whether a name means this other line as much as the first one.
fn as_good(name: &str, first: &Hit, other: &Hit) -> bool {
    if first.fit < 1.0 && other.fit < 1.0 {
        let word = |e: &Hit| norm(&e.row.title).words().first().map(|w| (*w).to_owned());
        return word(first) == word(other);
    }
    let status = |e: &Hit| STATUS.starts(e.row.title.bare().tail(name.size() as isize));
    if first.fit == 3.0 && other.fit == 2.5 && status(other) && !status(first) {
        return true; // “Tom, Ana, Leo” and “Tom yesterday hi”
    }
    first.fit == other.fit
        && (first.fit == 1.0
            || first.fit == 2.5
            || first.fit == 3.0 && (status(other) || !status(first)))
}

/// A question that came up with a click, such as “Discard your draft?”, in words for the person. "" when none did.
pub fn question(before: &[Row], after: &[Row]) -> String {
    let known: Vec<(i32, String)> = before.iter().map(|e| (e.kind, norm(&e.title))).collect();
    let mut new: Vec<&Row> = after
        .iter()
        .filter(|e| !e.title.is_empty() && !known.contains(&(e.kind, norm(&e.title))))
        .collect();
    let asks = new
        .iter()
        .find(|e| {
            (e.kind == TEXT || e.kind == GROUP)
                && re!(r#"\w[”\"')]?\?(?:\s|$)"#).has(&e.title)
                && e.title.size() <= 160
        })
        .map_or(String::new(), |e| e.title.bare().to_owned());
    // The page may have had a “Cancel” already. One at another place is another one.
    let place = |e: &Row| (norm(&e.title), e.rect[0], e.rect[1]);
    let places: Vec<_> = before.iter().map(place).collect();
    for e in after {
        if !e.title.is_empty()
            && !new.contains(&e)
            && ANSWERS.starts(&e.title)
            && !places.contains(&place(e))
        {
            new.push(e);
        }
    }
    let buttons: Vec<String> = unique(
        new.iter()
            .filter(|e| {
                (e.kind == BUTTON || e.kind == LINK && ANSWERS.starts(&e.title))
                    && !["close", "minimize", "maximize", "restore"]
                        .contains(&norm(&e.title).as_str())
            })
            .map(|e| e.title.bare().to_owned()),
    );
    // Without an answer among them it is a message that asks something, beside new buttons of the page.
    if asks.is_empty()
        || !(2..=5).contains(&buttons.len())
        || !buttons.iter().any(|b| ANSWERS.starts(b))
        || !withheld(&asks, "").is_empty()
    {
        return String::new();
    }
    // “Yes” and “No” said aloud could come back through the microphone as the answer.
    if buttons
        .iter()
        .any(|b| re!(r"(?:yes|no|ok|okay)\b", "i").starts(b))
    {
        return format!(" It asks: “{asks}”");
    }
    let last = buttons.len() - 1;
    format!(
        " It asks: “{asks}” You can say {} or {}.",
        buttons[..last].join(", "),
        buttons[last]
    )
}

/// Everything that answers to the name, the best one first.
pub fn answers(entries: &[Row], name: &str, area: Area, what: &str) -> Vec<Hit> {
    let [left, top, right, bottom] = area;
    let window: Rect = [left, top, right - left, bottom - top];
    let seen: Vec<usize> = (0..entries.len())
        .filter(|&n| {
            let e = &entries[n];
            e.rect[2].min(e.rect[3]) > 3
                && KINDS.contains(&e.kind)
                && e.enabled
                && inside(e.rect, window)
        })
        .collect();
    let size = |rect: Rect| i64::from(rect[2]) * i64::from(rect[3]);
    let rows: Vec<usize> = seen
        .iter()
        .copied()
        .filter(|&n| ROWS.contains(&entries[n].kind))
        .collect();
    let wanted = wanted(what);
    let smallest = |holders: Vec<usize>| holders.into_iter().min_by_key(|&n| size(entries[n].rect));
    let mut found = vec![];
    for &n in &seen {
        let e = &entries[n];
        let fit = fit(name, &e.title, e.kind);
        if fit == 0.0 || what == "exact" && fit < 4.0 {
            continue;
        }
        let [x, y, _, h] = e.rect;
        if e.kind == GROUP
            && (fit < 4.0
                || size(e.rect) as f64 > 0.2 * f64::from(right - left) * f64::from(bottom - top))
        {
            continue;
        }
        let line = ROWS.contains(&e.kind);
        let mut holder = None;
        if !line {
            holder = smallest(
                rows.iter()
                    .copied()
                    .filter(|&r| {
                        inside(e.rect, entries[r].rect) && size(entries[r].rect) > size(e.rect)
                    })
                    .collect(),
            );
            if let Some(row) = holder.map(|r| &entries[r])
                && !norm(&row.title).starts_with(&norm(&e.title))
            {
                let [_, ry, _, rh] = row.rect;
                if f64::from(rh) > 2.2 * f64::from(h)
                    && f64::from(y) + f64::from(h) / 2.0 > f64::from(ry) + f64::from(rh) / 2.0
                {
                    continue; // the second line of a row: a preview, not the row's name
                }
            }
        }
        let rank = (
            !wanted.is_empty() && !wanted.contains(&e.kind),
            -xenode_py::number::round_to(fit, 2),
            !(holder.is_some() || line),
            !PRESSABLE.contains(&e.kind),
        );
        let hit = Hit {
            row: e.clone(),
            at: n,
            fit,
            holder,
            rank: Some(rank),
        };
        found.push(((rank.0, rank.1, rank.2, rank.3, y.div_euclid(8), x), hit));
    }
    if what == "field" && !found.iter().any(|(_, f)| wanted.contains(&f.row.kind)) {
        return vec![];
    }
    if found.is_empty() && what != "field" && what != "exact" {
        // A misheard name: taken only when it is much closer to one name than to any other.
        let mut near: Vec<(f64, usize, usize)> = seen
            .iter()
            .enumerate()
            .filter(|&(_, &n)| {
                let e = &entries[n];
                (PRESSABLE.contains(&e.kind) || e.kind == TEXT)
                    && norm(&e.title).size() < 4 * name.size()
            })
            .map(|(k, &n)| {
                (
                    -alike(name, &entries[n].title, false),
                    entries[n].title.size(),
                    k,
                )
            })
            .collect();
        near.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1)).then(a.2.cmp(&b.2)));
        if let Some(&(score, _, k)) = near.first().filter(|near| near.0 <= -0.84) {
            let best = &entries[seen[k]];
            let title = |k: usize| norm(&entries[seen[k]].title);
            let first = title(k)
                .words()
                .into_iter()
                .take(norm(name).words().len())
                .collect::<Vec<_>>()
                .join(" ");
            if near[1..]
                .iter()
                .all(|&(other, _, k)| other > score + 0.1 || title(k).starts_with(&first))
            {
                let line = ROWS.contains(&best.kind);
                let hit = |k: usize, holder| Hit {
                    row: entries[seen[k]].clone(),
                    at: seen[k],
                    fit: 0.7,
                    holder,
                    rank: None,
                };
                let holder = if line {
                    None
                } else {
                    smallest(
                        rows.iter()
                            .copied()
                            .filter(|&r| inside(best.rect, entries[r].rect))
                            .collect(),
                    )
                };
                let mut out = vec![hit(k, holder)];
                let same = near[1..].iter().filter(|&&(_, _, k)| {
                    line && ROWS.contains(&entries[seen[k]].kind) && title(k).starts_with(&first)
                });
                out.extend(same.map(|&(_, _, k)| hit(k, None)));
                return out;
            }
        }
    }
    found.sort_by(|(a, _), (b, _)| {
        a.0.cmp(&b.0)
            .then(a.1.total_cmp(&b.1))
            .then((a.2, a.3, a.4, a.5).cmp(&(b.2, b.3, b.4, b.5)))
    });
    found.into_iter().map(|(_, hit)| hit).collect()
}

/// The one text field on screen that is meant for writing, such as a chat's message box. None when unclear.
pub fn writing_place(entries: &[Row], area: Area) -> Option<Hit> {
    let [left, top, right, bottom] = area;
    let window = [left, top, right - left, bottom - top];
    let mut fields: Vec<usize> = (0..entries.len())
        .filter(|&n| {
            let e = &entries[n];
            e.kind == EDIT
                && e.enabled
                && e.rect[2].min(e.rect[3]) > 8
                && inside(e.rect, window)
                && !re!(r"\b(?:search|find|filter|address|url|go to)\b", "i").has(&e.title)
        })
        .collect();
    if fields.len() > 1 {
        fields.retain(|&n| {
            re!(
                r"\b(?:message|type|write|reply|comment|note|compose|body|post|chat|ask)\b",
                "i"
            )
            .has(&entries[n].title)
        });
    }
    let [n] = fields[..] else { return None };
    Some(Hit {
        row: entries[n].clone(),
        at: n,
        fit: 4.0,
        holder: None,
        rank: None,
    })
}
