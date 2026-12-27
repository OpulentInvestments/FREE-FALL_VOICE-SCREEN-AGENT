//! Everything outside of the hands: what Windows shows, and what it is told.

use crate::{Done, Halt, input::Event};
use std::sync::Arc;
use xenode_mind::{
    launcher::Apps,
    rows::{Rect, Row},
    veil::Veil,
    window::{Area, Window},
};
use xenode_screen::{
    Seen,
    form::Form,
    lens::Lens,
    picture::{Box4, Grey, Picture},
    reader::Reader,
    windows::asks_to_sign_in,
};
pub use xenode_screen::{
    browser::Tab,
    caret::{At, Caret, Spot},
};

/// How a window is to be shown.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Show {
    Minimized,
    Maximized,
    Restored,
}

/// How a window is shown now.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct State {
    pub exists: bool,
    pub visible: bool,
    pub minimised: bool,
    pub maximised: bool,
    /// Windows itself has hidden it, as on another desktop.
    pub cloaked: bool,
}

impl State {
    /// Somebody could see it, if nothing lay over it.
    pub fn there(self) -> bool {
        self.exists && self.visible
    }
}

/// Something that plays, as Windows knows it.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Playing {
    /// The player.
    pub source: String,
    /// "Playing", "Paused", "Stopped", …
    pub state: String,
    pub title: String,
    pub artist: String,
}

/// A picture of the screen, and the places that were made black in it.
#[derive(Clone, Debug, Default)]
pub struct Shot {
    pub picture: Picture,
    pub covered: Vec<Rect>,
}

impl Shot {
    /// Nothing was black there.
    pub fn safe(&self, x: i32, y: i32) -> bool {
        !self
            .covered
            .iter()
            .any(|[l, t, w, h]| l - 4 <= x && x <= l + w + 4 && t - 4 <= y && y <= t + h + 4)
    }
}

/// A look once more, right before something is done.
pub type Guard<'a> = &'a mut dyn FnMut() -> bool;

pub trait World: Send + Sync {
    // ---- the clock

    /// Seconds that only go on.
    fn now(&self) -> f64;
    fn sleep(&self, seconds: f64);

    // ---- windows

    /// The window with the keyboard, which may be a part of another one. 0 for none.
    fn front(&self) -> isize;
    /// The whole window that this one is a part of.
    fn root(&self, hwnd: isize) -> isize;
    /// The window that this one belongs to in the end: a dialog to its app.
    fn root_owner(&self, hwnd: isize) -> isize;
    fn info(&self, hwnd: isize) -> Option<Window>;
    fn state(&self, hwnd: isize) -> State;
    /// All that a person would see or find in the taskbar, the one in front first.
    fn top_windows(&self) -> Vec<Window>;
    /// Menus, lists and small windows that this one has opened.
    fn popups(&self, front: &Window) -> Vec<Window>;
    /// The question of an app that waits in a window of its own. 0 for none.
    fn asks_in(&self, hwnd: isize) -> isize;
    /// The part of a Windows app inside of its frame.
    fn inner(&self, hwnd: isize) -> Option<Window>;
    /// Some window of this class that belongs to Windows itself, whether it is to be seen or not.
    fn shell(&self, class: &str) -> Option<Window>;
    fn window_at(&self, x: i32, y: i32) -> Option<Window>;
    /// `under` is `front`, or something that `front` has opened.
    fn part_of(&self, under: Option<&Window>, front: &Window) -> bool;
    /// Windows calls it “not responding”.
    fn hangs(&self, hwnd: isize) -> bool;
    /// It answers within a moment.
    fn answers(&self, hwnd: isize) -> bool;
    /// A palette that the taskbar does not show either.
    fn is_tool(&self, hwnd: isize) -> bool;
    /// A small window that always stays on top: a film, a call, a timer.
    fn is_float(&self, w: &Window) -> bool;
    /// Those that lie over this window, front first. They belong to nobody's work.
    fn floats(&self, front: &Window, own: u32) -> Vec<Window>;
    /// It has no title bar.
    fn bare_frame(&self, hwnd: isize) -> bool;
    fn elevated(&self, pid: u32) -> bool;
    /// What the maker calls the program, or "".
    fn product(&self, pid: u32) -> String;
    /// Why nothing may be done in this window.
    fn protected(&self, w: Option<&Window>) -> Option<String>;
    /// What the user should know before their yes opens this window. "" when no yes is needed, or none helps.
    fn liftable(&self, w: Option<&Window>) -> String;
    /// The user has said yes to this program.
    fn permit(&self, exe: &str);
    /// A window of the Explorer that somebody works in.
    fn folder(&self, w: &Window) -> bool;
    /// Windows itself asks for something, and no program may do anything.
    fn shut_out(&self) -> bool;
    /// Start, the search or the task view lies over the windows.
    fn shell_over(&self) -> bool;
    /// The folder that a dialog for opening or saving shows, or "".
    fn dialog_folder(&self, front: &Window) -> String;
    /// How many pixels one step is in this window: 1 at 96 dots an inch.
    fn scale(&self, hwnd: isize) -> f64;
    /// The whole screen that a window is on. Of 0 the main one.
    fn screen_of(&self, hwnd: isize) -> Area;
    /// The taskbar, its edge of the screen (0 left, 1 top, 2 right, 3 bottom), and whether it hides itself.
    fn taskbar(&self) -> (Option<Window>, u32, bool);

    /// Tell Windows to bring it to the front. `again`: how often that was tried before.
    fn raise(&self, hwnd: isize, again: u32);
    fn show(&self, hwnd: isize, how: Show);
    /// As the cross in its corner does.
    fn close(&self, hwnd: isize);
    /// Move it without giving it the keyboard. `size`: as large as that.
    fn place(&self, hwnd: isize, x: i32, y: i32, size: Option<(i32, i32)>) -> bool;
    /// Open a program, a file or an address, as Explorer does.
    fn open(&self, target: &str, args: &str) -> bool;
    fn lock(&self);
    /// The apps of the Start menu. `wait`: until Windows has told them. Else what is known already.
    fn apps(&self, wait: bool) -> Arc<Apps>;
    /// The user has said yes to a program that is closed otherwise.
    fn allow(&self, name: &str);

    // ---- what is in a window

    fn rows(&self, win: &Window, states: bool) -> Seen<Vec<Row>>;
    fn links(&self, win: &Window) -> Seen<Vec<(String, String)>>;
    fn names(&self, win: &Window, kind: i32) -> Seen<Vec<String>>;
    /// Press a control itself, whatever lies over it.
    fn press(&self, win: &Window, kind: i32, title: &str, rect: Rect) -> Seen<bool>;
    /// Scroll until this control can be seen.
    fn bring(&self, win: &Window, kind: i32, title: &str, rect: Rect) -> Seen<bool>;
    /// What a click there would reach.
    fn at(&self, win: &Window, x: i32, y: i32) -> Seen<Option<Row>>;
    /// `most`: so many letters.
    fn page_text(&self, win: &Window, most: usize) -> Seen<String>;
    fn console(&self, win: &Window) -> Seen<Option<(Rect, String)>>;
    fn focused_text(&self, win: &Window) -> Seen<Option<(&'static str, String)>>;
    fn focus_name(&self, win: &Window) -> Seen<(&'static str, String)>;
    fn mark(&self, win: &Window, words: &str) -> Seen<bool>;
    /// The text field with the cursor, and what stands around it. `size`: so many letters before the cursor. None: all of the text.
    fn caret(&self, win: &Window, size: Option<usize>) -> Seen<Caret>;
    /// Select from one place in that field to another. False when the words are not there.
    fn choose_words(&self, win: &Window, first: At, last: At) -> Seen<bool>;
    fn reveal(&self, win: &Window, words: &str) -> Seen<String>;
    fn masks(&self, win: &Window) -> Seen<Vec<Rect>>;
    fn sealed(&self, win: &Window) -> Seen<Vec<Row>>;
    /// Scroll the main part of a window by itself: whether it moved (None: it cannot be scrolled in this way), and what to say about it.
    fn scroll(&self, win: &Window, way: &str, amount: &str, guard: Guard)
    -> (Option<bool>, String);

    fn tabs(&self, win: &Window) -> Seen<Vec<Tab>>;
    /// Bring this tab to the front, when it still is where it was. `by_host`: its title may have changed.
    fn choose_tab(&self, win: &Window, tab: &Tab, by_host: bool, guard: Guard) -> Seen<bool>;
    /// Close all tabs that are to go, each by its own button. Gives how many.
    fn close_tabs(
        &self,
        win: &Window,
        gone: &mut dyn FnMut(&str) -> bool,
        guard: Guard,
    ) -> Seen<usize>;
    /// The address of the page in front. `focused`: only when the cursor is in the address bar.
    fn address(&self, win: &Window, focused: bool) -> Option<String>;

    // ---- signing in

    /// The controls of a window themselves, and not only their places.
    fn form(&self, win: &Window) -> Seen<Box<dyn Form + '_>>;
    /// Put the cursor into the password field of this window, when it shows exactly one. Gives whether that is so.
    fn enter_sealed(&self, win: &Window) -> Seen<bool>;
    /// The full path of a running program, or "".
    fn program(&self, pid: u32) -> String;
    /// Whether this account may change a program, or add something to its folder.
    fn replaceable(&self, path: &str) -> bool;
    /// Seconds since 1970.
    fn date(&self) -> f64;

    // ---- pictures

    /// A part of the screen with everything private in black. `own`: the process whose windows are left out by Windows.
    fn shot(&self, part: Box4, own: u32, sign_in: bool) -> Seen<Shot>;
    /// A part of the screen as it is, only to compare. It never leaves this PC, and is forgotten at once.
    fn bare(&self, part: Box4) -> Seen<Picture>;
    /// Looks at a part of the screen again and again, with every picture that the monitor shows. These never leave this PC either.
    fn lens(self: Arc<Self>, part: Box4) -> Seen<Box<dyn Lens>>;
    /// Whoever reads what is written in a picture. None: this PC cannot do that.
    fn reader(&self) -> Option<Arc<dyn Reader>> {
        None
    }
    /// From now on, all that this knows is black in every `shot`.
    fn veil(&self, _veil: &Veil) {}
    /// A small grey picture, only to compare.
    fn glance(&self, part: Box4) -> Option<Grey>;

    // ---- mouse and keyboard

    /// All screens together: left, top, width, height.
    fn room(&self) -> [i32; 4];
    fn cursor(&self) -> (i32, i32);
    /// Send this to Windows, all at once. False when it was refused.
    fn send(&self, events: &[Event]) -> bool;
    /// A key or a button is held down right now, by anybody.
    fn held(&self, code: u16) -> bool;
    /// The key of a letter on the keyboard of this window: its number, and what is held with it (1 Shift, 2 Ctrl, 4 Alt).
    fn key_of(&self, letter: char, hwnd: isize) -> Option<(u8, u8)>;
    fn caps_lock(&self) -> bool;
    /// Hand a whole text to a classic editor at the cursor, as one step that Ctrl+Z takes back. False when the field is something else.
    fn insert(&self, win: &Window, text: &str) -> bool;

    // ---- sound

    /// This PC makes a sound right now. Its voices are not those of the user.
    fn loud(&self) -> bool;
    /// "up", "down", "mute", "unmute" or a number. Gives what the user should hear about it.
    fn volume(&self, change: &str) -> Result<String, String>;
    fn playing(&self) -> Seen<Vec<Playing>>;
    /// "pause", "play", "next", "previous". Gives what the user should hear about it.
    fn player(&self, action: &str) -> Result<String, String>;
}

impl dyn World + '_ {
    /// The window in front as a whole.
    pub fn foreground(&self) -> Option<Window> {
        let front = self.front();
        let root = if front == 0 { 0 } else { self.root(front) };
        self.info(if root == 0 { front } else { root })
    }

    pub fn is_front(&self, hwnd: isize) -> bool {
        let front = self.front();
        front != 0 && (front == hwnd || self.root(front) == hwnd)
    }

    pub fn windows_of(&self, exe: &str) -> Vec<Window> {
        let mut exe = exe.to_lowercase();
        if !exe.ends_with(".exe") {
            exe += ".exe";
        }
        let mut all = self.top_windows();
        all.retain(|w| w.exe == exe);
        all
    }

    /// The window that a person means by the name of an app: the one in front, else the one that was used last.
    pub fn last_used(&self, all: &[Window]) -> Option<Window> {
        let front = self.front();
        all.iter()
            .min_by_key(|w| {
                (
                    w.hwnd != front,
                    asks_to_sign_in(&w.title),
                    self.state(w.hwnd).minimised,
                )
            })
            .cloned()
    }

    /// Wait until something is so. False when it is not after so many seconds.
    pub fn wait(&self, seconds: f64, step: f64, mut is_so: impl FnMut() -> bool) -> bool {
        self.wait_or(seconds, step, || Ok::<_, Halt>(is_so()))
            .unwrap_or(false)
    }

    /// The same for something that may be broken off.
    pub fn wait_or<E>(
        &self,
        seconds: f64,
        step: f64,
        mut is_so: impl FnMut() -> Result<bool, E>,
    ) -> Result<bool, E> {
        let end = self.now() + seconds;
        loop {
            if is_so()? {
                return Ok(true);
            }
            if self.now() >= end {
                return Ok(false);
            }
            self.sleep(step);
        }
    }

    /// False when an app still does not answer after half a minute. `told` is called once, when there is something to wait for.
    pub fn wait_for_app(
        &self,
        hwnd: isize,
        stopped: &dyn Fn() -> bool,
        told: &mut dyn FnMut(),
    ) -> bool {
        let mut since = None;
        while !self.answers(hwnd) {
            let began = *since.get_or_insert_with(|| {
                told();
                self.now()
            });
            if stopped() || self.now() > began + HANGS {
                return false;
            }
            self.sleep(0.1);
        }
        // Windows shows a picture of a silent app in a window of its own, and takes a moment to give the real one back
        let end = self.now() + 4.0;
        while since.is_some()
            && self.now() < end
            && !stopped()
            && self.info(self.front()).is_some_and(|w| w.cls == "Ghost")
        {
            self.sleep(0.1);
        }
        true
    }

    /// Do something that looks once more right before it is done. What that look finds wrong ends it.
    pub fn guarded<T>(
        &self,
        guard: &dyn Fn() -> Done<()>,
        act: impl FnOnce(Guard) -> T,
    ) -> Done<T> {
        let mut halt = None;
        let out = act(&mut || match guard() {
            Ok(()) => true,
            Err(why) => {
                halt = Some(why);
                false
            }
        });
        halt.map_or(Ok(out), Err)
    }
}

/// Seconds that an app may be silent, as while it saves something big.
const HANGS: f64 = 30.0;
