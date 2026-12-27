//! The processes that do the tasks. One waits with everything loaded, so that a task starts at once. One works, tells what it does, and is ended
//! when it does not stop by itself.

use crate::{
    Desk,
    plan::OLD,
    plans,
    world::{Ask, Worker},
};
use serde_json::{Map, Value, json};
use std::io;
use xenode_float::overlay::State;
use xenode_glass::look::Mood;
use xenode_hands::{Body, Line, runner::barrier};
use xenode_mind::{
    intent::{act, fill_answer, followup},
    mind::is_local,
    styles,
    window::Window,
    window_actions::{answered, leaves, local, starts_request},
    withheld::withheld,
};
use xenode_py::Str;
use xenode_task::{Order, Step, runs, worker::Told};

/// Seconds between a question and the first yes that counts. Nobody says yes to what they have not read yet.
const ARMED: f64 = 0.8;
/// Without an answer it is a no.
const PATIENCE: f64 = 300.0;
/// Seconds after which a task that was stopped is ended, and the same in an emergency.
const STOPS: f64 = 1.5;
const AT_ONCE: f64 = 0.4;
/// A task that sees the screen may take so long, and may be silent for so long.
const LONG: (f64, f64) = (3660.0, 120.0);

/// How a request is carried out.
pub enum Way {
    /// By the AI that sees the screen, with what is known for it.
    Sees(Value),
    /// By Windows, and only what that cannot do by the AI.
    Plain,
}

/// The task asks for a yes.
pub struct Confirmation {
    id: Value,
    pub summary: String,
    /// What the answer may name, like "delete".
    pub act: String,
    pub armed: f64,
    deadline: f64,
    again: bool,
}

/// What works right now.
pub struct Job {
    pub number: u64,
    /// None: it is only a question to the AI, and no task.
    worker: Option<Box<dyn Worker>>,
    /// What an older one tells does not count any more.
    generation: u64,
    began: f64,
    /// The last sign of life.
    alive: f64,
    most: f64,
    silence: f64,
}

impl Job {
    /// The number that Windows gives the process.
    pub fn pid(&self) -> Option<u32> {
        self.worker.as_ref().map(|one| one.pid())
    }
}

#[derive(Default)]
pub struct Tasks {
    pub job: Option<Job>,
    spare: Option<(u64, Box<dyn Worker>)>,
    keep: bool,
    count: u64,
    generation: u64,
    /// What the task process has reported last.
    outcome: Option<Value>,
    /// Esc twice has ended it, or the hand of the user.
    pub escaped: bool,
    pub taken: bool,
    last: String,
    pub confirmation: Option<Confirmation>,
    /// The question that waits for a yes, as it is shown.
    pub asking: String,
    /// What came of the last thing: a title, and the text. And whether that was shown already.
    result: Option<(String, String)>,
    shown: bool,
    /// Counts them, so that a new one can be told from an old one.
    pub(crate) results: u64,
}

/// Nobody to tell anything, and nothing that stops it.
struct Nobody;

impl Line for Nobody {
    fn emit(&self, _: &str, _: Map<String, Value>) {}
    fn stopped(&self) -> bool {
        false
    }
}

fn text<'a>(e: &'a Value, name: &str) -> &'a str {
    e[name].as_str().unwrap_or("")
}

impl Desk {
    /// The hands, only to look with them.
    pub(crate) fn body(&self) -> Body {
        Body {
            world: self.world.screen(),
            line: std::sync::Arc::new(Nobody),
            own: std::process::id(),
        }
    }

    // ---- the processes

    /// From now on one task process is always loaded. It does nothing until it is given something.
    pub fn keep_ready(&mut self) {
        self.tasks.keep = true;
        self.ready_worker();
    }

    fn new_worker(&mut self) -> io::Result<(u64, Box<dyn Worker>)> {
        self.tasks.count += 1;
        let number = self.tasks.count;
        Ok((number, self.world.worker(number)?))
    }

    fn ready_worker(&mut self) {
        let there = self
            .tasks
            .spare
            .as_ref()
            .is_some_and(|one| one.1.is_alive());
        if self.tasks.keep && !self.closing && !there {
            self.tasks.spare = self.new_worker().ok();
        }
    }

    fn spare(&self) -> Option<&dyn Worker> {
        let spare = self.tasks.spare.as_ref().filter(|one| one.1.is_alive())?;
        self.tasks.job.is_none().then_some(&*spare.1)
    }

    /// The user begins to speak: the waiting task process looks at the screen already. `again`: they pause, and something may be different by
    /// now. Whether it does.
    pub fn prepare_worker(&mut self, again: bool) -> bool {
        let line = json!({"prepare": std::process::id(), "again": again});
        self.spare().map(|one| one.send(line)).is_some()
    }

    /// The user is still speaking, and has already said what to open: the waiting task process does that, and gets the task afterwards.
    pub(crate) fn begin_worker(&mut self, name: &str, said: &str) -> bool {
        let line = json!({"start": name, "said": said, "own": std::process::id()});
        if self.spare().map(|one| one.send(line)).is_none() {
            return false;
        }
        let told = if name.starts_with("window:") {
            "to the window that was meant, at once".to_owned()
        } else if name.starts_with("minimize:") {
            "a window is minimized, at once".into()
        } else {
            format!("open {name}, while the user is still speaking")
        };
        self.write_log("EARLY", &told, "");
        true
    }

    /// Give this to the waiting task process, or to a new one.
    fn give(&mut self, order: &Order, (most, silence): (f64, f64)) -> io::Result<()> {
        let spare = self.tasks.spare.take().filter(|one| one.1.is_alive());
        let (number, worker) = match spare {
            Some(one) => one,
            None => self.new_worker()?,
        };
        if self.tasks.keep {
            self.after(0.5, Desk::ready_worker);
        }
        worker.send(json!({"task": order}));
        let now = self.now;
        self.tasks.job = Some(Job {
            number,
            worker: Some(worker),
            generation: self.tasks.generation,
            began: now,
            alive: now,
            most,
            silence,
        });
        (self.tasks.outcome, self.tasks.escaped, self.tasks.taken) = (None, false, false);
        self.every("task", 5.0, Desk::watch_task);
        self.float.say("Working", Some(Mood::Working), now);
        self.render();
        Ok(())
    }

    /// End a task process that takes too long. A task inside apps may take long, as long as it reports something.
    fn watch_task(&mut self) {
        let (now, asks) = (self.now, self.tasks.confirmation.is_some());
        let Some(job) = &mut self.tasks.job else {
            return self.calm("task");
        };
        if job.worker.as_ref().is_none_or(|one| !one.is_alive()) {
            return self.calm("task"); // it has ended, and tells it in a moment. A question to the AI alone is not watched
        }
        if asks {
            job.alive = now; // a question to the user may stand for a while
        }
        if now - job.began < job.most && now - job.alive < job.silence {
            return;
        }
        self.calm("task");
        if self.listener.active {
            self.stop_by_voice();
        } else {
            self.stop_task();
        }
        self.tasks.outcome =
            Some(json!({"status": "failed", "summary": "That took too long, so I stopped it."}));
        self.note(
            "The task timed out. No action will be replayed.",
            "warn",
            true,
        );
    }

    /// One line for the running task.
    pub(crate) fn send_task(&mut self, line: Value) {
        if let Some(worker) = self.tasks.job.as_ref().and_then(|job| job.worker.as_ref()) {
            worker.send(line);
        }
    }

    // ---- beginning something

    /// Why nothing may be done where the user is, such as an administrator's window. "" when it may. The way out of there is always open:
    /// another app or window.
    fn untouchable(&self, said: &str) -> String {
        let screen = self.world.screen();
        if screen.shut_out() {
            return "Windows shows a screen that no app may touch. I go on when it is gone.".into();
        }
        if !said.is_empty() && leaves(said, &screen.apps(true)) {
            return String::new();
        }
        let own = std::process::id();
        let before = Some(self.float.front).filter(|hwnd| *hwnd != 0);
        for window in [
            screen.foreground(),
            before.and_then(|hwnd| screen.info(hwnd)),
        ]
        .into_iter()
        .flatten()
        {
            let why = screen.protected(Some(&window));
            if window.pid != own && why.is_some() {
                return barrier(why.as_deref());
            }
        }
        String::new()
    }

    /// Why something was not begun, as it was told since `before`.
    pub(crate) fn why_not(&self, before: u64) -> String {
        match &self.tasks.result {
            Some((_, told)) if self.tasks.results != before => told.clone(),
            _ => "I could not start that.".into(),
        }
    }

    pub(crate) fn can_run(&mut self) -> bool {
        if self.tasks.confirmation.is_some() || self.welcome_is_open() {
            return false;
        }
        if self
            .pending
            .as_ref()
            .is_some_and(|one| self.now - one.2 >= OLD)
        {
            self.stop_task();
            self.note(
                "My question is too old by now. Please say again what you want.",
                "warn",
                true,
            );
            return false;
        }
        true
    }

    /// The task that waits for an answer, when these words are one.
    fn continuation(&self, said: &str) -> Option<(String, String)> {
        let (request, question, when) = self.pending.as_ref()?;
        let known = self.now - when < OLD && !request.is_empty();
        let fits = !answered(said, question).is_empty() || followup(said, question, starts_request);
        (known && fits).then(|| (request.clone(), question.clone()))
    }

    pub(crate) fn continues(&self, said: &str) -> bool {
        self.continuation(said).is_some()
    }

    /// Who thinks, and whether they can be asked: the provider, the model, the address. `plain`: it may go without a key. None: that is told.
    fn who_thinks(&mut self, plain: bool) -> Option<(String, String, String)> {
        let provider = self.s.text("cloud_provider").to_owned();
        let model = self.s.of("cloud_models", &provider).to_owned();
        if xenode_cloud::provider(&provider).is_none() || !xenode_cloud::valid_model(&model) {
            self.note(
                "Choose a model first, in my settings under “AI model”.",
                "warn",
                true,
            );
            return None;
        }
        let base = match plans::address(&self.s, &provider) {
            Ok(base) => base,
            Err(trouble) => {
                self.note(&trouble.text, "warn", true);
                return None;
            }
        };
        if !plans::keyed(&self.s, &provider) && !plain {
            self.note(
                "The key for the AI is missing. Somebody has to paste it once, in my settings under “AI model”. Opening, scrolling and typing work without it.",
                "warn",
                true,
            );
            return None;
        }
        Some((provider, model, base))
    }

    /// Remember the window in front. `works`: something is done there. When there is none, for example just after one was closed: the next one that
    /// is open, or else the desktop.
    fn note_front(&mut self, works: bool) {
        self.float.watch(self.now);
        let body = self.body();
        let screen = &body.world;
        if self.float.front != 0 && !screen.state(self.float.front).exists {
            self.float.front = 0;
        }
        if self.float.front == 0 && works {
            let may = |w: &&Window| {
                !screen.state(w.hwnd).minimised && screen.protected(Some(w)).is_none()
            };
            let all = xenode_hands::windows::app_windows(&**screen, body.own);
            self.float.front = all.iter().find(may).map_or(0, |w| w.hwnd);
        }
    }

    /// Give a request to a task process. False: it was not begun, and why is told already.
    pub(crate) fn start_task(&mut self, said: &str, way: Way) -> bool {
        let sees = matches!(way, Way::Sees(_));
        let mut said = said.to_owned();
        if !sees {
            if let Some((request, question)) = self.continuation(&said) {
                said = fill_answer(&request, &question, &said);
            }
            let why = withheld(&said, "");
            if !why.is_empty() {
                self.note(why, "warn", true);
                return false;
            }
        }
        self.note_front(true);
        let screen = self.world.screen();
        if !sees || screen.shut_out() {
            // The AI that sees the screen gets the words as they are, and finds the way out of a closed window itself
            let why = self.untouchable(&said);
            if !why.is_empty() {
                self.note(&why, "warn", true);
                return false;
            }
        }
        let plain = local(&said, &screen.apps(true));
        let Some((provider, model, _)) = self.who_thinks(plain) else {
            return false;
        };
        if !self.allowed() {
            // The user has taken it back since then
            self.agree(move |desk| _ = desk.start_task(&said, way));
            return false;
        }
        if !self.can_run() {
            return false;
        }
        self.pending = None;
        self.anew(&said);
        let memo = match way {
            Way::Sees(memo) => memo,
            Way::Plain => Value::Null,
        };
        let order = Order {
            text: said,
            sees,
            memo,
            sight: plans::sight(&self.s, &provider),
            model: format!("{provider}:{model}"),
            ..self.order()
        };
        let limits = if sees {
            LONG
        } else {
            (self.s.number_or("seconds", 240.0).max(1.0) + 10.0, f64::MAX)
        };
        self.give_or_tell(&order, limits, "I could not start the task.")
    }

    fn give_or_tell(&mut self, order: &Order, limits: (f64, f64), no: &str) -> bool {
        let given = self.give(order, limits).is_ok();
        if !given {
            self.note(no, "err", true);
        }
        self.controls();
        given
    }

    /// Something new begins: what an older task tells from here on does not count.
    fn anew(&mut self, last: &str) {
        self.tasks.generation += 1;
        last.clone_into(&mut self.tasks.last);
        self.float.clear();
        self.no_result();
        self.render();
    }

    /// What is the same in every order.
    fn order(&self) -> Order {
        Order {
            own: std::process::id(),
            focus: self.float.front,
            asks_first: self.s.on("ask_first"),
            picture_always: self.s.on("picture_always"),
            flight: self.s.text("pointer_speed") == "slow",
            veil: self.veil.clone(),
            log: self.logs(),
            ..Order::default()
        }
    }

    /// One step that Windows does: no AI, no picture, nothing leaves the PC. False: it was not begun, and why is told already.
    pub(crate) fn start_step(&mut self, kind: &str, arg: &str, more: Map<String, Value>) -> bool {
        self.float.watch(self.now);
        let why = self.untouchable("");
        if !why.is_empty() {
            self.note(&why, "warn", true);
            return false;
        }
        if !self.can_run() {
            return false;
        }
        let title = self.plan.title.clone();
        self.anew(&title);
        if !is_local(kind) {
            self.pending = None; // else the task that asked still waits
        }
        let order = Order {
            step: Some(Step {
                kind: kind.into(),
                arg: arg.into(),
                more,
            }),
            ..self.order()
        };
        let limits = (self.s.number_or("seconds", 240.0).max(1.0) + 10.0, f64::MAX);
        self.give_or_tell(&order, limits, "Could not start typing.")
    }

    /// In the mode that only answers questions: the words go to the AI, and nothing is done.
    pub(crate) fn start_question(&mut self, said: &str) {
        let why = withheld(said, "");
        if !why.is_empty() {
            return self.note(why, "warn", true);
        }
        self.note_front(false);
        let why = self.untouchable("");
        if !why.is_empty() {
            return self.note(&why, "warn", true);
        }
        let Some((provider, model, base)) = self.who_thinks(false) else {
            return;
        };
        if !self.can_run() {
            return;
        }
        self.pending = None;
        self.anew(said);
        self.tasks.count += 1;
        let (number, generation, now) = (self.tasks.count, self.tasks.generation, self.now);
        self.tasks.job = Some(Job {
            number,
            worker: None,
            generation,
            began: now,
            alive: now,
            most: f64::MAX,
            silence: f64::MAX,
        });
        self.float.say("Thinking", Some(Mood::Working), now);
        self.controls();
        let text = said.to_owned();
        let work = self
            .world
            .ask(&provider, &base, Ask::Answer { model, text });
        self.aside(work, move |desk, came| desk.question_over(number, came));
    }

    fn question_over(&mut self, number: u64, came: Result<Value, String>) {
        if let Ok(answer) = &came {
            self.record_use(&answer["usage"]);
        }
        let Some(job) = self.tasks.job.as_ref().filter(|job| job.number == number) else {
            return;
        };
        if job.generation == self.tasks.generation && !self.closing {
            let (title, told) = match &came {
                Ok(answer) => (
                    "Answer",
                    answer["answer"].as_str().unwrap_or("No response."),
                ),
                Err(why) => ("What happened", why.as_str()),
            };
            let told = told.to_owned();
            self.set_result(title, &told);
        }
        self.task_ended(i32::from(came.is_err()));
    }

    // ---- what a task tells

    /// Something came from the task process with this number.
    pub fn task_told(&mut self, number: u64, told: Told) {
        let Some(job) = self.tasks.job.as_mut().filter(|job| job.number == number) else {
            // The waiting one has died. The next task starts a new one
            if self.tasks.spare.as_ref().is_some_and(|one| one.0 == number)
                && matches!(told, Told::Ended { .. })
            {
                self.tasks.spare = None;
            }
            return;
        };
        let counts = job.generation == self.tasks.generation;
        match told {
            Told::Event(e) => {
                job.alive = self.now;
                self.task_event(e, counts);
            }
            Told::Ended { code, reported } => {
                if !reported {
                    let pid = job.worker.as_ref().map_or(0, |one| one.pid());
                    // It broke down or was killed, whatever it was doing. Nobody else lets go of what it held
                    self.world.let_go();
                    runs::lost(pid, code, !counts);
                    let (status, summary) = if counts {
                        (
                            "failed",
                            "The task ended before it reported a result. Check the window before trying again.",
                        )
                    } else {
                        ("stopped", "Stopped.")
                    };
                    let e = json!({"ev": "result", "status": status, "reason": "host_exit", "summary": summary});
                    self.task_event(e, counts);
                }
                self.task_ended(code);
            }
        }
    }

    fn task_event(&mut self, e: Value, counts: bool) {
        let kind = text(&e, "ev").to_owned();
        if !counts {
            if kind == "confirm" {
                self.send_task(json!({"cmd": "confirm", "id": e["id"], "ok": false}));
            }
            return;
        }
        self.log_event(&e);
        let (now, told) = (self.now, text(&e, "text").to_owned());
        match &*kind {
            "target" => self.float.fly(&e, now),
            "ink" => self.float.ink(&e, now),
            "ring" => self.float.ring(&e, now),
            "confirm" => self.ask_confirm(&e),
            "ask" => self.advise(e),
            "progress" => self.progress(&e),
            "free" => self.only_watches(&e),
            "aside" => self.float.dodge(now),
            "told" => {
                self.caption(&told);
                if self.listener.active {
                    let told = self.named(&told);
                    self.speak_out(&told, 420);
                }
            }
            // It keeps something about the user from now on, and does not do that secretly
            "noted" => {
                let words = if told.size() > 60 {
                    "Noted".into()
                } else {
                    format!("Noted: {told}")
                };
                self.flash(&words, 3.5);
            }
            // The language of messages or answers, from now on: they have said so in their own words
            "style" => {
                let (key, value) = (text(&e, "key").to_owned(), text(&e, "value").to_owned());
                if ["types_in", "answers_in"].contains(&&*key)
                    && (value.is_empty() || styles::known(&value))
                {
                    if self.s.text(&key) != value {
                        self.update(&key, value.as_str());
                    }
                    let what = if key == "types_in" {
                        "Messages"
                    } else {
                        "Answers"
                    };
                    let how = if value.is_empty() {
                        "as you speak".into()
                    } else {
                        styles::name(&value)
                    };
                    self.flash(&format!("{what} from now on: {how}"), 5.0);
                }
            }
            "heeded" => self.heeded(e["ok"] == true),
            "secret" => self.private_written(&e),
            "log" => {
                let msg = text(&e, "msg").to_owned();
                self.keep_message(&msg);
                self.tasks.escaped |= msg.starts_with("Esc twice");
                self.tasks.taken |= msg.starts_with("you took over");
            }
            "result" => self.task_result(e),
            _ => {}
        }
    }

    fn task_result(&mut self, e: Value) {
        let is = |name: &str| e[name] == true;
        let seen = is("none") || is("more") || is("drawn");
        let (status, summary) = (
            text(&e, "status").to_owned(),
            text(&e, "summary").to_owned(),
        );
        let clarify = e["routed"] == "clarify";
        self.tasks.outcome = Some(e);
        if seen {
            return; // nothing was done, or it is to be seen on the screen itself
        }
        if status == "asked" {
            // A request to repeat unclear speech has no task to continue
            let last = self.tasks.last.clone();
            self.pending = (!clarify).then(|| (last, summary.clone(), self.now));
            self.set_result("Freefall asks", &summary);
        } else {
            let title = match &*status {
                "done" => "Done",
                "unverified" => "Not verified",
                "stopped" => "Stopped",
                "blocked" => "Blocked",
                _ => "What happened",
            };
            self.set_result(title, &summary);
        }
        self.render();
    }

    fn task_ended(&mut self, code: i32) {
        self.decide(false);
        self.tasks.job = None;
        self.calm("task");
        if self.plan.host {
            let outcome = self.tasks.outcome.take();
            self.finished(outcome);
            self.controls();
            return self.wait_for_words();
        }
        if self.tasks.result.is_none() {
            let (title, told) = if code == 0 {
                ("Finished", "Done.")
            } else {
                ("What happened", "That stopped before it was finished.")
            };
            self.set_result(title, told);
        }
        self.controls();
        if self.listener.active {
            self.tasks.shown = true; // the ear tells it
            self.question_told();
        }
        self.render();
        self.wait_for_words();
    }

    /// The task has asked something, and nobody listens: the field opens for the answer.
    fn wait_for_words(&mut self) {
        let asks = self.pending.is_some() || !self.plan.asked.is_empty();
        if asks && !self.listener.active && !self.closing && self.tasks.job.is_none() {
            self.tell_facts();
            self.float.open("Your answer", self.now);
        }
    }

    // ---- what came of it

    pub(crate) fn set_result(&mut self, title: &str, told: &str) {
        self.tasks.result = Some((title.to_owned(), told.to_owned()));
        self.tasks.results += 1;
        self.tasks.shown = false;
    }

    /// What came of the last thing.
    pub(crate) fn came_of_it(&self) -> Option<String> {
        self.tasks.result.as_ref().map(|one| one.1.clone())
    }

    pub(crate) fn no_result(&mut self) {
        (self.tasks.result, self.tasks.shown) = (None, true);
    }

    /// What came of it was shown in another way.
    pub(crate) fn result_shown(&mut self, title: &str, told: &str) {
        self.set_result(title, told);
        self.tasks.shown = true;
    }

    /// An answer that no plan has told yet is shown once.
    pub(crate) fn render(&mut self) {
        if !self.tasks.shown {
            self.tasks.shown = true;
            if let Some((title, told)) = self.tasks.result.clone()
                && title != "Freefall"
                && !self.plan.host
            {
                self.caption(&told);
            }
        }
        self.arrange();
    }

    /// Something has begun or ended: what stands below the blossom may have to change, and how the pointer of the agent looks.
    pub(crate) fn controls(&mut self) {
        self.arrange();
        let state = if self.pending.is_some() || self.tasks.confirmation.is_some() {
            State::Waiting
        } else if self.tasks.job.is_some() || self.plan.busy() {
            State::Working
        } else {
            State::Idle
        };
        self.float.state(state, self.now);
    }

    // ---- questions that a yes or a no answers

    /// The task asks for a yes. Silence is never one.
    fn ask_confirm(&mut self, e: &Value) {
        self.decide(false);
        let summary = text(e, "summary").to_owned();
        self.tasks.confirmation = Some(Confirmation {
            id: e["id"].clone(),
            act: act(&summary).to_owned(),
            summary,
            armed: self.now + ARMED,
            deadline: self.now + PATIENCE,
            again: false,
        });
        self.every("confirm", 0.5, Desk::confirm_waits);
        self.ask_aloud();
        self.controls();
    }

    /// What is to be confirmed, in full. The answer is no part of the question: it would be taken for an echo.
    pub(crate) fn ask_aloud(&mut self) {
        let Some(asked) = &self.tasks.confirmation else {
            return;
        };
        let what = if asked.summary.is_empty() {
            "I need your permission"
        } else {
            &asked.summary
        };
        let what = what.bare().rstrip(".?!").to_owned();
        let told = self.voice.last.clone();
        self.tell(&format!("{what}. Shall I?"), 400);
        if self.listener.asleep && self.voice.last != told {
            let more = format!("{what}. Shall I? Please begin your answer with my name.");
            let more = self.named(&more);
            self.speak_out(&more, 400);
        }
        let how = if self.listener.active {
            "Say “yes” or “no”."
        } else {
            "Shall I?"
        };
        self.tasks.asking = format!("{what}. {how}");
        let asking = self.tasks.asking.clone();
        self.caption(&asking);
    }

    fn confirm_waits(&mut self) {
        let Some(asked) = &mut self.tasks.confirmation else {
            return self.calm("confirm");
        };
        let left = asked.deadline - self.now;
        if left <= 0.0 {
            self.decide(false);
        } else if self.listener.active && left < 240.0 && !asked.again {
            asked.again = true;
            self.ask_aloud();
        }
    }

    pub(crate) fn decide(&mut self, ok: bool) {
        let Some(asked) = self.tasks.confirmation.take() else {
            return;
        };
        self.calm("confirm");
        let valid = asked.armed <= self.now && self.now < asked.deadline;
        let ok = ok && valid && self.tasks.job.is_some();
        self.send_task(json!({"cmd": "confirm", "id": asked.id, "ok": ok}));
        self.controls();
    }

    // ---- the end

    /// “Stop”, and whatever else ends a task by what was said.
    pub(crate) fn stop_by_voice(&mut self) {
        self.decide(false);
        self.pending = None;
        self.float.clear();
        self.stop_job();
        self.result_shown("Stopped", "Stopped.");
        self.controls();
    }

    /// The buttons and the menu.
    pub fn stop_task(&mut self) {
        self.end_modes();
        self.halt();
        self.hush_voice();
        self.float.hush(self.now);
        self.stop_by_voice();
    }

    fn stop_job(&mut self) {
        let Some(job) = &self.tasks.job else { return };
        let (number, asks) = (job.number, job.worker.is_none());
        self.tasks.generation += 1;
        self.send_task(json!({"cmd": "stop"}));
        if asks {
            // Nobody waits for that answer any more
            self.after(0.0, move |desk| {
                desk.question_over(number, Err("Stopped.".into()))
            });
        } else {
            self.after(STOPS, move |desk| desk.kill(number));
        }
        self.note("Stopping…", "warn", false); // they hear “Stopped.”, or what is done instead
    }

    /// A task that did not stop by itself is ended, whatever it is doing.
    fn kill(&mut self, number: u64) {
        let Some(job) = self.tasks.job.as_ref().filter(|job| job.number == number) else {
            return;
        };
        if let Some(worker) = job.worker.as_ref().filter(|one| one.is_alive()) {
            worker.kill();
            self.world.let_go();
        }
    }

    /// Stop everything now: the task, held keys and buttons, and every way of listening that is on.
    pub fn emergency_stop(&mut self) {
        self.tasks.generation += 1;
        self.float.wipe(self.now);
        self.end_modes();
        self.halt();
        self.hush_voice(); // the microphone stays on: the voice may be all that the user has
        if let Some(job) = &self.tasks.job {
            let (number, asks) = (job.number, job.worker.is_none());
            self.send_task(json!({"cmd": "stop"}));
            if asks {
                self.after(0.0, move |desk| {
                    desk.question_over(number, Err("Stopped.".into()))
                });
            } else {
                self.after(AT_ONCE, move |desk| desk.kill(number));
            }
        }
        self.world.let_go();
        self.pending = None;
        self.decide(false);
        self.note(
            "Emergency stop. Everything has ended, and no key or button is held down.",
            "err",
            true,
        );
        self.arrange();
    }

    /// The app ends, and everything that works for it.
    pub(crate) fn end_tasks(&mut self) {
        self.tasks.keep = false;
        if let Some((_, spare)) = self.tasks.spare.take() {
            spare.kill();
        }
        if self.tasks.job.is_some() {
            self.emergency_stop();
            // It gets no more time: with the desk its line is gone, and that is a stop as well
        }
    }
}
