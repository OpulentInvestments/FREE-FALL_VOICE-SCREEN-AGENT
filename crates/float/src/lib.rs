//! The pieces that float over everything. There is no main window: what the app does shows in the blossom and its pill, what it says in the
//! captions, and what is typed goes into the black field.
//!
//! `Float` owns them all. It is told the time and what the user does, and says with `acts` what somebody else has to do. It never waits.
#![cfg(windows)]

pub mod badges;
pub mod caption;
pub mod entry;
pub mod field;
pub mod line;
pub mod memory;
pub mod overlay;
pub mod pill;
pub mod stage;
pub mod thing;
pub mod win;

use badges::Board;
use caption::{Caption, Spot, There};
use entry::After;
pub use entry::Key;
use field::{Field, Part};
use overlay::Overlay;
use pill::{Around, Pill, TOP};
use serde_json::Value;
use stage::{Monitor, Piece, Stage, screen_at};
use std::collections::BTreeMap;
use xenode_glass::{Area, Point, Rect, area, at, colours, look::Mood};
pub use xenode_mind::product::PRODUCT;

/// How everything looks.
#[derive(Clone, Debug)]
pub struct Wear {
    /// The name of the colour set.
    pub set: String,
    /// Windows wants less movement.
    pub reduce: bool,
}

/// What the desk knows and the pieces need. The desk writes it anew before it calls them.
#[derive(Clone, Copy, Debug)]
pub struct Facts {
    pub closing: bool,
    pub preview: bool,
    /// The welcome is open: nothing else is shown.
    pub welcome: bool,
    pub task: bool,
    /// The plan has something to do, or thinks about it.
    pub busy: bool,
    pub thinking: bool,
    /// The microphone is meant to be on, and is.
    pub wanted: bool,
    pub active: bool,
    /// A question wants a yes or a no.
    pub asks: bool,
    pub confirmation: bool,
    /// A question wants an answer in words.
    pub open_question: bool,
    /// Whether the drawn pointer is shown, and whether something may be drawn.
    pub buddy: bool,
    pub drawing: bool,
}

impl Default for Facts {
    fn default() -> Facts {
        Facts {
            closing: false,
            preview: false,
            welcome: false,
            task: false,
            busy: false,
            thinking: false,
            wanted: false,
            active: false,
            asks: false,
            confirmation: false,
            open_question: false,
            buddy: true,
            drawing: true,
        }
    }
}

/// What somebody else has to do.
#[derive(Clone, Debug, PartialEq)]
pub enum Act {
    /// This was typed. `Float::sent` is to be called afterwards.
    Run(String),
    /// The round button.
    Stopped,
    StopTask,
    /// Silence and Esc are never a yes.
    Refuse,
    Answer(bool),
    Microphone,
    Settings,
    /// For the task process.
    Send(Value),
}

/// What the user does with a window. Places are those of the window.
#[derive(Clone, Debug, PartialEq)]
pub enum Input {
    Move(Point),
    Leave,
    /// `times`: the second and third click at the same place, soon after each other.
    Press {
        at: Point,
        times: u32,
        shift: bool,
    },
    Release(Point),
    /// So many notches away from the user, at this place.
    Wheel(Point, f64),
    Key {
        key: Key,
        shift: bool,
        ctrl: bool,
    },
    /// Ctrl, Alt and this key, by the number that Windows gives it.
    Shortcut(u32),
    Text(String),
    /// Letters that are still being put together.
    Open(String),
    Focus(bool),
}

/// Seconds between two pictures of something that moves.
const FRAME: f64 = 0.016;

/// When something is due.
#[derive(Default)]
struct Due {
    pill: Option<f64>,
    field: Option<f64>,
    /// Typing is over when nothing else happens.
    leave: Option<f64>,
    blink: Option<f64>,
    caption: Option<f64>,
    overlay: Option<f64>,
    /// A look at the window in front.
    watch: Option<f64>,
    /// What stepped aside comes back.
    back: Option<f64>,
    /// Windows that Windows did not want to show: when to try again, and how often.
    again: Vec<(f64, Piece, u32)>,
}

pub struct Float {
    pub stage: Box<dyn Stage>,
    pub wear: Wear,
    pub facts: Facts,
    pub pill: Pill,
    pub field: Field,
    pub caption: Caption,
    pub overlay: Overlay,
    /// Numbers or the grid, one for each screen that has some.
    boards: Vec<Board>,
    pub acts: Vec<Act>,
    /// The last window in front that is not ours: a task starts there.
    pub front: isize,
    /// The mouse is over the round button.
    hot: bool,
    due: Due,
    dirty: BTreeMap<Piece, Option<Area>>,
}

impl Float {
    pub fn new(stage: Box<dyn Stage>) -> Float {
        let mut float = Float {
            stage,
            wear: Wear {
                set: colours::DEFAULT.into(),
                reduce: false,
            },
            facts: Facts::default(),
            pill: Pill::default(),
            field: Field::new(),
            caption: Caption::new(),
            overlay: Overlay::default(),
            boards: Vec::new(),
            acts: Vec::new(),
            front: 0,
            hot: false,
            due: Due::default(),
            dirty: BTreeMap::new(),
        };
        let screen = float.screen();
        float.pill.scale(screen);
        float
    }

    /// Other colours, or another way to move.
    pub fn dress(&mut self, wear: Wear, now: f64) {
        self.wear = wear;
        self.hasten(now);
        for piece in [Piece::Stop, Piece::Field, Piece::Caption] {
            self.dirty(piece, None);
        }
    }

    /// From now on it moves by itself.
    pub fn begin(&mut self, now: f64) {
        self.stage.undress(true); // whatever happened before
        self.due.overlay = Some(now);
        self.due.watch = Some(now + 0.4);
    }

    /// The end: nothing of it stays on the screen, and the pointer of Windows is the usual one.
    pub fn end(&mut self) {
        self.release(true);
        self.stage.undress(false);
        self.cover(Vec::new());
        let screens = self.stage.monitors().len();
        let glass = (0..screens).map(Piece::Glass);
        for piece in [
            Piece::Pill,
            Piece::Stop,
            Piece::Catch,
            Piece::Field,
            Piece::Caption,
        ]
        .into_iter()
        .chain(glass)
        {
            self.stage.hide(piece);
        }
        self.due = Due::default();
    }

    /// The screen with the mouse on it.
    fn screen(&self) -> Monitor {
        screen_at(&self.stage.monitors(), self.stage.pointer())
    }

    fn dirty(&mut self, piece: Piece, part: Option<Area>) {
        self.dirty
            .entry(piece)
            .and_modify(|now| {
                *now = match (*now, part) {
                    (Some(a), Some(b)) => Some(a.united(b)),
                    _ => None,
                }
            })
            .or_insert(part);
    }

    // ---- what the pill says

    /// New words, and the look that goes with them.
    pub fn say(&mut self, words: &str, mood: Option<Mood>, now: f64) {
        self.pill.say(words, mood, now);
        self.hasten(now);
    }

    /// Keys that are held down, "" when none are.
    pub fn sign(&mut self, keys: &str, now: f64) {
        self.pill.sign(keys, now);
        self.hasten(now);
    }

    fn hasten(&mut self, now: f64) {
        if self.wear.reduce {
            // Nothing moves, so it is as wide as it has to be at once
            self.pill.wide = self.pill.aim;
            self.fit();
        } else if self.stage.shown(Piece::Pill) {
            self.due.pill = Some(now + FRAME);
        }
        self.dirty(Piece::Pill, None);
    }

    // ---- where everything is

    /// There are other screens now, or they have another size.
    pub fn screens(&mut self) {
        let before = self.stage.monitors();
        self.stage.look_again();
        let now = self.stage.monitors();
        if before == now {
            return;
        }
        for n in 0..before.len().max(now.len()) {
            self.stage.hide(Piece::Glass(n)); // it comes back with its new size when there is something on it
        }
        self.cover(Vec::new()); // nobody knows whether the numbers are still beside their controls
        if self.stage.shown(Piece::Pill) {
            self.place();
        }
    }

    pub fn place(&mut self) {
        let screen = self.screen();
        self.pill.place(screen);
        self.stage.place(Piece::Pill, self.pill.area);
        self.fit_field();
        self.fit();
    }

    /// The button goes with the end of the pill.
    fn fit(&mut self) {
        self.stage.place(Piece::Stop, self.pill.button());
        self.stage.place(Piece::Catch, self.pill.area);
        self.dirty(Piece::Stop, None);
        self.dirty(Piece::Catch, None);
    }

    /// In the middle below the blossom.
    fn fit_field(&mut self) {
        let k = self.pill.k;
        let mut top = self.pill.area.y as f64 + TOP * k;
        if self.field.shape == field::Shape::Ask
            && self.caption.visible
            && self.caption.spot == Spot::Top
        {
            // The question stands above its buttons
            top = self.caption.area.y as f64 + self.caption.capsule().bottom() + 9.0 * k;
        }
        self.field.fit(k, self.pill.area, top);
        self.stage.place(Piece::Field, self.field.area);
        self.field.follow();
        self.dirty(Piece::Field, None);
    }

    fn field_on_screen(&self) -> Option<Rect> {
        (self.field.shape != field::Shape::None).then(|| {
            let corner = at(self.field.area.x as f64, self.field.area.y as f64);
            self.field.capsule().moved(corner)
        })
    }

    // ---- what stands below the blossom

    fn shows_pill(&self) -> bool {
        self.field.shape == field::Shape::None
    }

    /// Nobody listens and nothing is done.
    fn resting(&self) -> bool {
        let f = &self.facts;
        !self.shows_pill() && !(f.active || f.task || f.busy)
    }

    /// The pill while it listens or works, two buttons for a question that wants a yes or no, and else the black field.
    pub fn arrange(&mut self, now: f64) {
        let f = self.facts;
        if f.closing || f.preview {
            return;
        }
        if self.pill.away || self.pill.full || f.welcome {
            return self.hide();
        }
        let works = f.task || f.busy || f.thinking;
        if !self.stage.shown(Piece::Pill) {
            self.place();
            self.reveal(Piece::Pill, 8, now);
            if !self.stage.shown(Piece::Pill) {
                return;
            }
        }
        let typing = self.field.shape == field::Shape::Open
            && (self.field.focused
                || !self.field.entry.blank()
                || self.due.leave.is_some()
                || !works);
        if f.asks {
            self.take(field::Shape::Ask, now);
        } else if typing {
            // Somebody is typing
        } else if works || f.wanted || f.active {
            self.take(field::Shape::None, now);
        } else {
            self.take(field::Shape::Rest, now);
        }
        self.offer(works, now);
    }

    /// What can be clicked at the moment.
    fn offer(&mut self, works: bool, now: f64) {
        if self.pill.beside {
            return;
        }
        let catch = !works && matches!(self.field.shape, field::Shape::None | field::Shape::Rest);
        for (piece, there) in [(Piece::Stop, self.shows_pill()), (Piece::Catch, catch)] {
            if there != self.stage.shown(piece) {
                self.fit();
                if there {
                    self.reveal(piece, 8, now);
                } else {
                    self.stage.hide(piece);
                    self.dirty(Piece::Pill, None);
                }
            }
        }
        for piece in [Piece::Field, Piece::Stop] {
            if self.stage.shown(piece) {
                self.stage.raise(piece);
            }
        }
    }

    fn hide(&mut self) {
        self.stage.hide(Piece::Pill);
        self.due.pill = None;
        for piece in [Piece::Stop, Piece::Catch, Piece::Field] {
            self.stage.hide(piece);
        }
        if self.field.shape != field::Shape::Open {
            self.field.shape = field::Shape::None;
        }
    }

    /// From the tray: not even the blossom is there. Its shortcut brings it back.
    pub fn put_away(&mut self, on: bool, now: f64) {
        self.pill.away = on;
        self.arrange(now);
    }

    /// Remember the last window in front that is not ours. And while a film or a game fills the screen and nobody listens, nothing lies over it.
    pub fn watch(&mut self, now: f64) {
        let front = self.stage.front();
        if front.window != 0 && !front.own {
            self.front = front.window;
        }
        if front.window == 0 {
            return;
        }
        let f = &self.facts;
        let open = matches!(self.field.shape, field::Shape::Open | field::Shape::Ask);
        let full = !(f.wanted || f.task || f.busy || open) && front.film;
        if full != self.pill.full {
            self.pill.full = full;
            self.arrange(now);
        }
    }

    /// Something below is to be clicked: whatever could catch that click steps aside for a moment.
    pub fn dodge(&mut self, now: f64) {
        self.pill.beside = true;
        self.stage.hide(Piece::Stop);
        self.stage.hide(Piece::Catch);
        if self.field.shape == field::Shape::Rest {
            self.stage.hide(Piece::Field);
        }
        self.dirty(Piece::Pill, None);
        self.due.back = Some(now + 1.2);
    }

    fn back(&mut self, now: f64) {
        self.pill.beside = false;
        if self.stage.shown(Piece::Pill) {
            if !self.shows_pill() && !self.stage.shown(Piece::Field) {
                self.reveal(Piece::Field, 8, now);
            }
            self.arrange(now);
        }
    }

    /// Show it, but only once Windows keeps it out of pictures of the screen. While the PC is locked it refuses that for a while.
    fn reveal(&mut self, piece: Piece, tries: u32, now: f64) {
        if !self.stage.show(piece) {
            self.stage.hide(piece);
            if tries > 0 {
                self.due.again.push((now + 0.4, piece, tries - 1));
            }
            return;
        }
        self.dirty(piece, None);
        self.dirty(Piece::Pill, None);
        if piece == Piece::Pill {
            self.hasten(now);
            self.fit();
        }
    }

    // ---- the field

    /// Go over into this shape. From nothing it begins as wide as the pill that was there.
    fn take(&mut self, shape: field::Shape, now: f64) {
        use field::Shape;
        if shape == self.field.shape {
            return;
        }
        let was = std::mem::replace(&mut self.field.shape, shape);
        self.due.leave = None;
        if shape != Shape::None && (was == Shape::None || was == Shape::Ask || shape == Shape::Ask)
        {
            self.fit_field();
        }
        if was == Shape::Ask && self.caption.raised {
            self.caption_away(); // the question makes room at once
        }
        if was == Shape::Open {
            self.field.entry.clear();
            self.field.hint = field::HINT.into();
        }
        self.field.hears = self.facts.active;
        (self.field.over, self.field.down) = (None, None);
        self.field.go(was, self.pill.pill(), now);
        if shape != Shape::None && !self.stage.shown(Piece::Field) {
            self.reveal(Piece::Field, 8, now);
        }
        if self.wear.reduce || !self.stage.shown(Piece::Field) {
            self.field.jump();
            self.arrived();
        } else {
            self.due.field = Some(now + FRAME);
        }
        self.dirty(Piece::Field, None);
        self.dirty(Piece::Pill, None);
    }

    fn arrived(&mut self) {
        self.due.field = None;
        self.dirty(Piece::Field, None);
        self.dirty(Piece::Pill, None);
        self.written();
        if self.field.shape == field::Shape::None {
            self.stage.hide(Piece::Field);
        }
    }

    /// Somebody wants to type. The keyboard goes there, and the window they worked in is kept in mind.
    pub fn open(&mut self, hint: &str, now: f64) {
        self.watch(now);
        if !hint.is_empty() {
            self.field.hint = hint.to_owned();
        }
        self.take(field::Shape::Open, now);
        self.stage.raise(Piece::Field);
        self.stage.focus(Piece::Field);
        self.field.blink = now;
        self.offer_after_open(now);
    }

    fn offer_after_open(&mut self, now: f64) {
        let f = self.facts;
        if self.stage.shown(Piece::Pill) && !f.closing && !f.preview {
            self.offer(f.task || f.busy || f.thinking, now);
        }
    }

    /// The shortcut, or a click on the tray: the field opens where the pointer is. Once more, and it is closed again.
    pub fn type_something(&mut self, now: f64) {
        if self.field.shape == field::Shape::Open && self.field.focused && !self.pill.away {
            self.field.entry.clear();
            return self.leave(true, now);
        }
        (self.pill.away, self.pill.full) = (false, false);
        if !self.facts.welcome {
            self.watch(now);
            self.place();
            self.arrange(now);
            self.open("", now);
        }
    }

    /// Typing is over. `back`: the keyboard goes back to the window from before.
    pub fn leave(&mut self, back: bool, now: f64) {
        if self.field.shape != field::Shape::Open {
            return;
        }
        self.take(field::Shape::Rest, now);
        self.arrange(now);
        if back {
            self.stage.focus_window(self.front);
        }
    }

    fn send(&mut self) {
        let text = self.field.entry.text().trim().to_owned();
        if !text.is_empty() {
            self.acts.push(Act::Run(text));
        }
    }

    /// What was typed has been dealt with. When it was taken, the field closes.
    pub fn sent(&mut self, now: f64) {
        if self.field.entry.blank() {
            self.leave(true, now);
        }
        self.written();
    }

    /// The text has changed: the caret has to be seen.
    fn written(&mut self) {
        self.field.follow();
        self.dirty(Piece::Field, None);
        if let Some((place, high)) = self.field.caret() {
            self.stage.caret(Piece::Field, place, high);
        }
    }

    fn after(&mut self, after: After, now: f64) {
        match after {
            After::Nothing => return,
            After::Changed => {}
            After::Send => return self.send(),
            After::Escape => {
                self.field.entry.clear();
                if self.facts.open_question {
                    self.acts.push(Act::StopTask); // no answer is an answer too
                }
                return self.leave(true, now);
            }
            After::Copy(text) | After::Cut(text) => self.stage.copy(&text),
            After::Paste => {
                let text = self.stage.paste();
                self.field.entry.insert(&text);
            }
        }
        self.field.blink = now;
        self.written();
    }

    // ---- what the user does

    pub fn input(&mut self, piece: Piece, what: Input, now: f64) {
        match piece {
            Piece::Stop => match what {
                Input::Move(_) if !self.hot => {
                    self.hot = true;
                    self.stage.shape(piece, stage::Shape::Hand);
                    self.dirty(piece, None);
                }
                Input::Leave => {
                    self.hot = false;
                    self.dirty(piece, None);
                }
                Input::Press { .. } => self.acts.push(Act::Stopped),
                _ => {}
            },
            Piece::Catch => match what {
                Input::Move(_) => self.stage.shape(piece, stage::Shape::Hand),
                Input::Press { .. } => self.open("", now),
                _ => {}
            },
            Piece::Field => self.field_input(what, now),
            _ => {}
        }
    }

    fn field_input(&mut self, what: Input, now: f64) {
        use field::Shape;
        match what {
            Input::Move(place) => {
                if self.field.drags {
                    let byte = self.field.byte_at(place);
                    self.field.entry.click(byte, true);
                    return self.written();
                }
                let over = self.field.part_at(place);
                if over != self.field.over {
                    self.field.over = over;
                    self.dirty(Piece::Field, None);
                }
                let shape = match over {
                    Some(Part::Entry) => stage::Shape::Text,
                    Some(Part::Ground) if self.field.shape == Shape::Rest => stage::Shape::Text,
                    Some(Part::Ground) | None => stage::Shape::Arrow,
                    Some(_) => stage::Shape::Hand,
                };
                self.stage.shape(Piece::Field, shape);
            }
            Input::Leave => {
                self.field.over = None;
                self.dirty(Piece::Field, None);
            }
            Input::Press { at, times, shift } => {
                let part = self.field.part_at(at);
                self.field.down = part;
                match part {
                    Some(Part::Ground) if self.field.shape == Shape::Rest => self.open("", now),
                    Some(Part::Entry) => {
                        self.stage.focus(Piece::Field);
                        let byte = self.field.byte_at(at);
                        match times {
                            0 | 1 => {
                                self.field.entry.click(byte, shift);
                                self.field.drags = true;
                            }
                            2 => self.field.entry.choose_word(byte),
                            _ => self.field.entry.choose_all(),
                        }
                        self.field.blink = now;
                        self.written();
                    }
                    _ => {}
                }
            }
            Input::Release(place) => {
                self.field.drags = false;
                let part = self.field.part_at(place);
                if self.field.down.take() == part
                    && let Some(part) = part
                {
                    match part {
                        Part::Microphone => self.acts.push(Act::Microphone),
                        Part::Settings => self.acts.push(Act::Settings),
                        Part::Send => self.send(),
                        Part::No => self.acts.push(Act::Answer(false)),
                        Part::Yes => self.acts.push(Act::Answer(true)),
                        Part::Entry | Part::Ground => {}
                    }
                }
            }
            Input::Key { key, shift, ctrl } if self.field.shape == Shape::Open => {
                let after = self.field.entry.key(key, shift, ctrl);
                self.after(after, now);
            }
            Input::Text(text) if self.field.shape == Shape::Open => {
                self.field.entry.open.clear();
                self.field.entry.insert(&text);
                self.after(After::Changed, now);
            }
            Input::Open(text) if self.field.shape == Shape::Open => {
                self.field.entry.open = text;
                self.after(After::Changed, now);
            }
            Input::Focus(on) => {
                self.field.focused = on;
                self.field.blink = now;
                if on {
                    self.due.leave = None;
                    let blink = self.stage.blink();
                    self.due.blink = (blink > 0.0).then_some(now + blink);
                } else {
                    self.due.blink = None;
                    self.field.entry.open.clear();
                    if self.field.shape == Shape::Open && self.field.entry.blank() {
                        self.due.leave = Some(now + 0.16); // they clicked somewhere else
                    }
                }
                self.dirty(Piece::Field, None);
            }
            _ => {}
        }
    }

    // ---- the answers

    /// An answer. `finished`: it goes away by itself once it can be read.
    pub fn present(&mut self, text: &str, finished: bool, now: f64) {
        self.show_text(&[text], false, finished, now);
    }

    /// A list of many lines that stays for a minute.
    pub fn present_list(&mut self, lines: &[&str], now: f64) {
        self.show_text(lines, true, true, now);
    }

    fn show_text(&mut self, texts: &[&str], many: bool, finished: bool, now: f64) {
        let there = There {
            screen: self.screen(),
            pointer: self.stage.pointer(),
            asks: self.facts.asks,
        };
        let before = self.caption.area;
        self.caption.present(texts, many, finished, there, now);
        if !self.caption.visible {
            return;
        }
        if self.caption.area != before || !self.stage.shown(Piece::Caption) {
            self.stage.place(Piece::Caption, self.caption.area);
        }
        if !self.stage.shown(Piece::Caption) {
            self.reveal(Piece::Caption, 8, now);
        }
        self.due.caption = Some(now + FRAME);
        self.dirty(Piece::Caption, None);
    }

    /// An open question stays on the screen until it is answered. Something else may take its place for a moment.
    pub fn stay(&mut self, question: &str, now: f64) {
        let question = caption::plain(question);
        if !question.is_empty() {
            if !self.caption.visible || self.caption.gone != 0.0 {
                self.present(&question, false, now);
            } else if self.caption.text == question {
                self.caption.dismiss = None;
            }
        } else if !self.caption.waits.is_empty()
            && self.caption.text == self.caption.waits
            && self.caption.visible
        {
            self.caption.dismiss = Some(now + 1.2);
        }
        self.caption.waits = question;
    }

    pub fn hush(&mut self, now: f64) {
        self.caption.clear(now, self.wear.reduce);
        self.caption_changed(now);
    }

    fn caption_away(&mut self) {
        self.caption.away();
        self.stage.hide(Piece::Caption);
        self.due.caption = None;
    }

    fn caption_changed(&mut self, now: f64) {
        if !self.caption.visible {
            self.stage.hide(Piece::Caption);
            self.due.caption = None;
        } else if self.caption.moving && self.due.caption.is_none() {
            self.due.caption = Some(now + FRAME);
        }
    }

    // ---- time

    /// Do what is due. Gives when something is due the next time.
    pub fn tick(&mut self, now: f64) -> f64 {
        let due =
            |place: &mut Option<f64>| place.is_some_and(|at| at <= now) && place.take().is_some();
        if due(&mut self.due.watch) {
            self.watch(now);
            self.due.watch = Some(now + 0.4);
        }
        if due(&mut self.due.back) {
            self.back(now);
        }
        let again: Vec<_> = self.due.again.extract_if(.., |one| one.0 <= now).collect();
        for (_, piece, tries) in again {
            let wanted = match piece {
                Piece::Field => !self.shows_pill(),
                Piece::Caption => self.caption.visible,
                _ => !(self.pill.away || self.pill.full || self.facts.welcome),
            };
            if wanted && !self.stage.shown(piece) {
                self.reveal(piece, tries, now);
                if piece == Piece::Pill && self.stage.shown(piece) {
                    self.arrange(now);
                }
            }
        }
        if due(&mut self.due.leave) {
            self.leave(false, now);
        }
        if due(&mut self.due.overlay) {
            self.step_overlay(now);
            self.caption_changed(now);
            self.due.overlay = Some(now + FRAME);
        }
        if self.caption.dismiss.is_some_and(|at| at <= now) {
            self.hush(now);
        }
        if due(&mut self.due.caption) {
            if !self.caption.step(now, self.wear.reduce) {
                self.stage.hide(Piece::Caption);
            } else if self.caption.moving {
                self.due.caption = Some(now + FRAME);
            }
            self.dirty(Piece::Caption, None);
        }
        if due(&mut self.due.field) {
            if self.field.step(now) {
                self.arrived();
            } else {
                self.due.field = Some(now + FRAME);
                self.dirty(Piece::Field, None);
                self.dirty(Piece::Pill, None);
            }
        }
        if due(&mut self.due.blink) {
            self.due.blink = Some(now + self.stage.blink().max(0.1));
            self.dirty(Piece::Field, None);
        }
        if due(&mut self.due.pill) {
            self.step_pill(now);
        }
        let d = &self.due;
        [
            d.pill,
            d.field,
            d.leave,
            d.blink,
            d.caption,
            d.overlay,
            d.watch,
            d.back,
            self.caption.dismiss,
        ]
        .into_iter()
        .flatten()
        .chain(d.again.iter().map(|one| one.0))
        .fold(f64::MAX, f64::min)
    }

    fn step_pill(&mut self, now: f64) {
        if !self.stage.shown(Piece::Pill) {
            return;
        }
        if !self.facts.preview && self.shows_pill() && self.pill.looks_again(now) {
            let new = self.stage.below(self.pill.below());
            if new != self.pill.behind {
                self.pill.behind = new;
                self.dirty(Piece::Pill, None);
            }
        }
        let (moved, part, wait) = self.pill.step(now, self.resting());
        if moved {
            self.fit();
        }
        self.dirty(Piece::Pill, Some(part));
        self.due.pill = Some(now + wait);
    }

    /// Paint whatever has changed.
    pub fn flush(&mut self, now: f64) {
        let resting = self.resting();
        let shows_pill = self.shows_pill();
        let screens = self.stage.monitors();
        let blink = self.stage.blink();
        for (piece, part) in std::mem::take(&mut self.dirty) {
            if !self.stage.shown(piece) {
                continue;
            }
            let field = self.stage.shown(Piece::Field).then_some(self.field.solid);
            let button = self.stage.shown(Piece::Stop);
            let Float {
                stage,
                wear,
                pill,
                field: own,
                caption,
                overlay,
                boards,
                hot,
                facts,
                ..
            } = self;
            let whole = |one: Area| area(0, 0, one.w, one.h);
            match piece {
                Piece::Pill => {
                    let how = Around {
                        set: &wear.set,
                        reduce: wear.reduce,
                        field,
                        covered: own.shape != field::Shape::None && own.since.is_none(),
                        button,
                        resting,
                        out: overlay.away(),
                    };
                    let part = part.unwrap_or(whole(pill.area));
                    stage.paint(piece, part, &mut |p| pill.draw(p, now, &how));
                }
                Piece::Stop => {
                    let side = pill.button().w;
                    stage.paint(piece, area(0, 0, side, side), &mut |p| {
                        pill.draw_button(p, side, *hot, &wear.set);
                    });
                }
                Piece::Catch => stage.paint(piece, whole(pill.area), &mut |p| {
                    pill.draw_catch(p, shows_pill)
                }),
                Piece::Field => stage.paint(piece, whole(own.area), &mut |p| {
                    own.draw(p, now, blink, &wear.set)
                }),
                Piece::Caption => {
                    stage.paint(piece, whole(caption.area), &mut |p| {
                        caption.draw(p, now, wear.reduce)
                    });
                }
                Piece::Glass(n) => {
                    if let Some(screen) = screens.get(n) {
                        let corner = at(screen.area.x as f64, screen.area.y as f64);
                        let part = part.unwrap_or(whole(screen.area));
                        stage.paint(piece, part, &mut |p| {
                            p.shift(corner * -1.0);
                            overlay.paint(p, part.fine().moved(corner), &screens, facts.buddy, now);
                        });
                    }
                }
                Piece::Numbers(n) => {
                    let screen = screens.get(n);
                    let board = boards.iter().find(|one| one.screen == n);
                    if let (Some(screen), Some(board)) = (screen, board) {
                        let scaled = screens.iter().any(|one| one.ratio != 1.0);
                        stage.paint(piece, whole(screen.area), &mut |p| board.draw(p, scaled));
                    }
                }
                _ => {}
            }
        }
    }
}
