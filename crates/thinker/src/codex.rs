//! Codex is the agent. Its app server (open source, Apache 2.0) keeps the conversation and runs the loop: it asks the model, calls our tool with
//! what the model wants done, gives the result back, and goes on until it is over. The app is what it works with: the eyes, the hands and all
//! their checks.
//!
//! ```text
//! the user's words ---> Agent::ask ---> turn/start ------> Codex ---> Bridge ---> the model that the user has chosen
//! the task process <--- the lines <---- item/tool/call <-- Codex <--- its answer
//! what they did, and the new screen -> the next Agent::ask, as the result of that call -> Codex ---> ...
//! ```
//!
//! Codex knows no other server than the bridge, so it needs no key and sends nothing anywhere by itself, and every provider that the app knows
//! works with it. The bridge also translates: the model writes the short lines of `xenode-lines` (“click Save #5”), and Codex gets proper calls
//! of a tool. A call written out by the model takes a quarter of a second longer each time, and is no better.
//!
//! Nothing of a conversation is written to the disk. When Codex is missing or does not answer, the model is asked directly.

use crate::{
    bridge::{Bridge, token},
    model::{Answer, Ask, Meters, Model, Part, Role, Set, Use},
    server::{Server, find},
};
use base64::{Engine, engine::general_purpose::STANDARD};
use serde_json::{Value, json};
use std::{
    collections::BTreeMap,
    fs,
    path::{Path, PathBuf},
    sync::{
        Arc, Condvar, Mutex, MutexGuard, PoisonError, Weak,
        atomic::{AtomicBool, Ordering::SeqCst},
    },
    thread,
    time::{Duration, Instant},
};
use xenode_cloud::Trouble;
use xenode_lines::guides;
use xenode_py::{Str, re};

/// What begins like this is over once there is a newer one.
pub const SCREEN: &str = "Screen:\n";
/// So is this: the time, and what is remembered about the user.
pub const AROUND: &str = "Good to know:\n";
/// Tokens of a conversation, without the guide. Then a new one begins: a long one is slow and costs more.
const LONG: usize = 14000;
/// And after so long without a word.
const IDLE: Duration = Duration::from_secs(20 * 60);
/// Seconds that somebody waits for lines.
const WAIT: f64 = 100.0;
/// Seconds in which it is left alone after a failure.
const ALONE: Duration = Duration::from_secs(60);
/// Letters of one message to the model.
pub const MOST: isize = 40000;
/// The name that the model has in the settings of Codex.
const NAME: &str = crate::server::BRIDGE;

/// Codex does not work here. The model is asked directly.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Lost(pub String);

fn tools(skills: bool) -> Value {
    let text = |what: &str| json!({"type": "string", "description": what});
    let mut all = vec![json!({
        "type": "function",
        "name": "pc",
        "description": "Works on the user's PC: carries out your lines, one after the other, and gives back what they did and the new screen.",
        "inputSchema": {
            "type": "object",
            "properties": {"lines": text("Lines from the list in your instructions, one below the other")},
            "required": ["lines"],
            "additionalProperties": false,
        },
    })];
    if skills {
        all.push(json!({
            "type": "function",
            "name": "skill",
            "description": "Gives you the instructions of a skill, to read before you begin with such a task.",
            "inputSchema": {
                "type": "object", "properties": {"name": {"type": "string"}}, "required": ["name"], "additionalProperties": false,
            },
        }));
    }
    all.into()
}

/// What each skill is for, and its file, by its name. Each is a folder with a file SKILL.md, as Codex and others have them.
pub fn skills(folders: &[PathBuf]) -> BTreeMap<String, (String, PathBuf)> {
    let mut files: Vec<PathBuf> = folders
        .iter()
        .flat_map(|folder| fs::read_dir(folder).into_iter().flatten().flatten())
        .map(|one| one.path().join("SKILL.md"))
        .filter(|file| file.is_file())
        .collect();
    files.sort();
    files.truncate(60);
    let mut found = BTreeMap::new();
    for file in files {
        let Ok(text) = xenode_home::text(&file) else {
            continue;
        };
        let folder = file.parent().and_then(Path::file_name);
        let folder = folder.map_or(String::new(), |name| name.to_string_lossy().into_owned());
        let (mut name, mut what) = (folder, String::new());
        if let Some(head) = re!(r"\s*---\s*\n(.*?)\n---", "s").matches(&text) {
            let line = re!(r#"(?m)^(name|description)\s*:\s*["']?(.+?)["']?\s*$"#);
            for told in line.iter(head.g(1)) {
                if &told[1] == "name" {
                    name = told[2].to_owned();
                } else {
                    what = told[2].to_owned();
                }
            }
        }
        found.insert(
            name.head(60).to_owned(),
            (what.squash().head(300).to_owned(), file),
        );
    }
    found
}

fn text(value: &Value) -> &str {
    value.as_str().unwrap_or("")
}

/// The texts in one entry of the conversation.
fn parts_of(item: &Value) -> Vec<&str> {
    let output = item["type"] == "function_call_output";
    match &item[if output { "output" } else { "content" }] {
        Value::String(one) => vec![one],
        parts => parts
            .as_array()
            .into_iter()
            .flatten()
            .filter(|part| part["type"] == "input_text" || part["type"] == "output_text")
            .map(|part| text(&part["text"]))
            .collect(),
    }
}

/// What Codex keeps, as the model gets it: in turn what the user and the model have said. The calls are lines again. Of the screens, and of what
/// is good to know, only the newest is left, and it stands at the end: the older ones cost time and money, and their numbers no longer count.
/// What stands before the end never changes any more, so it is stored once and read again with every question.
pub fn conversation(items: &[Value]) -> Vec<(Role, String)> {
    let mut out: Vec<(Role, String)> = vec![];
    let (mut around, mut screen) = ("", "");
    for item in items {
        let (kind, role) = (text(&item["type"]), text(&item["role"]));
        let (who, said) = if kind == "function_call" {
            let given: Value =
                serde_json::from_str(text(&item["arguments"])).unwrap_or(Value::Null);
            let said = if item["name"] == "pc" {
                text(&given["lines"]).to_owned()
            } else {
                format!("skill: {}", text(&given["name"]))
            };
            (Role::Assistant, said)
        } else if kind == "function_call_output" || kind == "message" && role == "user" {
            let mut texts = vec![];
            for one in parts_of(item) {
                if one.starts_with(AROUND) {
                    around = one;
                } else if one.starts_with(SCREEN) {
                    screen = one;
                } else {
                    texts.push(one);
                }
            }
            let said = texts.join("\n");
            let said = if said.starts_with("<turn_aborted>") {
                "(The user broke in here. What was not reported as done was not done.)".into()
            } else {
                said
            };
            (Role::User, said)
        } else {
            continue; // the guide goes extra, and the last words of a task stand in its lines already
        };
        put(&mut out, who, &said);
    }
    let now: Vec<&str> = [around, screen]
        .into_iter()
        .filter(|one| !one.is_empty())
        .collect();
    put(&mut out, Role::User, &now.join("\n"));
    out
}

/// One more text. What the same one says goes on in the same place.
fn put(out: &mut Vec<(Role, String)>, who: Role, said: &str) {
    if said.is_empty() {
        return;
    }
    match out.last_mut() {
        Some(last) if last.0 == who => {
            last.1.push('\n');
            last.1 += said;
        }
        _ => out.push((who, said.to_owned())),
    }
}

/// The question that is being asked.
struct Now {
    text: String,
    parts: Value,
    jpeg: Option<Arc<Vec<u8>>>,
    part: Option<Part>,
    effort: String,
    /// The user has spoken into it. Nobody waits for its answer any more.
    over: AtomicBool,
    /// What was used for it, and why there is no answer.
    came: Mutex<(Meters, Option<Trouble>)>,
}

/// The way to an app server. In tests somebody else pretends to be one.
pub trait App: Send + Sync {
    fn call(&self, method: &str, seconds: f64, params: Value) -> Result<Value, Lost>;
    fn send(&self, message: Value) -> Result<(), Lost>;
    fn gone(&self) -> bool;
    fn close(&self);
}

impl App for Server {
    fn call(&self, method: &str, seconds: f64, params: Value) -> Result<Value, Lost> {
        Server::call(self, method, seconds, params)
    }

    fn send(&self, message: Value) -> Result<(), Lost> {
        Server::send(self, message)
    }

    fn gone(&self) -> bool {
        self.gone.load(SeqCst)
    }

    fn close(&self) {
        Server::close(self);
    }
}

/// For whom a conversation was made. With another one a new one begins.
type Wear = (String, String, String);

#[derive(Default)]
struct State {
    /// The conversation, and what is going on in it.
    thread: Option<String>,
    turn: Option<String>,
    /// A call that waits for its result: its number, and the lines.
    call: Option<(Value, String)>,
    /// The last turn that ended.
    done: Option<Value>,
    /// The last message that was no call.
    said: String,
    now: Option<Arc<Now>>,
    /// The last words of a turn that is over. The model is not asked for them.
    closing: Option<String>,
    size: usize,
    used: Option<Instant>,
    wear: Option<Wear>,
    broken: Option<Instant>,
}

/// Makes an app server. Tests have their own.
pub type Start = Box<dyn Fn(&Arc<Agent>) -> Result<Arc<dyn App>, Lost> + Send + Sync>;

/// One conversation with the model, over many tasks. `ask` gives lines to carry out, as the model does when it is asked directly.
pub struct Agent {
    model: Arc<Model>,
    state: Mutex<State>,
    changed: Condvar,
    /// One question at a time gets through to Codex.
    turns: Mutex<()>,
    server: Mutex<Option<Arc<dyn App>>>,
    bridge: Mutex<Option<Bridge>>,
    start: Start,
    /// Where skills are.
    folders: Vec<PathBuf>,
    log: Box<dyn Fn(&str) + Send + Sync>,
}

fn lock<T: ?Sized>(what: &Mutex<T>) -> MutexGuard<'_, T> {
    what.lock().unwrap_or_else(PoisonError::into_inner)
}

/// Its real app server. `home`: the folder that belongs to it.
pub fn started(home: PathBuf) -> Start {
    Box::new(move |agent| {
        let program =
            find(&agent.model.set().codex_path).ok_or(Lost("it is not on this PC".into()))?;
        let mut bridge = lock(&agent.bridge);
        if bridge.is_none() {
            let me = Arc::downgrade(agent);
            let think = move |body: &Value| match Weak::upgrade(&me) {
                Some(agent) => agent.think(body).map_err(|trouble| trouble.text),
                None => Err("no answer".into()),
            };
            let made = Bridge::new(Arc::new(think));
            *bridge = Some(made.map_err(|_| Lost("there is no way to the bridge".into()))?);
        }
        let Some(bridge) = &*bridge else {
            return Err(Lost("there is no way to the bridge".into()));
        };
        let me = Arc::downgrade(agent);
        let heard = move |message: Option<&Value>| {
            if let Some(agent) = Weak::upgrade(&me) {
                agent.heard(message);
            }
        };
        let server = Server::start(&program, &home, bridge.port, &bridge.word, Arc::new(heard))?;
        Ok(Arc::new(server) as Arc<dyn App>)
    })
}

impl Agent {
    /// `folders`: where skills are. `log`: what the user may read about it.
    pub fn new(
        model: Arc<Model>,
        start: Start,
        folders: Vec<PathBuf>,
        log: impl Fn(&str) + Send + Sync + 'static,
    ) -> Arc<Agent> {
        Arc::new(Agent {
            model,
            state: Mutex::default(),
            changed: Condvar::new(),
            turns: Mutex::default(),
            server: Mutex::default(),
            bridge: Mutex::default(),
            start,
            folders,
            log: Box::new(log),
        })
    }

    fn state(&self) -> MutexGuard<'_, State> {
        lock(&self.state)
    }

    fn server(&self) -> Option<Arc<dyn App>> {
        lock(&self.server).clone()
    }

    fn app(&self) -> Result<Arc<dyn App>, Lost> {
        self.server().ok_or_else(|| Lost("it has ended".into()))
    }

    fn gone(&self) -> bool {
        self.server().is_none_or(|server| server.gone())
    }

    /// Wait until something is so. Gives the state, and whether it is.
    fn until(&self, seconds: f64, is_so: impl Fn(&State) -> bool) -> (MutexGuard<'_, State>, bool) {
        let end = Instant::now() + Duration::from_secs_f64(seconds);
        let mut state = self.state();
        loop {
            if is_so(&state) {
                return (state, true);
            }
            let left = end.saturating_duration_since(Instant::now());
            if left.is_zero() {
                return (state, false);
            }
            // Some of what is waited for changes without a word, so it looks now and then
            let left = left.min(Duration::from_millis(250));
            let waited = self.changed.wait_timeout(state, left);
            state = waited.unwrap_or_else(PoisonError::into_inner).0;
        }
    }

    // ---- whether it can, and getting ready

    /// Whether Codex is the agent right now.
    pub fn able(&self) -> bool {
        let set = self.model.set();
        set.codex
            && self
                .state()
                .broken
                .is_none_or(|until| Instant::now() > until)
            && xenode_cloud::providers::provider(&set.provider).is_some()
            && find(&set.codex_path).is_some()
    }

    /// Start it ahead of time, in the background.
    pub fn warm(self: &Arc<Self>) {
        let agent = self.clone();
        let work = move || {
            if agent.able() {
                let _turn = lock(&agent.turns);
                _ = agent.ready(); // the question itself will notice
            }
        };
        _ = thread::Builder::new().name("codex".into()).spawn(work);
    }

    /// A server that runs, and a conversation in it.
    fn ready(self: &Arc<Self>) -> Result<Arc<dyn App>, Lost> {
        if self.gone() {
            {
                let mut state = self.state();
                (state.thread, state.turn, state.call) = (None, None, None);
                (state.done, state.closing) = (None, None);
            }
            *lock(&self.server) = None;
            let server = (self.start)(self)?;
            *lock(&self.server) = Some(server);
        }
        let app = self.app()?;
        let (set, known) = (self.model.set(), skills(&self.folders));
        let wear = (set.provider.clone(), set.model.clone(), guide(&set, &known));
        let old = {
            let mut state = self.state();
            let worn = state.wear.as_ref() != Some(&wear)
                || state.size > LONG
                || state.used.is_some_and(|used| used.elapsed() > IDLE);
            if state.turn.is_none() && worn {
                state.thread.take()
            } else {
                None
            }
        };
        if let Some(old) = old {
            _ = app.call("thread/unsubscribe", 3.0, json!({"threadId": old}));
        }
        if self.state().thread.is_none() {
            {
                let mut state = self.state();
                (state.wear, state.size) = (Some(wear.clone()), 0);
                state.used = Some(Instant::now());
            }
            let begun = app.call(
                "thread/start",
                15.0,
                json!({
                    "model": NAME,
                    "modelProvider": NAME,
                    "baseInstructions": wear.2,
                    "dynamicTools": tools(!known.is_empty()),
                    "cwd": xenode_home::folder().join("codex"),
                    "approvalPolicy": "never",
                    "sandbox": "read-only",
                    "ephemeral": true,
                    "environments": [],
                }),
            )?;
            let id = begun["thread"]["id"].as_str();
            let id = id.ok_or_else(|| Lost("thread/start: no conversation".into()))?;
            self.state().thread = Some(id.to_owned());
        }
        Ok(app)
    }

    pub fn close(&self) {
        if let Some(server) = lock(&self.server).take() {
            server.close();
        }
        *lock(&self.bridge) = None;
    }

    // ---- what Codex says

    pub fn heard(self: &Arc<Self>, message: Option<&Value>) {
        let Some(message) = message else {
            drop(self.state());
            return self.changed.notify_all(); // it has ended
        };
        let (method, told) = (text(&message["method"]), &message["params"]);
        let (number, item) = (message["id"].clone(), &told["item"]);
        let mut state = self.state();
        let ours = told["threadId"].as_str().is_some()
            && told["threadId"].as_str() == state.thread.as_deref();
        match method {
            "item/tool/call" if told["tool"] == "skill" => {
                let (agent, name) = (
                    self.clone(),
                    text(&told["arguments"]["name"]).bare().to_owned(),
                );
                thread::spawn(move || agent.read_skill(&number, &name));
            }
            "item/tool/call" => {
                if ours {
                    state.call = Some((number, text(&told["arguments"]["lines"]).to_owned()));
                }
            }
            // A permission or a form: nothing of that kind belongs here
            _ if !number.is_null() => {
                let agent = self.clone();
                thread::spawn(move || agent.refuse(&number));
            }
            "turn/started" if ours => {
                state.turn = told["turn"]["id"].as_str().map(str::to_owned);
            }
            "item/completed" if ours && item["type"] == "agentMessage" => {
                text(&item["text"]).clone_into(&mut state.said);
            }
            "turn/completed" if ours => {
                state.done = Some(told["turn"].clone());
                (state.turn, state.call) = (None, None);
            }
            _ => {}
        }
        drop(state);
        self.changed.notify_all();
    }

    fn refuse(&self, number: &Value) {
        if let Some(app) = self.server() {
            let no = json!({"code": -32601, "message": "not here"});
            _ = app.send(json!({"id": number, "error": no}));
        }
    }

    fn read_skill(&self, number: &Value, name: &str) {
        let found = skills(&self.folders);
        let file = found.get(name).map(|one| &one.1);
        let told = match file.map(|file| xenode_home::text(file)) {
            None => "There is no skill with this name.".to_owned(),
            Some(Ok(told)) => told.head(20000).to_owned(),
            Some(Err(_)) => return self.refuse(number),
        };
        if let Some(app) = self.server() {
            let parts = json!([{"type": "inputText", "text": told}]);
            let result = json!({"success": file.is_some(), "contentItems": parts});
            _ = app.send(json!({"id": number, "result": result}));
        }
    }

    // ---- one question

    /// The next lines of the model. `e`: the question of the task process, with its parts: what the user said, what the last lines did, the
    /// screen. `Err`: Codex does not work, and somebody else has to be asked.
    pub fn ask(
        self: &Arc<Self>,
        e: &Value,
        jpeg: Option<Arc<Vec<u8>>>,
        part: Option<Part>,
    ) -> Result<Answer, Lost> {
        let effort = match text(&e["effort"]) {
            "" => "none",
            effort => effort,
        };
        let now = Arc::new(Now {
            text: text(&e["text"]).into(),
            parts: e["parts"].clone(),
            jpeg,
            part,
            effort: effort.into(),
            over: AtomicBool::new(false),
            came: Mutex::default(),
        });
        if let Some(old) = self.state().now.replace(now.clone()) {
            old.over.store(true, SeqCst);
        }
        self.changed.notify_all();
        let answer = {
            let _turn = lock(&self.turns);
            if now.over.load(SeqCst) {
                Ok(Ok((String::new(), Meters::new())))
            } else {
                self.through(&now)
            }
        };
        let mut state = self.state();
        if state.now.as_ref().is_some_and(|one| Arc::ptr_eq(one, &now)) {
            state.now = None;
        }
        if let Err(Lost(why)) = &answer {
            state.broken = Some(Instant::now() + ALONE);
            drop(state);
            (self.log)(&format!(
                "Codex: {}. Freefall goes on with its own loop.",
                why.head(160)
            ));
            if let Some(server) = lock(&self.server).take() {
                server.close();
            }
        }
        answer
    }

    fn through(self: &Arc<Self>, now: &Now) -> Result<Answer, Lost> {
        let app = self.ready()?;
        self.hand(&*app, now)?;
        self.answer(now)
    }

    /// Hand it over: as the result of the call that waits, or as something new that the user says.
    fn hand(&self, app: &dyn App, now: &Now) -> Result<(), Lost> {
        let parts = &now.parts;
        let url = now
            .jpeg
            .as_ref()
            .map(|jpeg| format!("data:image/jpeg;base64,{}", STANDARD.encode(&**jpeg)));
        let shown = match text(&parts["screen"]) {
            "" => &now.text,
            shown => shown,
        };
        let screen = format!("{SCREEN}{shown}");
        let words: Vec<String> = parts["words"]
            .as_array()
            .into_iter()
            .flatten()
            .map(|one| format!("The user says: \"{}\"", text(one)))
            .collect();
        let (words, did) = (words.join("\n"), text(&parts["did"]));
        let (call, turn, thread, new) = {
            let mut state = self.state();
            state.said.clear();
            state.done = None;
            (
                state.call.clone(),
                state.turn.clone(),
                state.thread.clone(),
                state.used.is_none(),
            )
        };
        if let Some((number, _)) = call {
            if !words.is_empty() {
                // They speak while it works
                app.call(
                    "turn/steer",
                    15.0,
                    json!({"threadId": thread, "expectedTurnId": turn, "input": [{"type": "text", "text": words}]}),
                )?;
            }
            let came = match (did, words.is_empty()) {
                ("", false) => {
                    "These lines were not carried out, because the user said something first."
                }
                ("", true) => "Nothing new to tell.",
                (did, _) => did,
            };
            let mut items = vec![
                json!({"type": "inputText", "text": came}),
                json!({"type": "inputText", "text": screen}),
            ];
            items.extend(url.map(|url| json!({"type": "inputImage", "imageUrl": url})));
            self.state().call = None;
            return app
                .send(json!({"id": number, "result": {"success": true, "contentItems": items}}));
        }
        if turn.is_some() {
            self.interrupt(app)?;
        }
        let first = parts["first"] == true || new;
        let said = if first {
            text(&parts["said"])
        } else if words.is_empty() {
            "Go on."
        } else {
            &words
        };
        let mut told: Vec<&str> = [said, did]
            .into_iter()
            .filter(|one| !one.is_empty())
            .collect();
        if told.is_empty() {
            told.push(&now.text);
        }
        let mut input = vec![json!({"type": "text", "text": told.join("\n")})];
        let context = text(&parts["context"]);
        if first && !context.is_empty() {
            input.push(json!({"type": "text", "text": format!("{AROUND}{context}")}));
        }
        input.push(json!({"type": "text", "text": screen}));
        input.extend(url.map(|url| json!({"type": "image", "url": url})));
        app.call(
            "turn/start",
            15.0,
            json!({"threadId": thread, "effort": "none", "input": input}),
        )?;
        Ok(())
    }

    /// Wait until Codex wants lines carried out, or the turn is over.
    fn answer(&self, now: &Now) -> Result<Answer, Lost> {
        let failed = || lock(&now.came).1.is_some();
        let (mut state, came) = self.until(WAIT, |state| {
            now.over.load(SeqCst)
                || state.call.is_some()
                || state.done.is_some()
                || failed()
                || self.gone()
        });
        state.used = Some(Instant::now());
        let used = || lock(&now.came).0.clone();
        if now.over.load(SeqCst) {
            return Ok(Ok((String::new(), used())));
        }
        if failed() {
            drop(state);
            _ = self.until(3.0, |state| state.done.is_some() || self.gone());
            let trouble = lock(&now.came).1.take();
            return Ok(Err(
                trouble.unwrap_or_else(|| Trouble::new("no answer", "broken_off"))
            ));
        }
        if let Some((_, lines)) = &state.call {
            return Ok(Ok((lines.clone(), used())));
        }
        match &state.done {
            Some(done) if done["status"] == "completed" => {
                Ok(Ok((format!("done: {}", state.said.squash()), used())))
            }
            _ if !came => Err(Lost("it did not answer".into())),
            done => {
                let done = done.clone().unwrap_or(Value::Null);
                Err(Lost(format!(
                    "the turn is {}: {}",
                    text(&done["status"]),
                    text(&done["error"]["message"]).head(120)
                )))
            }
        }
    }

    fn interrupt(&self, app: &dyn App) -> Result<(), Lost> {
        let (turn, thread) = {
            let state = self.state();
            (state.turn.clone(), state.thread.clone())
        };
        if let (Some(turn), Some(thread)) = (turn, thread) {
            app.call(
                "turn/interrupt",
                5.0,
                json!({"threadId": thread, "turnId": turn}),
            )?;
            let (mut state, _) = self.until(5.0, |state| state.turn.is_none() || app.gone());
            state.done = None;
        }
        Ok(())
    }

    /// Codex wants an answer of the model: its parts, and what it used.
    pub fn think(self: &Arc<Self>, body: &Value) -> Result<(Vec<Value>, Meters), Trouble> {
        let (now, last, guide) = {
            let mut state = self.state();
            let guide = state
                .wear
                .as_ref()
                .map_or(String::new(), |wear| wear.2.clone());
            (state.now.clone(), state.closing.take(), guide)
        };
        if let Some(last) = last {
            // The task is over, and everybody knows how it ended
            return Ok((vec![message(&last)], Meters::new()));
        }
        let Some(now) = now else {
            return Err(Trouble::new("Nobody asks.", "broken_off"));
        };
        if now.parts["first"] == true {
            // A second line to the model, for the case that the user speaks into this question
            let model = self.model.clone();
            thread::spawn(move || {
                thread::sleep(Duration::from_millis(200));
                model.warm(Use::Act);
            });
        }
        let items: Vec<Value> = body["input"].as_array().cloned().unwrap_or_default();
        let mut talk = conversation(&items);
        let answer = match talk.pop() {
            None => Err(Trouble::new("no answer", "broken_off")),
            Some((_, last)) => {
                let size = talk.iter().map(|(_, said)| said.size()).sum::<usize>() / 4;
                let ask = Ask {
                    guide,
                    text: last.head(MOST).to_owned(),
                    purpose: Use::Act,
                    jpeg: now.jpeg.clone(),
                    effort: now.effort.clone(),
                    hands: true,
                    history: talk,
                };
                let answer = self.model.ask(&ask, now.part.clone());
                if answer.is_ok() {
                    self.state().size = size;
                }
                answer
            }
        };
        match answer {
            Ok((said, used)) => {
                lock(&now.came).0.clone_from(&used);
                Ok((vec![call(&said)], used))
            }
            Err(trouble) => {
                lock(&now.came).1 = Some(trouble.clone());
                drop(self.state());
                self.changed.notify_all();
                Err(trouble)
            }
        }
    }

    /// The task has ended. The conversation learns how, without another question to the model.
    pub fn over(self: &Arc<Self>, outcome: &Value) {
        {
            let state = self.state();
            if state.call.is_none() && state.turn.is_none() {
                return;
            }
        }
        let Some(app) = self.server() else { return };
        let (agent, outcome) = (self.clone(), outcome.clone());
        let work = move || {
            let _turn = lock(&agent.turns);
            _ = agent.ends(&*app, &outcome);
            agent.state().closing = None;
        };
        _ = thread::Builder::new().name("codex".into()).spawn(work);
    }

    fn ends(&self, app: &dyn App, outcome: &Value) -> Result<(), Lost> {
        let call = self.state().call.clone();
        let status = text(&outcome["status"]);
        let Some((number, _)) = call.filter(|_| status != "stopped") else {
            return self.interrupt(app);
        };
        let told = text(&outcome["summary"]);
        let did: Vec<String> = outcome["last"]
            .as_array()
            .into_iter()
            .flatten()
            .map(|line| format!("- {}", text(line)))
            .collect();
        let how = match status {
            "done" => "The user has read your answer.".to_owned(),
            "asked" => "The user has read your question. What they say next answers it, or is something new.".into(),
            _ => format!("It ended there. The user was told: {}", told.head(300)),
        };
        let closing = if ["done", "asked"].contains(&status) {
            told
        } else {
            "I could not finish that."
        };
        {
            let mut state = self.state();
            state.closing = Some(closing.to_owned());
            (state.call, state.done) = (None, None);
        }
        let how = did.into_iter().chain([how]).collect::<Vec<_>>().join("\n");
        let items = json!([{"type": "inputText", "text": how}]);
        app.send(json!({"id": number, "result": {"success": true, "contentItems": items}}))?;
        _ = self.until(5.0, |state| state.done.is_some() || app.gone());
        Ok(())
    }

    /// For tests: nothing of the last task is going on any more.
    #[doc(hidden)]
    pub fn rests(&self, seconds: f64) -> bool {
        self.until(seconds, |state| state.turn.is_none()).1
    }
}

/// What the model is told at the beginning, with the skills that there are.
fn guide(set: &Set, known: &BTreeMap<String, (String, PathBuf)>) -> String {
    let guide = if set.quick {
        guides::TALK_QUICK
    } else {
        guides::TALK
    };
    if known.is_empty() {
        return guide.to_owned();
    }
    let all: Vec<String> = known
        .iter()
        .map(|(name, (what, _))| format!("{name}: {what}"))
        .collect();
    format!(
        "{guide}\n\nSkills are instructions for certain tasks. When one fits, reply only with this line first, and you get it:\nskill: NAME\nThere are:\n{}",
        all.join("\n")
    )
}

/// The lines of the model, as a call of our tool.
fn call(said: &str) -> Value {
    let skill = re!(r"\s*(?:now:.*\n\s*)?skill\s*:\s*(\S.*?)\s*(?:\n|$)").matches(said);
    let (name, given) = match skill {
        Some(skill) => ("skill", json!({"name": skill.g(1)})),
        None => ("pc", json!({"lines": said})),
    };
    json!({
        "type": "function_call",
        "id": format!("fc_{}", token(8)),
        "call_id": format!("call_{}", token(8)),
        "name": name,
        "status": "completed",
        "arguments": given.to_string(),
    })
}

fn message(said: &str) -> Value {
    let said = if said.is_empty() { "Done." } else { said };
    json!({
        "type": "message",
        "id": format!("msg_{}", token(8)),
        "role": "assistant",
        "status": "completed",
        "content": [{"type": "output_text", "text": said, "annotations": []}],
    })
}
