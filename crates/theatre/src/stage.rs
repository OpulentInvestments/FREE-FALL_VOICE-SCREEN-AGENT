//! What is on the stage, and what happens when a key or a button is pressed there.

use crate::chess::Board;
use crate::editor::{Editing, Editor};
use crate::shapes::Shape;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::{
    collections::{BTreeMap, BTreeSet},
    sync::LazyLock,
};
use xenode_hands::{
    input::{Event, Which},
    world::{Playing, Tab},
};
use xenode_mind::{
    rows::{BUTTON, CHECK, COMBO, DOC, EDIT, OPTION, Rect, Row, SPIN, TAB, inside},
    window::{Area, Window},
};
use xenode_py::Str;

/// A window as a piece tells it.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct WindowTold {
    pub hwnd: isize,
    pub title: String,
    pub cls: String,
    pub exe: String,
    pub pid: u32,
    pub rect: Area,
    /// The page that it shows.
    pub page: String,
    /// What the maker calls the program.
    pub product: String,
    /// The window that has opened this one.
    pub owner: isize,
    /// It is a menu, a list or a question of its owner, and stands in no taskbar.
    pub popup: bool,
    pub minimised: bool,
    pub maximised: bool,
    pub cloaked: bool,
    pub tool: bool,
    /// It always stays on top.
    pub float: bool,
    /// It has no title bar.
    pub bare: bool,
    /// How many pixels one step is in it. 0 stands for 1.
    pub scale: f64,
    pub elevated: bool,
    /// Seconds from the beginning until it answers. Less than 0: it never does.
    pub silent: f64,
    /// The folder that a dialog for files shows.
    pub folder: String,
    /// It never comes to the front.
    pub stubborn: bool,
    /// The program inside of the frame of a Windows app.
    pub inner: Option<Window>,
    /// The tabs of a browser. The page and the title of the one in front are those of the window.
    pub tabs: Vec<TabTold>,
    /// So many times in a row it cannot be read, as when a menu is just closing.
    pub stumbles: u32,
    /// It does not tell what lies at a place: "none", or "error" when the question itself fails.
    pub vague: String,
    /// It does not tell which website a tab shows.
    pub nameless: bool,
    /// Seconds in which the address line still shows the tab before.
    pub late: f64,
    /// Tabs that were closed before.
    pub shut: Vec<TabTold>,
    /// The file of its program. "": the usual place.
    pub path: String,
    /// Others can change that file.
    pub loose: bool,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct TabTold {
    pub title: String,
    pub url: String,
    pub page: String,
    pub active: bool,
    /// The pages before and after this one.
    pub past: Vec<String>,
    pub next: Vec<String>,
}

/// What stands in a window.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Page {
    /// "" when the window keeps its title.
    pub title: String,
    pub rows: Vec<Row>,
    /// All of its text, "" when that is what the rows say.
    pub text: String,
    pub links: Vec<(String, String)>,
    /// Places that move all the time, as a film does.
    pub films: Vec<Rect>,
    pub boards: Vec<Board>,
    /// What can be found further down: name and kind.
    pub hidden: Vec<Row>,
    /// How far down it is, in percent. None when it cannot be scrolled by itself.
    pub far: Option<f64>,
    /// Fields that behave as real ones: with a cursor, and with ways of their own. By their names.
    pub editors: BTreeMap<String, Editor>,
    /// What its own document says about the address. None: the same as the browser.
    pub url: Option<String>,
    /// Documents inside of others. All else lies in the page itself, or in the window of a program.
    pub frames: Vec<Frame>,
    /// Controls that lie in no document, by their number.
    pub outside: Vec<usize>,
    /// What is special about some controls, by their number.
    pub ways: BTreeMap<usize, Way>,
    /// The cursor cannot be taken out of the address bar.
    pub holds: bool,
    /// What is only painted.
    pub shapes: Vec<Shape>,
}

/// A document inside of another one.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Frame {
    pub url: String,
    pub rect: Rect,
    /// The frame that this one lies in. None: the page itself.
    pub inside: Option<usize>,
    /// The numbers of its controls.
    pub rows: Vec<usize>,
}

/// How a field takes what is written into it.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Way {
    /// It takes so many characters and no more. 0: all.
    pub limit: usize,
    /// Its value cannot be set.
    pub stiff: bool,
    /// It says that it took the value, and nothing is in it.
    pub numb: bool,
    /// The cursor does not go into it.
    pub deaf: bool,
    /// Nobody can see it.
    pub away: bool,
    /// It belongs to another program.
    pub strange: bool,
}

/// A website, by the beginning of its address.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Site {
    pub url: String,
    pub title: String,
    pub page: String,
    /// Seconds until it is there.
    pub takes: f64,
}

/// What happens on the stage.
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Effect {
    /// A window shows another page.
    Page(isize, String),
    Title(isize, String),
    Add(Box<WindowTold>),
    Gone(isize),
    Front(isize),
    /// The value of a control: window, name, value.
    Value(isize, String, String),
    Toggle(isize, String),
    Select(isize, String),
    /// A control moves by so many pixels.
    Shift(isize, String, i32, i32),
    /// One more control, or one less.
    Row(isize, Box<Row>),
    Drop(isize, String),
    /// The page of the browser in front goes there.
    Visit(String),
    /// The page says that it has another address now, and nothing else is new.
    Address(isize, String),
    /// The cursor goes into the address bar.
    Bar(isize),
    /// A tab of this title is gone.
    Untab(isize, String),
    /// It does not answer for so many seconds.
    Silent(isize, f64),
    /// Something later: seconds, what.
    Later(f64, Vec<Effect>),
    /// The user says something: "hold", "go", "said …", "stop", or "secret …"
    Voice(String),
    /// Windows asks for something itself.
    Shut(bool),
    /// Somebody holds a key down, or lets it go.
    Hold(u16, bool),
    /// Somebody moves the mouse.
    Pointer(i32, i32),
    /// No window has the keyboard.
    Nobody(bool),
    /// From now on this is what plays.
    Plays(Vec<Playing2>),
    /// The board in this window makes the next move of its line.
    Played(isize),
    /// Another board, or the same one in another way.
    Board(isize, Box<Board>),
    /// The window goes so many pixels further, with everything in it.
    Moved(isize, i32, i32),
    /// A window goes there: its left and its top.
    Place(isize, i32, i32),
}

/// `when`: "click New event", "click *" (whatever it is), "double …", "right …", "drag A > B", "press ctrl+s", "open notepad.exe", "close 11", "ask 3", "scroll", "hover …"
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Rule {
    pub when: String,
    /// Only in this window.
    pub at: isize,
    /// How often, 0 for always.
    pub times: usize,
    #[serde(rename = "do")]
    pub does: Vec<Effect>,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Piece {
    pub windows: Vec<WindowTold>,
    pub front: isize,
    pub cursor: (i32, i32),
    pub screen: Area,
    pub pages: BTreeMap<String, Page>,
    pub sites: Vec<Site>,
    pub rules: Vec<Rule>,
    /// (seconds from the beginning, what happens)
    pub later: Vec<(f64, Vec<Effect>)>,
    /// (name, address) of the apps in the Start menu, by small names.
    pub apps: Vec<(String, String)>,
    pub playing: Vec<Playing2>,
    pub volume: i32,
    /// The process of the desk.
    pub own: u32,
    /// The edge of the taskbar, and whether it hides itself.
    pub taskbar: (u32, bool),
    /// The first number for windows that are opened.
    pub fresh: isize,
    /// Windows takes nothing that is sent.
    pub refuses: bool,
    /// The pointer stays where it is.
    pub stuck: bool,
    /// Keys that hang: they stay down whatever is sent.
    pub hang: Vec<u16>,
}

/// As in `Playing`, for JSON.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Playing2 {
    pub source: String,
    pub state: String,
    pub title: String,
    pub artist: String,
}

impl Playing2 {
    pub fn real(&self) -> Playing {
        Playing {
            source: self.source.clone(),
            state: self.state.clone(),
            title: self.title.clone(),
            artist: self.artist.clone(),
        }
    }
}

/// A window on the stage.
#[derive(Clone, Debug)]
pub struct Win {
    pub told: WindowTold,
    pub page: Page,
    /// The text that is selected in the field with the cursor. None: nothing, and what is typed comes at the end.
    pub chosen: Option<(usize, usize)>,
    /// The cursor is in the address bar, and this stands in it.
    pub bar: Option<String>,
    pub silent: f64,
    /// The address of the tab that was in front before, and until when it still stands there.
    pub before: (String, f64),
    /// The fields with ways of their own, as they are now.
    pub editing: BTreeMap<String, Editing>,
    /// Goes up with every page that is shown: the controls of the one before are gone.
    pub load: usize,
}

impl Win {
    pub fn window(&self) -> Window {
        Window {
            hwnd: self.told.hwnd,
            title: self.told.title.clone(),
            cls: self.told.cls.clone(),
            exe: self.told.exe.clone(),
            pid: self.told.pid,
            rect: self.told.rect,
        }
    }

    pub fn seen(&self) -> bool {
        !self.told.minimised && !self.told.cloaked
    }

    pub fn browser(&self) -> bool {
        !self.told.tabs.is_empty()
    }

    pub fn focused(&self) -> Option<usize> {
        self.page.rows.iter().position(|row| row.focused)
    }

    /// This stands in the control now, as far as there is room.
    pub fn fill(&mut self, n: usize, text: &str) {
        let limit = self.page.ways.get(&n).map_or(0, |way| way.limit);
        let row = &mut self.page.rows[n];
        let many = if limit > 0 { limit } else { usize::MAX };
        row.value = Some(text.chars().take(many).collect());
        if row.sealed {
            row.filled = Some(!row.value().is_empty());
        }
    }

    pub fn active(&mut self) -> Option<&mut TabTold> {
        self.told.tabs.iter_mut().find(|tab| tab.active)
    }

    pub fn tabs(&self) -> Vec<Tab> {
        let [l, t, ..] = self.told.rect;
        let place = |n: usize| [l + 10 + 180 * n as i32, t + 4, 176, 32];
        self.told
            .tabs
            .iter()
            .enumerate()
            .map(|(n, tab)| Tab {
                title: tab.title.clone(),
                rect: place(n),
                active: tab.active,
                host: if self.told.nameless {
                    String::new()
                } else {
                    xenode_screen::browser::host_in(&tab.url)
                },
            })
            .collect()
    }
}

/// Everything that is on the stage now.
pub struct Stage {
    pub piece: Piece,
    pub clock: f64,
    /// The one in front first.
    pub wins: Vec<Win>,
    pub front: isize,
    pub cursor: (i32, i32),
    pub held: BTreeSet<u16>,
    pub down: Option<(Which, (i32, i32))>,
    pub clicked: Option<(f64, (i32, i32))>,
    /// Every time that the left button went down, and where.
    pub taps: Vec<(f64, (i32, i32))>,
    pub later: Vec<(f64, Vec<Effect>)>,
    pub used: Vec<usize>,
    pub log: Vec<Value>,
    pub shut: bool,
    pub volume: i32,
    pub playing: Vec<Playing>,
    pub asked: usize,
    /// What the user says, in the order in which it comes.
    pub voice: Vec<String>,
    pub fresh: isize,
}

const FIELDS: &[i32] = &[EDIT, COMBO, SPIN, DOC];

impl Stage {
    pub fn new(piece: Piece) -> Stage {
        let mut stage = Stage {
            clock: 100.0,
            wins: vec![],
            front: piece.front,
            cursor: piece.cursor,
            held: BTreeSet::new(),
            down: None,
            clicked: None,
            taps: vec![],
            later: piece
                .later
                .iter()
                .map(|(at, what)| (100.0 + at, what.clone()))
                .collect(),
            used: vec![0; piece.rules.len()],
            log: vec![],
            shut: false,
            volume: piece.volume,
            playing: piece.playing.iter().map(Playing2::real).collect(),
            asked: 0,
            voice: vec![],
            fresh: piece.fresh.max(900),
            piece,
        };
        for one in stage.piece.windows.clone().into_iter().rev() {
            stage.add(one);
        }
        let front = stage.piece.front;
        stage.lift(front);
        for hwnd in stage.wins.iter().map(|w| w.told.hwnd).collect::<Vec<_>>() {
            stage.board_waits(hwnd);
        }
        let (now, later) = stage.later.into_iter().partition(|one| one.0 <= 100.0);
        stage.later = later;
        for (_, what) in now {
            stage.all(&what);
        }
        stage
    }

    /// With `XENODE_CLOCK` each line also tells when it was, to find out where two plays begin to differ.
    pub fn write(&mut self, mut line: Value) {
        static CLOCK: LazyLock<bool> = LazyLock::new(|| std::env::var("XENODE_CLOCK").is_ok());
        if *CLOCK && let Value::Array(line) = &mut line {
            line.push((self.clock).into());
        }
        self.log.push(line);
    }

    fn add(&mut self, mut told: WindowTold) {
        if let Some(tab) = told.tabs.iter().find(|tab| tab.active) {
            told.title.clone_from(&tab.title);
            told.page.clone_from(&tab.page);
        }
        let page = self
            .piece
            .pages
            .get(&told.page)
            .cloned()
            .unwrap_or_default();
        if !page.title.is_empty() {
            told.title.clone_from(&page.title);
        }
        let silent = if told.silent < 0.0 {
            f64::INFINITY
        } else {
            self.clock + told.silent
        };
        let mut win = Win {
            told,
            page,
            chosen: None,
            bar: None,
            silent,
            before: (String::new(), 0.0),
            editing: BTreeMap::new(),
            load: 0,
        };
        win.editors();
        let place = if win.told.float { 0 } else { self.floats() };
        self.wins.insert(place, win);
    }

    /// How many small windows lie on top of all others.
    fn floats(&self) -> usize {
        self.wins.iter().take_while(|w| w.told.float).count()
    }

    pub fn win(&self, hwnd: isize) -> Option<&Win> {
        self.wins.iter().find(|w| w.told.hwnd == hwnd)
    }

    pub fn win_mut(&mut self, hwnd: isize) -> Option<&mut Win> {
        self.wins.iter_mut().find(|w| w.told.hwnd == hwnd)
    }

    pub fn lift(&mut self, hwnd: isize) {
        let Some(at) = self.wins.iter().position(|w| w.told.hwnd == hwnd) else {
            return;
        };
        self.front = hwnd;
        let win = self.wins.remove(at);
        // Small windows that stay on top are never below another one
        let place = if win.told.float {
            0
        } else {
            self.wins
                .iter()
                .take_while(|w| w.told.float || w.told.owner == hwnd && w.told.popup)
                .count()
        };
        self.wins.insert(place, win);
    }

    /// The next window that can have the keyboard.
    fn fall_back(&mut self) {
        let next = self
            .wins
            .iter()
            .find(|w| w.seen() && !w.told.float)
            .map_or(0, |w| w.told.hwnd);
        self.front = next;
    }

    pub fn wait(&mut self, seconds: f64) {
        let end = self.clock + seconds.max(0.0005);
        loop {
            let due = self
                .later
                .iter()
                .enumerate()
                .filter(|(_, one)| one.0 <= end)
                .min_by(|a, b| a.1.0.total_cmp(&b.1.0))
                .map(|(n, _)| n);
            let Some(n) = due else { break };
            let (at, what) = self.later.remove(n);
            self.clock = self.clock.max(at);
            self.all(&what);
        }
        self.clock = end;
    }

    // ---- what happens

    fn all(&mut self, what: &[Effect]) {
        for one in what {
            self.happens(one.clone());
        }
    }

    fn show(&mut self, hwnd: isize, name: &str) {
        let page = self.piece.pages.get(name).cloned().unwrap_or_default();
        let Some(win) = self.win_mut(hwnd) else {
            return;
        };
        name.clone_into(&mut win.told.page);
        if !page.title.is_empty() {
            win.told.title.clone_from(&page.title);
        }
        let title = win.told.title.clone();
        if let Some(tab) = win.active() {
            tab.title = title;
            name.clone_into(&mut tab.page);
        }
        win.page = page;
        win.chosen = None;
        win.editors();
        win.load += 1;
        self.board_waits(hwnd);
    }

    fn row(&mut self, hwnd: isize, title: &str, change: impl FnOnce(&mut Row)) {
        let row = self
            .win_mut(hwnd)
            .and_then(|w| w.page.rows.iter_mut().find(|row| row.title == title));
        if let Some(row) = row {
            change(row);
        }
    }

    pub fn happens(&mut self, what: Effect) {
        match what {
            Effect::Page(hwnd, name) => self.show(hwnd, &name),
            Effect::Title(hwnd, title) => {
                if let Some(win) = self.win_mut(hwnd) {
                    win.told.title.clone_from(&title);
                    if let Some(tab) = win.active() {
                        tab.title = title;
                    }
                }
            }
            Effect::Add(told) => {
                let hwnd = told.hwnd;
                self.add(*told);
                self.lift(hwnd);
            }
            Effect::Gone(hwnd) => {
                self.wins
                    .retain(|w| w.told.hwnd != hwnd && !(w.told.owner == hwnd && w.told.popup));
                if self.front == hwnd {
                    self.fall_back();
                }
            }
            Effect::Front(hwnd) => self.lift(hwnd),
            Effect::Value(hwnd, title, value) => {
                let clock = self.clock;
                if let Some(win) = self.win_mut(hwnd)
                    && let Some(one) = win.editing.get_mut(&title)
                {
                    one.becomes(clock, &value);
                }
                self.row(hwnd, &title, |row| row.value = Some(value));
            }
            Effect::Toggle(hwnd, title) => self.row(hwnd, &title, toggled),
            Effect::Select(hwnd, title) => {
                let kind = self
                    .win(hwnd)
                    .and_then(|w| w.page.rows.iter().find(|row| row.title == title))
                    .map(|row| row.kind);
                if let Some(win) = self.win_mut(hwnd) {
                    for row in &mut win.page.rows {
                        if Some(row.kind) == kind {
                            row.selected = row.title == title;
                        }
                    }
                }
            }
            Effect::Shift(hwnd, title, x, y) => self.row(hwnd, &title, |row| {
                row.rect[0] += x;
                row.rect[1] += y;
            }),
            Effect::Row(hwnd, row) => {
                if let Some(win) = self.win_mut(hwnd) {
                    win.page.rows.push(*row);
                }
            }
            Effect::Drop(hwnd, title) => {
                if let Some(win) = self.win_mut(hwnd) {
                    win.page.rows.retain(|row| row.title != title);
                    win.load += 1; // the others have other numbers now
                }
            }
            Effect::Visit(url) => self.visit(&url),
            Effect::Address(hwnd, url) => {
                if let Some(win) = self.win_mut(hwnd) {
                    win.page.url = Some(url);
                }
            }
            Effect::Bar(hwnd) => {
                if let Some(win) = self.win_mut(hwnd) {
                    let url = win.told.tabs.iter().find(|tab| tab.active);
                    win.bar = Some(url.map_or(String::new(), |tab| tab.url.clone()));
                    win.chosen = Some((0, usize::MAX));
                    for row in &mut win.page.rows {
                        row.focused = false;
                    }
                }
            }
            Effect::Untab(hwnd, title) => {
                let at = self
                    .win(hwnd)
                    .and_then(|w| w.told.tabs.iter().position(|t| t.title == title));
                if let Some(at) = at {
                    self.shut_tab(hwnd, at);
                }
            }
            Effect::Silent(hwnd, seconds) => {
                let until = self.clock + seconds;
                if let Some(win) = self.win_mut(hwnd) {
                    win.silent = until;
                }
            }
            Effect::Later(seconds, what) => self.later.push((self.clock + seconds, what)),
            Effect::Voice(words) => self.voice.push(words),
            Effect::Shut(shut) => self.shut = shut,
            Effect::Hold(code, down) => {
                if down {
                    self.held.insert(code);
                } else {
                    self.held.remove(&code);
                }
            }
            Effect::Pointer(x, y) => self.cursor = (x, y),
            Effect::Nobody(gone) => {
                if gone {
                    self.front = 0;
                } else {
                    self.fall_back();
                }
            }
            Effect::Place(hwnd, x, y) => {
                if let Some(win) = self.win_mut(hwnd) {
                    let [l, t, r, b] = win.told.rect;
                    win.told.rect = [x, y, x + r - l, y + b - t];
                }
            }
            Effect::Plays(all) => self.playing = all.iter().map(Playing2::real).collect(),
            Effect::Played(hwnd) => self.board_plays(hwnd),
            Effect::Board(hwnd, board) => {
                if let Some(win) = self.win_mut(hwnd) {
                    win.page.boards = vec![*board];
                    self.board_waits(hwnd);
                }
            }
            Effect::Moved(hwnd, x, y) => {
                if let Some(win) = self.win_mut(hwnd) {
                    let [l, t, r, b] = win.told.rect;
                    win.told.rect = [l + x, t + y, r + x, b + y];
                    for row in &mut win.page.rows {
                        (row.rect[0], row.rect[1]) = (row.rect[0] + x, row.rect[1] + y);
                    }
                    win.page.boards.iter_mut().for_each(|one| one.shift(x, y));
                }
            }
        }
    }

    /// Whether the piece says what happens then.
    pub fn told(&mut self, when: &str, hwnd: isize) -> bool {
        let found = self.piece.rules.iter().enumerate().position(|(n, rule)| {
            let (rule_, when) = (rule.when.casefold(), when.casefold());
            let fits = match rule_.strip_suffix('*') {
                Some(begin) => when.starts_with(begin),
                None => when == rule_,
            };
            fits && (rule.at == 0 || rule.at == hwnd)
                && (rule.times == 0 || self.used[n] < rule.times)
        });
        let Some(n) = found else { return false };
        self.used[n] += 1;
        let what = self.piece.rules[n].does.clone();
        self.all(&what);
        true
    }

    // ---- the browser

    /// The browser that is used: the one in front, else the first.
    fn browser(&self) -> Option<isize> {
        let of = |w: &&Win| w.browser();
        self.win(self.front)
            .filter(of)
            .or_else(|| self.wins.iter().find(of))
            .map(|w| w.told.hwnd)
    }

    fn load(&mut self, hwnd: isize, url: &str) {
        let site = self
            .piece
            .sites
            .iter()
            .filter(|site| url.starts_with(&site.url))
            .max_by_key(|site| site.url.len())
            .cloned()
            .unwrap_or_else(|| Site {
                url: url.into(),
                title: "Page not found".into(),
                takes: 0.4,
                ..Site::default()
            });
        let Some(win) = self.win_mut(hwnd) else {
            return;
        };
        win.bar = None;
        if let Some(tab) = win.active() {
            url.clone_into(&mut tab.url);
            tab.title = "Untitled".into();
        }
        win.told.title = "Untitled".into();
        win.page = Page::default();
        win.load += 1;
        let takes = if site.takes > 0.0 { site.takes } else { 0.4 };
        let there = vec![
            Effect::Page(hwnd, site.page.clone()),
            Effect::Title(hwnd, site.title),
        ];
        self.later.push((self.clock + takes, there));
    }

    pub fn visit(&mut self, url: &str) {
        let Some(hwnd) = self.browser() else { return };
        if let Some(tab) = self.win_mut(hwnd).and_then(Win::active) {
            let old = std::mem::take(&mut tab.url);
            tab.past.push(old);
            tab.next.clear();
        }
        self.load(hwnd, url);
    }

    /// Another tab comes to the front.
    pub fn choose(&mut self, hwnd: isize, n: usize) {
        let clock = self.clock;
        let Some(win) = self.win_mut(hwnd) else {
            return;
        };
        let old = win.active().map_or(String::new(), |tab| tab.url.clone());
        win.before = (old, clock + win.told.late);
        // What was filled in stays in the tab that is left
        for (k, tab) in win.told.tabs.iter_mut().enumerate() {
            tab.active = k == n;
        }
        win.bar = None;
        let Some((title, page)) = win.active().map(|t| (t.title.clone(), t.page.clone())) else {
            return;
        };
        self.show(hwnd, &page);
        self.happens(Effect::Title(hwnd, title));
    }

    pub fn new_tab(&mut self, hwnd: isize, url: &str) {
        let Some(win) = self.win_mut(hwnd) else {
            return;
        };
        win.told.tabs.push(TabTold {
            title: "New tab".into(),
            ..TabTold::default()
        });
        let last = win.told.tabs.len() - 1;
        self.choose(hwnd, last);
        if !url.is_empty() {
            self.load(hwnd, url);
        }
    }

    pub fn shut_tab(&mut self, hwnd: isize, n: usize) {
        let Some(win) = self.win_mut(hwnd) else {
            return;
        };
        if n >= win.told.tabs.len() {
            return;
        }
        let gone = win.told.tabs.remove(n);
        let (active, left) = (gone.active, win.told.tabs.len());
        win.told.shut.push(gone);
        if left == 0 {
            self.happens(Effect::Gone(hwnd));
        } else if active {
            self.choose(hwnd, n.min(left - 1));
        }
    }

    fn travel(&mut self, hwnd: isize, back: bool) {
        let url = self.win_mut(hwnd).and_then(Win::active).and_then(|tab| {
            let (from, to) = if back {
                (&mut tab.past, &mut tab.next)
            } else {
                (&mut tab.next, &mut tab.past)
            };
            let url = from.pop()?;
            to.push(tab.url.clone());
            Some(url)
        });
        if let Some(url) = url {
            self.load(hwnd, &url);
        }
    }

    /// The keys that a browser knows itself.
    fn browses(&mut self, hwnd: isize, combo: &str) -> bool {
        let Some(win) = self.win(hwnd).filter(|w| w.browser()) else {
            return false;
        };
        let count = win.told.tabs.len();
        let at = win.told.tabs.iter().position(|t| t.active).unwrap_or(0);
        match combo {
            "ctrl+t" => self.new_tab(hwnd, ""),
            "ctrl+w" => self.shut_tab(hwnd, at),
            "ctrl+tab" | "ctrl+pagedown" => self.choose(hwnd, (at + 1) % count),
            "ctrl+pageup" => self.choose(hwnd, (at + count - 1) % count),
            "ctrl+1" => self.choose(hwnd, 0),
            "ctrl+shift+t" => {
                let Some(tab) = self.win_mut(hwnd).and_then(|w| w.told.shut.pop()) else {
                    return true;
                };
                if let Some(win) = self.win_mut(hwnd) {
                    win.told.tabs.push(tab);
                }
                self.choose(hwnd, count);
            }
            "alt+left" => self.travel(hwnd, true),
            "alt+right" => self.travel(hwnd, false),
            "f5" => {
                let url = win.told.tabs[at].url.clone();
                self.load(hwnd, &url);
            }
            "ctrl+l" | "alt+d" => {
                let url = win.told.tabs[at].url.clone();
                if let Some(win) = self.win_mut(hwnd) {
                    win.bar = Some(url);
                    win.chosen = Some((0, usize::MAX));
                    for row in &mut win.page.rows {
                        row.focused = false;
                    }
                }
            }
            _ => return false,
        }
        true
    }

    // ---- the pointer

    /// The window that lies on top there.
    pub fn at(&self, x: i32, y: i32) -> Option<&Win> {
        self.wins.iter().find(|w| {
            let [l, t, r, b] = w.told.rect;
            w.seen() && l <= x && x < r && t <= y && y < b
        })
    }

    /// The window there, and the names of the controls that a click there reaches: the smallest one first, then what it lies in.
    fn names_at(&self, (x, y): (i32, i32)) -> (isize, Vec<String>) {
        let Some(win) = self.at(x, y) else {
            return (0, vec![]);
        };
        let holds = |r: Rect| r[0] <= x && x < r[0] + r[2] && r[1] <= y && y < r[1] + r[3];
        let mut rows: Vec<&Row> = win.page.rows.iter().filter(|row| holds(row.rect)).collect();
        // What lies on top of the page comes before what is below it
        rows.sort_by_key(|row| (!row.top, row.rect[2] as i64 * row.rect[3] as i64));
        let names = rows.iter().map(|row| row.title.clone()).collect();
        (win.told.hwnd, names)
    }

    fn name_at(&self, at: (i32, i32)) -> (isize, String) {
        let (hwnd, names) = self.names_at(at);
        (hwnd, names.into_iter().next().unwrap_or_default())
    }

    pub fn press(&mut self, how: &str, at: (i32, i32)) {
        let (hwnd, names) = self.names_at(at);
        if hwnd == 0 {
            return;
        }
        if hwnd != self.front {
            let popup = self.win(hwnd).is_some_and(|w| w.told.popup);
            if !popup {
                self.lift(hwnd);
            }
        }
        let tab = self.win(hwnd).and_then(|w| {
            w.tabs()
                .iter()
                .position(|tab| inside([at.0, at.1, 1, 1], tab.rect))
        });
        if let Some(n) = tab.filter(|_| how == "click") {
            self.choose(hwnd, n);
            return;
        }
        if how == "click"
            && names.iter().all(|name| !self.tops(hwnd, name))
            && self.board_touched(hwnd, at, at)
        {
            return;
        }
        if how == "click"
            && let Some(first) = names.first()
        {
            self.touched(hwnd, first);
        }
        for name in names {
            if self.told(&format!("{how} {name}"), hwnd) {
                return;
            }
        }
    }

    /// This control lies on top of the page.
    fn tops(&self, hwnd: isize, title: &str) -> bool {
        let rows = self.win(hwnd).map(|w| &w.page.rows);
        rows.is_some_and(|rows| rows.iter().any(|row| row.top && row.title == title))
    }

    /// What every app does with a click by itself.
    fn touched(&mut self, hwnd: isize, title: &str) {
        let clock = self.clock;
        let Some(win) = self.win_mut(hwnd) else {
            return;
        };
        let Some(n) = win.page.rows.iter().position(|row| row.title == title) else {
            return;
        };
        let kind = win.page.rows[n].kind;
        for (k, row) in win.page.rows.iter_mut().enumerate() {
            row.focused = k == n && (FIELDS.contains(&row.kind) || row.kind == BUTTON);
            if kind == TAB && row.kind == TAB || kind == OPTION && row.kind == OPTION {
                row.selected = k == n;
            }
        }
        win.chosen = None;
        win.bar = None;
        if let Some(one) = win.editor() {
            one.select(clock, usize::MAX, usize::MAX);
        }
        if kind == CHECK || win.page.rows[n].togglable {
            toggled(&mut win.page.rows[n]);
        }
    }

    // ---- the keyboard

    /// The name of what is held and pressed: "ctrl+shift+t".
    fn combo(&self, code: u16) -> String {
        let mut names: Vec<String> = [
            (0x5B, "win"),
            (0x11, "ctrl"),
            (0x12, "alt"),
            (0x10, "shift"),
        ]
        .iter()
        .filter(|(held, _)| self.held.contains(held))
        .map(|(_, name)| (*name).to_owned())
        .collect();
        names.push(key_name(code));
        names.join("+")
    }

    /// A whole text comes to the cursor at once.
    pub fn insert(&mut self, text: &str) {
        if !self.edits(|one, clock| one.insert(clock, text)) {
            self.typed(text);
        }
    }

    /// Do something in the field with the cursor. False when that has no ways of its own.
    fn edits(&mut self, act: impl FnOnce(&mut Editing, f64)) -> bool {
        let clock = self.clock;
        let Some(win) = self.win_mut(self.front) else {
            return false;
        };
        let Some(one) = win.editor() else {
            return false;
        };
        act(one, clock);
        win.edited();
        true
    }

    fn typed(&mut self, text: &str) {
        if self.edits(|one, clock| text.encode_utf16().for_each(|unit| one.unit(clock, unit))) {
            return;
        }
        let Some(win) = self.win_mut(self.front) else {
            return;
        };
        let chosen = win.chosen.take();
        let place = |old: &str| -> String {
            match chosen {
                Some((from, to)) => {
                    let all: Vec<char> = old.chars().collect();
                    let (from, to) = (from.min(all.len()), to.min(all.len()));
                    let (head, tail) = (&all[..from], &all[to..]);
                    head.iter().collect::<String>() + text + &tail.iter().collect::<String>()
                }
                None => format!("{old}{text}"),
            }
        };
        if let Some(bar) = &mut win.bar {
            *bar = place(bar);
            return;
        }
        let Some(n) = win.focused().filter(|n| {
            let row = &win.page.rows[*n];
            FIELDS.contains(&row.kind) && row.enabled && !row.readonly
        }) else {
            return;
        };
        let text = place(win.page.rows[n].value());
        win.fill(n, &text);
        if win.told.exe == "notepad.exe" && !win.told.title.starts_with('*') {
            win.told.title.insert(0, '*');
        }
    }

    fn pressed(&mut self, code: u16) {
        let combo = self.combo(code);
        let front = self.front;
        if self.told(&format!("press {combo}"), front) {
            return;
        }
        if self.browses(front, &combo) {
            return;
        }
        let lines = self.win(front).is_some_and(Win::several);
        let mut known = false;
        self.edits(|one, clock| known = one.key(clock, &combo, lines));
        if known {
            return;
        }
        let notepad = self.win(front).is_some_and(|w| w.told.exe == "notepad.exe");
        let several = |win: &Win| {
            win.focused().is_some_and(|n| {
                win.page.rows[n].kind == DOC || win.page.rows[n].value().contains('\n')
            })
        };
        match &*combo {
            "ctrl+a" => self.chosen(Some((0, usize::MAX))),
            "ctrl+end" | "end" => self.chosen(None),
            "ctrl+n" if notepad => {
                if let Some(win) = self.win_mut(front) {
                    win.told.title = "Untitled - Notepad".into();
                    for row in &mut win.page.rows {
                        if row.kind == DOC {
                            row.value = Some(String::new());
                            row.focused = true;
                        }
                    }
                }
            }
            "ctrl+s" if notepad => {
                if let Some(win) = self.win_mut(front) {
                    win.told.title = win.told.title.trim_start_matches('*').to_owned();
                }
            }
            "shift+enter" => self.typed("\n"),
            "enter" => {
                let bar = self.win_mut(front).and_then(|w| w.bar.take());
                if let Some(url) = bar {
                    let url = if url.contains("://") {
                        url
                    } else {
                        format!("https://{url}")
                    };
                    self.visit(&url);
                } else if self.win(front).is_some_and(several) {
                    self.typed("\n");
                } else {
                    // As a page does it: Enter presses the button that has the keyboard
                    let name = self.win(front).and_then(|w| {
                        let n = w.focused()?;
                        (w.page.rows[n].kind == BUTTON).then(|| w.page.rows[n].title.clone())
                    });
                    if let Some(name) = name {
                        self.touched(front, &name);
                        self.told(&format!("click {name}"), front);
                    }
                }
            }
            "backspace" | "delete" => {
                let whole = self.win(front).is_some_and(|w| w.chosen.is_some());
                if whole {
                    self.typed("");
                }
            }
            "space" => self.typed(" "),
            "tab" => self.next_field(),
            _ => {
                let plain = combo.strip_prefix("shift+").unwrap_or(&combo);
                if plain.chars().count() == 1 {
                    let text = if plain.len() < combo.len() {
                        plain.to_uppercase()
                    } else {
                        plain.to_owned()
                    };
                    self.typed(&text);
                }
            }
        }
    }

    fn next_field(&mut self) {
        let front = self.front;
        let Some(win) = self.win_mut(front) else {
            return;
        };
        let fields: Vec<usize> = (0..win.page.rows.len())
            .filter(|n| FIELDS.contains(&win.page.rows[*n].kind))
            .collect();
        if fields.is_empty() {
            return;
        }
        let now = win
            .focused()
            .and_then(|n| fields.iter().position(|f| *f == n));
        let next = fields[now.map_or(0, |n| (n + 1) % fields.len())];
        for (n, row) in win.page.rows.iter_mut().enumerate() {
            row.focused = n == next;
        }
        win.chosen = Some((0, usize::MAX));
        self.edits(|one, clock| one.select(clock, 0, usize::MAX));
    }

    pub fn chosen(&mut self, part: Option<(usize, usize)>) {
        let front = self.front;
        if let Some(win) = self.win_mut(front) {
            win.chosen = part;
        }
    }

    // ---- what is sent

    /// Take what a program sends, as Windows would.
    pub fn take(&mut self, events: &[Event]) {
        self.note(events);
        for event in events {
            match *event {
                Event::Move { .. } if self.piece.stuck => {}
                Event::Move { x, y } => {
                    let [l, t, r, b] = self.piece.screen;
                    let along = |step: i32, from: i32, size: i32| {
                        from + (step as f64 * (size - 1) as f64 / 65535.0).round() as i32
                    };
                    self.cursor = (along(x, l, r - l), along(y, t, b - t));
                }
                Event::Button { which, up: false } => {
                    self.down = Some((which, self.cursor));
                    if which == Which::Left {
                        self.taps.push((self.clock, self.cursor));
                    }
                }
                Event::Button { which, up: true } => self.let_go(which),
                Event::Wheel { notches, .. } => self.rolled(notches),
                Event::Letter { unit, up: false } => {
                    if !self.edits(|one, clock| one.unit(clock, unit)) {
                        self.typed(&String::from_utf16_lossy(&[unit]));
                    }
                }
                Event::Letter { .. } => {}
                Event::Key { code, up: true, .. } => {
                    if !self.piece.hang.contains(&generic(code)) {
                        self.held.remove(&generic(code));
                    }
                }
                Event::Key { code, .. } => {
                    let code = generic(code);
                    if [0x10, 0x11, 0x12, 0x5B].contains(&code) {
                        self.held.insert(code);
                    } else if code != 0xE8 {
                        self.pressed(code);
                    }
                }
            }
        }
    }

    fn let_go(&mut self, which: Which) {
        let Some((down, from)) = self.down.take() else {
            return;
        };
        if down != which {
            return;
        }
        let at = self.cursor;
        if (at.0 - from.0).abs() > 5 || (at.1 - from.1).abs() > 5 {
            let ((hwnd, a), (_, b)) = (self.name_at(from), self.name_at(at));
            if !self.board_touched(hwnd, from, at) {
                self.told(&format!("drag {a} > {b}"), hwnd);
            }
            return;
        }
        if which == Which::Right {
            self.press("right", at);
            return;
        }
        let twice = self
            .clicked
            .is_some_and(|(when, place)| self.clock - when < 0.4 && place == at);
        self.clicked = (!twice).then_some((self.clock, at));
        self.press(if twice { "double" } else { "click" }, at);
    }

    fn rolled(&mut self, notches: i32) {
        let (hwnd, _) = self.name_at(self.cursor);
        let way = if notches > 0 { "down" } else { "up" };
        if self.told(&format!("scroll {way}"), hwnd) {
            return;
        }
        if let Some(win) = self.win_mut(hwnd)
            && let Some(far) = &mut win.page.far
        {
            *far = (*far + 10.0 * notches as f64).clamp(0.0, 100.0);
        }
    }

    /// Write down what was sent, short enough to be read.
    fn note(&mut self, events: &[Event]) {
        let joined = |log: &mut Vec<Value>, name: &str, more: Value| {
            if let Some(Value::Array(last)) = log.last_mut()
                && last[0] == name
                && let Some(list) = last[1].as_array_mut()
            {
                list.push(more);
                return;
            }
            log.push(json!([name, [more]]));
        };
        for event in events {
            match *event {
                Event::Move { x, y } => joined(&mut self.log, "move", json!([x, y])),
                Event::Letter { unit, up } => {
                    joined(
                        &mut self.log,
                        "letters",
                        json!(if up { -i32::from(unit) } else { unit.into() }),
                    );
                }
                Event::Key { code, up, far } => {
                    let how = format!(
                        "{}{}{}",
                        key_name(code),
                        if far { " far" } else { "" },
                        if up { " up" } else { " down" }
                    );
                    self.log.push(json!(["key", how]));
                }
                Event::Button { which, up } => {
                    let how = format!("{which:?} {}", if up { "up" } else { "down" });
                    self.log.push(json!(["button", how]));
                }
                Event::Wheel { notches, sideways } => {
                    self.log.push(json!(["wheel", notches, sideways]));
                }
            }
        }
    }
}

fn toggled(row: &mut Row) {
    row.toggle = Some(if row.toggle == Some(1) { 0 } else { 1 });
}

/// Left and right Ctrl are the same here.
fn generic(code: u16) -> u16 {
    match code {
        0xA0 | 0xA1 => 0x10,
        0xA2 | 0xA3 => 0x11,
        0xA4 | 0xA5 => 0x12,
        0x5C => 0x5B,
        code => code,
    }
}

pub fn key_name(code: u16) -> String {
    let name = match code {
        0x0D => "enter",
        0x1B => "escape",
        0x09 => "tab",
        0x20 => "space",
        0x08 => "backspace",
        0x2E => "delete",
        0x26 => "up",
        0x28 => "down",
        0x25 => "left",
        0x27 => "right",
        0x24 => "home",
        0x23 => "end",
        0x21 => "pageup",
        0x22 => "pagedown",
        0x10 => "shift",
        0x11 => "ctrl",
        0x12 => "alt",
        0x5B => "win",
        0xE8 => "nothing",
        0x70..=0x7B => return format!("f{}", code - 0x6F),
        0x30..=0x39 | 0x41..=0x5A => {
            return char::from(code as u8).to_ascii_lowercase().to_string();
        }
        _ => return format!("{code:#x}"),
    };
    name.into()
}
