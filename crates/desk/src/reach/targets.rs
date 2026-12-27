//! What can be pressed on the screen, and what lies at a place that has no name.

use xenode_float::badges::PAGE;
use xenode_hands::{Body, world::World};
use xenode_mind::{
    intent,
    names::{self, PRESSABLE, ROWS, WHAT},
    rows::{BUTTON, CHECK, COMBO, CUSTOM, DOC, EDIT, HEAD, IMAGE, LINK, Rect, SLIDER, TAB},
    window::Window,
};
use xenode_py::{Str, number::round_to};
use xenode_screen::Seen;

/// Something that can be pressed, or only a place.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Target {
    pub title: String,
    pub kind: i32,
    /// Where it is. None for a mere place.
    pub rect: Option<Rect>,
    /// The part of it that can be seen.
    pub seen: Option<Rect>,
    pub hwnd: isize,
    pub x: i32,
    pub y: i32,
    /// What is done instead of a click: a song is played and checked.
    pub request: String,
    /// What lies at this place, when somebody has looked.
    pub under: Option<Box<Target>>,
}

impl Target {
    /// The control itself, or the one that lies at this place.
    pub fn named(&self) -> &Target {
        self.under.as_deref().unwrap_or(self)
    }

    fn place(&self) -> Rect {
        self.rect.unwrap_or_default()
    }

    /// The part that can be seen, or all of it.
    pub fn shown(&self) -> Rect {
        self.seen.unwrap_or(self.place())
    }
}

/// A press on the inner control does what a press on the one around it does.
pub fn redundant(inner: &Target, outer: &Target) -> bool {
    let (a, b) = (inner.kind, outer.kind);
    let (name, other) = (names::norm(&inner.title), names::norm(&outer.title));
    if a == IMAGE && ![DOC, CUSTOM].contains(&b)
        || a == EDIT && (ROWS.contains(&b) || b == COMBO)
        || name == other && !name.is_empty()
    {
        return true;
    }
    if a == LINK && !inner.title.is_empty() && other.starts_with(&name) {
        return true;
    }
    let ([.., w, h], [.., wide, high]) = (inner.place(), outer.place());
    inner.title.is_empty() && (w as i64 * h as i64) as f64 > 0.6 * wide as f64 * high as f64
}

/// `inner` lies in `outer`, but for two pixels.
pub fn around(outer: Rect, inner: Rect) -> bool {
    let (a, b) = (outer, inner);
    a[0] - 2 <= b[0]
        && a[1] - 2 <= b[1]
        && b[0] + b[2] <= a[0] + a[2] + 2
        && b[1] + b[3] <= a[1] + a[3] + 2
}

fn web(win: &Window) -> bool {
    win.cls.starts_with("Chrome_WidgetWin")
}

/// Everything in a window that can be pressed, from top to bottom.
pub fn targets(world: &dyn World, win: &Window) -> Seen<Vec<Target>> {
    let (k, page) = (world.scale(win.hwnd), web(win));
    let [left, top, wide, high] = world.room();
    let (l, t) = (left.max(win.rect[0]), top.max(win.rect[1]));
    let (r, b) = (
        (left + wide).min(win.rect[2]),
        (top + high).min(win.rect[3]),
    );
    let row_like = |kind: i32| ROWS.contains(&kind);
    let mut kept: Vec<Target> = vec![];
    for row in world.rows(win, false)? {
        let ([x, y, w, h], kind) = (row.rect, row.kind);
        let named = !row.title.is_empty();
        // Only the part that can be seen
        let (w, h) = ((x + w).min(r) - x.max(l), (y + h).min(b) - y.max(t));
        let (x, y) = (x.max(l), y.max(t));
        // A password field says nothing about itself
        if w.min(h) < 4 || !(row.enabled || kind == EDIT && !named) {
            continue;
        }
        let pressed = PRESSABLE.contains(&kind) || [COMBO, EDIT, SLIDER, HEAD].contains(&kind);
        let little = 0.02 * (r - l) as f64 * (b - t) as f64;
        let fits = pressed && (named || !page || !row_like(kind)) // nameless rows of a page are its bullet points
            || kind == DOC && !page
            || kind == IMAGE && 10.0 * k <= w.min(h) as f64 && w.max(h) as f64 <= 72.0 * k
            || kind == CUSTOM && named && ((w as i64 * h as i64) as f64) < little;
        if !fits {
            continue;
        }
        // A file is held by its name, not by the empty rest of its line
        let grip = if win.exe == "explorer.exe" && row_like(kind) {
            (w / 2).min(h * 3 / 2)
        } else {
            w / 2
        };
        let one = Target {
            title: row.title,
            kind,
            rect: Some(row.rect),
            seen: Some([x, y, w, h]),
            hwnd: win.hwnd,
            x: x + grip,
            y: y + h / 2,
            ..Target::default()
        };
        // The control around another one comes first
        let same = |other: &Target| around(other.place(), one.place()) && redundant(&one, other);
        if !kept.iter().any(same) {
            kept.push(one);
        }
    }
    let holds = |n: usize| {
        let mut others = kept.iter().enumerate().filter(|(m, _)| *m != n);
        others.any(|(_, other)| around(kept[n].place(), other.place()))
    };
    let stays: Vec<bool> = (0..kept.len())
        .map(|n| {
            let one = &kept[n];
            let plain = !row_like(one.kind) && one.kind != CUSTOM;
            !one.title.is_empty() || plain || !holds(n)
        })
        .collect();
    let mut stays = stays.into_iter();
    kept.retain(|_| stays.next().unwrap_or(true));
    if kept.len() > PAGE {
        // What lies in a row of a list can wait
        let small: Vec<bool> = kept
            .iter()
            .map(|one| {
                kept.iter().any(|other| {
                    row_like(other.kind)
                        && other.rect != one.rect
                        && around(other.place(), one.place())
                })
            })
            .collect();
        if small.contains(&false) {
            let mut small = small.into_iter();
            kept.retain(|_| !small.next().unwrap_or(false));
        }
    }
    kept.retain(|one| {
        let top = world.window_at(one.x, one.y);
        top.is_some_and(|top| top.hwnd == win.hwnd)
    });
    Ok(kept)
}

/// Line by line, from left to right.
pub fn in_order(mut found: Vec<Target>, k: f64) -> Vec<Target> {
    found.sort_by_key(|one| one.y);
    let mut lines: Vec<Vec<Target>> = vec![];
    for one in found {
        match lines.last_mut() {
            Some(line) if (one.y - line[0].y) as f64 <= 12.0 * k => line.push(one),
            _ => lines.push(vec![one]),
        }
    }
    for line in &mut lines {
        line.sort_by_key(|one| one.x);
    }
    lines.into_iter().flatten().collect()
}

/// The window that the user works in. It may be the desktop or the Start menu.
pub fn front(body: &Body) -> Option<Window> {
    let win = body
        .world
        .foreground()
        .filter(|win| win.pid != body.own)
        .or_else(|| body.front_window())?;
    (!body.world.state(win.hwnd).minimised).then_some(win)
}

/// What can be pressed in a window and in its menus, and why not.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Look {
    pub win: Option<Window>,
    pub found: Vec<Target>,
    pub why: String,
}

/// Look at the window in front, or at the taskbar. It may take a while.
pub fn look(body: &Body, bar: bool) -> Look {
    let world = &*body.world;
    let win = if bar {
        world.shell("Shell_TrayWnd")
    } else {
        front(body)
    };
    let Some(win) = win else {
        return Look {
            why: "There is no open window. Try “show numbers on the taskbar”.".into(),
            ..Look::default()
        };
    };
    if world.protected(Some(&win)).is_some() {
        let why = if world.elevated(win.pid) {
            "This window runs as administrator. My clicks don't arrive there."
        } else {
            "This is a protected window, and I must not work there."
        };
        return Look {
            win: Some(win),
            why: format!("{why} Say “switch to” and the name of an app."),
            ..Look::default()
        };
    }
    let mut found: Vec<Target> = vec![];
    if !bar {
        for one in world.popups(&win) {
            found.extend(targets(world, &one).unwrap_or_default());
        }
    }
    if let Ok(mine) = targets(world, &win) {
        found.extend(mine);
        if web(&win) && found.len() < 25 {
            world.sleep(0.35); // a browser lists its page only after it was asked once
            if let Ok(again) = targets(world, &win) {
                found.retain(|one| one.hwnd != win.hwnd);
                found.extend(again);
            }
        }
    }
    let k = world.scale(win.hwnd);
    Look {
        win: Some(win),
        found: in_order(found, k),
        why: String::new(),
    }
}

/// The controls that answer to a spoken name equally well.
pub fn called(found: &[Target], name: &str, what: &str) -> Vec<Target> {
    let mut fits: Vec<(f64, &Target)> = found
        .iter()
        .map(|one| (round_to(names::fit(name, &one.title, one.kind), 1), one))
        .collect();
    if what == "exact" {
        fits.retain(|one| one.0 >= 4.0);
    }
    let kinds = WHAT
        .iter()
        .find(|one| one.0 == what)
        .map_or(&[][..], |one| one.2);
    if fits
        .iter()
        .any(|(fit, one)| *fit >= 0.8 && kinds.contains(&one.kind))
    {
        fits.retain(|(_, one)| kinds.contains(&one.kind));
    }
    let best = fits.iter().map(|one| one.0).fold(0.0, f64::max);
    let hits: Vec<Target> = fits
        .into_iter()
        .filter(|(fit, _)| best >= 0.8 && *fit == best)
        .map(|(_, one)| one.clone())
        .collect();
    // The chat in the list, not its name above the messages
    let rows: Vec<Target> = hits
        .iter()
        .filter(|one| ROWS.contains(&one.kind))
        .cloned()
        .collect();
    if rows.is_empty() { hits } else { rows }
}

/// What has to be asked before this is clicked: "", "ask", or what the answer has to name. A chat is only opened by it.
pub fn asks(one: &Target, how: &str) -> &'static str {
    let kind = one.kind;
    if ["right", "move"].contains(&how)
        || ROWS.contains(&kind)
        || [TAB, EDIT, COMBO, DOC].contains(&kind)
        || ![BUTTON, CHECK].contains(&kind) && one.title.words().len() > 6
    {
        return "";
    }
    intent::act(&one.title)
}

/// What lies at a place.
#[derive(Clone, Debug, PartialEq)]
pub enum Under {
    /// The window there tells nothing: a game, or the picture of another PC. Nobody knows whether “Pay” is there.
    Unlisted,
    Nothing,
    This(Box<Target>),
}

/// The smallest control at this place.
pub fn under(world: &dyn World, x: i32, y: i32) -> Seen<Under> {
    let Some(win) = world.window_at(x, y) else {
        return Ok(Under::Nothing);
    };
    let all = targets(world, &win)?;
    if all.is_empty() {
        return Ok(Under::Unlisted);
    }
    let small = all
        .into_iter()
        .filter(|one| around(one.place(), [x, y, 1, 1]))
        .min_by_key(|one| one.shown()[2] as i64 * one.shown()[3] as i64);
    Ok(small.map_or(Under::Nothing, |one| Under::This(Box::new(one))))
}
