//! What is to be done later. The desk has one clock, and whoever runs the desk tells it the time. So a test can let five minutes go by at once.

use crate::Desk;

pub type Later = Box<dyn FnOnce(&mut Desk)>;

enum Then {
    Once(Later),
    Always(fn(&mut Desk), f64),
}

struct Alarm {
    at: f64,
    number: u64,
    name: &'static str,
    then: Then,
}

#[derive(Default)]
pub struct Clock {
    alarms: Vec<Alarm>,
    count: u64,
}

impl Clock {
    fn add(&mut self, at: f64, name: &'static str, then: Then) {
        self.count += 1;
        self.alarms.push(Alarm {
            at,
            number: self.count,
            name,
            then,
        });
    }

    /// When something is due the next time.
    pub fn next(&self) -> f64 {
        self.alarms
            .iter()
            .map(|one| one.at)
            .fold(f64::MAX, f64::min)
    }

    /// The first one that is due by now.
    fn due(&mut self, now: f64) -> Option<Alarm> {
        let n = (0..self.alarms.len())
            .filter(|n| self.alarms[*n].at <= now)
            .min_by(|a, b| {
                let key = |n: usize| (self.alarms[n].at, self.alarms[n].number);
                key(*a)
                    .partial_cmp(&key(*b))
                    .unwrap_or(std::cmp::Ordering::Equal)
            })?;
        Some(self.alarms.remove(n))
    }
}

impl Desk {
    /// Do this after so many seconds. 0: when everything that is being done now is over.
    pub fn after(&mut self, seconds: f64, then: impl FnOnce(&mut Desk) + 'static) {
        let at = self.now + seconds;
        self.clock.add(at, "", Then::Once(Box::new(then)));
    }

    /// The same with a name: begun once more, it waits anew.
    pub fn alarm(
        &mut self,
        name: &'static str,
        seconds: f64,
        then: impl FnOnce(&mut Desk) + 'static,
    ) {
        self.calm(name);
        let at = self.now + seconds;
        self.clock.add(at, name, Then::Once(Box::new(then)));
    }

    /// Do this again and again.
    pub fn every(&mut self, name: &'static str, seconds: f64, then: fn(&mut Desk)) {
        self.calm(name);
        let at = self.now + seconds;
        self.clock.add(at, name, Then::Always(then, seconds));
    }

    /// Whether that one still waits.
    pub fn waits(&self, name: &str) -> bool {
        self.clock.alarms.iter().any(|one| one.name == name)
    }

    /// That one is not wanted any more.
    pub fn calm(&mut self, name: &str) {
        self.clock
            .alarms
            .retain(|one| one.name.is_empty() || one.name != name);
    }

    /// Do what is due.
    pub(crate) fn alarms(&mut self) {
        let now = self.now;
        // What is begun meanwhile with no time at all has its turn as well, but not without an end
        for _ in 0..1000 {
            let Some(alarm) = self.clock.due(now) else {
                return;
            };
            match alarm.then {
                Then::Once(then) => then(self),
                Then::Always(then, seconds) => {
                    // It keeps its beat, however late it was called. After the PC has slept nothing is made up for
                    let next = alarm.at + seconds;
                    let next = if next > now { next } else { now + seconds };
                    // Before it is done: so it can stop itself
                    self.clock
                        .add(next, alarm.name, Then::Always(then, seconds));
                    then(self);
                }
            }
        }
    }
}
