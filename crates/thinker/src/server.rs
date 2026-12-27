//! `codex app-server`: one JSON message for each line, to it and from it.

use crate::codex::Lost;
use serde_json::{Value, json};
use std::{
    collections::HashMap,
    fs,
    io::{BufRead, BufReader, Write},
    os::windows::process::CommandExt,
    path::{Path, PathBuf},
    process::{Child, ChildStdin, Command, Stdio},
    sync::{
        Arc, Condvar, Mutex, MutexGuard, PoisonError,
        atomic::{AtomicBool, AtomicI64, Ordering::SeqCst},
    },
    thread,
    time::{Duration, Instant},
};
use xenode_group::Group;
use xenode_py::{Str, re};

/// The name of the bridge in the settings of Codex.
pub const BRIDGE: &str = "desk";
/// The word for the bridge stands in this place of the environment, and on no command line.
const WORD: &str = "XENODE_BRIDGE";
const SILENT: u32 = 0x0800_0000;

/// The app has its own tools. What Codex brings for programmers would only make every question longer.
const OFF: &[&str] = &[
    "apps",
    "plugins",
    "remote_plugin",
    "multi_agent",
    "goals",
    "shell_tool",
    "unified_exec",
    "view_image",
    "image_generation",
    "browser_use",
    "computer_use",
    "in_app_browser",
    "hooks",
    "tool_suggest",
    "sleep_tool",
    "memories",
    "shell_snapshot",
];

/// Its settings, written anew at each start.
pub fn config() -> String {
    let off: Vec<String> = OFF.iter().map(|name| format!("{name} = false")).collect();
    include_str!("../codex.toml")
        .replace("\r\n", "\n")
        .replace("{off}", &off.join("\n"))
        .replace("{bridge}", BRIDGE)
        .replace("{word}", WORD)
}

/// The program of Codex on this PC: with the app, or as npm installs it. `chosen`: another place from the settings.
pub fn find(chosen: &str) -> Option<PathBuf> {
    let npm = std::env::var_os("APPDATA").map(|folder| {
        PathBuf::from(folder).join("npm/node_modules/@openai/codex/node_modules/@openai")
    });
    let mut places = vec![
        PathBuf::from(chosen),
        xenode_home::beside().join("codex/codex.exe"),
        xenode_home::folder().join("codex/codex.exe"),
    ];
    for (kind, name) in [("x64", "x86_64"), ("arm64", "aarch64")] {
        places.extend(npm.iter().map(|npm| {
            npm.join(format!(
                "codex-win32-{kind}/vendor/{name}-pc-windows-msvc/bin/codex.exe"
            ))
        }));
    }
    let program = |place: &PathBuf| {
        place
            .extension()
            .is_some_and(|end| end.eq_ignore_ascii_case("exe"))
            && place.is_file()
    };
    places.into_iter().find(program)
}

/// Is told every message. None: it has ended.
pub type Heard = Arc<dyn Fn(Option<&Value>) + Send + Sync>;

#[derive(Default)]
struct Answers {
    all: HashMap<i64, Value>,
}

pub struct Server {
    input: Mutex<Option<ChildStdin>>,
    answers: Arc<(Mutex<Answers>, Condvar)>,
    pub gone: Arc<AtomicBool>,
    count: AtomicI64,
    child: Mutex<Child>,
    /// It ends with the app, also after a crash.
    _group: Option<Group>,
}

fn lock<T>(what: &Mutex<T>) -> MutexGuard<'_, T> {
    what.lock().unwrap_or_else(PoisonError::into_inner)
}

impl Server {
    /// `home`: the folder that belongs to it. `port` and `word`: the way to the bridge.
    pub fn start(
        program: &Path,
        home: &Path,
        port: u16,
        word: &str,
        heard: Heard,
    ) -> Result<Server, Lost> {
        let lost = |why: std::io::Error| Lost(format!("it does not start: {}", why.kind()));
        fs::create_dir_all(home).map_err(lost)?;
        _ = fs::remove_dir_all(home.join("tmp")); // what the last runs have left there
        let (text, file) = (config(), home.join("config.toml"));
        if fs::read_to_string(&file).ok().as_ref() != Some(&text) {
            fs::write(file, text).map_err(lost)?;
        }
        let mut command = Command::new(program);
        let base = format!("model_providers.{BRIDGE}.base_url=\"http://127.0.0.1:{port}/v1\"");
        command
            .args(["app-server", "-c", &base])
            .current_dir(home)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .creation_flags(SILENT);
        for (name, _) in std::env::vars_os() {
            let name = name.to_string_lossy();
            if re!(r"(?:OPENAI|CODEX|AZURE|ANTHROPIC)_", "i").starts(&name) {
                command.env_remove(&*name);
            }
        }
        command
            .env("CODEX_HOME", home)
            .env(WORD, word)
            .env("RUST_LOG", "off")
            .env("NO_PROXY", "127.0.0.1,localhost");
        let mut child = command.spawn().map_err(lost)?;
        let group = Group::of(&child).ok();
        let (input, output) = (child.stdin.take(), child.stdout.take());
        let server = Server {
            input: Mutex::new(input),
            answers: Arc::default(),
            gone: Arc::default(),
            count: AtomicI64::new(0),
            child: Mutex::new(child),
            _group: group,
        };
        let (answers, gone) = (server.answers.clone(), server.gone.clone());
        let read = move || {
            let lines = output
                .map(BufReader::new)
                .into_iter()
                .flat_map(BufRead::lines);
            for line in lines.map_while(Result::ok) {
                let Ok(message) = serde_json::from_str::<Value>(&line) else {
                    continue;
                };
                if message["method"].is_string() {
                    heard(Some(&message));
                } else if let Some(n) = message["id"].as_i64() {
                    lock(&answers.0).all.insert(n, message);
                    answers.1.notify_all();
                }
            }
            gone.store(true, SeqCst);
            drop(lock(&answers.0));
            answers.1.notify_all();
            heard(None);
        };
        thread::Builder::new()
            .name("codex".into())
            .spawn(read)
            .map_err(lost)?;
        server.call(
            "initialize",
            15.0,
            json!({
                "clientInfo": {"name": "xenode", "title": xenode_mind::product::PRODUCT, "version": env!("CARGO_PKG_VERSION")},
                "capabilities": {"experimentalApi": true},
            }),
        )?;
        server.send(json!({"method": "initialized"}))?;
        Ok(server)
    }

    pub fn send(&self, message: Value) -> Result<(), Lost> {
        let ended = || Lost("it has ended".into());
        let mut line = message.to_string();
        line.push('\n');
        let mut input = lock(&self.input);
        let input = input.as_mut().ok_or_else(ended)?;
        let sent = input
            .write_all(line.as_bytes())
            .and_then(|()| input.flush());
        sent.map_err(|_| ended())
    }

    /// Ask it something, and wait for the answer.
    pub fn call(&self, method: &str, seconds: f64, params: Value) -> Result<Value, Lost> {
        let n = self.count.fetch_add(1, SeqCst) + 1;
        self.send(json!({"id": n, "method": method, "params": params}))?;
        let end = Instant::now() + Duration::from_secs_f64(seconds);
        let mut answers = lock(&self.answers.0);
        let answer = loop {
            if let Some(answer) = answers.all.remove(&n) {
                break Some(answer);
            }
            let left = end.saturating_duration_since(Instant::now());
            if left.is_zero() || self.gone.load(SeqCst) {
                break None;
            }
            answers = self
                .answers
                .1
                .wait_timeout(answers, left)
                .unwrap_or_else(PoisonError::into_inner)
                .0;
        };
        let no = |why: &str| Lost(format!("{method}: {}", why.head(200)));
        match answer {
            None => Err(no("no answer")),
            Some(answer) if !answer["error"].is_null() => Err(no(&answer["error"].to_string())),
            Some(mut answer) => Ok(answer["result"].take()),
        }
    }

    pub fn close(&self) {
        *lock(&self.input) = None;
        let mut child = lock(&self.child);
        _ = child.kill();
        _ = child.wait();
    }
}

impl Drop for Server {
    fn drop(&mut self) {
        self.close();
    }
}
