//! What is done while the user still speaks: the screen is looked at already, and what they have said to open is opened. So the question to the model
//! goes out as soon as their words are there. All of it stays on this PC, and is forgotten when nothing comes of it.

use crate::{
    Eyes, Memo, Photo, Start, Ways,
    desk::{Desk, Early, Question, Secret, Silence},
    words::HASTE,
};
use serde_json::{Map, Value};
use std::{collections::HashSet, sync::Arc};
use xenode_hands::{Body, Done, Halt, Line, Outcome, named, world::World};
use xenode_lines::listed::PRESS;
use xenode_mind::{
    launcher::{APPS, SITES, resolve_url},
    mind::{only_opens, opening},
    rows::Row,
    window::Window,
};
use xenode_py::{Re, Str, re::escape};
use xenode_screen::{glance::differs, picture::Grey, windows::AI_CHATS};

/// What was seen when the user began to speak.
#[derive(Clone, Debug)]
pub struct Ready {
    pub at: f64,
    pub win: Window,
    pub rows: Vec<Row>,
    pub view: Option<Arc<Photo>>,
    pub shot: Option<Grey>,
    /// The page was still coming.
    pub loading: bool,
    /// It changes by itself, as a film does.
    pub moves: bool,
}

/// What was opened while they were still speaking.
#[derive(Clone, Debug)]
pub struct Started {
    pub at: f64,
    /// Its name, or for a window their words.
    pub name: String,
    pub what: String,
    /// Whether that is sure. None: a window that was asked for plainly.
    pub sure: Option<bool>,
}

/// All that was done before the task was there.
#[derive(Clone, Debug, Default)]
pub struct Ahead {
    pub ready: Option<Ready>,
    pub started: Option<Started>,
}

/// Nobody to listen to, and nobody to ask.
struct Quiet;

impl Desk for Quiet {
    fn talking(&self) -> bool {
        false
    }
    fn speaking(&self) -> bool {
        false
    }
    fn hush(&self) {}
    fn has_words(&self) -> bool {
        false
    }
    fn has_secrets(&self) -> bool {
        false
    }
    fn wait(&self, _: f64) {}
    fn taken(&self) -> Vec<String> {
        vec![]
    }
    fn handed(&self) -> Vec<Secret> {
        vec![]
    }
    fn heard(&self) -> usize {
        0
    }
    fn ask(&self, _: &Question, _: Option<Early>) -> Result<String, Silence> {
        Err(Halt::Fault("nobody is there to ask".into()).into())
    }
    fn later(&self, _: &str) -> String {
        String::new()
    }
}

/// Nothing is told, and only `over` ends it.
struct Silent<F>(F);

impl<F: Fn() -> bool + Send + Sync> Line for Silent<F> {
    fn emit(&self, _: &str, _: Map<String, Value>) {}
    fn stopped(&self) -> bool {
        (self.0)()
    }
}

fn eyes(
    world: &Arc<dyn World>,
    own: u32,
    task: &str,
    over: impl Fn() -> bool + Send + Sync + 'static,
) -> Eyes {
    Eyes::new(Start {
        world: world.clone(),
        line: Arc::new(Silent(over)),
        desk: Arc::new(Quiet),
        beside: Arc::new(|_| {}),
        own,
        focus: 0,
        task,
        memo: Memo::default(),
        ways: Ways::default(),
        ahead: Ahead::default(),
    })
}

/// Whether what was seen beforehand is still so, as a word for the log, and what the window looks like now: “used” when it is, “moves” when only a
/// film or the like goes on. Anything else says why it is of no use any more.
pub fn holds(world: &dyn World, ready: Option<&Ready>) -> (&'static str, Option<Grey>) {
    let Some(ready) = ready else {
        return ("none", None);
    };
    if world.now() - ready.at > 20.0 {
        return ("old", None);
    }
    if ready.loading || ready.view.is_none() {
        return ("loading", None);
    }
    let win = &ready.win;
    let same = |now: &Window| (now.hwnd, &now.title, now.rect) == (win.hwnd, &win.title, win.rect);
    if !world.foreground().as_ref().is_some_and(same) {
        return ("window", None);
    }
    let now = world.glance(win.rect);
    let how = if !differs(ready.shot.as_ref(), now.as_ref(), &[]) {
        "used"
    } else if ready.moves {
        "moves"
    } else {
        "changed"
    };
    (how, now)
}

impl Ahead {
    /// The user begins to speak: look already. When the screen is still the same once their words are there, the question goes at once. Nothing is
    /// clicked, and no window is moved. `again`: they pause, and that may have been all. Look once more when something is different by now.
    pub fn prepare(&mut self, world: &Arc<dyn World>, own: u32, again: bool) {
        if again && ["used", "moves"].contains(&holds(&**world, self.ready.as_ref()).0) {
            return;
        }
        self.ready = None;
        let body = Body {
            world: world.clone(),
            line: Arc::new(Silent(|| false)),
            own,
        };
        let chats: HashSet<String> = AI_CHATS.iter().map(|one| (*one).to_owned()).collect();
        let front = world.foreground();
        if front
            .is_none_or(|win| !named::usable(&body, &win, &chats, true) || world.hangs(win.hwnd))
        {
            return;
        }
        self.ready = eyes(world, own, "", || false).seen_beforehand();
    }

    /// The user is still speaking, and has already said what to open. `hurried`: whether the task itself has come, and has more to do. Then it does
    /// not wait long any more. What came of it is told to that task.
    pub fn begin(
        &mut self,
        world: &Arc<dyn World>,
        own: u32,
        name: &str,
        said: &str,
        hurried: Arc<dyn Fn() -> bool + Send + Sync>,
    ) -> bool {
        let ready = self.ready.take();
        self.started = None;
        let began = world.now();
        let body = Body {
            world: world.clone(),
            line: Arc::new(Silent(|| false)),
            own,
        };
        let window = |hwnd: &str| {
            let hwnd: isize = hwnd.parse().unwrap_or(0);
            world.top_windows().into_iter().find(|w| w.hwnd == hwnd)
        };
        if let Some(hwnd) = name.strip_prefix("minimize:") {
            let win = window(hwnd).filter(|win| body.put_away(win.hwnd));
            let there = win.is_some();
            if let Some(win) = win {
                self.has_started(
                    world,
                    said,
                    format!("{} is minimized", body.name_of(&win)),
                    None,
                );
            }
            return there;
        }
        if let Some(hwnd) = name.strip_prefix("window:") {
            // “go to the other Claude window”
            let Some(win) = window(hwnd) else {
                return false;
            };
            let Ok((what, true)) = body.reach(&win) else {
                return false;
            };
            let which = if what.contains("It has") {
                format!(", window {}", body.open_windows().quoted(&win))
            } else {
                String::new()
            };
            let what = format!("{} is in front{which}", body.name_of(&win));
            self.has_started(world, said, what, None);
            return true;
        }
        let known = SITES.iter().any(|one| one.0 == name) || APPS.iter().any(|one| one.0 == name);
        let button = |r: &Row| r.is(PRESS) && r.title.bare().casefold() == name;
        if !known
            && let Some(ready) = &ready
            && ready.rows.iter().any(button)
        {
            self.ready = Some(ready.clone());
            return false; // “open settings”: there is a button with this name in front of them
        }
        let clock = world.clone();
        let over = move || hurried() && clock.now() - began > HASTE;
        let mut one = eyes(world, own, said, over);
        let came = one.goes(name);
        let (what, sure) = match came {
            Err(Halt::Stopped) => ("it was started, and is still on its way".into(), false),
            came => came.unwrap_or_default(),
        };
        let there = !what.is_empty();
        if there {
            self.has_started(world, name, what, Some(sure));
        }
        body.let_go();
        there
    }

    fn has_started(
        &mut self,
        world: &Arc<dyn World>,
        name: &str,
        what: String,
        sure: Option<bool>,
    ) {
        self.started = Some(Started {
            at: world.now(),
            name: name.to_owned(),
            what,
            sure,
        });
    }

    /// The result when the user wanted nothing but what was opened while they spoke, and it is there.
    pub fn only_that(&mut self, world: &dyn World, task: &str) -> Option<Outcome> {
        let started = self.started.clone()?;
        let Some(sure) = started.sure else {
            // A window that was asked for plainly
            self.started = None;
            let same = task.partition("\n").0.bare() == started.name.bare();
            return same.then(|| Outcome::done(format!("{}.", started.what)));
        };
        let apps = world.apps(true);
        let name = started.name;
        if world.now() - started.at > 20.0
            || !only_opens(task, &apps)
            || opening(task, true, false, &apps) != name
            || !sure && resolve_url(&name).is_some()
        {
            return None; // or a page that led somewhere else: somebody has to look at it
        }
        self.started = None;
        let name = Re::of(&escape(&name), "i")
            .search(task)
            .map_or(name.title(), |m| m[0].to_owned());
        Some(if sure {
            Outcome::done(format!("{name} is open."))
        } else {
            Outcome::new("unverified", format!("{name} was started."))
        })
    }
}

impl Eyes {
    fn seen_beforehand(mut self) -> Option<Ready> {
        let (win, rows) = self.look().ok()?;
        if win.hwnd == 0 {
            return None;
        }
        let view = self.picture(&win, &rows);
        let now = self.world().glance(win.rect);
        Some(Ready {
            at: self.now(),
            moves: differs(self.shot.as_ref(), now.as_ref(), &[]),
            shot: self.shot.take(),
            loading: self.loading,
            win,
            rows,
            view,
        })
    }

    fn goes(&mut self, name: &str) -> Done<(String, bool)> {
        self.go(name)
    }
}

/// Load and try everything once, so that the first look of a task is as fast as the next ones. Only the bar at the bottom of the screen is looked at,
/// and what is on it is forgotten at once.
pub fn warm(world: &dyn World) {
    world.apps(true);
    if let Some(bar) = world.shell("Shell_TrayWnd") {
        let (a, b) = (world.glance(bar.rect), world.glance(bar.rect));
        differs(a.as_ref(), b.as_ref(), &[]);
        _ = world.rows(&bar, true);
    }
    _ = world.playing();
}
