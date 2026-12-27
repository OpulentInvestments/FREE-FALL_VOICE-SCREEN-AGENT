//! The windows that somebody works in, and which one is meant by “this”, “the previous one”, or a name.

use crate::{Body, Done, world::World};
use xenode_mind::{
    launcher::BROWSER_EXES,
    window::Window,
    window_actions::{
        self as rules, CURRENT_WORDS, GENERIC, LAST_WORDS, OWN_EXES, PREVIOUS_WORDS, SKIP_CLASSES,
        content, norm, page_names, similarity,
    },
};
use xenode_py::{Str, unique};

/// The name that a program gives itself. The frame of a Windows app has none of its own.
pub fn made(world: &dyn World, w: &Window) -> String {
    world.product(w.pid)
}

/// What a window is called for the user: “Microsoft Edge”, “Notepad”.
pub fn display_name(world: &dyn World, w: &Window) -> String {
    rules::display_name(w, &made(world, w))
}

/// All windows of apps, the one that is used first, then the others from the front to the back. Minimised ones too, but never our own.
pub fn app_windows(world: &dyn World, own: u32) -> Vec<Window> {
    let mut found = world.top_windows();
    found.retain(|w| {
        !SKIP_CLASSES.contains(&&*w.cls)
            && (own == 0 || w.pid != own)
            && !w.exe.is_empty()
            && !(OWN_EXES.contains(&&*w.exe) && w.title.low().starts_with("freefall"))
    });
    if found.len() > 1 {
        let front = world.front();
        let owner = world.root_owner(front); // a dialog belongs to its window
        let used = |w: &Window| w.hwnd == front || w.hwnd == owner;
        found.sort_by_key(|w| {
            // A video that always stays on top is not in use
            if world.is_float(w) && (!used(w) || world.bare_frame(w.hwnd)) {
                2
            } else {
                i32::from(!used(w))
            }
        });
    }
    found
}

/// A film in its own little window has the keyboard, because somebody has pressed something in it. They work in the large one below, so that
/// one gets the keyboard back.
pub fn under_small(body: &Body) -> Done<()> {
    let world = &*body.world;
    let film = world
        .foreground()
        .filter(|w| w.pid != body.own && world.is_float(w) && world.bare_frame(w.hwnd));
    let Some(film) = film else { return Ok(()) };
    let large = app_windows(world, body.own)
        .into_iter()
        .find(|w| w.hwnd != film.hwnd && !world.state(w.hwnd).minimised && !world.is_float(w));
    if let Some(large) = large {
        body.focus(large.hwnd, 0.6)?;
    }
    Ok(())
}

/// Which window is meant.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Meant {
    pub win: Option<Window>,
    /// "current", "last", "previous", "named" or "page"
    pub how: &'static str,
    pub score: f64,
    /// A question to the user, when the name is not clear.
    pub ask: String,
    pub why: String,
}

impl Meant {
    pub fn this(win: Window, how: &'static str, score: f64) -> Meant {
        Meant {
            win: Some(win),
            how,
            score,
            ..Meant::default()
        }
    }

    pub fn none(why: &str) -> Meant {
        Meant {
            why: why.into(),
            ..Meant::default()
        }
    }

    fn ask(question: String, score: f64) -> Meant {
        Meant {
            ask: question,
            score,
            ..Meant::default()
        }
    }

    fn or(win: Option<Window>, how: &'static str, why: &str) -> Meant {
        win.map_or_else(|| Meant::none(why), |win| Meant::this(win, how, 1.0))
    }
}

pub fn is_browser(w: &Window) -> bool {
    BROWSER_EXES.contains(&&*w.exe)
}

/// The windows on the screen, as seen from what was asked.
#[derive(Clone)]
pub struct Desktop {
    pub body: Body,
    /// The window that was in front when the user began.
    pub focus: isize,
    /// The one that something was done with last.
    pub last: isize,
}

impl Desktop {
    pub fn windows(&self) -> Vec<Window> {
        app_windows(&*self.body.world, self.body.own)
    }

    pub fn current(&self) -> Option<Window> {
        let world = &*self.body.world;
        let wins = self.windows();
        let known = |w: &Window| wins.iter().any(|one| one.hwnd == w.hwnd);
        let front = world.foreground().filter(known);
        if let Some(front) = front.filter(|w| !(world.is_float(w) && world.bare_frame(w.hwnd))) {
            return Some(front);
        }
        if self.focus != 0
            && world.state(self.focus).exists
            && let Some(before) = world.info(self.focus).filter(known)
        {
            return Some(before);
        }
        wins.into_iter().find(|w| !world.state(w.hwnd).minimised)
    }

    fn previous(&self, other_app: bool) -> Option<Window> {
        let current = self.current();
        self.windows().into_iter().find(|w| {
            current
                .as_ref()
                .is_none_or(|c| w.hwnd != c.hwnd && !(other_app && w.exe == c.exe))
        })
    }

    fn last_one(&self) -> Option<Window> {
        let world = &*self.body.world;
        (self.last != 0 && world.state(self.last).exists)
            .then(|| world.info(self.last))
            .flatten()
            .filter(|w| w.pid != self.body.own)
    }

    /// The window that a phrase means. `browser`: only browsers count. `strict`, as for closing: rather a question than a guess.
    pub fn resolve(&self, phrase: &str, browser: bool, strict: bool) -> Meant {
        let (raw, words) = (norm(phrase), content(phrase));
        let mut wins = self.windows();
        if browser {
            wins.retain(is_browser);
        }
        let mut current = self.current();
        if browser && current.as_ref().is_some_and(|w| !is_browser(w)) {
            current = wins.first().cloned();
        }
        if wins.is_empty() {
            return Meant::none(if browser {
                "no matching window is open"
            } else {
                "no app window is open"
            });
        }
        let nothing = "nothing is in front";
        if LAST_WORDS.starts(&raw) || (raw == "it" || raw == "that") && words.is_empty() {
            let last = self.last_one().filter(|w| !browser || is_browser(w));
            return match last {
                Some(last) => Meant::this(last, "last", 1.0),
                None => Meant::or(current, "current", nothing),
            };
        }
        if PREVIOUS_WORDS.has(&raw) {
            let left = ["previous", "other", "last", "used", "before", "back"]
                .iter()
                .fold(words.clone(), |left, word| left.replace(word, ""));
            if left.bare().is_empty() {
                let other = self.previous(!raw.contains("window"));
                return Meant::or(other, "previous", "there is no other window");
            }
        }
        if words.is_empty() {
            return Meant::or(current, "current", nothing);
        }
        self.by_name(&raw, &words, &wins, current, strict)
    }

    fn by_name(
        &self,
        raw: &str,
        words: &str,
        wins: &[Window],
        current: Option<Window>,
        strict: bool,
    ) -> Meant {
        let world = &*self.body.world;
        let here = |w: &Window| current.as_ref().is_some_and(|c| c.hwnd == w.hwnd);
        let mut scored: Vec<(f64, &Window, &'static str)> = wins
            .iter()
            .map(|w| {
                let (mut best, mut how) = (0.0f64, "named");
                for name in rules::names_of(w, &made(world, w)) {
                    let weight = if GENERIC.contains(&&*name) { 0.85 } else { 1.0 };
                    best = best.max(similarity(words, &name) * weight);
                }
                if is_browser(w) {
                    for name in page_names(w) {
                        let score = similarity(words, &name);
                        if score > best {
                            (best, how) = (score, "page");
                        }
                    }
                }
                (best, w, how)
            })
            .collect();
        scored.sort_by(|a, b| b.0.total_cmp(&a.0).then(here(b.1).cmp(&here(a.1))));
        let (top, best, how) = scored[0];
        let points = CURRENT_WORDS.has(raw);
        if scored.len() > 1 && top >= 0.55 && top - scored[1].0 < 0.05 && !points {
            let same: Vec<Window> = wins
                .iter()
                .filter(|w| {
                    scored
                        .iter()
                        .any(|(s, x, _)| x.hwnd == w.hwnd && top - s < 0.05)
                })
                .cloned()
                .collect();
            // Several windows of one app: the one that was used last is meant. Closing the wrong one loses work, so there it asks
            let apps = unique(same.iter().map(|w| w.exe.clone())).len();
            if strict && !same.iter().any(here) || apps > 1 {
                return Meant::ask(
                    "Which window do you mean? Please give a distinctive title.".into(),
                    0.0,
                );
            }
            return Meant {
                win: world.last_used(&same),
                how,
                score: top.max(0.85),
                ..Meant::default()
            };
        }
        let rival = scored[1..]
            .iter()
            .find(|(_, w, _)| w.exe != best.exe)
            .map_or(0.0, |one| one.0);
        if points && let Some(current) = &current {
            let score = scored
                .iter()
                .find(|(_, w, _)| w.hwnd == current.hwnd)
                .map_or(0.0, |one| one.0);
            if score >= 0.4 && score >= top - 0.1 {
                return Meant::this(current.clone(), "current", score);
            }
        }
        let need = if strict { 0.75 } else { 0.55 };
        if top >= 0.97 || top >= 0.85 && top - rival >= 0.05 || top >= need && top - rival >= 0.15 {
            return Meant::this(best.clone(), how, top);
        }
        if points
            && top < 0.4
            && let Some(current) = current
        {
            // “this”, and something that nobody understands: the window in front is what the user is looking at
            return Meant::this(current, "current", 0.4);
        }
        let name = |w: &Window| display_name(world, w);
        let question = if top >= 0.45 {
            format!(
                "Do you mean \"{}\"? You can also name another window.",
                name(best)
            )
        } else {
            let names = unique(wins.iter().take(6).map(name)).join(", ");
            format!("Which window do you mean? Open now: {names}.")
        };
        Meant::ask(question, top)
    }
}
