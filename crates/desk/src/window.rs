//! The windows of the app: the settings, or the welcome. One of them is open at most. They can be read out, answered and closed by voice.

use crate::{Desk, brain::Brain, settings, welcome};
use xenode_float::{
    Input,
    stage::{Piece, screen_at},
};
use xenode_glass::{Area, area};
use xenode_kit::{
    paint::Wear,
    sheet::{AIR, Did, Sheet},
    voice::{self, Choice},
};
use xenode_mind::{
    intent::{act, named},
    mind::{agreed, bare, refused},
};
use xenode_py::{re, text::Str};

/// Seconds after which an answer can be meant for the window: one that comes sooner was meant for something else.
const SETTLE: f64 = 0.8;
const CLOSE: &[&str] = &[
    "close",
    "close it",
    "close this",
    "close that",
    "close the window",
    "close this window",
    "close window",
    "close the dialog",
    "leave",
    "exit",
    "go away",
    "done",
    "im done",
    "i am done",
    "finished",
];
const BACK: &[&str] = &["back", "go back", "previous", "previous page", "page back"];
const NEXT: &[&str] = &[
    "next",
    "next page",
    "next one",
    "continue",
    "go on",
    "skip",
    "skip this",
];
const READ: &[&str] = &[
    "read it",
    "read this",
    "read it to me",
    "read it out",
    "read it aloud",
    "read this page",
    "read the page",
    "read the window",
    "read it out loud",
    "what does it say",
    "what is this",
    "whats this",
    "what can i choose",
    "what are my options",
];

/// Whether these words close a window, or go on or back in it.
pub(crate) fn turns(key: &str) -> bool {
    CLOSE.contains(&key) || NEXT.contains(&key) || BACK.contains(&key)
}

/// What an answer says: yes, no, or nothing. A plain yes is enough for everything.
pub(crate) fn verdict(key: &str, wanted: &str) -> Option<bool> {
    let names = !wanted.is_empty()
        && named(key, wanted)
        && !re!(r"\b(?:no|not|dont|never|cant|wont)\b").has(key);
    if agreed(key) || names && re!(r"(?:yes|yeah|okay|ok|please|i)\b").starts(key) {
        return Some(true);
    }
    refused(key).then_some(false)
}

pub enum Page {
    Settings(settings::State),
    Welcome(welcome::State),
}

pub struct Window {
    pub sheet: Sheet,
    pub page: Page,
    /// Where it is on the screen.
    pub area: Area,
    /// The welcome was gone through to its end.
    pub done: bool,
    since: f64,
    /// Something is different now: it has to be made anew, or only painted.
    stale: bool,
    dirty: bool,
}

impl Window {
    pub(crate) fn brain(&self) -> Option<&Brain> {
        match &self.page {
            Page::Settings(state) => state.brain.as_ref(),
            Page::Welcome(state) => state.brain.as_ref(),
        }
    }

    pub(crate) fn brain_mut(&mut self) -> Option<&mut Brain> {
        match &mut self.page {
            Page::Settings(state) => state.brain.as_mut(),
            Page::Welcome(state) => state.brain.as_mut(),
        }
    }
}

impl Desk {
    // ---- open and closed

    /// `page`: its name, or "" for the first one.
    pub fn open_settings(&mut self, page: &str) {
        if self.welcome_is_open() {
            return;
        }
        let n = settings::PAGES
            .iter()
            .position(|one| one.0 == page)
            .unwrap_or(0);
        match self.settings().map(|one| one.now) {
            Some(now) => {
                if now != n {
                    self.settings_turned(n);
                }
            }
            None => {
                self.open(
                    Sheet::new("Settings", 780, 640, 186),
                    Page::Settings(settings::State::new(n)),
                );
                self.settings_page(n);
            }
        }
        self.show_window();
    }

    pub(crate) fn open_welcome(&mut self) {
        self.close_window();
        let state = self.new_welcome();
        let title = self.named("Welcome to Freefall");
        self.open(Sheet::new(&title, 620, 700, 0), Page::Welcome(state));
        self.show_window();
    }

    fn open(&mut self, mut sheet: Sheet, page: Page) {
        // On the screen with the mouse, in its middle
        let screens = self.float.stage.monitors();
        let room = screen_at(&screens, self.float.stage.pointer()).work;
        sheet.wide = sheet.wide.min(room.w - 16);
        sheet.high = sheet.high.min(room.h - 16);
        let (w, h) = sheet.size();
        let middle =
            |from: i32, long: i32, own: i32| (from + from + long - 1).div_euclid(2) - (own - 1) / 2;
        self.window = Some(Window {
            sheet,
            page,
            area: area(middle(room.x, room.w, w), middle(room.y, room.h, h), w, h),
            done: false,
            since: self.now,
            stale: true,
            dirty: true,
        });
    }

    fn show_window(&mut self) {
        self.settle();
        let now = self.now;
        self.float.watch(now); // which window had the keyboard until now
        let Some(window) = &mut self.window else {
            return;
        };
        let stage = &mut self.float.stage;
        if !stage.shown(Piece::Sheet) {
            window.since = self.now;
            stage.title(Piece::Sheet, &window.sheet.title);
            stage.badge(Piece::Sheet, &self.theme.set);
            stage.place(Piece::Sheet, window.area);
            if !stage.show(Piece::Sheet) {
                // While the PC is locked Windows does not keep it out of pictures. It is tried again
                self.alarm("window.show", 0.4, |desk| desk.show_window());
                return;
            }
            self.after(0.0, Desk::introduce);
        }
        let stage = &mut self.float.stage;
        stage.raise(Piece::Sheet);
        stage.focus(Piece::Sheet);
        self.redo();
    }

    pub(crate) fn welcome_is_open(&self) -> bool {
        matches!(&self.window, Some(one) if matches!(one.page, Page::Welcome(_)))
    }

    pub(crate) fn close_window(&mut self) {
        let Some(window) = self.window.take() else {
            return;
        };
        self.calm("window.show");
        self.tip_away();
        for piece in [Piece::List, Piece::Sheet] {
            self.float.stage.hide(piece);
        }
        match window.page {
            Page::Welcome(_) => self.setup_over(window.done),
            Page::Settings(_) => {
                // The keyboard goes back to the window that had it before
                let front = self.float.front;
                self.float.stage.focus_window(front);
            }
        }
    }

    // ---- what is on it

    /// Something is different now.
    pub(crate) fn redo(&mut self) {
        if let Some(window) = &mut self.window {
            window.stale = true;
        }
    }

    /// Make it anew when something is different.
    pub(crate) fn settle(&mut self) {
        if !self.window.as_ref().is_some_and(|one| one.stale) {
            return;
        }
        let items = match &self.window {
            Some(Window {
                page: Page::Settings(state),
                ..
            }) => self.settings_items(state),
            Some(Window {
                page: Page::Welcome(state),
                ..
            }) => self.welcome_items(state),
            None => return,
        };
        let items = items.with(&|text| self.named(text));
        let now = self.now;
        if let Some(window) = &mut self.window {
            window.sheet.set(items, now);
            (window.stale, window.dirty) = (false, true);
        }
    }

    /// What was typed there, up to now.
    pub(crate) fn typed(&self, id: &str) -> String {
        self.window
            .as_ref()
            .map_or(String::new(), |one| one.sheet.text(id).to_owned())
    }

    pub(crate) fn write_line(&mut self, id: &str, text: &str) {
        if let Some(window) = &mut self.window {
            window.sheet.write(id, text);
        }
    }

    /// The lines whose names begin like this are made anew, with what the page puts into them.
    pub(crate) fn forget_typed(&mut self, start: &str) {
        if let Some(window) = &mut self.window {
            window.sheet.forget(start);
        }
    }

    /// Something about the account is different now.
    pub(crate) fn account_changed(&mut self) {
        match &self.window {
            Some(Window {
                page: Page::Settings(_),
                ..
            }) => self.settings_account_changed(),
            Some(_) => self.brain_account_changed(),
            None => {}
        }
    }

    /// What is said when it opens, and when it is read out.
    pub fn window_told(&self) -> (String, String) {
        (self.window_intro(), self.window_read())
    }

    /// The same as if the user had done it.
    pub fn window_does(&mut self, all: Vec<Did>) {
        self.window_did(all);
        self.settle();
    }

    // ---- what the user does

    pub(crate) fn wear_of(&self) -> Wear<'static> {
        // The names of the sets live as long as the program
        let set = xenode_glass::colours::get(&self.theme.set).name;
        Wear {
            system: self.theme.system,
            ..Wear::new(self.theme.dark, set, self.theme.reduce)
        }
    }

    pub(crate) fn window_input(&mut self, piece: Piece, what: Input) {
        self.settle();
        let (wear, now) = (self.wear_of(), self.now);
        let Some(window) = &mut self.window else {
            return;
        };
        window.dirty = true;
        if what == Input::Focus(false) {
            self.stop_recording();
        }
        let Some(window) = &mut self.window else {
            return;
        };
        let did = match piece {
            Piece::List => window.sheet.list_input(&what),
            _ => window.sheet.input(what, &wear, now),
        };
        let shape = window.sheet.shape();
        self.float.stage.shape(Piece::Sheet, shape);
        self.window_did(did);
    }

    pub(crate) fn window_did(&mut self, all: Vec<Did>) {
        for did in all {
            match did {
                Did::Close => return self.close_window(),
                Did::Drag => self.float.stage.drag(Piece::Sheet),
                Did::Copy(text) => self.float.stage.copy(&text),
                Did::Paste(id) => {
                    let text = self.float.stage.paste();
                    let (wear, now) = (self.wear_of(), self.now);
                    if let Some(window) = &mut self.window {
                        let did = window.sheet.paste(&id, &text, &wear, now);
                        self.window_did(did);
                    }
                }
                did => {
                    if self.welcome_is_open() {
                        self.welcome_did(did);
                    } else {
                        self.settings_did(did);
                    }
                }
            }
            if self.window.is_none() {
                return;
            }
            self.redo();
            self.settle();
        }
    }

    /// The window was moved.
    pub(crate) fn window_moved(&mut self, place: Area) {
        if let Some(window) = &mut self.window {
            window.area = place;
            window.dirty = true;
        }
    }

    // ---- painting

    /// Paint what is different. Gives when it has to be painted again.
    pub(crate) fn paint_window(&mut self) -> f64 {
        self.settle();
        let (wear, now, blink) = (self.wear_of(), self.now, self.float.stage.blink());
        let Some(window) = &mut self.window else {
            return f64::MAX;
        };
        if !self.float.stage.shown(Piece::Sheet) {
            return f64::MAX;
        }
        let next = window.sheet.moves(&wear, blink, now);
        if window.dirty || window.sheet.due(now) {
            window.dirty = false;
            let ratio = self.float.stage.ratio(Piece::Sheet);
            let whole = area(0, 0, window.area.w, window.area.h);
            let sheet = &mut window.sheet;
            self.float.stage.paint(Piece::Sheet, whole, &mut |p| {
                sheet.draw(p, ratio, &wear, blink, now)
            });
            match window.sheet.list() {
                Some(place) => {
                    let stage = &mut self.float.stage;
                    let there = place.moved(window.area.x, window.area.y);
                    stage.place(Piece::List, there);
                    if stage.shown(Piece::List) || stage.show(Piece::List) {
                        stage.raise(Piece::List);
                        let sheet = &window.sheet;
                        stage.paint(Piece::List, area(0, 0, place.w, place.h), &mut |p| {
                            sheet.draw_list(p, &wear)
                        });
                    }
                }
                None => self.float.stage.hide(Piece::List),
            }
        }
        next.map_or(f64::MAX, |wait| {
            window.sheet.wake(now + wait);
            now + wait
        })
    }

    // ---- by voice

    /// Only for somebody who listens. Others see it.
    pub(crate) fn tell_window(&mut self, text: &str) {
        self.tell_window_long(text, 500);
    }

    fn tell_window_long(&mut self, text: &str, limit: usize) {
        if self.listener.wanted {
            self.tell(text, limit);
        }
    }

    /// Say what the window is about, when the answers are spoken.
    fn introduce(&mut self) {
        if self.s.on("voice_replies") && self.window.is_some() {
            let text = self.window_intro();
            self.tell_window(&text);
        }
    }

    pub(crate) fn window_intro(&self) -> String {
        match &self.window {
            Some(Window {
                page: Page::Settings(_),
                ..
            }) => self.settings_intro(),
            Some(window) => Desk::welcome_intro(&voice::texts(&window.sheet)),
            None => String::new(),
        }
    }

    pub(crate) fn window_read(&self) -> String {
        match &self.window {
            Some(Window {
                page: Page::Settings(state),
                sheet,
                ..
            }) => self.settings_read(sheet, state),
            Some(window) => voice::read(&window.sheet),
            None => String::new(),
        }
    }

    /// Whether this phrase was for the window that is open.
    pub(crate) fn window_answer(&mut self, text: &str) -> bool {
        self.settle();
        if self.welcome_is_open() {
            self.welcome_answer(text);
            return true;
        }
        let key = bare(text);
        self.window.is_some() && (self.settings_answer(&key) || self.window_answers(text))
    }

    /// What every window understands.
    pub(crate) fn window_answers(&mut self, text: &str) -> bool {
        self.settle();
        let key = bare(text);
        let has = |all: &[&str]| all.contains(&key.as_str());
        let Some(window) = &self.window else {
            return false;
        };
        let title = bare(&window.sheet.title);
        if has(READ) {
            let text = self.window_read();
            self.tell_window_long(&text, 900);
        } else if has(CLOSE)
            || key == format!("close {title}")
            || key == format!("close the {title}")
        {
            self.close_window();
        } else if (has(NEXT) || has(BACK)) && self.window_steps(has(BACK))
            || self.window_decided(&key)
            || self.window_pressed(&key)
        {
            // Done
        } else {
            return self.setup_hear(text);
        }
        true
    }

    fn window_steps(&mut self, back: bool) -> bool {
        if self.welcome_is_open() {
            return self.welcome_step(back);
        }
        self.settings_step(back);
        true
    }

    /// A yes or a no for the button that goes on.
    fn window_decided(&mut self, key: &str) -> bool {
        let Some(window) = &self.window else {
            return false;
        };
        let since = window.since;
        let Some((id, title, enabled)) = voice::main(&window.sheet) else {
            return false;
        };
        let wanted = act(&title);
        let wanted = if wanted == "ask" { "" } else { wanted };
        let said = if key == bare(&title) {
            Some(true)
        } else {
            verdict(key, wanted)
        };
        match said {
            None => return false,
            Some(false) => self.close_window(),
            Some(true) => {
                let began = self.listener.began;
                if self.now - since < SETTLE || 0.0 < began && began < since {
                    self.tell_window("Please say that again."); // said before the window was there
                } else if enabled {
                    self.window_press(&id, 0);
                } else {
                    self.tell_window("Something is still missing here.");
                }
            }
        }
        true
    }

    fn window_press(&mut self, id: &str, part: usize) {
        if let Some(window) = &mut self.window {
            let did = window.sheet.press(id, part);
            self.window_did(did);
        }
    }

    /// A button, a switch or a line of a list, by its name or by enough of it.
    fn window_pressed(&mut self, key: &str) -> bool {
        let Some(window) = &self.window else {
            return false;
        };
        let order = re!(r"(?:(?:please )?(?:click|press|choose|select|push|use|pick|open|go to|show)(?: on)?|(?:turn|switch) (on|off)) (?:the )?(.+)").full(key);
        let (on, key) = order.map_or((None, key), |found| {
            (found.has(1).then(|| found.g(1) == "on"), found.g(2))
        });
        let key = re!(r" (?:button|page|switch)$").sub("", key);
        let flat = |text: &str| text.replace(' ', "");
        let wanted = flat(&key);
        let main = voice::main(&window.sheet).map(|one| one.0);
        let rows: Vec<(Choice, String, String)> = voice::choices(&window.sheet)
            .into_iter()
            .map(|one| {
                let (name, long) = (bare(&one.name), bare(&one.long));
                (one, name, long)
            })
            .collect();
        let mut hits: Vec<&(Choice, String, String)> = rows
            .iter()
            .filter(|one| wanted == flat(&one.1) || wanted == flat(&one.2))
            .collect();
        if hits.is_empty() && wanted.size() > 3 {
            let within = |one: &&(Choice, String, String)| {
                let known: Vec<&str> = one.1.words().into_iter().chain(one.2.words()).collect();
                main.as_ref() != Some(&one.0.id)
                    && key.words().iter().all(|word| known.contains(word))
            };
            hits = rows.iter().filter(within).collect();
        }
        match hits.as_slice() {
            [] => return false,
            [one] => {
                let choice = one.0.clone();
                self.window_presses(choice, on, main);
            }
            many => {
                let names: Vec<&str> = many.iter().take(4).map(|one| one.2.as_str()).collect();
                let told = format!("I have more than one of these: {}.", names.join(", "));
                self.tell_window(&told);
            }
        }
        true
    }

    fn window_presses(&mut self, one: Choice, on: Option<bool>, main: Option<String>) {
        let question = match one.on {
            Some(now) => {
                let want = on.unwrap_or(!now);
                let warns = one.id.strip_prefix("set/").filter(|_| want != now);
                warns
                    .and_then(|key| settings::warning(key, want))
                    .map(str::to_owned)
            }
            None => {
                let asks = !act(&one.name).is_empty() && main.as_ref() != Some(&one.id);
                asks.then(|| format!("{}.", one.name))
            }
        };
        let change = move |desk: &mut Desk| {
            let Some(now) = one.on else {
                // It may open a window of its own
                return desk.after(0.0, move |desk| desk.window_press(&one.id, one.part));
            };
            let want = on.unwrap_or(!now);
            if want != now {
                desk.window_press(&one.id, one.part);
            }
            let told = if one.kind == "switch" {
                let all = desk
                    .window
                    .as_ref()
                    .map(|window| voice::choices(&window.sheet))
                    .unwrap_or_default();
                let on = all
                    .iter()
                    .find(|two| two.id == one.id)
                    .and_then(|two| two.on)
                    .unwrap_or(want);
                format!("{} is {}.", one.name, if on { "on" } else { "off" })
            } else {
                format!("{}.", one.name)
            };
            desk.tell_window(&told);
        };
        match question {
            None => change(self),
            Some(text) => self.question(&format!("{text} Shall I?"), "", move |desk, yes| {
                if yes {
                    change(desk);
                } else {
                    desk.tell_window("Okay, I leave it.");
                }
            }),
        }
    }
}

/// How far the shadow of a window goes.
pub const SHADOW: i32 = AIR;
