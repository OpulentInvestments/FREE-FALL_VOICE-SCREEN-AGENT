//! Open or click something on the screen by the name that a person says: a chat, a link, a tab, a button.
//!
//! Windows already knows the names of visible controls, so this needs no model and sends nothing anywhere. The names are read, matched and
//! forgotten; they are never logged.

use crate::{
    Body, Done, Outcome,
    ground::{self, Aim},
    input::How,
    world::World,
};
use serde_json::json;
use std::collections::HashSet;
use xenode_mind::{
    intent::act,
    names::{self, Hit, KINDS},
    rows::{COMBO, EDIT, Rect, Row},
    window::{Area, Window},
};
use xenode_py::Str;
use xenode_screen::{
    Seen,
    picture::Grey,
    windows::{AI_CHATS, asks_to_sign_in},
};

/// Every named control that is on the screen in one window. `more`: kinds that are not looked at else.
pub fn visible(world: &dyn World, win: &Window, more: &[i32]) -> Seen<Vec<Row>> {
    if world.hangs(win.hwnd) {
        return Ok(vec![]); // it would keep the question waiting
    }
    let mut rows = world.rows(win, false)?;
    rows.retain(|row| row.is(KINDS) || row.is(more));
    Ok(rows)
}

/// A window where something may be clicked: not our own, no command line, no chat with an AI that nobody named. A page for signing in only with
/// `sign_in`.
pub fn usable(body: &Body, win: &Window, named: &HashSet<String>, sign_in: bool) -> bool {
    win.pid != body.own
        && body.world.protected(Some(win)).is_none()
        && (sign_in || !asks_to_sign_in(&win.title))
        && win.exe != "explorer.exe"
        && (!AI_CHATS.contains(&&*win.exe) || named.contains(&win.exe))
}

/// What the screen looks like now, in grey. Only compared, never kept.
pub fn grey(world: &dyn World, part: Area) -> Seen<Grey> {
    Ok(world.shot(part, 0, false)?.picture.grey())
}

/// How much of the picture is different, without the thing that was clicked itself.
fn moved(before: &Grey, after: &Grey, [l, t, ..]: Area, [x, y, w, h]: Rect) -> f64 {
    let mut gap = before.difference(after);
    gap.fill([x - l, y - t, x - l + w, y - t + h], 0);
    gap.above(13) as f64 / (gap.wide * gap.high) as f64
}

/// What tells one view from another, without keeping the text of the page.
#[derive(PartialEq)]
struct Sign {
    window: (isize, String),
    headings: usize,
    chosen: bool,
}

fn sign(win: &Window, rows: &[Row], name: &str) -> Sign {
    let want = names::norm(name);
    Sign {
        window: (win.hwnd, win.title.clone()),
        headings: rows
            .iter()
            .filter(|row| names::fit(name, &row.title, row.kind) >= 1.0)
            .count(),
        chosen: rows
            .iter()
            .any(|row| row.selected && names::norm(&row.title).starts_with(&want)),
    }
}

/// How something is found, instead of by its name.
pub type Pick<'a> = &'a dyn Fn(&[Row], Area) -> Option<Hit>;

/// What is to be clicked.
#[derive(Clone)]
pub struct Wish<'a> {
    pub name: &'a str,
    /// What the person called it: “chat”, “tab”, “exact”, …
    pub what: &'a str,
    pub limit: f64,
    /// Seconds that it may take until it is there.
    pub wait: f64,
    /// Chats with an AI that were named.
    pub named: &'a HashSet<String>,
    pub tries: u32,
    pub pick: Option<Pick<'a>>,
    /// The user has chosen this button already.
    pub agreed: bool,
    pub more: &'a [i32],
}

impl<'a> Wish<'a> {
    pub fn new(name: &'a str, named: &'a HashSet<String>) -> Wish<'a> {
        Wish {
            name,
            what: "",
            limit: ground::LIMIT,
            wait: 2.0,
            named,
            tries: 2,
            pick: None,
            agreed: false,
            more: &[],
        }
    }
}

/// Click the visible thing of this name with the real pointer, and look whether something happened. None: it is not on the screen, and nothing
/// was touched. “many”: several have this name, `rows` are they, and nothing was touched either.
pub fn click(body: &Body, wish: &Wish) -> Done<Option<Outcome>> {
    let world = &*body.world;
    let stopped = || Ok(Some(Outcome::new("stopped", "Stopped.")));
    if !wish.agreed && !act(wish.name).is_empty() {
        return Ok(None); // Send, delete, pay, allow: these are asked for in their own way
    }
    let end = body.now() + wish.wait;
    let mut found: Option<(Window, Hit)> = None;
    let mut entries: Vec<Row> = vec![];
    let mut count = usize::MAX;
    while !body.line.halted() {
        if let Some(win) = world
            .foreground()
            .filter(|win| usable(body, win, wish.named, false))
        {
            entries = visible(world, &win, wish.more).unwrap_or_default();
            let hit = match wish.pick {
                Some(pick) => pick(&entries, win.rect),
                None => names::choose(&entries, wish.name, win.rect, wish.what),
            };
            // A name that only sounds alike is taken once the page has stopped growing
            let sure = hit
                .as_ref()
                .is_some_and(|hit| hit.fit >= 1.0 || entries.len() == count);
            found = hit.map(|hit| (win, hit));
            if sure {
                break;
            }
            count = entries.len();
        }
        if body.now() >= end {
            break;
        }
        body.sleep(0.25);
    }
    if body.line.halted() {
        return stopped();
    }
    let Some((win, hit)) = found else {
        return Ok(None);
    };
    if wish.pick.is_none() {
        let same = names::equals(&entries, wish.name, win.rect, wish.what);
        if same.len() > 1 {
            return Ok(Some(many(wish.name, &win, &hit, &same)));
        }
    }
    let row = hit.row.clone();
    let [x, y, w, h] = row.rect;
    let screen = world.screen_of(win.hwnd);
    // Stay on the visible part of a long row
    let [l, t, r, b] = [
        x.max(win.rect[0]),
        y.max(win.rect[1]),
        (x + w).min(win.rect[2]),
        (y + h).min(win.rect[3]),
    ];
    let point = ((l + r).div_euclid(2), (t + b).div_euclid(2));
    // A row also reads out its message: only the name is ever shown or spoken
    let label = if hit.fit >= 4.0 {
        row.title.clone()
    } else if hit.fit >= 1.0 {
        wish.name.to_owned()
    } else {
        let words = row.title.words();
        words[..words.len().min(wish.name.words().len())].join(" ")
    };
    let label = label.strip(" ,;:").head(60).to_owned();
    let (before, picture) = (sign(&win, &entries, &label), grey(world, screen)?);
    let still = |now: &Window| {
        visible(world, now, wish.more).is_ok_and(|rows| {
            now.hwnd == win.hwnd
                && rows.iter().any(|one| {
                    one.title == row.title && one.kind == row.kind && near(one.rect, row.rect)
                })
        })
    };
    let aim = Aim {
        target: "the named item",
        exe: &win.exe,
        point,
        how: How::Click,
        limit: wish.limit,
        still: &still,
    };
    let result = ground::click(body, &aim)?;
    if !result.ok {
        if body.line.halted() {
            return stopped();
        }
        if wish.tries > 0 && result.stale {
            // Nothing was clicked. The list moved or a caption passed over it: look again
            body.sleep(0.3);
            let wish = Wish {
                tries: wish.tries - 1,
                ..wish.clone()
            };
            return click(body, &wish);
        }
        let why = format!(
            "I found {label}, but the screen changed before I could click it. Please say it again."
        );
        return Ok(Some(
            Outcome::new("unverified", why).with("stale", result.stale),
        ));
    }
    if row.is(&[EDIT, COMBO]) {
        return Ok(Some(Outcome::done(format!("The {label} field is ready."))));
    }
    seen(
        body, &win, &entries, &hit, &label, &before, &picture, screen,
    )
    .map(Some)
}

/// Both rectangles are at the same place, but for a few pixels.
pub fn near(a: Rect, b: Rect) -> bool {
    a.iter().zip(b).all(|(p, q)| (p - q).abs() <= 3)
}

fn many(name: &str, win: &Window, hit: &Hit, same: &[Hit]) -> Outcome {
    let equal = same
        .iter()
        .all(|one| names::norm(&one.row.title) == names::norm(&same[0].row.title));
    let head = if equal {
        format!("I see “{}” {} times.", hit.row.title.head(60), same.len())
    } else {
        format!("Several names begin with “{name}”.")
    };
    let rows: Vec<_> = same
        .iter()
        .take(20)
        .map(|one| {
            json!({"title": one.row.title, "kind": one.row.kind, "rect": one.row.rect, "hwnd": win.hwnd})
        })
        .collect();
    Outcome::new("many", head + " Which one do you mean?").with("rows", rows)
}

/// What came of the click.
#[allow(clippy::too_many_arguments)]
fn seen(
    body: &Body,
    win: &Window,
    entries: &[Row],
    hit: &Hit,
    label: &str,
    before: &Sign,
    picture: &Grey,
    screen: Area,
) -> Done<Outcome> {
    let world = &*body.world;
    let app = body.name_of(win);
    let mut start = body.now();
    let (mut share, mut after) = (0.0, None);
    let over = |summary: String, shown: Option<&Vec<Row>>| {
        let asks = shown.map_or(String::new(), |rows| names::question(entries, rows));
        let out = Outcome::done(summary + &asks);
        if asks.is_empty() {
            out
        } else {
            out.with("say", true)
        }
    };
    while body.now() < start + 3.0 && !body.line.halted() {
        body.sleep(0.15);
        if !world.answers(win.hwnd) {
            let mut told = || {
                let now = format!("Waiting for {app}, it does not answer");
                body.emit("progress", [("now", now.into())]);
            };
            if !world.wait_for_app(win.hwnd, &|| body.line.halted(), &mut told)
                && !body.line.halted()
            {
                return Ok(Outcome::new(
                    "unverified",
                    format!(
                        "I clicked {label} once, but {app} does not answer. I can wait, or you can say “close it”."
                    ),
                ));
            }
            start = body.now();
            continue;
        }
        let Some(now) = world.foreground() else {
            continue;
        };
        let Ok(shown) = visible(world, &now, &[]) else {
            continue;
        };
        let new = sign(&now, &shown, label);
        let shown = after.insert(shown);
        if new.window != before.window
            || new.chosen && !before.chosen
            || new.headings > before.headings
        {
            body.emit(
                "verify",
                [("method", "named item".into()), ("p", 1.0.into())],
            );
            return Ok(over(format!("Opened {label}."), Some(shown)));
        }
        share = moved(picture, &grey(world, screen)?, screen, hit.row.rect);
        if share > 0.02 && body.now() > start + 0.9 {
            break;
        }
    }
    let p = (share * 2000.0).round_ties_even() / 100.0;
    body.emit(
        "verify",
        [
            ("method", "picture change".into()),
            ("p", p.min(1.0).into()),
        ],
    );
    if share > 0.002 {
        return Ok(over(format!("Clicked {label}."), after.as_ref()));
    }
    if hit.row.selected || hit.holder.is_some_and(|n| entries[n].selected) {
        return Ok(Outcome::done(format!("{label} is already open.")));
    }
    Ok(Outcome::new(
        "unverified",
        format!("I clicked {label}, but nothing on the screen changed."),
    ))
}
