//! New versions of the app: it looks once a day, asks in a quiet moment, and does nothing without a clear yes. Without an address for them nothing
//! of this happens, and what is said about it goes where every other phrase goes.
//!
//! The Python app had no updates. What is signed, checked and started is in the crate for that.

use crate::{Desk, own::exact, world::Found};
use chrono::{Days, NaiveDate};
use serde_json::{Value, json};
use std::path::PathBuf;
use xenode_mind::called::Called;
use xenode_py::Re;
use xenode_update::{Newest, No, Version};

/// Seconds after the start, and then between two looks.
const FIRST: f64 = 120.0;
const DAY: f64 = 24.0 * 3600.0;
/// When it is no good moment to ask, it is tried again after so many.
const LATER: f64 = 60.0;
/// After a no the same version is not offered for so many days.
const REST: u64 = 7;
/// So long the user can read that it closes now.
const READS: f64 = 3.0;
/// What was asked about, and what was installed.
const KEPT: &str = "updates.json";

#[derive(Default)]
pub struct Updates {
    /// It looks, asks, or brings something right now.
    busy: bool,
    /// The user has asked for it: they get an answer in any case.
    wanted: bool,
    /// What the user is asked about.
    newest: Option<Newest>,
    /// The installer that waits for a quiet moment.
    file: Option<PathBuf>,
}

fn kept() -> Value {
    xenode_home::read_json(&xenode_home::file(KEPT)).unwrap_or_else(|| json!({}))
}

fn keep(name: &str, value: Value) {
    let mut all = kept();
    all[name] = value;
    _ = xenode_home::write_json(&xenode_home::file(KEPT), &all);
}

/// Whether the app itself is meant, and not another program or Windows.
fn wish(text: &str, called: &Called) -> bool {
    const APP: &str = r"(?:freefall|yourself|you)";
    let all = [
        r"update (?:freefall|yourself)(?: now)?".to_string(),
        format!(r"(?:check|look|search) for (?:an? )?(?:updates?|new versions?) (?:of|for) {APP}"),
        format!(
            r"(?:is there|do you have|are there) (?:an? |any )?(?:updates?|new versions?|newer versions?) (?:of|for) {APP}"
        ),
        format!(r"(?:get|install) the (?:update|new version|newest version) (?:of|for) {APP}"),
    ];
    let way = Re::of(
        &format!("(?:please )?(?:{})(?: please)?", all.join("|")),
        "",
    );
    way.is(&exact(text, called))
}

impl Desk {
    /// From now on it looks for new versions, when somebody has set where they are.
    pub fn updates_begin(&mut self) {
        self.updates_told();
        if self.world.newest().is_some() {
            self.alarm("updates", FIRST, Desk::updates_daily);
        }
    }

    /// It was installed anew: the user hears once which one it is now.
    fn updates_told(&mut self) {
        let from = kept()["from"].as_str().and_then(Version::of);
        let Some((from, own)) = from.zip(Version::own()) else {
            return;
        };
        keep("from", Value::Null);
        let told = if own > from {
            format!(
                "Here I am again. This is Freefall {} now.",
                env!("CARGO_PKG_VERSION")
            )
        } else {
            "The new version could not be installed. Everything is as it was.".to_owned()
        };
        self.after(1.0, move |desk| desk.say(&told));
    }

    fn updates_daily(&mut self) {
        self.alarm("updates", DAY, Desk::updates_daily);
        if !self.updates.busy {
            self.updates_look(false);
        }
    }

    /// Whether this phrase asked for a new version of the app.
    pub(crate) fn updates_hear(&mut self, text: &str) -> bool {
        if !wish(text, &self.called) || self.world.newest().is_none() {
            return false;
        }
        if self.updates.busy {
            self.updates.wanted = true;
            self.say("I am looking after that already.");
        } else {
            self.say("I am looking for it.");
            self.updates_look(true);
        }
        true
    }

    fn updates_look(&mut self, wanted: bool) {
        let Some(look) = self.world.newest() else {
            return;
        };
        (self.updates.busy, self.updates.wanted) = (true, wanted);
        self.aside(look, |desk, found| desk.updates_found(found));
    }

    fn updates_found(&mut self, found: Found) {
        let wanted = self.updates.wanted;
        match found {
            Ok(Some(newest)) if wanted || self.updates_offers(&newest.version) => {
                self.updates.newest = Some(newest);
                return self.updates_ask();
            }
            Ok(Some(_)) => {}
            Ok(None) if wanted => {
                self.say(&format!(
                    "There is nothing newer. You have Freefall {}.",
                    env!("CARGO_PKG_VERSION")
                ));
            }
            Err(no) if wanted => self.say(no.told()),
            Err(no) => self.keep_message(no.told()),
            Ok(None) => {}
        }
        self.updates.busy = false;
    }

    /// The same version is offered again only some days after a no.
    fn updates_offers(&self, version: &str) -> bool {
        let kept = kept();
        let day = |text: &str| NaiveDate::parse_from_str(text, "%Y-%m-%d").ok();
        let again = kept["asked"]
            .as_str()
            .and_then(day)
            .and_then(|asked| asked.checked_add_days(Days::new(REST)));
        kept["version"] != version
            || again
                .zip(day(&self.world.day()))
                .is_none_or(|(again, today)| today >= again)
    }

    /// Nobody works, speaks, asks or watches a film.
    fn updates_may(&self) -> bool {
        self.s.on("onboarded")
            && !self.works()
            && !self.mode_is_on()
            && !self.asked()
            && !self.talking()
            && self.pending.is_none()
            && self.window.is_none()
            && self.own.question.is_none()
            && self.tasks.confirmation.is_none()
            && !self.listener.asleep
            && !self.float.stage.front().film
    }

    fn updates_ask(&mut self) {
        let Some(newest) = self.updates.newest.clone() else {
            return;
        };
        if !self.updates_may() {
            return self.alarm("updates.ask", LATER, Desk::updates_ask);
        }
        keep("version", newest.version.as_str().into());
        keep("asked", self.world.day().into());
        let news = newest.news.trim();
        let question = format!(
            "There is a new version of Freefall, {}.{}{news} Shall I install it? Then I am away for a moment.",
            newest.version,
            if news.is_empty() { "" } else { " " },
        );
        self.question(&question, "", |desk, yes| {
            if yes {
                desk.updates_bring();
            } else {
                desk.updates = Updates::default();
                desk.say("Okay. Say “update Freefall” when you want it.");
            }
        });
    }

    fn updates_bring(&mut self) {
        let Some(newest) = self.updates.newest.clone() else {
            return;
        };
        self.say("I am getting it. You can go on meanwhile.");
        let bring = self.world.bring(&newest);
        self.aside(bring, |desk, brought| match brought {
            Ok(file) => {
                desk.updates.file = Some(file);
                desk.updates_install();
            }
            Err(no) => desk.updates_failed(no),
        });
    }

    /// It is here. The app closes when nothing is going on any more.
    fn updates_install(&mut self) {
        if !self.updates_may() {
            return self.alarm("updates.ask", LATER, Desk::updates_install);
        }
        self.say("The new version is here. I close now, and come back with it.");
        self.after(READS, |desk| {
            let Some((file, newest)) = desk.updates.file.take().zip(desk.updates.newest.take())
            else {
                return;
            };
            keep("from", env!("CARGO_PKG_VERSION").into());
            if let Err(no) = desk.world.install(&file, &newest) {
                keep("from", Value::Null);
                desk.updates_failed(no);
            }
        });
    }

    fn updates_failed(&mut self, no: No) {
        self.updates = Updates::default();
        self.say(&format!("{} Everything is as it was.", no.told()));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_app_itself_is_meant() {
        for meant in [
            "Update Freefall.",
            "Please update yourself!",
            "Is there a new version of Freefall?",
            "check for updates for Freefall",
            "Install the new version of Freefall",
            "Are there any updates for you?",
        ] {
            assert!(wish(meant, &Called::new("Ada")), "{meant}");
        }
        for other in [
            "Check for updates",
            "Update Chrome",
            "Is there an update?",
            "Update the sheet for Asha",
            "Update Freefall in my list of apps",
            "Is there a new version of the contract?",
        ] {
            assert!(!wish(other, &Called::new("Ada")), "{other}");
        }
    }
}
