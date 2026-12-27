//! Starting apps. Only what is in the Start menu or in a fixed list is ever started, and never a command line that a model has written.

use crate::{Body, Done, Halt, Outcome, windows::made, world::World};
use std::collections::HashSet;
use xenode_mind::{
    launcher::{BROWSER_EXES, Way, normalize},
    window::Window,
};
use xenode_py::{Str, re};

/// The windows of the Explorer that show a folder.
const FOLDERS: &[&str] = &["CabinetWClass", "ExploreWClass"];
const SKIP: &[&str] = &[
    "Progman",
    "WorkerW",
    "Shell_TrayWnd",
    "Shell_SecondaryTrayWnd",
];
const CALCULATOR: &str = "calculatorapp.exe";
const FRAME: &str = "applicationframehost.exe";

fn plain(text: &str) -> String {
    re!("[^a-z0-9]").sub("", &text.low())
}

/// The open windows of an app that is only known from the Start menu. Nobody has listed its program, but the program or the window is called
/// like the app.
pub fn windows_called(world: &dyn World, name: &str) -> Vec<Window> {
    let want = plain(name);
    if want.size() <= 2 {
        return vec![];
    }
    let fits = |w: &Window| {
        if BROWSER_EXES.contains(&&*w.exe) || w.title.is_empty() {
            return false; // a page may be called like anything
        }
        let parts = re!(r"\s+[-–—|]\s+").split(&w.title);
        let made = plain(&made(world, w));
        !made.is_empty()
            && (made == want
                || made.size() > 4 && (made.starts_with(&want) || want.starts_with(&made)))
            || plain(w.app()).starts_with(&want)
            || plain(&w.title) == want
            || parts.last().is_some_and(|end| plain(end) == want)
    };
    let mut all = world.top_windows();
    all.retain(fits);
    all
}

/// What came of starting an app.
pub struct Launch {
    pub ok: bool,
    /// It was open already.
    pub switched: bool,
    pub said: String,
    /// The program that owns its windows, "" when nobody knows.
    pub owner: String,
}

impl Body {
    /// Start an app that is allowed, or bring its window forward.
    pub fn launch(&self, name: &str) -> Done<Launch> {
        let world = &*self.world;
        let short = normalize(name);
        let Some((way, target, owner)) = world.apps(true).resolve(name) else {
            return Ok(Launch {
                ok: false,
                switched: false,
                said: format!(
                    "\"{name}\" is not an allowed app name (shells and security tools are never opened)"
                ),
                owner: String::new(),
            });
        };
        let mut wins = if owner.is_empty() {
            windows_called(world, &short)
        } else {
            world.windows_of(&owner)
        };
        if owner == "explorer.exe" {
            wins.retain(|w| FOLDERS.contains(&&*w.cls));
        }
        if let Some(w) = world.last_used(&wins) {
            let ok = self.focus(w.hwnd, 2.0)?;
            let name = if owner.is_empty() { &short } else { w.app() };
            let said = if ok {
                format!("switched to {name}")
            } else {
                format!("{name} is open but would not come forward")
            };
            return Ok(Launch {
                ok,
                switched: ok,
                said,
                owner,
            });
        }
        let ok = match way {
            Way::Exe => self.open(&target, ""),
            Way::AppId => self.open("explorer.exe", &format!("shell:AppsFolder\\{target}")),
        };
        let said = if ok {
            format!("launched {short}")
        } else {
            format!("Windows could not start {short}")
        };
        Ok(Launch {
            ok,
            switched: false,
            said,
            owner,
        })
    }

    /// Wait for a window of this program that was not there before.
    pub fn wait_window(
        &self,
        owner: &str,
        seconds: f64,
        before: &HashSet<isize>,
    ) -> Option<Window> {
        let world = &*self.world;
        let end = self.now() + seconds;
        while self.now() < end && !self.line.stopped() {
            let found = world.windows_of(owner).into_iter().find(|w| {
                (owner != "explorer.exe" || FOLDERS.contains(&&*w.cls))
                    && world.protected(Some(w)).is_none()
                    && !before.contains(&w.hwnd)
            });
            if found.is_some() {
                return found;
            }
            self.sleep(0.15);
        }
        None
    }

    /// Open an app, and see that it is in front.
    pub fn open_app(&self, app: &str) -> Done<Outcome> {
        let world = &*self.world;
        let Some((_, _, owner)) = world.apps(true).resolve(app) else {
            return Ok(Outcome::failed(format!("\"{app}\" is not an allowed app")));
        };
        let name = normalize(app);
        let title = name.title();
        let before: HashSet<isize> = world.top_windows().iter().map(|w| w.hwnd).collect();
        self.step(&format!("open \"{name}\""));
        let launch = self.launch(app)?;
        if !launch.ok {
            return Ok(Outcome::failed(launch.said));
        }
        if launch.switched {
            let front = world.foreground().filter(|front| {
                if owner.is_empty() {
                    windows_called(world, &name)
                        .iter()
                        .any(|w| w.hwnd == front.hwnd)
                } else {
                    front.exe == owner
                }
            });
            return Ok(match front {
                Some(_) => Outcome::done(format!("{title} was already open; it is now in front.")),
                None => Outcome::new(
                    "unverified",
                    "I could not confirm which window came forward.",
                ),
            });
        }
        let Some(w) = self.new_window(&name, &owner, &before)? else {
            return Ok(Outcome::new(
                "unverified",
                format!("Started {name}, but I could not tell which window is its own."),
            ));
        };
        self.check()?;
        let framed = owner == CALCULATOR && w.exe == FRAME && w.title == "Calculator";
        if !owner.is_empty() && w.exe != owner && !framed
            || !self.focus(w.hwnd, 1.5)?
            || world.front() != w.hwnd
        {
            return Ok(Outcome::new(
                "unverified",
                "I could not verify the requested application in front.",
            ));
        }
        Ok(
            Outcome::done(format!("{title} is open and in front (verified window)."))
                .with("hwnd", w.hwnd as i64),
        )
    }

    fn new_window(&self, name: &str, owner: &str, before: &HashSet<isize>) -> Done<Option<Window>> {
        let world = &*self.world;
        let end = self.now() + 10.0;
        let (mut new, mut since) = (0, 0.0);
        while self.now() < end {
            self.check()?;
            let front = world.foreground();
            if owner.is_empty() {
                let mine = windows_called(world, name).into_iter().find(|w| {
                    !before.contains(&w.hwnd) || front.as_ref().is_some_and(|f| f.hwnd == w.hwnd)
                });
                if mine.is_some() {
                    return Ok(mine);
                }
            }
            if let Some(front) = &front
                && !before.contains(&front.hwnd)
                && !SKIP.contains(&&*front.cls)
                && front.pid != self.own
            {
                if front.hwnd != new {
                    (new, since) = (front.hwnd, self.now());
                } else if self.now() - since > 1.0 {
                    // Something came up that is called otherwise. Whoever looks at the screen sees what it is
                    return Ok(None);
                }
            }
            let own = |w: &Window| {
                if owner == CALCULATOR && w.exe == FRAME && w.title == "Calculator" {
                    return world.inner(w.hwnd).is_some_and(|child| child.exe == owner);
                }
                !owner.is_empty()
                    && w.exe == owner
                    && (owner != "explorer.exe" || FOLDERS.contains(&&*w.cls))
            };
            let found = world
                .top_windows()
                .into_iter()
                .filter(|w| !SKIP.contains(&&*w.cls) && !before.contains(&w.hwnd))
                .find(own);
            if found.is_some() {
                return Ok(found);
            }
            self.sleep(0.15);
        }
        Ok(None)
    }

    /// The same, and what stops it is told as well.
    pub fn run_open(&self, app: &str) -> Done<Outcome> {
        let tried = self.safely(|| {
            self.check()?;
            if self.world.shut_out() {
                return Ok(Outcome::failed("The desktop is protected."));
            }
            let out = self.open_app(app)?;
            self.check()?;
            Ok(out)
        });
        match tried {
            Err(Halt::Unexpected { why, .. }) => Ok(Outcome::failed(why)),
            Err(Halt::Stopped) => {
                self.let_go();
                Ok(Outcome::new("stopped", "stopped by you"))
            }
            Err(halt) => {
                self.let_go();
                Err(halt)
            }
            out => out,
        }
    }
}
