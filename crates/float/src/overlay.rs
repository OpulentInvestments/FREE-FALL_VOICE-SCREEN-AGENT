//! The glass over the screen: the pointer of the agent, its pen, everything it writes and draws, and the ring before something is sent.
//!
//! No click lands on it and no picture of the screen shows it. What is drawn stays until it is changed or erased.

use crate::{
    Act, Float,
    stage::{Monitor, Piece, logical, screen_at},
    thing::{Flight, Kind, Thing},
};
use serde_json::{Value, json};
use xenode_glass::{
    Area, Point, Rect, at,
    look::{self, INK, PAPER},
    paint::{Painter, pen},
    rect,
    text::{self, Font},
};
use xenode_py::text::Str;

/// The pointer.
pub const SIZE: f64 = 22.0;
/// Seconds without work until the pointer goes back into the blossom.
const HOME: f64 = 45.0;

/// Where the pointer is: at home in the blossom, or `Hand`: then it is the pointer of Windows itself.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Mode {
    #[default]
    Home,
    Rest,
    Fly,
    Pen,
    Hand,
}

/// What the task does at the moment.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum State {
    #[default]
    Idle,
    Working,
    Waiting,
    Paused,
    Done,
    Error,
}

/// What comes after a flight.
enum Then {
    Nothing,
    Landed,
    Write(Box<Thing>),
    Home,
}

struct Count {
    at: Point,
    text: String,
    since: f64,
    long: f64,
}

pub struct Overlay {
    /// Drawn, still to be drawn, being drawn, fading away.
    pub things: Vec<Thing>,
    pub queue: Vec<Thing>,
    now: Option<Thing>,
    going: Vec<Thing>,
    pub pos: Point,
    pub mode: Mode,
    state: State,
    until: f64,
    worked: f64,
    touched: f64,
    flight: Option<Flight>,
    then: Then,
    /// The click that waits until the drawn pointer is there.
    token: Option<Value>,
    /// Where the user had left their pointer.
    yours: Option<Point>,
    count: Option<Count>,
    ripples: Vec<(Point, f64)>,
    escape: bool,
    any: bool,
    /// Where the pointers were painted last.
    lay: Vec<Point>,
    /// What was painted anew on each screen the last time.
    dirty: Vec<Area>,
}

impl Default for Overlay {
    fn default() -> Overlay {
        Overlay {
            things: Vec::new(),
            queue: Vec::new(),
            now: None,
            going: Vec::new(),
            pos: Point::default(),
            mode: Mode::Home,
            state: State::Idle,
            until: 0.0,
            worked: 0.0,
            touched: 0.0,
            flight: None,
            then: Then::Nothing,
            token: None,
            yours: None,
            count: None,
            ripples: Vec::new(),
            escape: false,
            any: false,
            lay: Vec::new(),
            dirty: Vec::new(),
        }
    }
}

impl Overlay {
    /// The pointer is not in the blossom.
    pub fn away(&self) -> bool {
        self.mode != Mode::Home
    }

    fn known(&mut self, name: &str) -> Option<&mut Thing> {
        self.things.iter_mut().find(|one| one.name == name)
    }

    fn keep(&mut self, thing: Thing) {
        match self.known(&thing.name) {
            Some(place) => *place = thing,
            None => self.things.push(thing),
        }
    }

    /// The capsule with the ring: above the button, a little to the right.
    fn badge(&self, all: &[Monitor]) -> Option<Rect> {
        let count = self.count.as_ref()?;
        let wide = badge_font().advance(&count.text) + 35.0 + 15.0;
        let g = screen_at(all, count.at).area.fine();
        let mut r = rect(count.at.x + 8.0, count.at.y - 52.0, wide, 32.0);
        r.x = (g.x + 6.0).max(r.x).min(g.right() - wide - 6.0);
        if r.y < g.y + 6.0 {
            r.y = count.at.y + 26.0;
        }
        Some(r)
    }

    pub fn paint(&mut self, p: &mut Painter, part: Rect, all: &[Monitor], buddy: bool, now: f64) {
        for one in self.going.iter().chain(&self.things) {
            if one.area().intersects(part)
                && let Some(end) = one.draw(p, now)
                && self
                    .now
                    .as_ref()
                    .is_some_and(|now| now.name == one.name && now.since == one.since)
            {
                self.pos = end;
            }
        }
        if let (Some(r), Some(count)) = (self.badge(all), &self.count) {
            look::capsule(p, r, 0.0, 1.0);
            let middle = r.centre().y;
            look::ring(
                p,
                at(r.x + 18.0, middle),
                15.0,
                (now - count.since) / count.long,
                2.6,
            );
            let font = badge_font();
            p.text(
                at(r.x + 34.0, middle + font.metrics().cap / 2.0),
                &count.text,
                &font,
                PAPER,
            );
        }
        for (place, since) in &self.ripples {
            let u = (now - since) / 0.34;
            if u > 0.0 {
                for (ink, width) in [(INK, 3.6), (PAPER, 1.8)] {
                    p.circle(
                        *place,
                        5.0 + 17.0 * look::out(u),
                        &pen(ink.solid((0.75 * (1.0 - u)).max(0.0)), width),
                    );
                }
            }
        }
        if let Some(yours) = self.yours {
            look::yours(p, yours);
        }
        if buddy && matches!(self.mode, Mode::Rest | Mode::Fly) {
            let tilt = self.flight.map_or(0.0, |flight| {
                ((flight.at(now + 0.03) - self.pos).x * 0.5).clamp(-16.0, 16.0)
            });
            look::pointer(p, self.pos, SIZE, tilt);
        }
    }
}

fn badge_font() -> Font {
    text::face(14.0, 600)
}

fn around(place: Point) -> Rect {
    rect(place.x - 30.0, place.y - 30.0, 78.0, 78.0)
}

fn number(e: &Value, name: &str) -> f64 {
    e[name].as_f64().unwrap_or(0.0)
}

fn words(e: &Value, name: &str) -> String {
    match &e[name] {
        Value::String(text) => text.clone(),
        Value::Null => String::new(),
        other => other.to_string(),
    }
}

fn flag(e: &Value, name: &str) -> bool {
    match &e[name] {
        Value::Bool(on) => *on,
        Value::Null => false,
        Value::Number(one) => one.as_f64() != Some(0.0),
        Value::String(text) => !text.is_empty(),
        _ => true,
    }
}

/// Whether this name is meant: itself, one that begins like it, or everything.
fn meant(name: &str, wanted: &str) -> bool {
    let name = name.casefold();
    matches!(wanted, "all" | "everything")
        || name == wanted
        || name.starts_with(&format!("{wanted}-"))
}

impl Float {
    pub fn state(&mut self, state: State, now: f64) {
        let o = &mut self.overlay;
        o.state = state;
        o.until = if matches!(state, State::Done | State::Error) {
            now + 1.5
        } else {
            0.0
        };
        if state == State::Working {
            o.worked = now;
        } else {
            self.release(true);
        }
    }

    // ---- the pointer

    /// Where the pointer sets out.
    fn sets_out(&self) -> Point {
        if self.overlay.mode != Mode::Home {
            self.overlay.pos
        } else if self.stage.shown(Piece::Pill) {
            self.pill.centre()
        } else {
            self.stage.pointer()
        }
    }

    /// The drawn pointer flies there.
    fn fly_to(&mut self, target: Point, then: Then, slow: bool, now: f64) {
        let mut flight = Flight::new(
            self.sets_out(),
            target,
            now,
            if slow { "slow" } else { "normal" },
        );
        if !slow {
            flight.long = (flight.long * 1.5).clamp(0.12, 0.26);
        }
        if self.wear.reduce || !self.facts.buddy {
            flight.long = 0.001;
        }
        let o = &mut self.overlay;
        (o.flight, o.mode, o.then, o.worked) = (Some(flight), Mode::Fly, then, now);
    }

    /// The task is about to move the real pointer there, or to click. That pointer looks like the agent's meanwhile.
    pub fn fly(&mut self, e: &Value, now: f64) {
        let all = self.stage.monitors();
        let target = logical(&all, number(e, "x"), number(e, "y"));
        (self.overlay.worked, self.overlay.touched) = (now, now);
        self.overlay.token = flag(e, "flight").then(|| e["flight"].clone());
        let Some(target) = target else {
            return self.land(false);
        };
        if self.overlay.token.is_some() {
            // The click waits for the pointer that is drawn
            return self.fly_to(target, Then::Landed, true, now);
        }
        if !self.facts.buddy {
            return;
        }
        if self.overlay.mode != Mode::Hand {
            let place = if e.get("from_x").is_some() {
                logical(&all, number(e, "from_x"), number(e, "from_y"))
            } else {
                Some(self.stage.pointer())
            };
            if self.stage.dress(screen_at(&all, target).ratio) {
                let o = &mut self.overlay;
                (o.yours, o.mode, o.flight) = (place, Mode::Hand, None);
            }
        }
        self.overlay.pos = target;
        if self.overlay.mode != Mode::Hand {
            return self.fly_to(target, Then::Nothing, false, now);
        }
        if !matches!(e["verb"].as_str(), Some("scroll" | "drag" | "ahead")) {
            self.overlay.ripples.push((target, now + 0.1));
        }
    }

    /// The click that waited may come, or may not.
    fn land(&mut self, well: bool) {
        if let Some(id) = self.overlay.token.take() {
            self.acts
                .push(Act::Send(json!({"cmd": "landed", "id": id, "ok": well})));
        }
    }

    /// The pointer of Windows belongs to the user again, and is where they had left it. The agent's stays where it was, drawn.
    pub fn release(&mut self, back: bool) {
        if self.overlay.mode != Mode::Hand {
            return;
        }
        self.stage.undress(false);
        if let (true, Some(yours)) = (back, self.overlay.yours) {
            let (x, y) = screen_at(&self.stage.monitors(), yours).physical(yours);
            self.stage.move_pointer(x, y);
        }
        (self.overlay.yours, self.overlay.mode) = (None, Mode::Rest);
    }

    // ---- drawing

    /// Something to draw, change or erase. Places and sizes come in pixels of the screen.
    pub fn ink(&mut self, e: &Value, now: f64) {
        if e["do"] == "erase" {
            let name = words(e, "name");
            return self.erase(if name.is_empty() { "all" } else { &name }, now);
        }
        if !self.facts.drawing || self.facts.preview && !flag(e, "shown") {
            return;
        }
        let Some(mut made) = self.thing(e) else {
            return;
        };
        let o = &self.overlay;
        let same = |one: &&Thing| one.name == made.name;
        let mut old = o
            .things
            .iter()
            .find(same)
            .or_else(|| o.queue.iter().rev().find(same))
            .cloned();
        if made.name == "answer" && old.is_none() {
            // The reply on the screen: it is changed where it stands
            old = self.caption.lend();
        }
        if let Some(mut old) = old {
            old.old = None;
            made.same(old);
        }
        let o = &mut self.overlay;
        o.queue.retain(|one| one.name != made.name);
        o.queue.push(made);
        o.worked = now;
        self.release(true);
    }

    /// What is to be drawn, from the words of the task. None when it has no place.
    pub fn thing(&self, e: &Value) -> Option<Thing> {
        let all = self.stage.monitors();
        let (kind, name) = (words(e, "kind"), words(e, "name"));
        let place = if e.get("x").is_some() {
            logical(&all, number(e, "x"), number(e, "y"))
        } else {
            None
        };
        let points: Vec<Point> = e["points"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(|one| logical(&all, one[0].as_f64()?, one[1].as_f64()?))
            .collect();
        let long = matches!(kind.as_str(), "line" | "arrow");
        if long && points.len() < 2 || !long && place.is_none() {
            return None;
        }
        let k = screen_at(&all, place.unwrap_or_else(|| points[0])).ratio;
        let or = |name: &str, otherwise: f64| match number(e, name) {
            0.0 => otherwise,
            value => value,
        };
        let text = words(e, "text");
        let mut made = Thing {
            at: place.unwrap_or_default(),
            points,
            whole: text.clone(),
            text,
            size: (or("size", 30.0) / k).clamp(9.0, 220.0),
            ink: look::colour(
                &words(e, "color"),
                if flag(e, "capsule") {
                    "#ffffff"
                } else {
                    "#0b0b0c"
                },
            ),
            width: (or("width", 3.0) / k).max(1.0),
            filled: flag(e, "filled"),
            capsule: flag(e, "capsule"),
            radius: number(e, "radius") / k,
            wide: number(e, "w") / k,
            high: number(e, "h") / k,
            bold: flag(e, "bold"),
            italic: flag(e, "italic"),
            font: words(e, "font").head(40).to_owned(),
            ..Thing::new(
                Kind::named(&kind),
                if name.is_empty() { &kind } else { &name },
            )
        };
        if made.kind == Kind::Text {
            made.keep_on(screen_at(&all, made.at));
            let over = self
                .pill
                .cover(self.field_on_screen())
                .adjusted(-8.0, 0.0, 8.0, 16.0);
            let r = made.bounds(made.size);
            if r.intersects(over) {
                made.at += at(0.0, over.bottom() - r.y); // not below the pill
            }
        }
        Some(made)
    }

    /// One thing, all whose names begin like that, or everything.
    pub fn erase(&mut self, name: &str, now: f64) {
        let name = name.bare().casefold();
        let o = &mut self.overlay;
        let (gone, stays): (Vec<Thing>, Vec<Thing>) = std::mem::take(&mut o.things)
            .into_iter()
            .partition(|one| meant(&one.name, &name));
        o.things = stays;
        o.going.extend(gone.into_iter().map(|one| Thing {
            gone: now,
            old: None,
            ..one
        }));
        o.queue.retain(|one| !meant(&one.name, &name));
        if matches!(name.as_str(), "all" | "everything" | "answer") {
            self.caption.clear(now, self.wear.reduce);
        }
    }

    /// Where the agent's pointer is, in pixels of the screen: it sets out from there.
    pub fn home(&self) -> (i32, i32) {
        let place = self.sets_out();
        screen_at(&self.stage.monitors(), place).physical(place)
    }

    /// What is drawn, for the model: it cannot see it in the pictures.
    pub fn told(&self) -> Vec<Value> {
        let (o, all) = (&self.overlay, self.stage.monitors());
        let there = |name: &str| o.things.iter().any(|one| one.name == name);
        let answer = if there("answer") {
            None
        } else {
            self.caption.lend()
        };
        let now = o.now.iter().filter(|one| !there(&one.name));
        let out: Vec<Value> = o
            .things
            .iter()
            .chain(now)
            .chain(&o.queue)
            .chain(&answer)
            .map(|one| {
                let screen = screen_at(&all, one.points.first().copied().unwrap_or(one.at));
                let pixels = |value: f64| (value * screen.ratio).round_ties_even() as i64;
                let mut spec = json!({
                    "name": one.name,
                    "kind": one.kind.name(),
                    "color": one.ink.name(),
                    "size": pixels(one.size),
                    "width": pixels(one.width),
                    "text": one.whole.head(4000),
                    "capsule": one.capsule,
                    "filled": one.filled,
                    "radius": pixels(one.radius),
                    "w": pixels(one.wide),
                    "h": pixels(one.high),
                });
                if one.bold {
                    spec["bold"] = true.into();
                }
                if one.italic {
                    spec["italic"] = true.into();
                }
                if !one.font.is_empty() {
                    spec["font"] = one.font.as_str().into();
                }
                if one.points.is_empty() {
                    let (x, y) = screen.physical(one.at);
                    (spec["x"], spec["y"]) = (x.into(), y.into());
                } else {
                    let points = one.points.iter().map(|q| screen_at(&all, *q).physical(*q));
                    spec["points"] = points.map(|(x, y)| json!([x, y])).collect();
                }
                spec
            })
            .collect();
        out[out.len().saturating_sub(60)..].to_vec()
    }

    /// Marks from the engine that only answers questions.
    pub fn draw(&mut self, spec: &Value, now: f64) {
        if spec["ev"] == "clear" {
            return self.clear();
        }
        let shape = spec["shape"].as_str().unwrap_or("note");
        let name = format!(
            "mark-{}",
            self.overlay.things.len() + self.overlay.queue.len()
        );
        if matches!(shape, "note" | "answer" | "text" | "label") || spec.get("x").is_none() {
            return self.present(&words(spec, "text"), true, now);
        }
        let n = |name: &str| number(spec, name);
        let (x, y, w, h) = (n("x"), n("y"), n("w"), n("h"));
        let mark = match shape {
            "box" | "rect" => {
                json!({"kind": "box", "name": name, "x": x + w / 2.0, "y": y + h / 2.0,
                "w": w, "h": h, "color": "red", "width": 4})
            }
            "arrow" => {
                let (a, b) = (json!([x, y]), json!([x + w, y + h]));
                let points = if flag(spec, "reverse_x") {
                    json!([b, a])
                } else {
                    json!([a, b])
                };
                json!({"kind": "arrow", "name": name, "points": points, "color": "red", "width": 4})
            }
            _ => {
                let number = spec.get("number").map_or("1".to_owned(), |one| match one {
                    Value::String(text) => text.clone(),
                    other => other.to_string(),
                });
                json!({"kind": "text", "name": name, "x": x + 15.0, "y": y + 15.0, "text": number,
                    "size": 22, "capsule": true, "color": "white"})
            }
        };
        self.ink(&mark, now);
    }

    /// The capsule with the ring beside something that is about to be sent.
    pub fn ring(&mut self, e: &Value, now: f64) {
        if flag(e, "over") {
            self.overlay.count = None;
            return;
        }
        let place = if e.get("x").is_some() {
            logical(&self.stage.monitors(), number(e, "x"), number(e, "y"))
        } else {
            None
        };
        let text = words(e, "text");
        let seconds = number(e, "seconds");
        self.overlay.count = Some(Count {
            at: place.unwrap_or(self.overlay.pos),
            text: if text.is_empty() {
                "Sending".into()
            } else {
                text
            },
            since: now,
            long: if seconds == 0.0 {
                1.0
            } else {
                seconds.max(0.2)
            },
        });
    }

    /// The task is over, or another one begins. What was drawn for the user stays.
    pub fn clear(&mut self) {
        self.land(false);
        let o = &mut self.overlay;
        o.count = None;
        o.ripples.clear();
        if o.mode == Mode::Fly
            && let Some(flight) = o.flight.take()
        {
            (o.pos, o.mode, o.then) = (flight.end, Mode::Rest, Then::Nothing);
        }
    }

    /// Everything off the screen.
    pub fn wipe(&mut self, now: f64) {
        self.clear();
        self.erase("all", now);
    }

    // ---- moving

    pub(crate) fn step_overlay(&mut self, now: f64) {
        let down = self.stage.escape_is_down();
        if down && !self.overlay.escape {
            if !self.facts.task {
                self.wipe(now); // a task presses this key itself, to close a menu
            }
            if self.facts.confirmation {
                self.acts.push(Act::Refuse);
            }
        }
        self.overlay.escape = down;
        let mut areas: Vec<Rect> = Vec::new();
        if self.overlay.until != 0.0 && now >= self.overlay.until {
            (self.overlay.until, self.overlay.state) = (0.0, State::Idle);
        }
        if self.overlay.mode == Mode::Hand
            && now - self.overlay.touched > 0.5
            && (self.stage.pointer() - self.overlay.pos).length() > 14.0
        {
            self.release(false); // the user has taken the mouse
        }
        if let Some(flight) = self.overlay.flight {
            self.overlay.pos = flight.at(now);
            if now >= flight.since + flight.long {
                let o = &mut self.overlay;
                (o.pos, o.flight, o.mode) = (flight.end, None, Mode::Rest);
                match std::mem::replace(&mut o.then, Then::Nothing) {
                    Then::Nothing => {}
                    Then::Landed => self.land(true),
                    Then::Home => o.mode = Mode::Home,
                    Then::Write(one) => self.write(*one, now),
                }
            }
        } else if let Some(one) = &self.overlay.now {
            if one.share(now) >= 1.0 {
                areas.push(one.area());
                let (rest, name) = (one.rest(), one.name.clone());
                let o = &mut self.overlay;
                o.pos = rest;
                if let Some(one) = o.known(&name) {
                    one.old = None;
                }
                (o.now, o.mode) = (None, Mode::Rest);
            }
        } else if !self.overlay.queue.is_empty() {
            let one = self.overlay.queue.remove(0);
            self.caption.taken(&one.name);
            self.fly_to(one.first(), Then::Write(Box::new(one)), false, now);
        } else if self.overlay.mode == Mode::Rest
            && self.overlay.state == State::Idle
            && now - self.overlay.worked > HOME
            && !self.facts.task
        {
            let target = if self.stage.shown(Piece::Pill) {
                self.pill.centre()
            } else {
                self.overlay.pos
            };
            self.fly_to(target, Then::Home, false, now);
        }
        let all = self.stage.monitors();
        let o = &mut self.overlay;
        areas.extend(o.now.as_ref().map(Thing::area));
        // The pointers: painted anew only when they have moved
        let mut lay: Vec<Point> = Vec::new();
        if matches!(o.mode, Mode::Rest | Mode::Fly) {
            lay.push(o.pos);
        }
        lay.extend(o.yours);
        if lay != o.lay {
            areas.extend(lay.iter().chain(&o.lay).map(|one| around(*one)));
            o.lay = lay;
        }
        areas.extend(o.going.iter().map(Thing::area));
        o.going.retain(|one| now - one.gone <= 0.24);
        o.ripples.retain(|one| now - one.1 < 0.34);
        areas.extend(o.ripples.iter().map(|one| Rect::around(one.0, 40.0, 40.0)));
        areas.extend(
            o.badge(&all)
                .map(|one| one.adjusted(-14.0, -14.0, 14.0, 18.0)),
        );
        if o.count
            .as_ref()
            .is_some_and(|one| now - one.since > one.long + 0.25)
        {
            o.count = None;
        }
        let any = !o.things.is_empty()
            || o.now.is_some()
            || !o.going.is_empty()
            || !o.ripples.is_empty()
            || o.count.is_some()
            || o.yours.is_some()
            || !matches!(o.mode, Mode::Home | Mode::Hand) && self.facts.buddy;
        if any || o.any {
            self.renew(&all, &areas, any);
        }
        self.overlay.any = any;
    }

    /// Paint anew what has changed on each screen.
    fn renew(&mut self, all: &[Monitor], areas: &[Rect], any: bool) {
        self.overlay.dirty.resize(all.len(), Area::default());
        for (n, screen) in all.iter().enumerate() {
            let (piece, whole) = (Piece::Glass(n), screen.area);
            let area = areas.iter().fold(Area::default(), |sum, one| {
                sum.united(one.whole().common(whole).moved(-whole.x, -whole.y))
            });
            let area = if area.empty() { Area::default() } else { area };
            if !any {
                if self.stage.shown(piece) {
                    self.stage.hide(piece);
                }
            } else if !self.stage.shown(piece) {
                self.stage.place(piece, whole);
                if self.stage.show(piece) {
                    self.dirty(piece, None);
                }
            } else {
                let both = area.united(self.overlay.dirty[n]);
                if !both.empty() {
                    self.dirty(piece, Some(both));
                }
            }
            self.overlay.dirty[n] = area;
        }
    }

    /// The pen is there: it begins.
    fn write(&mut self, mut one: Thing, now: f64) {
        let o = &mut self.overlay;
        one.begin(now, 1.0 + (o.queue.len() as f64 * 0.35).min(5.0));
        o.keep(one.clone());
        (o.now, o.mode) = (Some(one), Mode::Pen);
    }
}
