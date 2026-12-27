//! The model on lines that stay open: one kind for reading long texts, and one for working in an app.

use serde_json::Value;
use std::{
    sync::{
        Arc, Mutex, MutexGuard, OnceLock, PoisonError,
        atomic::{AtomicBool, AtomicI64, Ordering::SeqCst},
        mpsc::{RecvTimeoutError, channel},
    },
    thread,
    time::{Duration, Instant},
};
pub use xenode_cloud::client::{Meters, Role};
use xenode_cloud::{
    Trouble,
    client::{Client, Question},
    exchange::Kept,
    foundry,
    providers::endpoint,
};
use xenode_lines::guides;
use xenode_mind::veil::Veil;
use xenode_py::Str;

/// Who thinks, and what the user has set about it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Set {
    pub provider: String,
    pub model: String,
    /// Another address than the usual one.
    pub custom: String,
    /// Questions go over a line that stays open, and the answer comes word by word.
    pub open_line: bool,
    /// The model may also answer with its own computer tool.
    pub computer_tool: bool,
    /// A cheaper model that reads long pages, on Azure. "": the same one does it.
    pub reader: String,
    /// Ask once more beside a slow answer, and take the first one.
    pub second_request: bool,
    /// Codex keeps the conversation.
    pub codex: bool,
    /// Where its program is, when that is not a usual place.
    pub codex_path: String,
    /// The model may write programs that run at the speed of the screen.
    pub quick: bool,
}

impl Default for Set {
    fn default() -> Set {
        Set {
            provider: String::new(),
            model: String::new(),
            custom: String::new(),
            open_line: true,
            computer_tool: true,
            reader: String::new(),
            second_request: false,
            codex: true,
            codex_path: String::new(),
            quick: false,
        }
    }
}

/// What a question is for.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Use {
    #[default]
    Act,
    Read,
}

/// One question, with all that belongs to it.
#[derive(Clone, Debug, Default)]
pub struct Ask {
    pub guide: String,
    pub text: String,
    pub purpose: Use,
    pub jpeg: Option<Arc<Vec<u8>>>,
    /// How long it may think. "": as usual for this purpose.
    pub effort: String,
    /// It sees the screen and acts on it, so it may use its own computer tool as well.
    pub hands: bool,
    /// What was said before in this conversation.
    pub history: Vec<(Role, String)>,
}

/// Is told the answer so far.
pub type Part = Arc<dyn Fn(&str) + Send + Sync>;
pub type Answer = Result<(String, Meters), Trouble>;

/// Seconds after which a slow answer is asked for once more, by how long it may think, with the setting for it.
const LATE: [(&str, f64); 5] = [
    ("none", 2.5),
    ("low", 4.0),
    ("medium", 9.0),
    ("brief", 7.0),
    ("high", 18.0),
];
/// Without that setting: only when not one word has come by then. That is hardly ever.
const HANGS: [(&str, f64); 5] = [
    ("none", 6.0),
    ("low", 9.0),
    ("medium", 16.0),
    ("brief", 10.0),
    ("high", 28.0),
];
/// Seconds in which the model for reading is left alone after a failure.
const ALONE: Duration = Duration::from_secs(600);

#[derive(Default)]
pub struct Model {
    set: Mutex<Set>,
    lines: Mutex<Vec<(Use, Arc<Kept>)>>,
    /// Requests that are not in the usage yet. Also those that failed cost something.
    sent: AtomicI64,
    unread: Mutex<Option<Instant>>,
    /// This deployment does not know the computer tool.
    plain: AtomicBool,
    veil: Mutex<Veil>,
}

fn lock<T>(what: &Mutex<T>) -> MutexGuard<'_, T> {
    what.lock().unwrap_or_else(PoisonError::into_inner)
}

impl Model {
    pub fn new(set: Set) -> Arc<Model> {
        Arc::new(Model {
            set: Mutex::new(set),
            ..Model::default()
        })
    }

    pub fn set(&self) -> Set {
        lock(&self.set).clone()
    }

    /// The user has changed something.
    pub fn choose(&self, set: Set) {
        *lock(&self.set) = set;
    }

    /// What the user has read out for a field goes to nobody, wherever it stands by now.
    pub fn hide(&self, veil: &Veil) {
        lock(&self.veil).clone_from(veil);
    }

    /// Whether these questions go over a line for texts.
    fn wired(&self, set: &Set, purpose: Use) -> bool {
        purpose == Use::Act && ["foundry", "openai"].contains(&&*set.provider) && set.open_line
    }

    /// Whether the model gets its own computer tool beside the lines.
    fn tool(&self, set: &Set, hands: bool) -> bool {
        hands
            && !self.plain.load(SeqCst)
            && ["foundry", "openai"].contains(&&*set.provider)
            && set.computer_tool
    }

    /// A connection that waits for no other answer. One that is just being opened will do.
    fn line(&self, set: &Set, purpose: Use) -> Arc<Kept> {
        let words = self.wired(set, purpose);
        let mut lines = lock(&self.lines);
        let free = lines
            .iter()
            .find(|(kind, line)| *kind == purpose && line.has_words() == words && line.is_free());
        if let Some((_, line)) = free {
            return line.clone();
        }
        let line = Arc::new(Kept::new(words));
        lines.push((purpose, line.clone()));
        line
    }

    /// Connect while the user is still talking.
    pub fn warm(self: &Arc<Self>, purpose: Use) {
        let model = self.clone();
        _ = thread::Builder::new()
            .name("warm".into())
            .spawn(move || model.connect(purpose));
    }

    fn connect(&self, purpose: Use) {
        let set = self.set();
        let line = self.line(&set, purpose);
        // Whatever goes wrong here, the question itself will report it
        let Ok(base) = endpoint(&set.provider, &set.custom) else {
            return;
        };
        if set.provider != "foundry" {
            return line.open(&base, None);
        }
        let Ok(token) = foundry::token(false) else {
            return;
        };
        let headers = vec![("Authorization".to_owned(), format!("Bearer {token}"))];
        line.open(&base, line.has_words().then_some(&headers));
        foundry::renew();
    }

    /// To be called now and then: lines that nobody has used for a while are closed.
    pub fn tidy(&self) {
        let lines: Vec<Arc<Kept>> = lock(&self.lines).iter().map(|one| one.1.clone()).collect();
        for line in lines {
            line.tidy();
        }
    }

    /// The app ends.
    pub fn close(&self) {
        for (_, line) in lock(&self.lines).drain(..) {
            line.cut();
        }
    }

    /// A long page is read by somebody who sees nothing else. A cheaper model does that as well as the big one: 38 of 38 right for a tenth of
    /// the price.
    pub fn read(self: &Arc<Self>, guide: &str, text: &str, effort: &str) -> Answer {
        let set = self.set();
        let ask = Ask {
            guide: guide.into(),
            text: text.into(),
            purpose: Use::Read,
            effort: effort.into(),
            ..Ask::default()
        };
        let alone = lock(&self.unread).is_some_and(|until| Instant::now() < until);
        if !set.reader.is_empty() && set.provider == "foundry" && set.reader != set.model && !alone
        {
            match self.question(&ask, effort, &set.reader, None) {
                Ok(answer) => return Ok(self.counted(answer)),
                Err(trouble) if ["network", "dns"].contains(&trouble.code) => return Err(trouble),
                // The usual one does it for a while
                Err(_) => *lock(&self.unread) = Some(Instant::now() + ALONE),
            }
        }
        self.ask(&ask, None)
    }

    /// One question to the model, asked once more when that can help.
    pub fn ask(self: &Arc<Self>, ask: &Ask, part: Option<Part>) -> Answer {
        let mut effort = ask.effort.clone();
        let trouble = match self.question(ask, &effort, "", part.clone()) {
            Ok(answer) => return Ok(self.counted(answer)),
            Err(trouble) => trouble,
        };
        let set = self.set();
        let http = trouble.http.unwrap_or(0);
        if [400, 404].contains(&http)
            && trouble.code != "provider_blocked"
            && self.tool(&set, ask.hands)
        {
            self.plain.store(true, SeqCst); // it goes on without that tool, until the app is started again
        } else if http == 401 && set.provider == "foundry" {
            foundry::forget();
        } else if trouble.code == "empty_answer" {
            effort = "low".into(); // it thought until its space was used up
        } else if ["overloaded", "rate_limit"].contains(&trouble.code) || http >= 500 {
            let wait = trouble.retry.filter(|wait| *wait > 0).unwrap_or(1);
            if wait > 20 {
                return Err(trouble);
            }
            thread::sleep(Duration::from_secs(wait));
        } else {
            return Err(trouble);
        }
        let answer = self.question(ask, &effort, "", part)?;
        Ok(self.counted(answer))
    }

    fn counted(&self, (text, mut meters): (String, Meters)) -> (String, Meters) {
        meters.insert("requests".into(), self.sent.swap(0, SeqCst).into());
        (text, meters)
    }

    /// `model`: another one than usual.
    fn question(
        self: &Arc<Self>,
        ask: &Ask,
        effort: &str,
        model: &str,
        part: Option<Part>,
    ) -> Answer {
        let set = self.set();
        let (computer, wired) = (self.tool(&set, ask.hands), self.wired(&set, ask.purpose));
        let mut whole = ask.clone();
        let veil = lock(&self.veil).clone();
        if !veil.is_empty() {
            whole.text = veil.cover(&whole.text);
            for (_, said) in &mut whole.history {
                *said = veil.cover(said);
            }
        }
        if computer {
            whole.guide += guides::TOOL;
        }
        // In long lists of controls a little thought is worth its 0.3 s: 43 of 45 answers right instead of 39
        whole.effort = match (effort, ask.purpose) {
            ("", Use::Act) => "low",
            ("", Use::Read) => "none",
            (effort, _) => effort,
        }
        .to_owned();
        let model = if model.is_empty() { &set.model } else { model }.to_owned();
        let table = if set.second_request { LATE } else { HANGS };
        let usual = table.iter().find(|one| one.0 == whole.effort);
        let mut late = usual.map_or(9.0, |one| one.1)
            + whole.text.size() as f64 / 8000.0
            + f64::from(u8::from(whole.jpeg.is_some()));
        if set.custom.starts_with("http:") {
            // A model at home takes its time, and a second question beside the first would only slow it down
            late = 3600.0;
        }
        let whole = Arc::new(whole);
        // The line that began to answer. What it says counts
        let first: Arc<OnceLock<usize>> = Arc::default();
        let (tell, answers) = channel::<(usize, Answer)>();
        // One request for one question: a second one beside a slow first one is billed as well. It goes out when the first one hangs, or earlier
        // with the setting
        let (mut asked, mut waiting, mut spare) = (0, 0, None);
        loop {
            if asked == 0 || asked < 2 && first.get().is_none() {
                self.sent.fetch_add(1, SeqCst);
                let line = self.line(&set, ask.purpose);
                line.taken.store(true, SeqCst);
                let (number, tell) = (asked, tell.clone());
                let (set, model, whole) = (set.clone(), model.clone(), whole.clone());
                let (first, part) = (first.clone(), part.clone());
                let started = thread::Builder::new()
                    .name("question".into())
                    .spawn(move || {
                        let mut hear = |said: &str| {
                            let one = *first.get_or_init(|| number);
                            if let Some(part) = &part
                                && !said.is_empty()
                                && one == number
                            {
                                part(said);
                            }
                        };
                        let answer =
                            Client::new(&set.provider, &set.custom, &*line).and_then(|client| {
                                client.generate(
                                    &Question {
                                        model: &model,
                                        instruction: &whole.guide,
                                        text: &whole.text,
                                        jpeg: whole.jpeg.as_ref().map(|jpeg| jpeg.as_slice()),
                                        effort: &whole.effort,
                                        computer,
                                        respond: !computer && wired,
                                        history: &whole.history,
                                    },
                                    &mut hear,
                                )
                            });
                        line.taken.store(false, SeqCst);
                        _ = tell.send((number, answer));
                    });
                if started.is_err() {
                    return Err(Trouble::new(
                        "This PC is too busy at the moment.",
                        "network",
                    ));
                }
                (asked, waiting) = (asked + 1, waiting + 1);
            }
            let got = if asked < 2 && first.get().is_none() {
                answers.recv_timeout(Duration::from_secs_f64(late))
            } else {
                answers.recv().map_err(|_| RecvTimeoutError::Disconnected)
            };
            let Ok((number, answer)) = got else { continue };
            waiting -= 1;
            match answer {
                // The other one is being written already, and the task got ready for it
                Ok(answer) if first.get().is_some_and(|one| *one != number) && waiting > 0 => {
                    spare = Some(answer);
                }
                Ok(answer) => return Ok(answer),
                Err(trouble) if waiting == 0 => return spare.ok_or(trouble),
                Err(_) => {}
            }
        }
    }
}

/// How often the model used its own tool in this answer.
pub fn tool_calls(meters: &Meters) -> i64 {
    meters
        .get("tool_calls")
        .and_then(Value::as_i64)
        .unwrap_or(0)
}
