//! The app as the user meets it. There is no main window: what it does shows in the blossom and its pill, what it says in the captions, and what
//! is typed goes into the black field. Only the settings and the welcome are windows, and only while they are open.
//!
//! `Desk` owns all of it and lives on one thread. It never waits: what takes a while runs beside it and comes back as an errand.
#![cfg(windows)]

pub mod account;
pub mod app;
pub mod brain;
pub mod clock;
pub mod listener;
pub mod log;
pub mod menu;
pub mod own;
pub mod parts;
pub mod plans;
pub mod settings;
pub mod setup;
pub mod signin;
pub mod store;
pub mod system;
pub mod theme;
mod tips;
pub mod tray;
pub mod voice;
pub mod watch;
pub mod welcome;
pub mod window;
pub mod world;

use account::Account;
use chrono::Local;
use clock::Clock;
use listener::Listener;
use log::Log;
use menu::Menu;
use own::Own;
use serde_json::Value;
use setup::Setup;
use std::collections::{BTreeMap, VecDeque};
use store::Settings;
use theme::Theme;
use tips::Tips;
use voice::Voice;
use window::Window;
use world::World;
use xenode_cloud::office;
use xenode_float::{Act, Facts, Float, Input, caption::Spot, stage::Piece, stage::Stage};
use xenode_glass::look::Mood;
pub use xenode_mind::product::PRODUCT;
use xenode_mind::{called::Called, product, withheld::withheld};
use xenode_py::{number::round_to, text::Str};

/// How the app ends: closed by the user, or to be started again by whoever watches it.
pub const AGAIN: i32 = 77;

/// So many of the last messages are kept for whoever has to find a mistake.
const MESSAGES: usize = 500;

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
    account: Account,
    menu: Option<Menu>,
    tips: Tips,
    clock: Clock,
    /// What the sign beside the clock says.
    tip: String,
    /// A task that has asked something: its request, its question, and when that was.
    pending: Option<(String, String, f64)>,
    messages: VecDeque<String>,
    /// Counts what is asked beside the desk.
    jobs: u64,
    pub closing: bool,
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
            account: Account::default(),
            menu: None,
            tips: Tips::default(),
            clock: Clock::default(),
            tip: "Freefall".into(),
            pending: None,
            messages: VecDeque::new(),
            jobs: 0,
            closing: false,
            over: None,
            plain: false,
        };
        let file = desk.s.text("foundry_env");
        if !file.is_empty() {
            xenode_cloud::foundry::choose(Some(file.into()));
        }
        desk.wear();
        desk.tune();
        desk
    }

    /// From now on it moves by itself.
    pub fn begin(&mut self) {
        let now = self.now;
        self.float.begin(now);
        self.every("theme", 0.75, Desk::wear);
        self.after(8.0, Desk::account_refresh);
        self.tray();
        if self.s.on("onboarded") {
            self.arrange();
        } else {
            self.begin_setup();
        }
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
        String::new()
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

    fn act(&mut self, act: Act) {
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
            Act::Refuse => {}
            Act::Answer(yes) => {
                let now = self.now;
                self.float.hush(now);
                self.question_answered(yes);
                self.arrange();
            }
            Act::Microphone => self.toggle_microphone(),
            Act::Settings => self.open_settings(""),
            Act::Send(_) => {}
        }
    }

    // ---- what the pieces have to know

    fn tell_facts(&mut self) {
        let works = self.works();
        self.float.facts = Facts {
            closing: self.closing,
            preview: false,
            welcome: self.welcome_is_open(),
            task: works,
            busy: works,
            thinking: false,
            wanted: self.listener.wanted,
            active: self.listener.active,
            asks: self.own.question.is_some(),
            confirmation: false,
            open_question: self.pending.is_some(),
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

    /// Whether a task runs.
    pub(crate) fn works(&self) -> bool {
        false
    }

    /// The plan waits for an answer in words.
    pub(crate) fn asked(&self) -> bool {
        false
    }

    // ---- what it says

    /// A text with the name of the product in it.
    pub(crate) fn named(&self, text: &str) -> String {
        if self.plain {
            text.to_owned()
        } else {
            product::own(text).into_owned()
        }
    }

    /// Show it, and say it when the voice is on.
    pub(crate) fn show(&mut self, text: &str, limit: usize) {
        self.caption(text);
        let text = self.named(text);
        self.speak_out(&text, limit);
    }

    fn caption(&mut self, text: &str) {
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
        if matches!(kind, "err" | "warn")
            && self.pending.is_none()
            && (aloud || !self.listener.wanted)
        {
            self.show(text, 300);
        }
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

    pub(crate) fn mode_changed(&mut self) {
        self.pending = None;
        self.arrange();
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
    fn run(&mut self, text: &str) {
        let request = text.trim();
        if request.is_empty() {
            return;
        }
        if request.size() > 4000 {
            return self.note("Please keep it under 4,000 characters.", "warn", true);
        }
        self.float.field.entry.clear();
        if self.mine(request) {
            return;
        }
        if !self.allowed() {
            let request = request.to_owned();
            self.agree(move |desk| desk.run(&request));
        }
    }

    /// Whether this phrase was for the app itself, and not for a task.
    pub fn mine(&mut self, text: &str) -> bool {
        if self.window.is_some() && self.window_answer(text) {
            return true;
        }
        // Whoever calls the app by the name of the product means it as well. Only its own commands may know that: everybody else gets the words
        // that were said
        self.commands(text)
            || product::heard(text).is_some_and(|with_name| self.commands(&with_name))
    }

    /// Commands for the app itself.
    fn commands(&mut self, text: &str) -> bool {
        self.own_hears(text) || self.setup_hear(text) || self.account_hear(text)
    }

    fn own_hears(&mut self, text: &str) -> bool {
        use own::Wish;
        let key = xenode_mind::mind::bare(text);
        if self.own.question.is_some() && self.question_hears(&key) {
            self.arrange();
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
            Some(Wish::Did) => self.show("I have not done anything yet.", 600),
            Some(Wish::Wake) => self.show("I am listening.", 300),
            Some(Wish::State { screen: false }) => self.show("Nothing right now. I am listening.", 300),
            Some(Wish::Help) => self.help(""),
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

    pub fn stop_task(&mut self) {
        self.pending = None;
        self.float.clear();
        let now = self.now;
        self.float.hush(now);
        self.arrange();
    }

    /// Stop everything now.
    pub fn emergency_stop(&mut self) {
        self.float.wipe(self.now);
        self.question_stops();
        self.account_stop();
        self.pending = None;
        self.note(
            "Emergency stop. Everything has ended, and no key or button is held down.",
            "err",
            true,
        );
        self.arrange();
    }

    /// The watcher starts the app again.
    pub fn restart(&mut self) {
        self.quit();
        self.over = Some(AGAIN);
    }

    pub fn quit(&mut self) {
        self.closing = true;
        self.close_menu();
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
