//! What the task process notes for itself: places, times and kinds. Never a title, a text, a key or what the AI has said.

use chrono::Local;
use serde_json::{Map, Value, json};
use std::{
    fs::{self, File, OpenOptions},
    io::Write,
    path::{Path, PathBuf},
};

/// So many files are kept.
const KEEP: usize = 1500;

/// Only these may stand in it: numbers, and words of a fixed list.
#[rustfmt::skip]
const SAFE: &[&str] = &[
    "ev", "mode", "model", "t", "ms", "total_ms", "kind", "status", "turns", "p", "role", "count", "source", "step", "path", "failure",
    "reason", "routed", "calls", "actions", "planned_by", "stage", "code", "request", "width", "height", "turn", "verb", "extra", "start",
    "target", "sent", "x", "y", "button", "masks", "window", "worker",
];

pub fn folder() -> PathBuf {
    xenode_home::folder().join("logs").join("runs")
}

pub struct Runs(File);

impl Runs {
    /// A new file for this task. None: it cannot be written, and nothing is noted.
    pub fn begin() -> Option<Runs> {
        let folder = folder();
        fs::create_dir_all(&folder).ok()?;
        tidy(&folder);
        let name = format!(
            "{}-{}.jsonl",
            Local::now().format("%Y%m%d-%H%M%S"),
            std::process::id()
        );
        let file = OpenOptions::new()
            .create(true)
            .append(true)
            .open(folder.join(name));
        Some(Runs(file.ok()?))
    }

    pub fn write(&mut self, event: &str, more: &Map<String, Value>) {
        let mut line = safe(event, more);
        line.insert("task_id".into(), std::process::id().into());
        _ = writeln!(self.0, "{}", Value::Object(line)); // no log is worth that something else stops
    }
}

/// The part of an event that may be noted.
pub fn safe(event: &str, more: &Map<String, Value>) -> Map<String, Value> {
    let short = |value: &Value| value.is_boolean() || value.is_string();
    let mut line: Map<String, Value> = more
        .iter()
        .filter(|(name, _)| SAFE.contains(&name.as_str()))
        .filter(|(name, value)| event != "result" || *name != "routed" || short(value))
        .map(|(name, value)| (name.clone(), value.clone()))
        .collect();
    match event {
        "start" => _ = line.insert("task".into(), "Drive request".into()),
        "result" => {
            let status = more
                .get("status")
                .and_then(Value::as_str)
                .unwrap_or("unknown");
            line.insert("summary".into(), xenode_py::Str::title(status).into());
        }
        "action" => _ = line.insert("line".into(), "Desktop operation".into()),
        _ => {}
    }
    line.insert("ev".into(), event.into());
    line
}

fn files(folder: &Path) -> Vec<PathBuf> {
    let mut all: Vec<PathBuf> = fs::read_dir(folder)
        .into_iter()
        .flatten()
        .filter_map(|one| Some(one.ok()?.path()))
        .filter(|one| one.extension().is_some_and(|end| end == "jsonl"))
        .collect();
    all.sort();
    all
}

fn tidy(folder: &Path) {
    let all = files(folder);
    for old in &all[..(all.len() + 1).saturating_sub(KEEP)] {
        _ = fs::remove_file(old);
    }
}

/// The task process has died without a result. Its file is closed, so that no task is left open in it.
pub fn lost(pid: u32, code: i32, stopped: bool) {
    let end = format!("-{pid}.jsonl");
    let last = files(&folder())
        .into_iter()
        .rfind(|one| one.to_string_lossy().ends_with(&end));
    let Some(mut file) = last.and_then(|one| OpenOptions::new().append(true).open(one).ok()) else {
        return;
    };
    let line = json!({
        "ev": "result", "t": Local::now().timestamp(), "task_id": pid, "source": "watchdog",
        "status": if stopped { "stopped" } else { "incomplete" }, "reason": "host_exit", "path": code.to_string(),
        "summary": "No result was reported",
    });
    _ = writeln!(file, "{line}");
}
