//! What Codex takes for its model server. It listens on this PC only, and only to who knows the word that was made up for this run.

use serde_json::{Value, json};
use std::{
    io::{self, BufRead, BufReader, Read, Write},
    net::{Ipv4Addr, TcpListener, TcpStream},
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering::SeqCst},
    },
    thread,
};
use xenode_cloud::client::Meters;

/// Letters of one question. A picture is the largest part of it.
const MOST: usize = 64 * 1024 * 1024;

/// Gives the parts of an answer and what was used for it, or why there is none.
pub type Think = Arc<dyn Fn(&Value) -> Result<(Vec<Value>, Meters), String> + Send + Sync>;

pub struct Bridge {
    pub port: u16,
    pub word: String,
    over: Arc<AtomicBool>,
}

/// So many letters that nobody can guess.
pub fn token(bytes: usize) -> String {
    let mut some = vec![0u8; bytes];
    _ = getrandom::fill(&mut some);
    some.iter().map(|one| format!("{one:02x}")).collect()
}

impl Bridge {
    pub fn new(think: Think) -> io::Result<Bridge> {
        let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0))?;
        let (port, word) = (listener.local_addr()?.port(), token(24));
        let over = Arc::new(AtomicBool::new(false));
        let (ends, known) = (over.clone(), word.clone());
        thread::Builder::new()
            .name("bridge".into())
            .spawn(move || {
                for stream in listener.incoming().flatten() {
                    if ends.load(SeqCst) {
                        break;
                    }
                    let (think, word) = (think.clone(), known.clone());
                    // Codex hangs up when a question is broken off, so an error here is none
                    thread::spawn(move || _ = answer(&stream, &think, &word));
                }
            })?;
        Ok(Bridge { port, word, over })
    }
}

impl Drop for Bridge {
    fn drop(&mut self) {
        self.over.store(true, SeqCst);
        // Somebody has to knock, or it goes on waiting
        _ = TcpStream::connect((Ipv4Addr::LOCALHOST, self.port));
    }
}

/// The same time for every wrong word.
fn same(a: &str, b: &str) -> bool {
    let differ = a
        .bytes()
        .zip(b.bytes())
        .fold(0, |all, (a, b)| all | (a ^ b));
    a.len() == b.len() && differ == 0
}

fn reply(out: &mut &TcpStream, status: &str, kind: &str, data: &str) -> io::Result<()> {
    write!(
        out,
        "HTTP/1.1 {status}\r\nContent-Type: {kind}\r\nContent-Length: {}\r\n\r\n{data}",
        data.len()
    )
}

/// One connection, with as many questions as Codex has.
fn answer(stream: &TcpStream, think: &Think, word: &str) -> io::Result<()> {
    stream.set_nodelay(true)?;
    let (mut from, mut out) = (BufReader::new(stream), stream);
    loop {
        let mut first = String::new();
        if from.read_line(&mut first)? == 0 {
            return Ok(());
        }
        let (mut size, mut knows, mut last) = (0, false, false);
        loop {
            let mut line = String::new();
            if from.read_line(&mut line)? == 0 {
                return Ok(());
            }
            let Some((name, value)) = line.trim_end().split_once(':') else {
                break;
            };
            let value = value.trim();
            match &*name.to_ascii_lowercase() {
                "content-length" => size = value.parse().unwrap_or(0),
                "authorization" => knows = same(value, &format!("Bearer {word}")),
                "connection" => last = value.eq_ignore_ascii_case("close"),
                _ => {}
            }
        }
        let mut raw = vec![0; size.min(MOST)];
        from.read_exact(&mut raw)?;
        let mut parts = first.split_whitespace();
        let (how, path) = (parts.next().unwrap_or(""), parts.next().unwrap_or(""));
        if how == "GET" {
            let nothing = r#"{"object": "list", "data": [], "models": []}"#;
            reply(&mut out, "200 OK", "application/json", nothing)?;
        } else if !knows || !path.ends_with("/responses") {
            let no = r#"{"error": {"message": "not for you"}}"#;
            reply(&mut out, "403 Forbidden", "application/json", no)?;
        } else {
            let body: Value = serde_json::from_slice(&raw).unwrap_or(Value::Null);
            match think(&body) {
                Ok((items, used)) => {
                    reply(
                        &mut out,
                        "200 OK",
                        "text/event-stream",
                        &events(&items, &used),
                    )?;
                }
                // Its text is safe to show, and the agent has kept the real one
                Err(why) => {
                    let kind = "invalid_request_error";
                    let no = json!({"error": {"message": why, "type": kind, "code": "bridge"}});
                    reply(
                        &mut out,
                        "400 Bad Request",
                        "application/json",
                        &no.to_string(),
                    )?;
                }
            }
        }
        if last {
            return Ok(());
        }
    }
}

/// An answer as Codex expects it from its server.
fn events(items: &[Value], used: &Meters) -> String {
    let number = format!("resp_{}", token(8));
    let many = |name: &str| used.get(name).and_then(Value::as_i64).unwrap_or(0);
    let usage = json!({
        "input_tokens": many("input"), "output_tokens": many("output"), "total_tokens": many("input") + many("output"),
        "input_tokens_details": {"cached_tokens": many("cached")},
        "output_tokens_details": {"reasoning_tokens": many("reasoning")},
    });
    let begins = json!({"id": number, "status": "in_progress", "output": []});
    let mut all = vec![json!({"type": "response.created", "response": begins})];
    for (n, item) in items.iter().enumerate() {
        for kind in ["response.output_item.added", "response.output_item.done"] {
            all.push(json!({"type": kind, "output_index": n, "item": item}));
        }
    }
    let ends = json!({"id": number, "status": "completed", "output": items, "usage": usage});
    all.push(json!({"type": "response.completed", "response": ends}));
    all.iter()
        .map(|one| {
            format!(
                "event: {}\ndata: {one}\n\n",
                one["type"].as_str().unwrap_or("")
            )
        })
        .collect()
}
