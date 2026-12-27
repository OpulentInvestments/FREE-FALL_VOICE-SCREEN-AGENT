//! How each thing on a window looks.

use crate::{
    flow::flow,
    item::{Button, Choice, Drop, Item, Look, Role, Switch, Words},
    layout::{Placed, choice_room, face, segment, switch_room},
};
use xenode_float::field::centred;
use xenode_glass::{
    Area, Colour, Path, Rect, WHITE, area, at, between, colours, hex,
    kit::Tone,
    look::{self, Bloom, Mood},
    paint::{Painter, pen, round},
    rect, rgb, rgba, text,
};

/// How a thing is at the moment.
#[derive(Clone, Copy, Debug, Default)]
pub struct State {
    pub hot: bool,
    pub down: bool,
    /// The keyboard has got here with Tab.
    pub ring: bool,
    pub focused: bool,
    /// The knob of a switch on its way, 0 to 1.
    pub knob: f64,
}

/// What everything wears.
#[derive(Clone, Copy, Debug)]
pub struct Wear<'a> {
    pub dark: bool,
    /// Windows itself is dark. It marks the chosen line of a list.
    pub system: bool,
    pub set: &'a str,
    pub reduce: bool,
    pub tone: Tone,
}

impl<'a> Wear<'a> {
    pub fn new(dark: bool, set: &'a str, reduce: bool) -> Wear<'a> {
        Wear {
            dark,
            system: dark,
            set,
            reduce,
            tone: xenode_glass::kit::tone(dark, set),
        }
    }
}

/// The typeface sets the two of “http://” so close that they look like one.
const SLASHES: &str = "/\u{200a}/";

/// Write the lines of a text from the upper edge of `r` on.
fn pour(p: &mut Painter, r: Rect, text: &str, role: Role, ink: Colour, wide: f64, middle: bool) {
    let font = face(role);
    let ascent = font.metrics().ascent;
    for (line, y) in flow(text, &font, wide).lines {
        let line = line.replace("//", SLASHES);
        let left = if middle {
            (r.w - font.advance(&line)) / 2.0
        } else {
            0.0
        };
        p.text(at(r.x + left, r.y + y + ascent), &line, &font, ink);
    }
}

pub fn words(p: &mut Painter, r: Rect, one: &Words, t: &Tone) {
    let [left, top, right, bottom] = one.air.map(f64::from);
    let r = r.adjusted(left, top, -right, -bottom);
    let ink = match one.role {
        Role::Bad => t.bad,
        Role::Small => t.sub,
        _ => t.ink,
    };
    let wide = if one.wrap { r.w } else { 100_000.0 };
    pour(p, r, &one.text, one.role, ink, wide, one.middle);
}

/// A box with soft corners, filled, with an edge, or both. The edge lies inside of it.
pub fn soft(
    p: &mut Painter,
    r: Rect,
    radius: f64,
    fill: Option<Colour>,
    edge: Option<(Colour, f64)>,
) {
    let inside = r.grown(-edge.map_or(0.0, |one| one.1 / 2.0));
    if let Some(fill) = fill {
        p.rounded(inside, radius, fill);
    }
    if let Some((ink, width)) = edge {
        p.outline(inside, radius, &pen(ink, width));
    }
}

/// One line of words beside a sign, in the middle of its height.
fn beside(p: &mut Painter, r: Rect, words: &str, role: Role, ink: Colour, right: bool) {
    let font = face(role);
    let m = font.reaches(words);
    let x = if right {
        r.right() - font.advance(words)
    } else {
        r.x
    };
    p.text(
        at(x, r.y + (r.h - m.height()) / 2.0 + m.ascent),
        words,
        &font,
        ink,
    );
}

/// The title and the words below it, in the middle of the height.
fn told(p: &mut Painter, r: Rect, left: f64, room: f64, title: &str, detail: &str, t: &Tone) {
    let high = |text: &str, role| {
        if text.is_empty() {
            0.0
        } else {
            flow(text, &face(role), room).high
        }
    };
    let (first, rest) = (high(title, Role::Text), high(detail, Role::Small));
    let more = if rest > 0.0 { rest + 3.0 } else { 0.0 };
    let top = r.y + (r.h - first - more) / 2.0;
    pour(
        p,
        rect(left, top, room, first),
        title,
        Role::Text,
        t.ink,
        room,
        false,
    );
    if !detail.is_empty() {
        let place = rect(left, top + first + 3.0, room, rest);
        pour(p, place, detail, Role::Small, t.sub, room, false);
    }
}

fn button(p: &mut Painter, r: Rect, one: &Button, s: State, t: &Tone) {
    let hot = s.hot && one.enabled;
    let font = face(Role::Text);
    match one.look {
        Look::Main => {
            let fill = if s.down {
                t.main.darker(112)
            } else if hot {
                t.main.lighter(114)
            } else {
                t.main
            };
            soft(p, r, 9.0, Some(fill), None);
            centred(p, r, &one.title, &font, WHITE);
        }
        Look::Plain => {
            soft(
                p,
                r,
                9.0,
                Some(if hot { t.over } else { t.card }),
                Some((t.line, 1.0)),
            );
            centred(p, r, &one.title, &font, t.ink);
        }
        Look::Quiet => {
            if hot {
                soft(p, r, 8.0, Some(t.over), None);
            }
            centred(p, r, &one.title, &font, if hot { t.ink } else { t.sub });
        }
    }
}

fn switch(p: &mut Painter, r: Rect, one: &Switch, s: State, t: &Tone) {
    let room = switch_room(r.w as i32) as f64;
    told(p, r, r.x + 16.0, room, &one.title, &one.detail, t);
    let knob = rect(r.right() - 16.0 - 38.0, r.centre().y - 11.0, 38.0, 22.0);
    soft(p, knob, 11.0, Some(between(t.off, t.main, s.knob)), None);
    let dot = rect(knob.x + 3.0 + 16.0 * s.knob, knob.y + 3.0, 16.0, 16.0);
    soft(p, dot, 8.0, Some(WHITE), None);
}

fn choice(p: &mut Painter, r: Rect, one: &Choice, s: State, t: &Tone) {
    let ground = if s.hot && !one.on { t.over } else { t.card };
    let edge = if one.on { (t.lit, 1.6) } else { (t.line, 1.0) };
    soft(p, r, 12.0, Some(ground), Some(edge));
    let dot = rect(r.x + 18.0, r.centre().y - 8.0, 16.0, 16.0);
    if one.on {
        soft(p, dot, 8.0, Some(t.main), None);
        soft(p, dot.grown(-5.0), 3.0, Some(WHITE), None);
    } else {
        soft(p, dot, 8.0, None, Some((t.off, 1.4)));
    }
    let room = choice_room(r.w as i32, &one.note);
    told(p, r, r.x + 48.0, room, &one.title, &one.detail, t);
    if !one.note.is_empty() {
        let ink = if one.on { t.lit } else { t.sub };
        beside(
            p,
            r.adjusted(0.0, 0.0, -18.0, 0.0),
            &one.note,
            Role::Small,
            ink,
            true,
        );
    }
}

/// Where the segments of a pick are.
pub fn segments(options: &[String], area_: Area) -> Vec<Area> {
    let mut x = area_.x + 3;
    options
        .iter()
        .map(|one| {
            let wide = segment(one);
            let r = area(x, area_.y + 3, wide, 28);
            x += wide + 2;
            r
        })
        .collect()
}

/// `hot`, `ring`: the segment with the mouse on it, and the one that the keyboard has got to.
pub fn pick(
    p: &mut Painter,
    place: Area,
    one: &crate::item::Pick,
    hot: Option<usize>,
    ring: Option<usize>,
    t: &Tone,
) {
    soft(p, place.fine(), 9.0, Some(t.over), None);
    for (n, (title, r)) in one
        .options
        .iter()
        .zip(segments(&one.options, place))
        .enumerate()
    {
        let (r, on) = (r.fine(), n == one.now);
        if on {
            soft(p, r, 7.0, Some(t.main), None);
        } else if hot == Some(n) {
            soft(p, r, 7.0, Some(t.card), None);
        }
        centred(
            p,
            r,
            title,
            &face(Role::Small),
            if on { WHITE } else { t.ink },
        );
        if ring == Some(n) {
            soft(p, r.grown(-1.0), 7.0, None, Some((t.lit, 1.6)));
        }
    }
}

fn arrow_down(p: &mut Painter, r: Rect, t: &Tone) {
    let (x, y) = (r.right() - 17.0, r.y + r.h / 2.0);
    let mut path = Path::new();
    path.move_to(at(x - 4.0, y - 2.0))
        .line_to(at(x, y + 2.0))
        .line_to(at(x + 4.0, y - 2.0));
    p.stroke(&path, &round(t.sub, 1.5));
}

/// The box in which something is typed or chosen.
pub fn field(p: &mut Painter, r: Rect, focused: bool, t: &Tone) {
    let edge = if focused { t.lit } else { t.line };
    soft(p, r, 9.0, Some(t.field), Some((edge, 1.0)));
}

fn drop(p: &mut Painter, r: Rect, one: &Drop, s: State, t: &Tone) {
    field(p, r, s.focused, t);
    if !one.writes {
        let words = one
            .now
            .and_then(|n| one.options.get(n))
            .map_or("", String::as_str);
        let font = face(Role::Text);
        let room = rect(r.x + 12.0, r.y, r.w - 12.0 - 40.0, r.h);
        beside(
            p,
            room,
            &font.elided(words, room.w),
            Role::Text,
            t.ink,
            false,
        );
    }
    arrow_down(p, r, t);
}

/// Where the letters of a field and of a list stand that can be written into.
pub fn typed(r: Rect, writes: bool) -> Rect {
    if writes {
        rect(r.x + 16.0, r.y + 8.0, r.w - 12.0 - 40.0 - 8.0, r.h - 16.0)
    } else {
        rect(r.x + 12.0, r.y + 8.0, r.w - 24.0, r.h - 16.0)
    }
}

pub fn line_look(secret: bool, writes: bool, t: &Tone) -> xenode_float::line::Look {
    let mut font = face(Role::Text);
    font.kerning = writes; // an address is read letter by letter
    xenode_float::line::Look {
        font,
        ink: t.ink,
        quiet: Colour { a: 0x8080, ..t.ink },
        chosen: t.main,
        chosen_ink: WHITE,
        secret,
    }
}

/// Closes the window it stands on.
pub fn cross(p: &mut Painter, r: Rect, s: State, t: &Tone) {
    if s.hot {
        soft(p, r, 8.0, Some(t.over), None);
    }
    let (c, pen) = (r.centre(), round(if s.hot { t.ink } else { t.sub }, 1.4));
    for a in [1.0, -1.0] {
        let mut path = Path::new();
        path.move_to(at(c.x - 4.4, c.y - 4.4 * a))
            .line_to(at(c.x + 4.4, c.y + 4.4 * a));
        p.stroke(&path, &pen);
    }
    if s.ring {
        soft(p, r.grown(-1.0), 9.0, None, Some((t.lit, 1.6)));
    }
}

/// Everything that is no pick and no line.
pub fn thing(p: &mut Painter, placed: &Placed, s: State, w: &Wear, now: f64) {
    let (r, t) = (placed.area.fine(), &w.tone);
    let mut corner = 9.0;
    match &placed.item {
        Item::Words(one) => return words(p, r, one, t),
        Item::Button(one) => {
            p.save();
            if !one.enabled {
                p.set_opacity(0.45);
            }
            button(p, r, one, s, t);
            p.restore();
        }
        Item::Switch(one) => {
            switch(p, r, one, s, t);
            corner = 11.0;
        }
        Item::Choice(one) => {
            choice(p, r, one, s, t);
            corner = 12.0;
        }
        Item::Dot(one) => {
            if one.on || s.hot {
                let own = colours::get(&one.set);
                let edge = hex(if w.dark { own.work[1] } else { own.main });
                soft(p, r, 21.0, Some(t.over), one.on.then_some((edge, 1.8)));
            }
            let how = Bloom {
                still: true,
                ..Bloom::new(Mood::Working, &one.set)
            };
            look::blossom(p, r.centre(), 27.0, 1.0, how);
            corner = 21.0;
        }
        Item::Page(one) => {
            if one.on || s.hot {
                soft(p, r, 9.0, Some(if one.on { t.over } else { t.back }), None);
            }
            let sign = rect(r.x + 11.0, r.y, 20.0, r.h);
            let ink = if one.on { t.lit } else { t.sub };
            centred(p, sign, &one.sign.to_string(), &text::glyphs(15.0), ink);
            let ink = if one.on { t.ink } else { t.sub };
            beside(
                p,
                r.adjusted(41.0, 0.0, -8.0, 0.0),
                &one.title,
                Role::Text,
                ink,
                false,
            );
        }
        Item::Drop(one) => return drop(p, r, one, s, t),
        Item::Gauge(part) => {
            soft(p, r, 3.0, Some(t.off), None);
            if *part > 0.0 {
                let wide = (r.w * part.min(1.0)).max(6.0);
                soft(p, rect(r.x, r.y, wide, 6.0), 3.0, Some(t.main), None);
            }
            return;
        }
        Item::Flower(size) => {
            let how = Bloom {
                still: w.reduce,
                ..Bloom::new(Mood::Working, w.set)
            };
            return look::blossom(p, r.centre(), *size, now, how);
        }
        Item::Steps { many, now } => {
            let mut x = r.x;
            for n in 0..*many {
                let wide = if n == *now { 18.0 } else { 6.0 };
                let fill = if n == *now { t.main } else { t.off };
                soft(p, rect(x, r.y + 1.0, wide, 6.0), 3.0, Some(fill), None);
                x += wide + 6.0;
            }
            return;
        }
        Item::Point { sign, .. } => {
            let place = rect(r.x + 14.0, r.y, 26.0, r.h);
            return centred(p, place, &sign.to_string(), &text::glyphs(18.0), t.lit);
        }
        Item::Group(_) => {
            soft(p, r, 12.0, Some(t.card), Some((t.line, 1.0)));
            for y in &placed.lines {
                let y = r.y + *y as f64 + 0.5;
                let mut path = Path::new();
                path.move_to(at(r.x + 16.0, y))
                    .line_to(at(r.right() - 16.0, y));
                p.stroke(&path, &pen(t.line, 1.0));
            }
            return;
        }
        _ => return,
    }
    if s.ring {
        soft(p, r.grown(-1.0), corner, None, Some((t.lit, 1.6)));
    }
}

/// The ground of a window: a soft shadow around it, round corners, and a darker part at its left side. `air`: the room for the shadow.
pub fn ground(p: &mut Painter, wide: i32, high: i32, air: i32, side: i32, w: &Wear) {
    const ROUND: f64 = 14.0;
    let t = &w.tone;
    let r = rect(air as f64, air as f64, wide as f64, high as f64);
    let shade = rgba(0, 0, 0, if w.dark { 7 } else { 5 });
    for n in (1..=air - 2).rev().step_by(2) {
        let more = n as f64;
        let down = if n < air - 4 { more + 4.0 } else { more };
        p.rounded(
            r.adjusted(-more, -more + 4.0, more, down),
            ROUND + more,
            shade,
        );
    }
    soft(p, r, ROUND, Some(t.back), None);
    if side > 0 {
        p.save();
        p.clip(&Path::rounded(r, ROUND));
        p.fill_rect(rect(r.x, r.y, side as f64, r.h), t.side);
        p.restore();
    }
    soft(p, r, ROUND, None, Some((t.line, 1.0)));
}

/// The bar at the right side of a part that scrolls. `at`: how far, `high`: of how much.
pub fn bar(view: Area, high: i32, scroll: i32) -> Area {
    let room = view.h - 4;
    let most = (high - view.h).max(1);
    let long = ((view.h as i64 * room as i64) / (most + view.h) as i64).max(32) as i32;
    let free = room - long;
    let place = (scroll as i64 * free as i64 * 2 + most as i64) / (2 * most as i64);
    area(view.x + view.w - 8, view.y + 2 + place as i32, 6, long)
}

/// How high a row of a list or of a menu is: a line of words, and some air.
pub fn row_high() -> i32 {
    face(Role::Text).metrics().height().ceil() as i32 + 14
}

/// The rows of an opened list.
pub mod list {
    use super::*;

    pub const LINE: i32 = 1;
    /// More rows than these are scrolled.
    pub const MOST: usize = 14;

    /// How high the rows are, "" is only a line between two of them.
    pub fn rows(options: &[String]) -> Vec<i32> {
        let row = row_high();
        options
            .iter()
            .map(|one| if one.is_empty() { LINE } else { row })
            .collect()
    }

    pub fn high(options: &[String]) -> i32 {
        rows(options).iter().take(MOST).sum::<i32>() + 10
    }

    /// How far it can be scrolled.
    fn most(options: &[String]) -> i32 {
        (rows(options).iter().sum::<i32>() - high(options) + 10).max(0)
    }

    /// Scroll so far that this row can be seen.
    pub fn reveal(options: &[String], n: usize, scroll: &mut i32) {
        let rows = rows(options);
        let top: i32 = rows.iter().take(n).sum();
        let view = high(options) - 10;
        if top < *scroll {
            *scroll = top;
        } else if top + rows.get(n).unwrap_or(&0) > *scroll + view {
            *scroll = top + rows.get(n).unwrap_or(&0) - view;
        }
        *scroll = (*scroll).clamp(0, most(options));
    }

    /// Scroll by whole rows.
    pub fn roll(options: &[String], by: i32, scroll: &mut i32) {
        *scroll = (*scroll + by * row_high()).clamp(0, most(options));
    }

    /// The row at this height, counted from the upper edge of the window of the list.
    pub fn at(options: &[String], y: f64, scroll: i32) -> Option<usize> {
        let mut top = 5 - scroll;
        for (n, high) in rows(options).into_iter().enumerate() {
            if y >= top as f64 && y < (top + high) as f64 {
                return (!options[n].is_empty()).then_some(n);
            }
            top += high;
        }
        None
    }

    pub fn draw(
        p: &mut Painter,
        wide: i32,
        options: &[String],
        over: Option<usize>,
        scroll: i32,
        w: &Wear,
    ) {
        let t = &w.tone;
        let r = rect(0.0, 0.0, wide as f64, high(options) as f64);
        soft(p, r, 0.0, Some(t.card), Some((t.line, 1.0)));
        let whole: i32 = rows(options).iter().sum();
        let view = area(5, 5, wide - 10, high(options) - 10);
        let bar = whole > view.h;
        p.save();
        p.clip_rect(view.fine());
        let mut y = view.y - scroll;
        for (n, (one, high)) in options.iter().zip(rows(options)).enumerate() {
            let row = area(view.x, y, view.w - if bar { 10 } else { 0 }, high).fine();
            if one.is_empty() {
                p.fill_rect(rect(row.x, row.y - 1.0, row.w, 2.0), rgba(0, 0, 0, 28));
            } else {
                if over == Some(n) {
                    let shade = if w.system {
                        rgba(255, 255, 255, 15)
                    } else {
                        rgba(0, 0, 0, 9)
                    };
                    soft(p, row.grown(-2.0), 4.0, Some(shade), None);
                    let mark = rect(row.x + 3.0, row.y + 7.0, 2.0, row.h - 14.0);
                    soft(p, mark, 1.0, Some(accent(w.system)), None);
                }
                let font = face(Role::Text);
                let room = rect(row.x + 9.0, row.y, row.w - 18.0, row.h);
                beside(p, room, &font.elided(one, room.w), Role::Text, t.ink, false);
            }
            y += high;
        }
        p.restore();
        if bar {
            soft(
                p,
                super::bar(view, whole, scroll).fine(),
                3.0,
                Some(t.off),
                None,
            );
        }
    }

    /// The colour that the user has chosen for Windows.
    fn accent(dark: bool) -> Colour {
        static NOW: std::sync::OnceLock<Option<[Colour; 2]>> = std::sync::OnceLock::new();
        let known = *NOW.get_or_init(crate::sheet::accent);
        known.map_or(
            rgb(0x4c, 0xc2, 0xff),
            |[bright, deep]| if dark { bright } else { deep },
        )
    }
}

/// The menu of the sign beside the clock.
pub mod menu {
    use super::*;

    /// A line of it: its name, its shortcut, and which one it is. None is a fine line.
    pub type Line = Option<(String, String)>;

    pub fn size(lines: &[Line]) -> (i32, i32) {
        let font = face(Role::Text);
        let most = |of: fn(&(String, String)) -> &String| {
            lines
                .iter()
                .flatten()
                .map(|one| font.advance(of(one)))
                .fold(0.0, f64::max)
        };
        let (names, keys) = (most(|one| &one.0), most(|one| &one.1));
        let keys = if keys > 0.0 { keys + 12.0 } else { 0.0 };
        let row = row_high();
        let high: i32 = lines
            .iter()
            .map(|one| if one.is_some() { row } else { 11 })
            .sum();
        ((names + keys).ceil() as i32 + 36 + 14, high + 14)
    }

    pub fn at(lines: &[Line], y: f64) -> Option<usize> {
        let mut top = 7.0;
        for (n, one) in lines.iter().enumerate() {
            let high = if one.is_some() {
                row_high() as f64
            } else {
                11.0
            };
            if y >= top && y < top + high {
                return one.is_some().then_some(n);
            }
            top += high;
        }
        None
    }

    pub fn draw(p: &mut Painter, lines: &[Line], over: Option<usize>, w: &Wear) {
        let (t, (wide, high)) = (&w.tone, size(lines));
        let r = rect(0.0, 0.0, wide as f64, high as f64);
        soft(p, r, 0.0, Some(t.card), Some((t.line, 1.0)));
        let font = face(Role::Text);
        let shortcuts = lines
            .iter()
            .flatten()
            .map(|one| font.advance(&one.1))
            .fold(0.0, f64::max)
            .ceil();
        let mut y = 7.0;
        for (n, one) in lines.iter().enumerate() {
            let Some((name, keys)) = one else {
                p.fill_rect(rect(15.0, y + 5.0, r.w - 30.0, 1.0), t.line);
                y += 11.0;
                continue;
            };
            let row = rect(7.0, y, r.w - 14.0, row_high() as f64);
            if over == Some(n) {
                soft(p, row, 6.0, Some(t.over), None);
            }
            let room = row.adjusted(14.0, 0.0, -22.0, 0.0);
            beside(p, room, name, Role::Text, t.ink, false);
            beside(
                p,
                room.adjusted(room.w - shortcuts - 1.0, 0.0, 0.0, 0.0),
                keys,
                Role::Text,
                t.ink,
                false,
            );
            y += row.h;
        }
    }
}

/// A few words about what the mouse is on.
pub mod tip {
    use super::*;
    use xenode_glass::text::Font;

    /// Windows writes its hints with this one.
    fn font() -> Font {
        Font {
            size: 12,
            ..text::face(12.0, 400).styled(false, "Segoe UI")
        }
    }

    /// `ours`: over a window of the app. Else it looks as Windows wants it.
    pub fn size(words: &str, ours: bool) -> (i32, i32) {
        let wide = font().advance(words).round() as i32;
        if ours {
            (wide + 27, 30)
        } else {
            (wide + 13, 20)
        }
    }

    pub fn draw(p: &mut Painter, words: &str, ours: Option<&Wear>, dark: bool) {
        let (wide, high) = size(words, ours.is_some());
        let r = rect(0.0, 0.0, wide as f64, high as f64);
        let (place, ink) = match ours {
            Some(w) => {
                soft(p, r, 0.0, Some(w.tone.card), Some((w.tone.line, 1.0)));
                (at(13.0, 20.0), w.tone.ink)
            }
            None => {
                let (ground, edge, ink) = if dark {
                    (
                        rgb(0x3c, 0x3c, 0x3c),
                        rgb(0x3c, 0x3c, 0x3c),
                        rgb(0xd4, 0xd4, 0xd4),
                    )
                } else {
                    (rgb(0xf3, 0xf3, 0xf3), rgb(0xe5, 0xe5, 0xe5), rgb(0, 0, 0))
                };
                soft(p, r, 3.0, Some(ground), Some((edge, 1.0)));
                (at(6.0, 15.0), ink)
            }
        };
        p.text(place, words, &font(), ink);
    }
}
