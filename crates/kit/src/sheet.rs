//! A window of the app: rounded, with a soft shadow, moved by its upper edge. It knows what is on it, what the mouse and the keyboard are at,
//! and what is typed. What happens with that is up to its owner, who is told with `Did`.

use crate::{
    item::{Item, Line},
    layout::{Placed, Plan, plan},
    paint::{self, State, Wear, list},
};
use std::collections::BTreeMap;
use windows::Win32::System::Registry::{HKEY_CURRENT_USER, RRF_RT_REG_BINARY, RegGetValueW};
use xenode_float::{
    Input,
    entry::{After, Entry, Key},
    line,
    stage::Shape,
};
use xenode_glass::{
    Area, Colour, Point, Rect, area, at,
    paint::{Canvas, Painter, Picture},
    rgb,
};

/// Room around the window for its shadow.
pub const AIR: i32 = 20;
/// The part at the top by which it is moved.
const EDGE: f64 = 58.0;
/// Seconds that the knob of a switch is on its way.
const GLIDE: f64 = 0.14;

/// What the user has done. The names are those of the items.
#[derive(Clone, Debug, PartialEq)]
pub enum Did {
    Press(String),
    Turn(String, bool),
    Pick(String, usize),
    /// Something else stands in a line now.
    Type(String, String),
    /// Enter was pressed in it.
    Enter(String),
    /// The keyboard has left it.
    Leave(String),
    Close,
    /// The window is to be moved with the mouse.
    Drag,
    /// A key that nobody here wanted.
    Key(Key),
    Copy(String),
    Paste(String),
}

struct Typed {
    entry: Entry,
    /// The text that the owner gave the last time.
    given: String,
    scroll: i32,
}

#[derive(Clone, Copy)]
struct Knob {
    from: f64,
    to: f64,
    since: f64,
}

impl Knob {
    fn at(self, now: f64) -> f64 {
        let t = ((now - self.since) / GLIDE).clamp(0.0, 1.0);
        self.from + (self.to - self.from) * (1.0 + (t - 1.0).powi(3))
    }
}

/// An opened list.
struct Opened {
    id: String,
    options: Vec<String>,
    over: Option<usize>,
    scroll: i32,
}

pub struct Sheet {
    pub title: String,
    pub wide: i32,
    pub high: i32,
    side: i32,
    items: Item,
    plan: Plan,
    pub scroll: i32,
    /// What the mouse is over, and what it has gone down on.
    over: Option<Target>,
    down: Option<Target>,
    /// What has the keyboard, which segment of it, and whether it got there with Tab.
    focus: Option<String>,
    part: usize,
    ring: bool,
    pub active: bool,
    typed: BTreeMap<String, Typed>,
    knobs: BTreeMap<String, Knob>,
    opened: Option<Opened>,
    /// The bar is held with the mouse: where on it.
    held: Option<f64>,
    blink: f64,
    ground: Option<(f64, bool, String, Picture)>,
    /// When it has to be painted again because something on it moves.
    wake: f64,
    /// Letters that were typed on a list, and when the last one was.
    search: (String, f64),
}

/// One thing, or a part of it.
#[derive(Clone, Debug, PartialEq)]
struct Target {
    id: String,
    part: usize,
}

const CLOSE: &str = "close";
/// The part that scrolls. The keyboard can be there as well, and scrolls it then.
const AREA: &str = "area";
/// Seconds in which more letters belong to the same word that is looked for in a list.
const SEARCH: f64 = 0.4;

/// The name of something that can be pressed or filled in.
pub fn id(item: &Item) -> Option<&str> {
    Some(match item {
        Item::Button(one) => &one.id,
        Item::Switch(one) => &one.id,
        Item::Choice(one) => &one.id,
        Item::Pick(one) => &one.id,
        Item::Dot(one) => &one.id,
        Item::Page(one) => &one.id,
        Item::Line(one) => &one.id,
        Item::Drop(one) => &one.id,
        _ => return None,
    })
}

/// Things of which one counts share the first part of their name: “page/3”, “ai/plan/key”.
fn family(id: &str) -> Option<&str> {
    id.rsplit_once('/').map(|one| one.0)
}

impl Sheet {
    /// `side`: how wide the darker part at the left side is.
    pub fn new(title: &str, wide: i32, high: i32, side: i32) -> Sheet {
        Sheet {
            title: title.to_owned(),
            wide,
            high,
            side,
            items: Item::Stretch(1),
            plan: Plan::default(),
            scroll: 0,
            over: None,
            down: None,
            focus: None,
            part: 0,
            ring: false,
            active: false,
            typed: BTreeMap::new(),
            knobs: BTreeMap::new(),
            opened: None,
            held: None,
            blink: 0.0,
            ground: None,
            wake: f64::MAX,
            search: (String::new(), 0.0),
        }
    }

    /// The size with the shadow.
    pub fn size(&self) -> (i32, i32) {
        (self.wide + 2 * AIR, self.high + 2 * AIR)
    }

    /// Something else is on it now. What has the same name as before keeps the keyboard and what was typed.
    pub fn set(&mut self, items: Item, now: f64) {
        self.items = items;
        self.lay();
        let mut there = Vec::new();
        for one in &self.plan.placed {
            let Some(name) = id(&one.item) else { continue };
            there.push(name.to_owned());
            match &one.item {
                Item::Switch(one) => {
                    let to = one.on as u8 as f64;
                    let knob = self.knobs.entry(one.id.clone()).or_insert(Knob {
                        from: to,
                        to,
                        since: 0.0,
                    });
                    if knob.to != to {
                        *knob = Knob {
                            from: knob.at(now),
                            to,
                            since: now,
                        };
                    }
                }
                Item::Line(Line { id, text, .. }) => keep(&mut self.typed, id, text),
                Item::Drop(one) if one.writes => keep(&mut self.typed, &one.id, &one.text),
                _ => {}
            }
        }
        self.typed.retain(|name, _| there.contains(name));
        self.knobs.retain(|name, _| there.contains(name));
        if self
            .focus
            .as_ref()
            .is_some_and(|one| !there.contains(one) && one != CLOSE && one != AREA)
        {
            self.focus = None;
        }
        if self
            .opened
            .as_ref()
            .is_some_and(|one| !there.contains(&one.id))
        {
            self.opened = None;
        }
    }

    fn lay(&mut self) {
        self.plan = plan(&self.items, area(AIR, AIR, self.wide, self.high));
        self.scroll = self.scroll.clamp(0, self.most());
    }

    /// How far it can be scrolled.
    fn most(&self) -> i32 {
        self.plan
            .view
            .map_or(0, |(view, high)| (high - view.h).max(0))
    }

    /// Everything on it with its place.
    pub fn placed(&self) -> &[Placed] {
        &self.plan.placed
    }

    /// The part that scrolls, and how high all of it is.
    pub fn view(&self) -> Option<(Area, i32)> {
        self.plan.view
    }

    pub fn items(&self) -> &Item {
        &self.items
    }

    // ---- what is typed

    pub fn text(&self, id: &str) -> &str {
        self.typed.get(id).map_or("", |one| one.entry.text())
    }

    pub fn write(&mut self, id: &str, text: &str) {
        if let Some(one) = self.typed.get_mut(id) {
            one.entry.set(text);
            one.given = text.to_owned();
            one.scroll = 0;
        }
    }

    /// What was typed into the lines whose names begin like this is forgotten.
    pub fn forget(&mut self, start: &str) {
        self.typed.retain(|name, _| !name.starts_with(start));
    }

    pub fn focused(&self) -> Option<&str> {
        self.focus.as_deref()
    }

    /// The keyboard goes there.
    pub fn focus(&mut self, id: &str, now: f64) {
        (self.focus, self.part) = (Some(id.to_owned()), 0);
        self.ring = false;
        self.blink = now;
        if let Some(one) = self.typed.get_mut(id) {
            one.entry.choose_all();
        }
    }

    // ---- where things are

    /// Where it is closed.
    pub fn cross(&self) -> Area {
        area(self.wide + 2 * AIR - AIR - 30 - 13, AIR + 13, 30, 30)
    }

    /// The place of a thing as it can be seen, with the scrolling in it.
    fn seen(&self, one: &Placed) -> Area {
        if one.inside {
            one.area.moved(0, -self.scroll)
        } else {
            one.area
        }
    }

    fn find(&self, name: &str) -> Option<&Placed> {
        self.plan
            .placed
            .iter()
            .find(|one| id(&one.item) == Some(name))
    }

    fn target(&self, p: Point) -> Option<Target> {
        let within = |r: Area| r.contains(p.x.floor() as i32, p.y.floor() as i32);
        if within(self.cross()) {
            return Some(Target {
                id: CLOSE.into(),
                part: 0,
            });
        }
        for one in self.plan.placed.iter().rev() {
            let (Some(name), r) = (id(&one.item), self.seen(one)) else {
                continue;
            };
            if one.inside && !self.plan.view.is_some_and(|(view, _)| within(view)) || !within(r) {
                continue;
            }
            let part = match &one.item {
                Item::Pick(pick) => paint::segments(&pick.options, r)
                    .into_iter()
                    .position(within)?,
                Item::Button(button) if !button.enabled => return None,
                _ => 0,
            };
            return Some(Target {
                id: name.into(),
                part,
            });
        }
        None
    }

    /// The box in which the letters of a line stand.
    fn letters(&self, name: &str) -> Option<(Rect, bool, bool)> {
        let one = self.find(name)?;
        let r = self.seen(one).fine();
        match &one.item {
            Item::Line(line) => Some((paint::typed(r, false), line.secret, false)),
            Item::Drop(drop) if drop.writes => Some((paint::typed(r, true), false, true)),
            _ => None,
        }
    }

    fn written(&mut self, name: &str, w: &Wear) {
        if let Some((r, secret, writes)) = self.letters(name)
            && let Some(one) = self.typed.get_mut(name)
        {
            let look = paint::line_look(secret, writes, &w.tone);
            one.scroll = line::follow(r, &one.entry, one.scroll, &look);
        }
    }

    /// Where the caret is, for whatever helps with typing.
    pub fn caret(&self, w: &Wear) -> Option<(Point, f64)> {
        let name = self.focus.as_deref()?;
        let (r, secret, writes) = self.letters(name)?;
        let one = self.typed.get(name)?;
        Some(line::caret(
            r,
            &one.entry,
            one.scroll,
            &paint::line_look(secret, writes, &w.tone),
        ))
    }

    // ---- the list that opens

    /// Where the opened list is, in the places of this window, and what is in it.
    pub fn list(&self) -> Option<Area> {
        let opened = self.opened.as_ref()?;
        let r = self.seen(self.find(&opened.id)?);
        Some(area(r.x, r.y + r.h - 1, r.w, list::high(&opened.options)))
    }

    pub fn draw_list(&self, p: &mut Painter, w: &Wear) {
        if let (Some(opened), Some(r)) = (&self.opened, self.list()) {
            list::draw(p, r.w, &opened.options, opened.over, opened.scroll, w);
        }
    }

    fn open(&mut self, name: &str) {
        if let Some(Item::Drop(one)) = self.find(name).map(|one| one.item.clone()) {
            let mut opened = Opened {
                id: name.to_owned(),
                over: one.now,
                options: one.options,
                scroll: 0,
            };
            if opened.options.is_empty() {
                return;
            }
            reveal(&mut opened);
            self.opened = Some(opened);
        }
    }

    pub fn close_list(&mut self) {
        self.opened = None;
    }

    /// What the user does with the opened list.
    pub fn list_input(&mut self, what: &Input) -> Vec<Did> {
        let Some(opened) = &mut self.opened else {
            return Vec::new();
        };
        match what {
            Input::Move(p) => {
                if let Some(n) = list::at(&opened.options, p.y, opened.scroll) {
                    opened.over = Some(n);
                }
            }
            Input::Wheel(_, by) => list::roll(
                &opened.options,
                -(by * 3.0).round() as i32,
                &mut opened.scroll,
            ),
            Input::Release(p) => {
                if let Some(n) = list::at(&opened.options, p.y, opened.scroll) {
                    let id = opened.id.clone();
                    self.opened = None;
                    return vec![Did::Pick(id, n)];
                }
            }
            _ => {}
        }
        Vec::new()
    }

    // ---- what the user does

    pub fn input(&mut self, what: Input, w: &Wear, now: f64) -> Vec<Did> {
        match what {
            Input::Move(p) => self.moved(p, w),
            Input::Leave => {
                self.over = None;
                Vec::new()
            }
            Input::Press { at, times, shift } => self.pressed(at, times, shift, w, now),
            Input::Release(p) => {
                self.held = None;
                let down = self.down.take();
                match self.target(p) {
                    Some(target) if down.as_ref() == Some(&target) => self.act(&target),
                    _ => Vec::new(),
                }
            }
            Input::Wheel(p, by) => {
                if self.opened.is_none()
                    && self
                        .plan
                        .view
                        .is_some_and(|(view, _)| view.fine().contains(p))
                {
                    // Three lines of 20 for one notch, as everywhere in Windows
                    self.scroll = (self.scroll - (by * 60.0).round() as i32).clamp(0, self.most());
                }
                Vec::new()
            }
            Input::Key { key, shift, ctrl } => self.key(key, shift, ctrl, w, now),
            Input::Text(text) => {
                if self
                    .focus
                    .as_ref()
                    .is_some_and(|one| !self.typed.contains_key(one))
                {
                    return if text == " " {
                        self.press_focused()
                    } else {
                        self.look_for(&text, now)
                    };
                }
                self.type_in(w, now, |entry| {
                    entry.open.clear();
                    entry.insert(&text);
                })
            }
            Input::Shortcut(_) => Vec::new(),
            Input::Open(text) => self.type_in(w, now, |entry| entry.open = text),
            Input::Focus(on) => {
                self.active = on;
                self.blink = now;
                if !on {
                    self.opened = None;
                    if let Some(name) = self
                        .focus
                        .clone()
                        .filter(|one| self.typed.contains_key(one))
                    {
                        return vec![Did::Leave(name)];
                    }
                }
                Vec::new()
            }
        }
    }

    fn moved(&mut self, p: Point, w: &Wear) -> Vec<Did> {
        if let (Some(on), Some((view, high))) = (self.held, self.plan.view) {
            let long = paint::bar(view, high, 0).h;
            let free = (view.h - 4 - long).max(1) as f64;
            let place = p.y - on - (view.y + 2) as f64;
            self.scroll =
                ((place / free * self.most() as f64).round() as i32).clamp(0, self.most());
            return Vec::new();
        }
        if let Some(name) = self.down.as_ref().map(|one| one.id.clone())
            && let Some((r, secret, writes)) = self.letters(&name)
            && let Some(one) = self.typed.get_mut(&name)
        {
            let look = paint::line_look(secret, writes, &w.tone);
            let byte = line::byte_at(r, &one.entry, one.scroll, &look, p.x);
            one.entry.click(byte, true);
            self.written(&name, w);
            return Vec::new();
        }
        self.over = self.target(p);
        Vec::new()
    }

    /// A few words about what the mouse is on.
    pub fn hint(&self) -> Option<String> {
        let target = self.over.as_ref()?;
        if target.id == CLOSE {
            return Some("Close".into());
        }
        match &self.find(&target.id)?.item {
            Item::Dot(one) => Some(xenode_glass::colours::get(&one.set).label.to_owned()),
            _ => None,
        }
    }

    /// How the pointer looks at this place.
    pub fn shape(&self) -> Shape {
        match &self.over {
            None => Shape::Arrow,
            Some(target) => match self.find(&target.id).map(|one| &one.item) {
                Some(Item::Line(_)) => Shape::Text,
                Some(Item::Drop(_)) => Shape::Arrow,
                _ => Shape::Hand,
            },
        }
    }

    fn pressed(&mut self, p: Point, times: u32, shift: bool, w: &Wear, now: f64) -> Vec<Did> {
        if self.opened.take().is_some() {
            return Vec::new(); // a click beside the list only closes it
        }
        if let Some((view, high)) = self.plan.view
            && self.plan.scrolls()
            && p.x >= (view.x + view.w - 10) as f64
            && view.fine().contains(p)
        {
            let bar = paint::bar(view, high, self.scroll);
            if bar.fine().contains(at(bar.x as f64 + 1.0, p.y)) {
                self.held = Some(p.y - bar.y as f64);
            } else {
                // Beside the handle: a whole page further
                let by = if p.y < bar.y as f64 { -view.h } else { view.h };
                self.scroll = (self.scroll + by).clamp(0, self.most());
            }
            return Vec::new();
        }
        let target = self.target(p);
        self.down = target.clone();
        let mut did = Vec::new();
        let before = self.focus.clone();
        match &target {
            Some(target) => {
                (self.focus, self.part) = (Some(target.id.clone()), target.part);
                self.ring = false;
                self.blink = now;
                if let Some((r, secret, writes)) = self.letters(&target.id)
                    && r.grown(8.0).contains(p)
                    && let Some(one) = self.typed.get_mut(&target.id)
                {
                    let look = paint::line_look(secret, writes, &w.tone);
                    let byte = line::byte_at(r, &one.entry, one.scroll, &look, p.x);
                    match times {
                        0 | 1 => one.entry.click(byte, shift),
                        2 => one.entry.choose_word(byte),
                        _ => one.entry.choose_all(),
                    }
                } else if matches!(
                    self.find(&target.id).map(|one| &one.item),
                    Some(Item::Drop(_))
                ) {
                    self.down = None;
                    let id = target.id.clone();
                    self.open(&id);
                }
            }
            None => {
                if self
                    .plan
                    .view
                    .is_some_and(|(view, _)| view.fine().contains(p))
                {
                    (self.focus, self.part, self.ring) = (Some(AREA.into()), 0, false);
                }
                if p.y < AIR as f64 + EDGE {
                    did.push(Did::Drag);
                }
            }
        }
        if let Some(before) =
            before.filter(|one| self.typed.contains_key(one) && self.focus.as_ref() != Some(one))
        {
            did.push(Did::Leave(before));
        }
        did
    }

    /// Something was pressed, with the mouse, the keyboard, or by voice.
    fn act(&mut self, target: &Target) -> Vec<Did> {
        if target.id == CLOSE {
            return vec![Did::Close];
        }
        self.press(&target.id, target.part)
    }

    /// Press it. `part`: which segment of a pick.
    pub fn press(&mut self, name: &str, part: usize) -> Vec<Did> {
        let Some(one) = self.find(name) else {
            return Vec::new();
        };
        match &one.item {
            Item::Button(one) if one.enabled => vec![Did::Press(one.id.clone())],
            Item::Switch(one) => vec![Did::Turn(one.id.clone(), !one.on)],
            Item::Choice(one) => vec![Did::Press(one.id.clone())],
            Item::Dot(one) => vec![Did::Press(one.id.clone())],
            Item::Page(one) if !one.on => vec![Did::Press(one.id.clone())],
            Item::Pick(one) => vec![Did::Pick(one.id.clone(), part)],
            _ => Vec::new(),
        }
    }

    fn press_focused(&mut self) -> Vec<Did> {
        let Some(name) = self.focus.clone() else {
            return Vec::new();
        };
        if name == CLOSE {
            return vec![Did::Close];
        }
        if let Some(Item::Drop(_)) = self.find(&name).map(|one| &one.item) {
            self.open(&name);
            return Vec::new();
        }
        self.press(&name, self.part)
    }

    // ---- the keyboard

    /// Everything that Tab goes to, in its order: the cross, what stands around the part that scrolls, that part, and what is in it. The number
    /// counts segments.
    pub fn stops(&self) -> Vec<(String, usize)> {
        let stop = |one: &Placed| -> Vec<(String, usize)> {
            let Some(name) = id(&one.item) else {
                return Vec::new();
            };
            let many = match &one.item {
                Item::Button(one) => one.enabled as usize,
                Item::Pick(one) => one.options.len(),
                _ => 1,
            };
            (0..many).map(|n| (name.to_owned(), n)).collect()
        };
        let all = &self.plan.placed;
        let first = all.iter().position(|one| one.inside).unwrap_or(all.len());
        let mut found = vec![(CLOSE.to_owned(), 0)];
        found.extend(all[..first].iter().flat_map(stop));
        found.extend(self.plan.view.map(|_| (AREA.to_owned(), 0)));
        found.extend(all[first..].iter().filter(|one| !one.inside).flat_map(stop));
        found.extend(all.iter().filter(|one| one.inside).flat_map(stop));
        found
    }

    /// Whether this one counts, of those that belong together.
    fn is_on(&self, name: &str, part: usize) -> bool {
        self.find(name).is_some_and(|one| match &one.item {
            Item::Choice(one) => one.on,
            Item::Dot(one) => one.on,
            Item::Page(one) => one.on,
            Item::Pick(one) => one.now == part,
            _ => false,
        })
    }

    fn step(&mut self, back: bool, w: &Wear, now: f64) -> Vec<Did> {
        let stops = self.stops();
        let at = self.focus.as_ref().and_then(|one| {
            stops
                .iter()
                .position(|two| two.0 == *one && two.1 == self.part)
        });
        let next = match (at, back) {
            (None, false) => 0,
            (None, true) => stops.len() - 1,
            (Some(n), false) => (n + 1) % stops.len(),
            (Some(n), true) => (n + stops.len() - 1) % stops.len(),
        };
        let before = self
            .focus
            .clone()
            .filter(|one| self.typed.contains_key(one));
        let (name, part) = &stops[next];
        self.focus(name, now);
        (self.part, self.ring) = (*part, true);
        self.show(name);
        self.written(name, w);
        before.map(Did::Leave).into_iter().collect()
    }

    /// Scroll so far that this can be seen.
    pub fn show(&mut self, name: &str) {
        if let (Some(one), Some((view, _))) = (self.find(name), self.plan.view)
            && one.inside
        {
            let r = one.area;
            if r.y - self.scroll < view.y {
                self.scroll = r.y - view.y - 20;
            } else if r.y + r.h - self.scroll > view.y + view.h {
                self.scroll = r.y + r.h - view.y - view.h + 20;
            }
            self.scroll = self.scroll.clamp(0, self.most());
        }
    }

    /// The one of the same family that lies next in this direction. When one of them counts, it is that one from then on.
    fn neighbour(&mut self, name: &str, key: Key) -> Option<Vec<Did>> {
        let own = family(name);
        let from = self.find(name)?.area;
        let middle = |r: Area| {
            (
                (2 * r.x + r.w - 1).div_euclid(2),
                (2 * r.y + r.h - 1).div_euclid(2),
            )
        };
        let (x, y) = middle(from);
        let down = matches!(key, Key::Up | Key::Down);
        let mut best: Option<(i64, String)> = None;
        for one in &self.plan.placed {
            let Some(two) = id(&one.item).filter(|two| *two != name && family(two) == own) else {
                continue;
            };
            let r = one.area;
            let (a, b) = middle(r);
            let there = match key {
                Key::Up => b < y,
                Key::Down => b > y,
                Key::Left => a < x,
                _ => a > x,
            };
            // First what lies in the same row or column, then what is nearest
            let (dx, dy) = ((a - x).abs() as i64, (b - y).abs() as i64);
            let beside = r.x < from.x + from.w - 1 && from.x < r.x + r.w - 1;
            let level = r.y < from.y + from.h - 1 && from.y < r.y + r.h - 1;
            let far = if beside && down {
                (dy << 16) + dx
            } else if level && !down {
                (dx << 16) + dy
            } else {
                (1 << 30) + dx * dx + dy * dy
            };
            if there && best.as_ref().is_none_or(|best| far <= best.0) {
                best = Some((far, two.to_owned()));
            }
        }
        let (_, next) = best?;
        let counts = self.is_on(name, 0);
        (self.focus, self.part, self.ring) = (Some(next.clone()), 0, true);
        self.show(&next);
        Some(if counts {
            self.press(&next, 0)
        } else {
            Vec::new()
        })
    }

    /// The keys on a closed list, and on a few short words of which one counts.
    fn chooses(&mut self, name: &str, key: Key) -> Option<Vec<Did>> {
        match &self.find(name)?.item {
            Item::Pick(one) => {
                let next = match key {
                    Key::Left => self.part.checked_sub(1),
                    Key::Right => Some(self.part + 1).filter(|n| *n < one.options.len()),
                    _ => None,
                }?;
                let counts = one.now == self.part;
                (self.part, self.ring) = (next, true);
                Some(if counts {
                    vec![Did::Pick(name.to_owned(), next)]
                } else {
                    Vec::new()
                })
            }
            Item::Drop(one) => {
                let there = |n: &usize| one.options.get(*n).is_some_and(|one| !one.is_empty());
                let (now, many) = (one.now, one.options.len());
                let next = match key {
                    Key::Up => now.and_then(|now| (0..now).rev().find(there)),
                    Key::Down => (now.map_or(0, |now| now + 1)..many).find(there),
                    Key::Home | Key::PageUp if !one.writes => (0..many).find(there),
                    Key::End | Key::PageDown if !one.writes => (0..many).rev().find(there),
                    _ => return None,
                };
                let next = next.filter(|n| Some(*n) != now);
                Some(
                    next.map(|n| Did::Pick(name.to_owned(), n))
                        .into_iter()
                        .collect(),
                )
            }
            _ => None,
        }
    }

    /// Letters on a closed list choose the next line that begins like that.
    fn look_for(&mut self, text: &str, now: f64) -> Vec<Did> {
        let Some(name) = self.focus.clone() else {
            return Vec::new();
        };
        let Some(Item::Drop(one)) = self.find(&name).map(|one| one.item.clone()) else {
            return Vec::new();
        };
        let more = now - self.search.1 < SEARCH;
        let mut wanted = if more {
            self.search.0.clone()
        } else {
            String::new()
        };
        wanted.push_str(&text.to_lowercase());
        // The same letter once more: the next one with it
        let first = wanted.chars().next();
        let same = wanted.chars().count() > 1 && wanted.chars().all(|one| Some(one) == first);
        let word: String = if same {
            first.into_iter().collect()
        } else {
            wanted.clone()
        };
        self.search = (wanted, now);
        let many = one.options.len();
        let from = one.now.unwrap_or(0) + (word.chars().count() == 1) as usize;
        let found = (0..many)
            .map(|n| (from + n) % many)
            .find(|n| one.options[*n].to_lowercase().starts_with(&word));
        found
            .filter(|n| Some(*n) != one.now)
            .map(|n| Did::Pick(name, n))
            .into_iter()
            .collect()
    }

    fn key(&mut self, key: Key, shift: bool, ctrl: bool, w: &Wear, now: f64) -> Vec<Did> {
        if let Some(opened) = &mut self.opened {
            let step = match key {
                Key::Escape => {
                    self.opened = None;
                    return Vec::new();
                }
                Key::Enter => {
                    let (id, over) = (opened.id.clone(), opened.over);
                    self.opened = None;
                    return over.map(|n| Did::Pick(id, n)).into_iter().collect();
                }
                Key::Up => -1,
                Key::Down => 1,
                _ => return Vec::new(),
            };
            let mut n = opened.over.map_or(-1, |n| n as i32);
            loop {
                n += step;
                match opened.options.get(n.max(-1) as usize) {
                    Some(one) if !one.is_empty() => {
                        opened.over = Some(n as usize);
                        break;
                    }
                    Some(_) => {}
                    None => break,
                }
            }
            reveal(opened);
            return Vec::new();
        }
        if key == Key::Tab {
            return self.step(shift, w, now);
        }
        let Some(name) = self.focus.clone() else {
            return vec![Did::Key(key)];
        };
        if let Some(did) = self.chooses(&name, key) {
            return did;
        }
        if let Some(one) = self.typed.get_mut(&name) {
            let after = one.entry.key(key, shift, ctrl);
            let text = one.entry.text().to_owned();
            self.blink = now;
            self.written(&name, w);
            return match after {
                After::Nothing => Vec::new(),
                After::Changed => vec![Did::Type(name, text)],
                After::Send => vec![Did::Enter(name)],
                After::Escape => vec![Did::Key(Key::Escape)],
                // Nobody gets a key out of the box in which it was pasted
                After::Copy(_) if self.is_secret(&name) => Vec::new(),
                After::Copy(text) => vec![Did::Copy(text)],
                After::Cut(_) if self.is_secret(&name) => vec![Did::Type(name, text)],
                After::Cut(cut) => vec![Did::Copy(cut), Did::Type(name, text)],
                After::Paste => vec![Did::Paste(name)],
            };
        }
        let arrow = matches!(key, Key::Left | Key::Right | Key::Up | Key::Down);
        let one_counts = family(&name).is_some()
            && matches!(
                self.find(&name).map(|one| &one.item),
                Some(Item::Page(_) | Item::Dot(_) | Item::Choice(_))
            );
        let alone = matches!(
            self.find(&name).map(|one| &one.item),
            Some(Item::Button(_) | Item::Switch(_) | Item::Choice(_))
        ) || name == CLOSE;
        if arrow && one_counts {
            if let Some(did) = self.neighbour(&name, key) {
                return did;
            }
        } else if arrow && alone {
            return self.step(matches!(key, Key::Left | Key::Up), w, now);
        }
        // Whatever is left scrolls, when the keyboard is somewhere in the part that does
        let inside = name == AREA || self.find(&name).is_some_and(|one| one.inside);
        let page = self.plan.view.map_or(0, |(view, _)| view.h);
        let by = match key {
            Key::Up => -20,
            Key::Down => 20,
            Key::PageUp => -page,
            Key::PageDown => page,
            _ => return vec![Did::Key(key)],
        };
        if inside {
            self.scroll = (self.scroll + by).clamp(0, self.most());
        }
        Vec::new()
    }

    fn is_secret(&self, name: &str) -> bool {
        self.letters(name).is_some_and(|one| one.1)
    }

    /// Something from the clipboard, for a line.
    pub fn paste(&mut self, name: &str, text: &str, w: &Wear, now: f64) -> Vec<Did> {
        self.focus = Some(name.to_owned());
        self.type_in(w, now, |entry| entry.insert(text))
    }

    fn type_in(&mut self, w: &Wear, now: f64, change: impl FnOnce(&mut Entry)) -> Vec<Did> {
        let Some(name) = self.focus.clone() else {
            return Vec::new();
        };
        let Some(one) = self.typed.get_mut(&name) else {
            return Vec::new();
        };
        change(&mut one.entry);
        let text = one.entry.text().to_owned();
        self.blink = now;
        self.written(&name, w);
        vec![Did::Type(name, text)]
    }

    // ---- painting

    /// It has to be painted again at this time.
    pub fn wake(&mut self, at: f64) {
        self.wake = at;
    }

    pub fn due(&self, now: f64) -> bool {
        now >= self.wake
    }

    /// Whether something on it moves by itself, and in how many seconds it has to be painted again.
    pub fn moves(&self, w: &Wear, blink: f64, now: f64) -> Option<f64> {
        let glides = !w.reduce && self.knobs.values().any(|one| now - one.since < GLIDE);
        let alive = !w.reduce
            && self
                .plan
                .placed
                .iter()
                .any(|one| matches!(one.item, Item::Flower(_)));
        let writes = self.active
            && blink > 0.0
            && self
                .focus
                .as_ref()
                .is_some_and(|one| self.typed.contains_key(one));
        if glides {
            Some(0.016)
        } else if alive {
            Some(0.04)
        } else {
            writes.then(|| blink - (now - self.blink).rem_euclid(blink))
        }
    }

    fn state(&self, one: &Placed, now: f64, w: &Wear) -> State {
        let Some(name) = id(&one.item) else {
            return State::default();
        };
        let here = |target: &Option<Target>| target.as_ref().is_some_and(|one| one.id == name);
        let focused = self.active && self.focus.as_deref() == Some(name);
        State {
            hot: here(&self.over) && (self.down.is_none() || here(&self.down)),
            down: here(&self.down) && here(&self.over),
            ring: focused && self.ring,
            focused: focused || self.opened.as_ref().is_some_and(|one| one.id == name),
            knob: self
                .knobs
                .get(name)
                .map_or(0.0, |one| if w.reduce { one.to } else { one.at(now) }),
        }
    }

    /// `ratio`: how many pixels one step is. `blink`: seconds in which the caret is there, and then away.
    pub fn draw(&mut self, p: &mut Painter, ratio: f64, w: &Wear, blink: f64, now: f64) {
        let fits = |one: &(f64, bool, String, Picture)| {
            one.0 == ratio && one.1 == w.dark && one.2 == w.set
        };
        if !self.ground.as_ref().is_some_and(fits) {
            let (wide, high) = self.size();
            let pixels = |value: i32| (value as f64 * ratio).round() as i32;
            if let Ok(mut canvas) = Canvas::new(pixels(wide), pixels(high)) {
                let all = canvas.whole();
                canvas.paint(all, ratio, |p| {
                    paint::ground(p, self.wide, self.high, AIR, self.side, w)
                });
                self.ground = Some((ratio, w.dark, w.set.to_owned(), canvas.picture()));
            }
        }
        if let Some((.., ground)) = &self.ground {
            p.stamp(ground);
        }
        for name in self.typed.keys().cloned().collect::<Vec<_>>() {
            self.written(&name, w);
        }
        let seen = blink <= 0.0 || ((now - self.blink) / blink).rem_euclid(2.0) < 1.0;
        for inside in [false, true] {
            p.save();
            if let (true, Some((view, _))) = (inside, self.plan.view) {
                p.clip_rect(view.fine());
            }
            for one in self.plan.placed.iter().filter(|one| one.inside == inside) {
                let placed = Placed {
                    area: self.seen(one),
                    ..one.clone()
                };
                let s = self.state(one, now, w);
                match &placed.item {
                    Item::Pick(pick) => {
                        let hot = self
                            .over
                            .as_ref()
                            .filter(|one| one.id == pick.id)
                            .map(|one| one.part);
                        paint::pick(
                            p,
                            placed.area,
                            pick,
                            hot,
                            s.ring.then_some(self.part),
                            &w.tone,
                        );
                    }
                    Item::Line(line) => {
                        paint::field(p, placed.area.fine(), s.focused, &w.tone);
                        self.draw_typed(p, &line.id, &line.hint, s.focused && seen, w);
                    }
                    Item::Drop(drop) => {
                        paint::thing(p, &placed, s, w, now);
                        if drop.writes {
                            self.draw_typed(p, &drop.id, &drop.hint, s.focused && seen, w);
                        }
                    }
                    _ => paint::thing(p, &placed, s, w, now),
                }
            }
            p.restore();
        }
        if let Some((view, high)) = self.plan.view.filter(|_| self.plan.scrolls()) {
            let bar = paint::bar(view, high, self.scroll).fine();
            paint::soft(p, bar, 3.0, Some(w.tone.off), None);
        }
        let over = self.over.as_ref().is_some_and(|one| one.id == CLOSE);
        let s = State {
            hot: over,
            ring: self.active && self.ring && self.focus.as_deref() == Some(CLOSE),
            ..State::default()
        };
        paint::cross(p, self.cross().fine(), s, &w.tone);
    }

    fn draw_typed(&self, p: &mut Painter, name: &str, hint: &str, caret: bool, w: &Wear) {
        if let (Some((r, secret, writes)), Some(one)) = (self.letters(name), self.typed.get(name)) {
            let look = paint::line_look(secret, writes, &w.tone);
            line::draw(
                p,
                r,
                &one.entry,
                one.scroll,
                &look,
                hint,
                caret && self.active,
            );
        }
    }
}

/// The text of a line, unless the user has typed something else since it was given.
fn keep(typed: &mut BTreeMap<String, Typed>, id: &str, text: &str) {
    if let Some(one) = typed.get_mut(id)
        && one.entry.text() == text
    {
        one.given = text.to_owned(); // the owner has only heard of it
    } else if typed.get(id).is_none_or(|one| one.given != text) {
        let mut entry = Entry::default();
        entry.set(text);
        typed.insert(
            id.to_owned(),
            Typed {
                entry,
                given: text.to_owned(),
                scroll: 0,
            },
        );
    }
}

/// Scroll a list so far that the chosen row can be seen.
fn reveal(opened: &mut Opened) {
    if let Some(n) = opened.over {
        list::reveal(&opened.options, n, &mut opened.scroll);
    }
}

/// The accent colour of Windows: for a dark ground, and for a light one.
pub(crate) fn accent() -> Option<[Colour; 2]> {
    let mut bytes = [0u8; 32];
    let mut many = bytes.len() as u32;
    // SAFETY: Windows writes at most as many bytes as there are places.
    let done = unsafe {
        RegGetValueW(
            HKEY_CURRENT_USER,
            windows::core::w!(r"Software\Microsoft\Windows\CurrentVersion\Explorer\Accent"),
            windows::core::w!("AccentPalette"),
            RRF_RT_REG_BINARY,
            None,
            Some(bytes.as_mut_ptr().cast()),
            Some(&mut many),
        )
    };
    let one = |n: usize| rgb(bytes[4 * n], bytes[4 * n + 1], bytes[4 * n + 2]);
    (done.is_ok() && many == 32).then(|| [one(1), one(4)])
}
