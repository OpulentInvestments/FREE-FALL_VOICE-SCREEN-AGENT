//! The app from before, the one in Python: what the user has there comes over, at the first start by itself and later when they want it. And as long as
//! it still runs, the shortcuts and the microphone are its own: with two apps that listen, everything would be done twice.

use crate::{Desk, store::Settings};
use std::{path::PathBuf, sync::Arc};
use xenode_kit::item::{Item, Role, button, row, short, words};
use xenode_mind::called::Called;
use xenode_moving::{Before, Nowhere, Old, Taken, Thing};
use xenode_py::number::round;

/// Seconds between two looks whether it runs.
const LOOKS: f64 = 3.0;
/// The page of the settings with the rows about it.
pub(crate) const PAGE: &str = "About";
const BOTH: &str = "The old app is still running, so it has the shortcuts and the microphone. Close it, and they are mine.";
const AS_WELL: &str = "The old app runs as well now, so I stopped listening: otherwise everything is done twice. Close it, and I go on.";
const ALONE: &str = "The old app is closed. The shortcuts and the microphone are mine now.";

/// What is being done beside the desk.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum Work {
    #[default]
    Nothing,
    Takes,
    Copies,
}

/// What is known about it.
#[derive(Clone, Debug, PartialEq)]
struct Known {
    old: Old,
    /// Windows starts it.
    starts: bool,
    /// Bytes that are used and lie only there.
    borrowed: u64,
}

pub struct Moving {
    before: Arc<dyn Before>,
    /// It runs right now.
    runs: bool,
    /// The app may take the shortcuts that work everywhere. A test may not.
    keys: bool,
    /// It has stopped listening because of the old app, and goes on afterwards.
    rests: bool,
    known: Option<Known>,
    /// Somebody has asked for it, so there is something to be seen about it, also when it was not found.
    asked: bool,
    work: Work,
    /// What came of the last thing. The page shows it.
    told: String,
}

impl Default for Moving {
    fn default() -> Moving {
        Moving {
            before: Arc::new(Nowhere),
            runs: false,
            keys: false,
            rests: false,
            known: None,
            asked: false,
            work: Work::Nothing,
            told: String::new(),
        }
    }
}

/// At the first start everything comes over, without a question. None: this app is set up already, or there is nothing to take.
pub fn first(before: &dyn Before, s: &mut Settings) -> Option<Taken> {
    if s.on("onboarded") {
        return None;
    }
    let taken = with(s, before.take(&before.find()?));
    Some(taken).filter(|one| !one.is_empty())
}

/// The settings among it are put to ours.
fn with(s: &mut Settings, mut taken: Taken) -> Taken {
    let old = std::mem::take(&mut taken.settings);
    let many = s.join(&old);
    let saved = if many > 0 { s.save() } else { Ok(()) };
    taken.note(Thing::Settings, saved.map(|()| many));
    taken
}

/// 1.4 GB, 320 MB
fn size(bytes: u64) -> String {
    let mega = bytes as f64 / 1e6;
    if mega < 1000.0 {
        format!("{} MB", round(mega.max(1.0)))
    } else {
        format!("{:.1} GB", mega / 1000.0)
    }
}

impl Desk {
    /// Once at the start. `taken`: what came over right now. `keys`: whether the shortcuts may be taken.
    pub fn meet_old(&mut self, before: Arc<dyn Before>, taken: Option<Taken>, keys: bool) {
        let runs = before.runs();
        self.moving = Moving {
            before,
            runs,
            keys,
            ..Moving::default()
        };
        if !runs && keys {
            self.take_shortcuts();
        }
        let mut told = vec![];
        if let Some(taken) = taken {
            self.log_taken(&taken);
            told.push(taken.told());
        }
        if runs {
            told.push(BOTH.to_owned());
        }
        if !told.is_empty() {
            self.tell_later(told.join(" "));
        }
        self.every("moving", LOOKS, Desk::look_at_old);
    }

    /// As soon as nothing lies over it.
    fn tell_later(&mut self, text: String) {
        self.after(1.0, move |desk| {
            if desk.welcome_is_open() {
                desk.tell_later(text);
            } else {
                desk.tell(&text, 700);
            }
        });
    }

    /// The old app does not run, so the shortcuts and the microphone are free.
    pub fn is_alone(&self) -> bool {
        !self.moving.runs
    }

    fn look_at_old(&mut self) {
        let runs = self.moving.before.runs();
        if runs == self.moving.runs || self.closing {
            return;
        }
        self.moving.runs = runs;
        let listens = self.listener.wanted || self.listener.active;
        if runs {
            // It has come later, as when Windows starts both
            if listens {
                self.toggle_listening();
                self.moving.rests = true;
            }
            return self.tell_later(if listens { AS_WELL } else { BOTH }.to_owned());
        }
        if self.moving.keys {
            self.take_shortcuts();
        }
        // It listens by itself only when the user has set that, or when it did before
        let wanted = std::mem::take(&mut self.moving.rests) || self.s.on("gemini_live_start");
        let may = self.allowed() && self.s.on_or("gemini_continuous", true);
        if wanted && may && !listens && !self.welcome_is_open() {
            self.toggle_microphone();
        }
        self.tell(ALONE, 700);
    }

    /// How many of each thing, and nothing of what they are.
    fn log_taken(&mut self, taken: &Taken) {
        let new: Vec<String> = taken
            .new
            .iter()
            .map(|(what, many)| format!("{what:?} {many}"))
            .collect();
        let broken: Vec<String> = taken.broken.iter().map(|one| format!("{one:?}")).collect();
        let mut about = format!("from the old app: {}", new.join(", "));
        if !broken.is_empty() {
            about += &format!(" · damaged: {}", broken.join(", "));
        }
        self.write_log("TOOK", "", &about);
    }

    // ---- in the settings

    /// The page with the rows about it is open: is there one?
    pub(crate) fn look_for_old(&mut self) {
        let before = self.moving.before.clone();
        self.aside(
            Box::new(move || {
                let old = before.find()?;
                let (starts, borrowed) = (before.starts(), before.borrowed(&old));
                Some(Known {
                    old,
                    starts,
                    borrowed,
                })
            }),
            |desk, known| {
                if desk.moving.known != known {
                    desk.moving.known = known;
                    desk.redo();
                }
            },
        );
    }

    /// The rows about it. Without an old app there are none.
    pub(crate) fn old_items(&self) -> Vec<Item> {
        let Moving {
            known, work, told, ..
        } = &self.moving;
        if known.is_none() && !self.moving.asked {
            return vec![];
        }
        let (app, starts, borrowed) = known.as_ref().map_or((false, false, 0), |known| {
            (known.old.app.is_some(), known.starts, known.borrowed)
        });
        let detail = match told.as_str() {
            "" if known.is_none() => "I can't find it by myself. Show me its folder.",
            "" => "Settings, keys, memory, words and logins. What you have here stays.",
            told => told,
        };
        let works = |what: &str| short(what, Role::Small);
        let mut things: Vec<Item> = vec![];
        if !app {
            things.push(button("old/folder", "Choose its folder").quiet().into());
        }
        if known.is_some() {
            things.push(match work {
                Work::Takes => works("One moment…"),
                _ => button("old/take", "Take over")
                    .about("Take over my things from the old app")
                    .into(),
            });
        }
        let mut rows = vec![row("Your things from there", detail, things).into()];
        if borrowed > 0 {
            rows.push(
                row(
                    "Speech and reading",
                    &format!(
                        "{} are still used from its folder. Copy them before you delete it.",
                        size(borrowed)
                    ),
                    vec![match work {
                        Work::Copies => works("Copying…"),
                        _ => button("old/copy", "Copy")
                            .about("Copy the large files of the old app")
                            .into(),
                    }],
                )
                .into(),
            );
        }
        if starts {
            rows.push(
                row(
                    "It starts with Windows",
                    "Then both run, and only one of us can have the shortcuts and the microphone.",
                    vec![
                        button("old/rest", "Switch off")
                            .about("Do not start the old app with Windows")
                            .into(),
                    ],
                )
                .into(),
            );
        }
        vec![words("The old app", Role::Head), Item::Group(rows)]
    }

    pub(crate) fn old_pressed(&mut self, what: &str) {
        match what {
            "take" => self.take_from_old(),
            "copy" => self.copy_from_old(),
            "rest" => self.old_rests(),
            "folder" => self.choose_old(),
            _ => {}
        }
    }

    /// Say it, and show it on the page when that is open.
    fn told_about_old(&mut self, text: &str) {
        text.clone_into(&mut self.moving.told);
        self.look_for_old();
        self.redo();
        if self.window.is_some() {
            self.tell_window(text);
        } else {
            self.tell(text, 700);
        }
    }

    /// Take over what is not here yet. It can be done as often as the user likes.
    pub fn take_from_old(&mut self) {
        if self.moving.work != Work::Nothing {
            return;
        }
        self.moving.work = Work::Takes;
        self.redo();
        let before = self.moving.before.clone();
        self.aside(
            Box::new(move || before.find().map(|old| before.take(&old))),
            |desk, taken| {
                desk.moving.work = Work::Nothing;
                match taken {
                    Some(taken) => desk.took(taken),
                    None => {
                        desk.moving.asked = true;
                        desk.open_settings(PAGE);
                        desk.told_about_old(
                            "I can't find the old app on this PC. Show me its folder.",
                        );
                    }
                }
            },
        );
    }

    fn took(&mut self, taken: Taken) {
        let taken = with(&mut self.s, taken);
        self.log_taken(&taken);
        if taken.new.iter().any(|one| one.0 == Thing::Settings) {
            // All that hangs on them
            let file = self.s.text("foundry_env");
            if !file.is_empty() {
                xenode_cloud::foundry::choose(Some(PathBuf::from(file)));
            }
            self.called = Called::new(self.s.text("called"));
            self.wear();
            self.tune();
            self.listen_again();
        }
        self.think_as_set();
        self.mode_changed();
        self.account_refresh();
        if taken.is_empty() {
            self.told_about_old("Everything from the old app is here already.");
        } else {
            self.told_about_old(&taken.told());
        }
    }

    /// The large files come here, so that its folder can be deleted.
    fn copy_from_old(&mut self) {
        let Some(old) = self.moving.known.as_ref().map(|known| known.old.clone()) else {
            return;
        };
        if self.moving.work != Work::Nothing {
            return;
        }
        self.moving.work = Work::Copies;
        self.redo();
        let before = self.moving.before.clone();
        self.aside(
            Box::new(move || before.bring(&old).map_err(|error| error.kind())),
            |desk, done| {
                desk.moving.work = Work::Nothing;
                desk.told_about_old(match done {
                    Ok(()) => "The large files are here now. Nothing in its folder is needed any more.",
                    Err(std::io::ErrorKind::StorageFull) => {
                        "There is not enough room on this disk for the large files. They stay where they are."
                    }
                    Err(_) => "I could not copy the large files. They stay where they are, and still work.",
                });
            },
        );
    }

    fn old_rests(&mut self) {
        let told = match self.moving.before.rests() {
            Ok(()) => "The old app does not start with Windows any more.",
            Err(_) => "Windows did not let me change that.",
        };
        self.told_about_old(told);
    }

    fn choose_old(&mut self) {
        let before = self.moving.before.clone();
        self.aside(
            Box::new(move || {
                let folder =
                    before.choose("The folder of the old app, with FreefallDesk.pyw in it");
                folder.map(|one| one.is_some_and(|one| xenode_home::look_in(&one).is_ok()))
            }),
            |desk, chosen| match chosen {
                None => {} // closed without a choice
                Some(true) => desk.take_from_old(),
                Some(false) => desk.told_about_old("The old app is not in that folder."),
            },
        );
    }

    // ---- by voice

    /// “Take over my things from the old app”
    pub(crate) fn old_hears(&mut self, key: &str) -> bool {
        const OLD: &str = "(?:the |my )?(?:(?:old|previous|python|other) (?:app|version|program|one)|(?:old|previous|python)(?: freefall)?)";
        const THINGS: &str = "(?: (?:all|my|the|of|and|things|settings|data|keys|memory|words|logins|passwords|everything|it))*";
        let is = |pattern: &str| xenode_py::Re::of(pattern, "").is(key);
        if is(&format!(
            "(?:please )?(?:take|bring|get|import|move|copy|transfer|fetch)(?: over)?{THINGS}(?: over)? from {OLD}(?: over)?"
        )) {
            self.take_from_old();
        } else if is(&format!(
            "(?:please )?(?:(?:dont|do not|never) start {OLD}(?: (?:with|by|at|when) .{{1,30}})?(?: any ?more)?|(?:switch|turn) off {OLD})"
        )) && self.moving.before.starts()
        {
            self.old_rests();
        } else {
            return false;
        }
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn how_much_it_is() {
        for (bytes, told) in [
            (1_410_453_952, "1.4 GB"),
            (62_300_000, "62 MB"),
            (100, "1 MB"),
            (999_600_000, "1.0 GB"),
        ] {
            assert_eq!(size(bytes), told);
        }
    }
}
