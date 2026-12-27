//! The app as the user meets it. There is no main window: what it does shows in the blossom and its pill, what it says in the captions, and what
//! is typed goes into the black field. Only the settings and the welcome are windows, and only while they are open.
//!
//! `Desk` owns all of it and lives on one thread. It never waits: what takes a while runs beside it and comes back as an errand.
#![cfg(windows)]

pub mod account;
pub mod app;
pub mod brain;
pub mod clock;
pub mod dictation;
pub mod leaving;
pub mod listener;
pub mod log;
pub mod menu;
pub mod own;
pub mod packed;
pub mod parts;
pub mod place;
pub mod plan;
pub mod plans;
pub mod private;
pub mod reach;
pub mod remember;
pub mod settings;
pub mod setup;
pub mod signin;
pub mod store;
pub mod system;
pub mod tasks;
pub mod theme;
mod tips;
pub mod tray;
pub mod updates;
pub mod voice;
pub mod watch;
pub mod welcome;
pub mod window;
pub mod world;

use account::Account;
use chrono::Local;
use clock::Clock;
use dictation::Dictation;
use listener::Listener;
use log::Log;
use menu::Menu;
use own::Own;
use plan::Plan;
use private::Private;
use reach::Reach;
use remember::Remember;
use serde_json::Value;
use setup::Setup;
use std::collections::{BTreeMap, VecDeque};
use store::Settings;
use tasks::Tasks;
use theme::Theme;
use tips::Tips;
use updates::Updates;
use voice::Voice;
use window::Window;
use world::World;
use xenode_cloud::office;
use xenode_float::{Act, Facts, Float, Input, caption::Spot, stage::Piece, stage::Stage};
use xenode_glass::look::Mood;
pub use xenode_mind::product::PRODUCT;
use xenode_mind::{called::Called, mind::STOP, product, veil::Veil, withheld::withheld};
use xenode_py::{number::round_to, text::Str};
use xenode_thinker::Set;

/// How the app ends: closed by the user, or to be started again by whoever watches it.
pub const AGAIN: i32 = 77;

/// So many of the last messages are kept for whoever has to find a mistake.
const MESSAGES: usize = 500;

/// Who gets a phrase before the plan does, in this order.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Ear {
    Own,
    Private,
    Setup,
    Account,
    Remember,
    Dictation,
    Reach,
    Updates,
}

const EARS: [Ear; 8] = [
    Ear::Own,
    Ear::Private,
    Ear::Setup,
    Ear::Account,
    Ear::Remember,
    Ear::Dictation,
    Ear::Reach,
    Ear::Updates,
];

/// Leaving a window of the app.
const LEAVE: &[&str] = &[
    "close",
    "close it",
    "close this",
    "close that",
    "close the window",
    "close this window",
    "close the dialog",
    "leave",
    "leave it",
    "exit",
    "go back",
    "back",
    "done",
    "im done",
    "finished",
];

pub struct Desk {
    /// Seconds. They only grow. Whoever runs the desk tells it the time.
    pub now: f64,
    pub s: Settings,
    pub world: Box<dyn World>,
    pub float: Float,
    pub theme: Theme,
    pub called: Called,
    /// The settings or the welcome, while they are open.
    pub window: Option<Window>,
    pub listener: Listener,
    pub voice: Voice,
    pub own: Own,
    pub setup: Setup,
    pub log: Log,
    pub plan: Plan,
    pub tasks: Tasks,
    pub private: Private,
    pub dictation: Dictation,
    pub remember: Remember,
    pub reach: Reach,
    pub updates: Updates,
    /// What the user has read out for a field. It is told to nobody and noted nowhere.
    veil: Veil,
    account: Account,
    menu: Option<Menu>,
    tips: Tips,
    clock: Clock,
    /// What the sign beside the clock says.
    tip: String,
    /// A task that has asked something: its request, its question, and when that was.
    pub pending: Option<(String, String, f64)>,
    messages: VecDeque<String>,
    /// Counts what is asked beside the desk.
    jobs: u64,
    /// When a window of the app was closed by voice.
    left: Option<f64>,
    pub closing: bool,
    /// The mode that it was in when that was looked at last.
    last_mode: &'static str,
    /// It has ended, with this code.
    pub over: Option<i32>,
    /// For tests: the texts keep the name that they have in the Python app.
    pub plain: bool,
}

impl Desk {
    pub fn new(stage: Box<dyn Stage>, world: Box<dyn World>, s: Settings, now: f64) -> Desk {
        let called = Called::new(s.text("called"));
        let mut desk = Desk {
            now,
            s,
            world,
            float: Float::new(stage),
            theme: Theme::default(),
            called,
            window: None,
            listener: Listener::default(),
            voice: Voice::default(),
            own: Own::default(),
            setup: Setup::default(),
            log: Log::default(),
            plan: Plan::default(),
            tasks: Tasks::default(),
            private: Private::default(),
            dictation: Dictation::default(),
            remember: Remember::default(),
            reach: Reach::default(),
            updates: Updates::default(),
            veil: Veil::default(),
            account: Account::default(),
            menu: None,
            tips: Tips::default(),
            clock: Clock::default(),
            tip: "Freefall".into(),
            pending: None,
            messages: VecDeque::new(),
            jobs: 0,
            left: None,
            closing: false,
            last_mode: "",
            over: None,
            plain: false,
        };
        let file = desk.s.text("foundry_env");
        if !file.is_empty() {
            xenode_cloud::foundry::choose(Some(file.into()));
        }
        desk.wear();
        desk.tune();
        desk.last_mode = desk.mode();
        desk.think_as_set();
        desk
    }

    /// Whoever thinks gets to know how the user has set it.
    pub(crate) fn think_as_set(&mut self) {
        let s = &self.s;
        let provider = s.text("cloud_provider");
        let set = Set {
            provider: provider.into(),
            model: s.of("cloud_models", provider).into(),
            custom: s.of("cloud_endpoints", provider).into(),
            open_line: s.on_or("open_line", true),
            computer_tool: s.on_or("computer_tool", true),
            reader: s.text("reader").into(),
            second_request: s.on("second_request"),
            codex: !s.has("agent") || s.text("agent") == "codex",
            codex_path: s.text("codex_path").into(),
            quick: s.on_or("reflexes", true) && self.world.reads(),
        };
        self.world.thinks(set, &self.veil);
    }

    /// From now on it moves by itself.
    pub fn begin(&mut self) {
        let now = self.now;
        self.float.begin(now);
        self.every("theme", 0.75, Desk::wear);
        self.lives();
        self.every("rest", 30.0, |desk| desk.world.rest());
        self.after(0.9, Desk::keep_ready);
        self.after(1.2, |desk| desk.world.warm(true));
        self.after(8.0, Desk::account_refresh);
        self.updates_begin();
        self.tray();
        if self.s.on("onboarded") {
            self.arrange();
        } else {
            self.begin_setup();
        }
    }

    /// From now on it looks once a second whether the user should know something.
    pub fn lives(&mut self) {
        self.every("alive", 1.0, Desk::alive);
    }

    /// Do everything that is due, and paint what is different. Gives when it has to be called again.
    pub fn tick(&mut self) -> f64 {
        self.alarms();
        self.tell_facts();
        let floats = self.float.tick(self.now);
        while !self.float.acts.is_empty() {
            for act in std::mem::take(&mut self.float.acts) {
                self.act(act);
            }
        }
        let window = self.paint_window();
        self.paint_menu();
        self.float.flush(self.now);
        self.clock.next().min(floats).min(window)
    }

    /// Something was changed in the settings of Windows.
    pub fn look_again(&mut self) {
        self.wear();
    }

    /// Somebody has started the app once more: this one shows itself.
    pub fn knocked(&mut self) {
        if self.listener.asleep {
            self.wake();
        }
        self.type_something();
    }

    /// What it is doing, for whoever has to start it again after a crash.
    pub fn doing(&self) -> String {
        let step = self.plan.active();
        step.map_or(String::new(), |step| step.what.label())
    }

    /// After a crash: say so, and what was interrupted. Nothing is repeated without being asked. `was`: what it was doing.
    pub fn back_again(&mut self, was: &str) {
        self.world.let_go(); // nobody knows what was down when it ended
        let more = if was.is_empty() {
            String::new()
        } else {
            format!(" I was working on this: {was}. Tell me if I should do it again.")
        };
        self.note(
            &format!("I had a problem and started again.{more}"),
            "warn",
            true,
        );
    }

    // ---- what the user does

    pub fn input(&mut self, piece: Piece, what: Input) {
        if let Input::Shortcut(key) = what {
            if self.records() {
                self.recorded(key);
            }
            return;
        }
        let hints = what.clone();
        match piece {
            Piece::Sheet | Piece::List => self.window_input(piece, what),
            Piece::Menu => self.menu_input(what),
            _ => {
                self.tell_facts();
                let now = self.now;
                self.float.input(piece, what, now);
            }
        }
        self.tip_input(piece, &hints);
    }

    /// One of our windows went with the mouse.
    pub fn moved(&mut self, piece: Piece) {
        let place = self.float.stage.dragged(piece);
        if piece == Piece::Sheet {
            self.window_moved(place);
        }
    }

    /// Somebody wants a window closed: Alt and F4, or the taskbar.
    pub fn close(&mut self, piece: Piece) {
        if piece == Piece::Sheet {
            self.close_window();
        }
    }

    /// One of the shortcuts that work everywhere: the microphone, typing, stop everything.
    pub fn shortcut(&mut self, number: usize) {
        match number {
            1 => self.toggle_microphone(),
            2 => self.type_something(),
            _ => self.emergency_stop(),
        }
    }

    pub fn type_something(&mut self) {
        self.tell_facts();
        let now = self.now;
        self.float.type_something(now);
    }

    /// Something that one of the pieces leaves to the desk.
    pub fn act(&mut self, act: Act) {
        match act {
            Act::Run(text) => {
                self.run(&text);
                self.tell_facts();
                let now = self.now;
                self.float.sent(now);
            }
            Act::Stopped => {
                if self.works() || self.pending.is_some() {
                    self.stop_task();
                } else if self.listener.active || self.listener.wanted {
                    self.toggle_listening();
                }
            }
            Act::StopTask => self.stop_task(),
            Act::Refuse => self.decide(false),
            Act::Answer(yes) => {
                let now = self.now;
                self.float.hush(now);
                if self.tasks.confirmation.is_some() {
                    self.decide(yes);
                } else {
                    self.question_answered(yes);
                }
                self.controls();
            }
            Act::Microphone => self.toggle_microphone(),
            Act::Settings => self.open_settings(""),
            Act::Send(line) => self.send_task(line),
        }
    }

    // ---- what the pieces have to know

    pub(crate) fn tell_facts(&mut self) {
        let confirms = self.tasks.confirmation.is_some();
        self.float.facts = Facts {
            closing: self.closing,
            preview: false,
            welcome: self.welcome_is_open(),
            task: self.tasks.job.is_some(),
            busy: self.plan.busy(),
            thinking: self.plan.thinking,
            wanted: self.listener.wanted,
            active: self.listener.active,
            asks: confirms || self.own.question.is_some(),
            confirmation: confirms,
            open_question: self.pending.is_some() || self.asked(),
            buddy: true,
            drawing: self.s.on_or("drawing", true),
        };
    }

    /// Something has begun or ended: what stands below the blossom may have to change.
    pub fn arrange(&mut self) {
        self.tell_facts();
        let now = self.now;
        self.float.arrange(now);
    }

    /// Whether a task runs, or something is still to be done.
    pub(crate) fn works(&self) -> bool {
        self.tasks.job.is_some() || self.plan.busy()
    }

    /// The plan waits for an answer in words.
    pub(crate) fn asked(&self) -> bool {
        !self.plan.asked.is_empty()
    }

    // ---- what it says

    /// A text with the name of the product in it.
    pub(crate) fn named(&self, text: &str) -> String {
        let text = if self.plain {
            product::plain(text)
        } else {
            product::own(text)
        };
        text.into_owned()
    }

    /// Show it, and say it when the voice is on.
    pub(crate) fn show(&mut self, text: &str, limit: usize) {
        self.caption(text);
        let text = self.named(text);
        self.speak_out(&text, limit);
    }

    pub(crate) fn caption(&mut self, text: &str) {
        self.tell_facts();
        let (text, now) = (self.named(text), self.now);
        self.float.present(&text, true, now);
    }

    /// The same. With other people around only what is harmless is spoken.
    pub fn tell(&mut self, text: &str, limit: usize) {
        if self.s.on("quiet") && self.s.on("voice_replies") {
            self.caption(text);
            if self.listener.wanted {
                self.speak_out("It is on the screen.", 160);
            }
        } else {
            self.show(text, limit);
        }
    }

    pub fn say(&mut self, text: &str) {
        self.tell(text, 300);
    }

    /// Something that the user should know. `kind`: "info", "warn" or "err".
    pub fn note(&mut self, text: &str, kind: &str, aloud: bool) {
        self.keep_message(text);
        if !matches!(kind, "err" | "warn") || self.pending.is_some() {
            return;
        }
        self.result_shown("What happened", text);
        if !self.listener.wanted {
            self.caption(text);
        } else if aloud && !self.listener.asleep {
            // A better sentence about the same thing may be said right after it
            let told = (self.voice.said.len(), self.voice.last.clone());
            let text = text.to_owned();
            self.after(0.5, move |desk| {
                if told == (desk.voice.said.len(), desk.voice.last.clone()) {
                    desk.show(&text, 300);
                }
            });
        }
        self.render();
    }

    /// A short remark. Afterwards the pill shows again what goes on.
    pub(crate) fn flash(&mut self, words: &str, seconds: f64) {
        let (words, now) = (self.named(words), self.now);
        let mood = match self.float.pill.mood {
            Mood::Hearing => Mood::Listening,
            mood => mood,
        };
        self.float.say(&words, Some(mood), now);
        let said = self.float.pill.words.clone();
        self.after(seconds, move |desk| {
            if desk.float.pill.words == said {
                if desk.listener.active {
                    desk.rest();
                } else {
                    desk.remark("");
                }
            }
        });
    }

    pub(crate) fn keep_message(&mut self, text: &str) {
        if self.messages.len() == MESSAGES {
            self.messages.pop_front();
        }
        self.messages
            .push_back(format!("{}  {text}", Local::now().format("%H:%M:%S")));
    }

    /// The last messages, without anything private.
    pub(crate) fn diagnostics(&self) -> String {
        let (s, provider) = (&self.s, self.s.text("cloud_provider"));
        let first = format!(
            "{} for Windows · {} · {} · {provider} · {}",
            product::PRODUCT,
            env!("CARGO_PKG_VERSION"),
            plans::chosen(s).name(),
            plans::model(s, provider)
        );
        let mut all = vec![first];
        all.extend(self.messages.iter().cloned());
        all.join("\n")
    }

    /// The voice and the captions as the user wants them.
    pub(crate) fn tune(&mut self) {
        self.tune_voice();
        let place = self.s.text("caption_place");
        let spot = Spot::named(if place.is_empty() { "top" } else { place });
        self.float
            .caption
            .tune(self.s.number_or("caption_size", 15.0), spot);
    }

    // ---- what is set

    pub fn save(&mut self) {
        self.think_as_set();
        if self.s.save().is_err() {
            self.note("I could not save the settings.", "err", true);
        }
    }

    /// "drive": it does things. "view": it only answers questions.
    pub fn mode(&self) -> &'static str {
        if self.s.text("mode") == "view" || !self.s.on_or("allow_drive", true) {
            "view"
        } else {
            "drive"
        }
    }

    /// The user has agreed that this provider gets their words and what is on the screen. Each one is asked about for itself.
    pub fn allowed(&self) -> bool {
        let s = &self.s;
        let name = format!("{}_direct_tasks", s.text("cloud_provider"));
        s.get(&name).as_bool() == Some(true) && !s.on("private") && !s.on("redact_typing")
    }

    pub fn mode_changed(&mut self) {
        let mode = self.mode();
        if mode != self.last_mode {
            self.halt();
            (self.pending, self.last_mode) = (None, mode);
            self.world.warm(true);
        }
        self.controls();
    }

    /// Something is missing before anything can be done: somebody who thinks, or the user's word for it. Afterwards `then`.
    pub(crate) fn agree(&mut self, then: impl FnOnce(&mut Desk) + 'static) {
        let code = self.s.text("cloud_provider").to_owned();
        if !self.s.on("onboarded") {
            return self.begin_setup();
        }
        if !plans::ready(&self.s, &code) {
            self.say("First choose who thinks for Freefall, on this page.");
            return self.open_settings("AI model");
        }
        let question = format!(
            "{} Shall I work like that?",
            plans::what_goes(&self.s, &code)
        );
        self.question(&question, "", move |desk, yes| {
            if yes {
                let plan = plans::chosen(&desk.s);
                desk.use_plan(plan, &code);
                then(desk);
            } else {
                desk.say("Okay. Then I can't work for you.");
            }
        });
    }

    /// Something was used that costs money: tokens of the AI, or seconds of speech. It is only counted here.
    pub fn record_use(&mut self, meters: &Value) {
        let mut all: BTreeMap<String, f64> = meters
            .as_object()
            .into_iter()
            .flatten()
            .filter_map(|(name, value)| Some((name.clone(), value.as_f64()?)))
            .collect();
        if all.is_empty() {
            return;
        }
        let model = plans::model(&self.s, self.s.text("cloud_provider"));
        all.insert("credits".into(), round_to(office::credits(&all, &model), 4));
        let today = self.world.day();
        for (period, date) in [("daily", today.as_str()), ("monthly", today.head(7))] {
            let mut total = self.s.get("cloud_usage")[period].clone();
            if total["date"] != date {
                total = serde_json::json!({ "date": date });
            }
            for (name, value) in &all {
                total[name] = round_to(total[name].as_f64().unwrap_or(0.0) + value, 4).into();
            }
            self.s.put_of("cloud_usage", period, total);
        }
        self.save();
        self.account_used(); // the office is asked soon how much is left
    }

    // ---- the microphone

    /// The microphone in the field, its shortcut, and the tray.
    pub fn toggle_microphone(&mut self) {
        let can = self.allowed() && self.s.on_or("gemini_continuous", true);
        if self.listener.wanted || self.listener.active || can {
            self.toggle_listening();
            self.arrange();
        } else {
            self.agree(Desk::toggle_microphone);
        }
    }

    pub(crate) fn toggle_listening(&mut self) {
        let on = !(self.listener.wanted || self.listener.active);
        self.listener.wanted = on;
        let now = self.now;
        if on {
            self.float.say("Listening", Some(Mood::Listening), now);
        }
        self.arrange();
    }

    /// The ear starts anew, with other settings.
    pub(crate) fn listen_again(&mut self) {}

    /// Another shortcut for the microphone. False when some other program uses it.
    pub(crate) fn take_key(&mut self, key: u32) -> bool {
        let old = self.s.number_or("talk_key", 32.0) as u32;
        if !self.world.shortcut(1, key) {
            self.world.shortcut(1, old);
            return false;
        }
        self.s.put("talk_key", key);
        self.save();
        true
    }

    // ---- requests

    /// A request that was typed.
    pub fn run(&mut self, text: &str) {
        let request = text.trim();
        if request.is_empty() {
            return;
        }
        if self.private_on() {
            self.float.field.entry.clear();
            return self.private_take(request);
        }
        if request.size() > 4000 {
            return self.note("Please keep it under 4,000 characters.", "warn", true);
        }
        if self.tasks.confirmation.is_none() && self.mine(request) {
            return self.float.field.entry.clear();
        }
        if !self.allowed() {
            self.float.field.entry.clear();
            let request = request.to_owned();
            return self.agree(move |desk| desk.run(&request));
        }
        if !self.can_run() {
            return;
        }
        self.float.field.entry.clear();
        if self.enabled() {
            self.hear(request, false);
        } else {
            self.start_question(request);
        }
        self.controls();
    }

    /// One of the ways of listening that take every word is on, such as dictation.
    pub(crate) fn mode_is_on(&self) -> bool {
        EARS.iter().any(|ear| self.ear_is_on(*ear))
    }

    fn ear_is_on(&self, ear: Ear) -> bool {
        match ear {
            Ear::Own | Ear::Setup | Ear::Updates => false,
            Ear::Private => self.private_on(),
            Ear::Account => self.account_on(),
            Ear::Remember => self.remember_on(),
            Ear::Dictation => self.dictation_on(),
            Ear::Reach => self.reach_on(),
        }
    }

    fn ear_hears(&mut self, ear: Ear, text: &str) -> bool {
        match ear {
            Ear::Own => self.own_hears(text),
            Ear::Private => self.private_hear(text),
            Ear::Setup => self.setup_hear(text),
            Ear::Account => self.account_hear(text),
            Ear::Remember => self.remember_hear(text),
            Ear::Dictation => self.dictation_hear(text),
            Ear::Reach => self.reach_hear(text),
            Ear::Updates => self.updates_hear(text),
        }
    }

    /// The user works in a window of the app.
    pub(crate) fn window_in_front(&self) -> bool {
        self.window.is_some() && self.float.stage.front().own
    }

    /// “Stop” ends every way of listening that is on.
    pub(crate) fn end_modes(&mut self) {
        self.question_stops();
        self.private_stop();
        self.account_stop();
        self.remember_stop();
        self.dictation_stop();
        self.reach_stop();
    }

    /// Whether this phrase was for the app itself, and not for a task. The plan gets everything else.
    pub fn mine(&mut self, text: &str) -> bool {
        if self.private_on() {
            self.private_take(text); // no more kept or shown than what is said
            return true;
        }
        let key = xenode_mind::mind::bare(text);
        let leaves = LEAVE.contains(&key.as_str());
        let (confirms, welcome) = (self.tasks.confirmation.is_some(), self.welcome_is_open());
        if STOP.contains(&key.as_str()) {
            if welcome && !confirms {
                self.close_window();
                self.left = Some(self.now);
            }
            return false; // the plan stops everything, and tells each of them
        }
        let front = !welcome && self.window_in_front();
        if front && !confirms && self.own.question.is_none() && self.window_answer(text) {
            if self.window.is_none() {
                self.left = Some(self.now);
            }
            return true; // it lies in front, and the user works in it. What it does not know is an ordinary request
        }
        // Whoever calls the app by the name of the product means it as well. Only its own commands may know that: everybody else gets the words
        // that were said
        if self.commands(text)
            || product::heard(text).is_some_and(|with_name| self.commands(&with_name))
        {
            return true;
        }
        if welcome && !confirms {
            self.window_answer(text);
            if leaves {
                self.left = Some(self.now);
            }
            return true;
        }
        let lately = self.left.is_some_and(|then| self.now - then < 8.0);
        if leaves && key.starts_with("close") && lately {
            self.left = None; // it was meant for our window. Said once more it is meant for the one behind it
            self.show(
                "My window is closed already. Say it again to close the one in front.",
                300,
            );
            return true;
        }
        false
    }

    /// Whether one of those takes it that hear a phrase before the plan. A way of listening that is on goes first, but an open question of the
    /// app itself goes before it. Dictation takes every word, so numbers and scrolling go before that.
    fn commands(&mut self, text: &str) -> bool {
        let mut ears = EARS.to_vec();
        if self.tasks.confirmation.is_some() || self.welcome_is_open() {
            ears.truncate(1);
        } else if self.own.question.is_none() {
            ears.sort_by_key(|ear| match (self.ear_is_on(*ear), ear) {
                (false, _) => 2,
                (true, Ear::Dictation) => 1,
                (true, _) => 0,
            });
        }
        for ear in ears {
            if self.ear_hears(ear, text) {
                self.log_heard(text, true, &format!("{ear:?}"));
                return true;
            }
        }
        false
    }

    fn own_hears(&mut self, text: &str) -> bool {
        use own::Wish;
        let key = xenode_mind::mind::bare(text);
        if self.own.question.is_some() && self.question_hears(&key) {
            return true;
        }
        match own::wish(text, &self.called) {
            Some(Wish::Close) => self.ask_own(
                "When I am closed I cannot hear you, and somebody has to start me again. I could go to sleep instead. Shall I really close?",
                "",
                false,
                |desk, _| desk.quit(),
            ),
            Some(Wish::Mode(mode)) => {
                self.s.put("mode", mode);
                self.mode_changed();
                let told = if self.mode() == "drive" {
                    "Drive mode. I can work on your computer."
                } else {
                    "View mode. I only answer questions. Say “drive mode” when I should work for you."
                };
                self.show(told, 300);
            }
            Some(Wish::Sleep) => self.sleep(),
            Some(Wish::Repeat) => {
                let last = match self.voice.last.as_str() {
                    "" => "I have not said anything yet.".to_owned(),
                    last => last.to_owned(),
                };
                self.show(&last, 600);
            }
            Some(Wish::More) if !(self.voice.rest.is_empty() && self.float.caption.left.is_empty()) => {
                let rest = if self.voice.rest.is_empty() { &self.float.caption.left } else { &self.voice.rest };
                let rest = rest.clone();
                self.show(&rest, 600);
            }
            Some(Wish::Did) => {
                let told = self.did();
                self.show(&told, 600);
            }
            Some(Wish::Wake) => self.show("I am listening.", 300),
            // “What is happening?” is about the screen, when the app does nothing
            Some(Wish::State { screen }) if !screen || self.plan.busy() || self.pending.is_some() => {
                let told = self.state_told();
                self.show(&told, 300);
            }
            Some(Wish::Help) => self.help(),
            Some(Wish::Heard) => {
                let told = match self.own.before.as_str() {
                    "" => "Nothing yet.".to_owned(),
                    before => format!("I heard: {before}"),
                };
                self.show(&told, 300);
            }
            Some(Wish::Restart) => {
                self.show("I am starting again. That takes a moment.", 300);
                self.after(2.5, Desk::restart);
            }
            _ => {
                // It is answered aloud
                self.own.before = if withheld(text, "").is_empty() {
                    text.to_owned()
                } else {
                    "something that sounded like a secret".into()
                };
                return false;
            }
        }
        true
    }

    /// The watcher starts the app again.
    pub fn restart(&mut self) {
        self.quit();
        self.over = Some(AGAIN);
    }

    pub fn quit(&mut self) {
        self.closing = true;
        self.close_menu();
        self.end_tasks();
        self.window = None;
        self.tip_away();
        self.hush_voice();
        for piece in [Piece::List, Piece::Sheet] {
            self.float.stage.hide(piece);
        }
        self.float.end();
        self.over = Some(0);
    }
}
