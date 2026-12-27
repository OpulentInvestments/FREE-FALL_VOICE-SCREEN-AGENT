//! A server that only exists for these tests, on this PC, with its answers written down beforehand. The same as in migration/think.py.
#![allow(dead_code)] // each test takes what it needs

use base64::{Engine, engine::general_purpose::STANDARD};
use serde_json::{Value, json};
use std::{
    collections::VecDeque,
    io::{BufRead, BufReader, Read, Write},
    net::{TcpListener, TcpStream},
    sync::{Arc, Mutex},
    thread,
    time::Duration,
};
use xenode_py::Str;

pub struct Server {
    pub base: String,
    asked: Arc<Mutex<Vec<Value>>>,
}

type Answers = Arc<Mutex<VecDeque<Value>>>;

impl Server {
    pub fn new(answers: Vec<Value>) -> Server {
        let listener = TcpListener::bind("127.0.0.1:0").expect("a place");
        let base = format!("http://{}/v1", listener.local_addr().expect("an address"));
        let asked: Arc<Mutex<Vec<Value>>> = Arc::default();
        let (all, answers) = (asked.clone(), Arc::new(Mutex::new(VecDeque::from(answers))));
        thread::spawn(move || {
            for stream in listener.incoming().flatten() {
                let (all, answers) = (all.clone(), answers.clone());
                thread::spawn(move || serve(stream, &all, &answers));
            }
        });
        Server { base, asked }
    }

    pub fn asked(&self) -> Vec<Value> {
        self.asked.lock().expect("nobody failed").clone()
    }
}

fn serve(stream: TcpStream, all: &Mutex<Vec<Value>>, answers: &Answers) -> Option<()> {
    let mut out = stream.try_clone().ok()?;
    let mut from = BufReader::new(stream);
    loop {
        let (mut first, mut size) = (String::new(), 0);
        from.read_line(&mut first).ok().filter(|many| *many > 0)?;
        loop {
            let mut line = String::new();
            from.read_line(&mut line).ok().filter(|many| *many > 0)?;
            if line.trim().is_empty() {
                break;
            }
            if let Some(value) = line.to_lowercase().strip_prefix("content-length:") {
                size = value.trim().parse().ok()?;
            }
        }
        let mut raw = vec![0; size];
        from.read_exact(&mut raw).ok()?;
        let body: Value = serde_json::from_slice(&raw).ok()?;
        let path = first.split(' ').nth(1)?;
        all.lock().ok()?.push(json!({"path": path, "body": body}));
        let answer = answers.lock().ok()?.pop_front();
        let answer = answer.unwrap_or(json!("stuck: nothing more"));
        thread::sleep(Duration::from_secs_f64(
            answer["after"].as_f64().unwrap_or(0.0),
        ));
        let status = answer["status"].as_i64().unwrap_or(200);
        let text = answer.as_str().or(answer["text"].as_str()).unwrap_or("");
        let usage = json!({"prompt_tokens": 50, "completion_tokens": 7});
        let (kind, data) = if status != 200 {
            (
                "application/json",
                json!({"error": {"message": text}}).to_string(),
            )
        } else if body["stream"] == true {
            let letters: Vec<char> = text.chars().collect();
            let mut events: Vec<Value> = letters
                .chunks(9)
                .map(|some| json!({"choices": [{"delta": {"content": some.iter().collect::<String>()}, "finish_reason": null}]}))
                .collect();
            events.push(json!({"choices": [{"delta": {}, "finish_reason": "stop"}]}));
            events.push(json!({"choices": [], "usage": usage}));
            let lines: String = events
                .iter()
                .map(|one| format!("data: {one}\n\n"))
                .collect();
            ("text/event-stream", lines + "data: [DONE]\n\n")
        } else {
            let choice = json!({"message": {"content": text}, "finish_reason": "stop"});
            (
                "application/json",
                json!({"choices": [choice], "usage": usage}).to_string(),
            )
        };
        let head = format!(
            "HTTP/1.1 {status} X\r\nContent-Type: {kind}\r\nContent-Length: {}\r\n\r\n",
            data.len()
        );
        out.write_all((head + &data).as_bytes()).ok()?;
    }
}

/// CRC-32, as in Python's zlib.
pub fn crc(data: &[u8]) -> u32 {
    !data.iter().fold(!0, |crc: u32, byte| {
        (0..8).fold(crc ^ u32::from(*byte), |n, _| {
            if n & 1 == 1 {
                0xEDB8_8320 ^ (n >> 1)
            } else {
                n >> 1
            }
        })
    })
}

/// A request without what is long: of a picture and of a guide only the checksum.
pub fn told(body: &Value) -> Value {
    match body {
        Value::Object(all) => all
            .iter()
            .map(|(name, one)| (name.clone(), told(one)))
            .collect(),
        Value::Array(all) => all.iter().map(told).collect(),
        Value::String(text) => match text.strip_prefix("data:image/jpeg;base64,") {
            Some(data) => format!(
                "picture {}",
                crc(&STANDARD.decode(data).expect("a picture"))
            )
            .into(),
            None if text.size() > 2000 => format!(
                "{} … {} letters, {}",
                text.head(80),
                text.size(),
                crc(text.as_bytes())
            )
            .into(),
            None => body.clone(),
        },
        other => other.clone(),
    }
}
