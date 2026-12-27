//! The first start: who thinks, and what the app may do. Three pages, by mouse, by keyboard or by voice: it listens on this PC already.
//!
//! Nothing is sent before the last page was agreed to. It ends with the blossom at the top of the screen, and nothing else.

use crate::{
    Desk,
    brain::{After, Brain},
    plans::{self, Plan},
    window::Page,
};
use xenode_float::Key;
use xenode_kit::{
    item::{Item, Role, Switch, Words, button, words},
    sheet::Did,
};
use xenode_mind::mind::bare;
use xenode_py::re;

const LAST: usize = 2;
const NEXT: [&str; 3] = ["Get started", "Continue", "Allow and start"];

pub struct State {
    pub i: usize,
    pub brain: Option<Brain>,
    listen: bool,
    start: bool,
    plan: Plan,
    code: String,
    /// What was heard, so that nobody talks to a wall.
    heard: String,
}

fn middle(text: &str, role: Role) -> Item {
    Item::Words(Words {
        text: text.to_owned(),
        role,
        wrap: true,
        middle: true,
        ..Words::default()
    })
}

fn point(sign: char, title: &str, detail: &str) -> Item {
    Item::Point {
        sign,
        title: title.to_owned(),
        detail: detail.to_owned(),
    }
}

impl Desk {
    pub(crate) fn new_welcome(&self) -> State {
        State {
            i: 0,
            brain: None,
            listen: true,
            start: self.s.on("startup") || self.world.starts().unwrap_or(false),
            plan: plans::chosen(&self.s),
            code: String::new(),
            heard: String::new(),
        }
    }

    pub(crate) fn welcome(&mut self) -> Option<&mut State> {
        match &mut self.window.as_mut()?.page {
            Page::Welcome(state) => Some(state),
            _ => None,
        }
    }

    // ---- what is on it

    pub(crate) fn welcome_items(&self, state: &State) -> Item {
        let content = match state.i {
            0 => self.hello(),
            1 => self.choose(state),
            _ => self.allow(state),
        };
        let content = Item::Column {
            gap: 12,
            air: [0; 4],
            items: content,
        };
        let ready = state.i != 1
            || state.brain.as_ref().is_some_and(|one| {
                self.brain_missing(one).is_empty() && one.job.is_none() && !one.adding
            });
        let mut below = Vec::new();
        if state.i > 0 {
            below.push((button("welcome/back", "Back").quiet().into(), 0));
        }
        below.extend([
            (Item::Stretch(1), 0),
            (
                Item::Steps {
                    many: LAST + 1,
                    now: state.i,
                },
                0,
            ),
            (Item::Stretch(1), 0),
            (
                button("welcome/next", NEXT[state.i])
                    .main()
                    .enabled(ready)
                    .into(),
                0,
            ),
        ]);
        let heard = Item::Words(Words {
            text: state.heard.clone(),
            role: Role::Small,
            wrap: true,
            middle: true,
            high: Some(20),
            ..Words::default()
        });
        Item::Column {
            gap: 14,
            air: [34, 26, 34, 24],
            items: vec![
                (Item::Scroll(Box::new(content)), 1),
                (heard, 0),
                (
                    Item::Across {
                        gap: 8,
                        items: below,
                    },
                    0,
                ),
            ],
        }
    }

    fn hello(&self) -> Vec<(Item, i32)> {
        let ear = &self.listener;
        // The speech model takes some seconds to load
        let ears = if ear.state == "Listening" && !ear.muted {
            "I listen already, on this PC only. Say “get started”, or click."
        } else if ear.state == "No microphone" || ear.muted && ear.active {
            "I hear no microphone. Please click."
        } else {
            "One moment, then you can also talk to me. Or just click."
        };
        let all = vec![
            Item::Stretch(3),
            Item::Flower(104.0),
            middle("Meet Freefall", Role::Title),
            middle(
                "Say what you want, and it gets done: in your apps, on websites, anywhere.\nYou never need your hands.",
                Role::Text,
            ),
            Item::Space(10),
            middle(ears, Role::Small),
            Item::Stretch(4),
        ];
        all.into_iter().map(|one| (one, 0)).collect()
    }

    fn heading(title: &str, detail: &str) -> Vec<(Item, i32)> {
        let title = Item::Words(Words {
            text: title.to_owned(),
            role: Role::Title,
            wrap: true,
            air: [0, 0, 36, 0],
            ..Words::default()
        });
        vec![
            (title, 0),
            (words(detail, Role::Small), 0),
            (Item::Space(4), 0),
        ]
    }

    fn choose(&self, state: &State) -> Vec<(Item, i32)> {
        let mut all = Desk::heading(
            "Who shall think for Freefall?",
            "You can change this at any time in the settings.",
        );
        all.extend(state.brain.as_ref().map(|one| (self.brain_items(one), 0)));
        all.push((Item::Stretch(1), 0));
        all
    }

    fn allow(&self, state: &State) -> Vec<(Item, i32)> {
        let goes = plans::what_goes(&self.s, state.plan.target(&state.code));
        let mut all = Desk::heading(
            "May Freefall work on this PC?",
            "It starts only when you ask it to do something.",
        );
        let switch = |id: &str, title: &str, on: bool| {
            Item::Switch(Switch {
                id: id.to_owned(),
                title: title.to_owned(),
                detail: String::new(),
                on,
            })
        };
        all.push((
            Item::Group(vec![
                point('\u{e720}', "It listens", "Your voice stays on this PC. Only the words go on."),
                point('\u{e7b3}', "It looks", &goes),
                point(
                    '\u{e962}',
                    "It uses your mouse and keyboard",
                    "It sends, buys and deletes what you ask for, without asking again. You can change that under Safety.",
                ),
                point('\u{e71a}', "You stop it at any time", "Say “stop”, press Esc twice, or Ctrl + Alt + X."),
            ]),
            0,
        ));
        all.push((
            Item::Group(vec![
                switch(
                    "welcome/listen",
                    "Listen as soon as Freefall opens",
                    state.listen,
                ),
                switch(
                    "welcome/start",
                    "Open Freefall when I sign in to Windows",
                    state.start,
                ),
            ]),
            0,
        ));
        all.push((Item::Stretch(1), 0));
        all
    }

    // ---- going on

    fn welcome_page(&mut self, i: usize) {
        let brain = (i == 1).then(|| self.new_brain(false));
        let Some(state) = self.welcome() else { return };
        (state.i, state.brain) = (i, brain);
        self.forget_typed("");
        if i == 1 {
            self.brain_fill();
        }
        self.redo();
        if let Some(window) = &mut self.window {
            window.sheet.scroll = 0;
        }
    }

    pub(crate) fn welcome_forward(&mut self) {
        let Some(state) = self.welcome() else { return };
        match state.i {
            1 => {
                let Some(brain) = &state.brain else { return };
                let (plan, code) = (brain.plan, brain.code.clone());
                let ready = brain.job.is_none() && !brain.adding;
                (state.plan, state.code) = (plan, code);
                if ready {
                    self.brain_check(After::Next, false);
                }
            }
            LAST => {
                let (plan, code, listen, start) =
                    (state.plan, state.code.clone(), state.listen, state.start);
                self.use_plan(plan, &code);
                self.update("gemini_live_start", listen);
                self.update("onboarded", true);
                if start != self.world.starts().unwrap_or(false) {
                    self.update("startup", start);
                }
                if let Some(window) = &mut self.window {
                    window.done = true;
                }
                self.close_window();
            }
            i => self.welcome_page(i + 1),
        }
    }

    /// The chosen one answers.
    pub(crate) fn welcome_checked(&mut self) {
        if self.welcome().is_some_and(|one| one.i == 1) {
            self.welcome_page(LAST);
        }
    }

    pub(crate) fn welcome_did(&mut self, did: Did) {
        match did {
            Did::Press(id) => match id.as_str() {
                "welcome/next" => self.welcome_forward(),
                "welcome/back" => self.welcome_back(),
                "plan/open" => self.account_open(),
                "plan/connect" => self.connect_pc(),
                _ => {
                    if let Some(id) = id.strip_prefix("ai/") {
                        self.brain_pressed(id);
                    }
                }
            },
            Did::Turn(id, on) => {
                if let Some(state) = self.welcome() {
                    match id.as_str() {
                        "welcome/listen" => state.listen = on,
                        _ => state.start = on,
                    }
                    self.redo();
                }
            }
            Did::Pick(id, n) => {
                if let Some(id) = id.strip_prefix("ai/") {
                    self.brain_picked(id, n);
                }
            }
            Did::Enter(id) => {
                if let Some(id) = id.strip_prefix("ai/") {
                    self.brain_filled(id, true);
                }
                // The window hears of Enter as well
                self.welcome_enter();
            }
            Did::Leave(id) => {
                if let Some(id) = id.strip_prefix("ai/") {
                    self.brain_filled(id, false);
                }
            }
            Did::Key(Key::Escape) => {
                if self.welcome().is_some_and(|one| one.i > 0) {
                    self.welcome_back();
                } else {
                    self.close_window();
                }
            }
            Did::Key(Key::Enter) => self.welcome_enter(),
            _ => {}
        }
    }

    /// Enter presses the button that goes on, when it can be pressed.
    fn welcome_enter(&mut self) {
        let ready = self.window.as_ref().is_some_and(|one| {
            let all = xenode_kit::voice::choices(&one.sheet);
            all.iter().any(|one| one.id == "welcome/next")
        });
        if ready {
            self.welcome_forward();
        }
    }

    pub(crate) fn welcome_back(&mut self) {
        if let Some(i) = self.welcome().and_then(|one| one.i.checked_sub(1)) {
            self.welcome_page(i);
        }
    }

    // ---- by voice

    pub(crate) fn welcome_intro(texts: &[String]) -> String {
        let all: Vec<String> = texts
            .iter()
            .map(|line| format!("{}.", line.trim_end_matches('.')))
            .collect();
        let all: String = all.join(" ").chars().take(400).collect();
        let whole = all.rsplit_once(". ").map_or(all.as_str(), |one| one.0);
        format!("{whole}. Say “next”, “back” or “close”.")
    }

    /// “Next” and “back”. The last page wants a clear yes.
    pub(crate) fn welcome_step(&mut self, back: bool) -> bool {
        if back {
            self.welcome_back();
        } else if self.welcome().is_some_and(|one| one.i == LAST) {
            return false;
        } else {
            self.welcome_enter();
        }
        true
    }

    /// Everything that is said while it is open is for it. What it is not known here goes on to whoever answers for every window.
    pub(crate) fn welcome_answer(&mut self, text: &str) {
        let key = bare(text);
        let shown = format!("“{}”", self.fit(text));
        let Some(state) = self.welcome() else { return };
        state.heard = shown;
        let first = state.i == 0;
        self.redo();
        self.alarm("welcome.heard", 3.5, |desk| {
            if let Some(state) = desk.welcome() {
                state.heard.clear();
                desk.redo();
            }
        });
        if first && re!(r"(?:lets |let us )?(?:get started|begin|start|go)").is(&key) {
            return self.welcome_enter();
        }
        if !crate::window::turns(&key) && self.brain_said(&key) {
            return;
        }
        if !self.window_answers(text) {
            self.tell_window("Say “next” to go on, or the name of what you want.");
        }
    }
}
