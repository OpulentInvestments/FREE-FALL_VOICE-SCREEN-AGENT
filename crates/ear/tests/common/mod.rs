//! A speech service that is invented: Sarvam, the gateway of the plan, or a server of one's own. It listens on 127.0.0.1 only and writes down what
//! it gets. The same as `Service` in migration/listen.py.
#![allow(dead_code)]

use base64::{Engine, prelude::BASE64_STANDARD};
use serde_json::{Map, Value, json};
use sha1::{Digest, Sha1};
use std::{
    collections::HashMap,
    io::{self, Read, Write},
    net::{Shutdown, TcpListener, TcpStream},
    sync::{
        Arc, Mutex, MutexGuard, PoisonError,
        atomic::{AtomicBool, Ordering},
    },
    thread,
    time::{Duration, Instant},
};

/// So long nothing may happen until a step is over.
pub const REST: Duration = Duration::from_millis(60);

pub fn own<T>(lock: &Mutex<T>) -> MutexGuard<'_, T> {
    lock.lock().unwrap_or_else(PoisonError::into_inner)
}

#[derive(Clone, Debug, PartialEq)]
pub enum Got {
    Text(String),
    Sound(Vec<u8>),
}

struct Inside {
    /// Who has knocked: the path with everything that is asked for, and the key.
    heads: Vec<[String; 2]>,
    lines: Vec<TcpStream>,
    got: Vec<Got>,
    at: Instant,
    many: usize,
    says: Map<String, Value>,
}

#[derive(Clone)]
pub struct Service {
    who: String,
    pub port: u16,
    inside: Arc<Mutex<Inside>>,
    open: Arc<Mutex<Arc<AtomicBool>>>,
}

/// One message as it lies on the line.
fn frame(kind: u8, data: &[u8]) -> Vec<u8> {
    let mut out = vec![0x80 | kind];
    match data.len() {
        small @ 0..126 => out.push(small as u8),
        size @ 126..65536 => {
            out.push(126);
            out.extend((size as u16).to_be_bytes());
        }
        size => {
            out.push(127);
            out.extend((size as u64).to_be_bytes());
        }
    }
    out.extend(data);
    out
}

fn next(line: &mut TcpStream) -> io::Result<(u8, Vec<u8>)> {
    let mut head = [0; 2];
    line.read_exact(&mut head)?;
    let size = match head[1] & 127 {
        126 => {
            let mut more = [0; 2];
            line.read_exact(&mut more)?;
            u16::from_be_bytes(more).into()
        }
        127 => {
            let mut more = [0; 8];
            line.read_exact(&mut more)?;
            u64::from_be_bytes(more) as usize
        }
        small => usize::from(small),
    };
    assert!(
        head[0] & 0x80 != 0 && head[1] & 0x80 != 0,
        "whole and masked"
    );
    let mut mask = [0; 4];
    line.read_exact(&mut mask)?;
    let mut data = vec![0; size];
    line.read_exact(&mut data)?;
    for (n, one) in data.iter_mut().enumerate() {
        *one ^= mask[n % 4];
    }
    Ok((head[0] & 15, data))
}

fn say(line: &mut TcpStream, told: &Value) {
    let text = told
        .as_str()
        .map_or_else(|| told.to_string(), str::to_owned);
    _ = line.write_all(&frame(1, text.as_bytes()));
}

pub fn crc32(data: &[u8], before: u32) -> u32 {
    !data.iter().fold(!before, |mut crc, one| {
        crc ^= u32::from(*one);
        for _ in 0..8 {
            crc = crc >> 1 ^ if crc & 1 == 1 { 0xedb8_8320 } else { 0 };
        }
        crc
    })
}

impl Service {
    pub fn new(who: &str, says: &Value) -> Service {
        let inside = Inside {
            heads: vec![],
            lines: vec![],
            got: vec![],
            at: Instant::now(),
            many: 0,
            says: says.as_object().cloned().unwrap_or_default(),
        };
        let mut one = Service {
            who: who.to_owned(),
            port: 0,
            inside: Arc::new(Mutex::new(inside)),
            open: Arc::default(),
        };
        one.comes();
        one
    }

    fn inside(&self) -> MutexGuard<'_, Inside> {
        own(&self.inside)
    }

    pub fn comes(&mut self) {
        let listener = (0..50).find_map(|_| {
            let there = TcpListener::bind(("127.0.0.1", self.port)).ok();
            if there.is_none() {
                thread::sleep(Duration::from_millis(100));
            }
            there
        });
        let listener = listener.expect("a place");
        self.port = listener.local_addr().expect("an address").port();
        let open = Arc::new(AtomicBool::new(true));
        *own(&self.open) = open.clone();
        let one = self.clone();
        thread::spawn(move || {
            for line in listener.incoming().flatten() {
                if !open.load(Ordering::SeqCst) {
                    return;
                }
                let one = one.clone();
                thread::spawn(move || _ = one.talk(line));
            }
        });
    }

    pub fn goes(&self) {
        own(&self.open).store(false, Ordering::SeqCst);
        _ = TcpStream::connect(("127.0.0.1", self.port)); // whoever waits for somebody wakes up
        self.hang_up(0);
    }

    pub fn hang_up(&self, code: u16) {
        for mut line in std::mem::take(&mut self.inside().lines) {
            if code > 0 {
                _ = line.write_all(&frame(8, &code.to_be_bytes()));
            } else {
                _ = line.shutdown(Shutdown::Both);
            }
        }
    }

    pub fn now_says(&self, more: &Value) {
        let more = more.as_object().expect("what it says").clone();
        self.inside().says.extend(more);
    }

    fn greet(&self, line: &mut TcpStream) -> io::Result<bool> {
        let mut head = vec![];
        while !head.ends_with(b"\r\n\r\n") {
            let mut one = [0];
            line.read_exact(&mut one)?;
            head.push(one[0]);
        }
        let head = String::from_utf8(head).expect("text");
        let lines: HashMap<String, String> = head
            .lines()
            .filter_map(|one| one.split_once(": "))
            .map(|(name, value)| (name.to_lowercase(), value.to_owned()))
            .collect();
        let path = head.split(' ').nth(1).expect("a path").to_owned();
        let key = match self.who.as_str() {
            "sarvam" => "api-subscription-key",
            _ => "authorization",
        };
        let who = [path, lines.get(key).cloned().unwrap_or_default()];
        let status = {
            let mut inside = self.inside();
            if !inside.heads.contains(&who) {
                inside.heads.push(who);
            }
            inside.at = Instant::now();
            inside.says.get("status").and_then(Value::as_u64)
        };
        if let Some(status) = status {
            let text = format!("HTTP/1.1 {status} No\r\nContent-Length: 2\r\n\r\nno");
            line.write_all(text.as_bytes())?;
            return Ok(false);
        }
        let key = &lines["sec-websocket-key"];
        let sum = Sha1::digest(format!("{key}258EAFA5-E914-47DA-95CA-C5AB0DC85B11"));
        let text = format!(
            "HTTP/1.1 101 Switching Protocols\r\nUpgrade: websocket\r\nConnection: Upgrade\r\nSec-WebSocket-Accept: {}\r\n\r\n",
            BASE64_STANDARD.encode(sum)
        );
        line.write_all(text.as_bytes())?;
        Ok(true)
    }

    fn talk(&self, mut line: TcpStream) -> io::Result<()> {
        _ = line.set_nodelay(true);
        if !self.greet(&mut line)? {
            return Ok(());
        }
        let says = {
            let mut inside = self.inside();
            inside.many += 1;
            inside.lines.push(line.try_clone()?);
            inside.says.clone()
        };
        let usual = json!(r#"{"event": "session.begin"}"#);
        say(&mut line, says.get("hello").unwrap_or(&usual));
        if let Some(code) = says.get("code").and_then(Value::as_u64) {
            line.write_all(&frame(8, &(code as u16).to_be_bytes()))?;
        }
        let (mut turns, mut phrases) = (Vec::<usize>::new(), HashMap::<u64, usize>::new());
        loop {
            let (kind, data) = next(&mut line)?;
            let text = match kind {
                1 => String::from_utf8(data).expect("text"),
                2 => {
                    self.note(Got::Sound(data.clone()));
                    if self.who == "server" {
                        let number = u32::from_le_bytes(data[..4].try_into().expect("a number"));
                        *phrases.get_mut(&number.into()).expect("a phrase") += data.len() - 4;
                        continue;
                    }
                    *turns.last_mut().expect("a phrase") += data.len();
                    let live = self.inside().says.get("live").cloned();
                    if let Some(live) = live.filter(|one| *one != "") {
                        let turn = turns.len() - 1;
                        say(
                            &mut line,
                            &json!({"event": "transcript.partial", "utterance_idx": turn, "text": live}),
                        );
                    }
                    continue;
                }
                8 => {
                    _ = line.write_all(&frame(8, &data));
                    return Ok(());
                }
                9 => {
                    line.write_all(&frame(10, &data))?;
                    continue;
                }
                _ => continue,
            };
            self.note(Got::Text(text.clone()));
            let asked: Value = serde_json::from_str(&text).expect("JSON");
            let says = self.inside().says.clone();
            let dumb = says.get("dumb").is_some_and(|one| one == true);
            if let Some(look) = asked["look"].as_u64() {
                if dumb {
                    continue;
                }
                let phrase = phrases[&asked["phrase"].as_u64().expect("a phrase")];
                let words = says.get("words").cloned().unwrap_or_else(|| {
                    let from = asked["from"].as_u64().unwrap_or(0);
                    json!(format!("Words {from} to {} of {phrase}", asked["to"]))
                });
                let told = if says.get("skips").is_some_and(|one| one == true) {
                    json!({"look": look, "skipped": true})
                } else {
                    json!({"look": look, "text": words})
                };
                say(&mut line, &told);
            } else if let Some(phrase) = asked["phrase"].as_u64() {
                phrases.insert(phrase, 0);
            } else if asked["event"] == "speech_start" {
                turns.push(0);
            } else if asked["event"] == "speech_end" && !dumb {
                let turn = turns.len() - 1;
                let seconds = turns[turn] as f64 / 16000.0;
                let words = match says.get("words") {
                    None => json!(format!("Phrase of {seconds:.1} seconds.")),
                    Some(Value::Array(all)) => all
                        .iter()
                        .find(|one| seconds < one[0].as_f64().expect("seconds"))
                        .expect("words")[1]
                        .clone(),
                    Some(words) => words.clone(),
                };
                say(
                    &mut line,
                    &json!({"event": "transcript.final", "utterance_idx": turn, "text": words}),
                );
            }
        }
    }

    fn note(&self, what: Got) {
        let mut inside = self.inside();
        inside.got.push(what);
        inside.at = Instant::now();
    }

    /// Everything that has come since the last time, as it came.
    pub fn raw(&self) -> Vec<Got> {
        std::mem::take(&mut self.inside().got)
    }

    /// The same, with sound that belongs together as one entry: how many messages, bytes, and their sum.
    pub fn took(&self) -> Vec<Value> {
        let mut out: Vec<Value> = vec![];
        for one in self.raw() {
            let sound = match one {
                Got::Text(text) => {
                    out.push(text.into());
                    continue;
                }
                Got::Sound(sound) => sound,
            };
            let (head, sound) = match self.who.as_str() {
                "server" => {
                    let number = u32::from_le_bytes(sound[..4].try_into().expect("a number"));
                    (vec![json!(number)], &sound[4..])
                }
                _ => (vec![], &sound[..]),
            };
            let (at, number) = (head.len(), |value: &Value| {
                value.as_u64().expect("a number") as u32
            });
            let last = out.last_mut().and_then(Value::as_array_mut);
            if let Some(last) = last.filter(|last| last[..at] == head) {
                last[at] = (number(&last[at]) + 1).into();
                last[at + 1] = (number(&last[at + 1]) + sound.len() as u32).into();
                last[at + 2] = crc32(sound, number(&last[at + 2])).into();
            } else {
                let more = [json!(1), sound.len().into(), crc32(sound, 0).into()];
                out.push([head, more.to_vec()].concat().into());
            }
        }
        out
    }

    pub fn heads(&self) -> Vec<[String; 2]> {
        self.inside().heads.clone()
    }

    pub fn many(&self) -> usize {
        self.inside().many
    }

    /// Wait until nothing comes any more. `least`: so many messages have to come first, for a while.
    pub fn still(&self, least: usize) {
        let end = Instant::now() + Duration::from_secs(3);
        while self.inside().got.len() < least && Instant::now() < end {
            thread::sleep(Duration::from_millis(1));
        }
        self.inside().at = Instant::now();
        while self.inside().at.elapsed() < REST {
            thread::sleep(Duration::from_millis(3));
        }
    }
}

/// How many messages these are that Python has noted.
pub fn many(sent: &Value) -> usize {
    let all = sent.as_array().into_iter().flatten();
    all.map(|one| match one.as_array() {
        Some(sound) => sound[sound.len() - 3].as_u64().expect("a number") as usize,
        None => 1,
    })
    .sum()
}
