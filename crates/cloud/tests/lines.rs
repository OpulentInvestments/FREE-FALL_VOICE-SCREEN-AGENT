//! Lines to a server that only exists for these tests, on this PC. By the meaning of tests/benchmark/test_fireworks.py, test_providers.py and
//! test_facts.py of the Python app.

use serde_json::{Value, json};
use std::{
    io::{BufRead, BufReader, Read, Write},
    net::{TcpListener, TcpStream},
    sync::{
        Arc, Mutex,
        atomic::{AtomicUsize, Ordering},
    },
    thread,
    time::{Duration, Instant},
};
use xenode_cloud::{
    client::{Client, Question},
    exchange::{Headers, Kept, Once, Transport},
};

type Asked = (String, Vec<String>, Value);

/// What one connection does with one question: gets its number and the question, and writes the answer. False: it hangs up afterwards.
type Act = dyn Fn(usize, &Asked, &mut TcpStream) -> bool + Send + Sync;

struct Server {
    base: String,
    asked: Arc<Mutex<Vec<Asked>>>,
    lines: Arc<AtomicUsize>,
}

fn question(from: &mut BufReader<TcpStream>) -> Option<Asked> {
    let (mut first, mut headers, mut size) = (String::new(), Vec::new(), 0);
    from.read_line(&mut first).ok().filter(|many| *many > 0)?;
    loop {
        let mut line = String::new();
        from.read_line(&mut line).ok().filter(|many| *many > 0)?;
        let line = line.trim().to_owned();
        if line.is_empty() {
            break;
        }
        if let Some(value) = line.to_lowercase().strip_prefix("content-length:") {
            size = value.trim().parse().ok()?;
        }
        headers.push(line);
    }
    let mut body = vec![0; size];
    from.read_exact(&mut body).ok()?;
    Some((
        first.trim().to_owned(),
        headers,
        serde_json::from_slice(&body).unwrap_or(Value::Null),
    ))
}

impl Server {
    fn new(act: impl Fn(usize, &Asked, &mut TcpStream) -> bool + Send + Sync + 'static) -> Server {
        let listener = TcpListener::bind("127.0.0.1:0").expect("a place");
        let base = format!("http://{}/v1", listener.local_addr().expect("an address"));
        let (asked, lines, act): (Arc<Mutex<Vec<Asked>>>, Arc<AtomicUsize>, Arc<Act>) =
            (Arc::default(), Arc::default(), Arc::new(act));
        let (all, many) = (asked.clone(), lines.clone());
        thread::spawn(move || {
            for stream in listener.incoming().flatten() {
                many.fetch_add(1, Ordering::SeqCst);
                let (all, act) = (all.clone(), act.clone());
                thread::spawn(move || {
                    let mut out = stream.try_clone().expect("a second handle");
                    let mut from = BufReader::new(stream);
                    while let Some(one) = question(&mut from) {
                        let n = {
                            let mut all = all.lock().expect("nobody failed");
                            all.push(one.clone());
                            all.len()
                        };
                        if !act(n, &one, &mut out) {
                            break;
                        }
                    }
                });
            }
        });
        Server { base, asked, lines }
    }

    fn lines(&self) -> usize {
        self.lines.load(Ordering::SeqCst)
    }

    fn asked(&self) -> Vec<Asked> {
        self.asked.lock().expect("nobody failed").clone()
    }
}

fn whole(out: &mut TcpStream, status: u16, kind: &str, more: &str, body: &str) {
    let text = format!(
        "HTTP/1.1 {status} X\r\nContent-Type: {kind}\r\nContent-Length: {}\r\n{more}\r\n{body}",
        body.len()
    );
    _ = out.write_all(text.as_bytes());
}

fn begin(out: &mut TcpStream) {
    _ = out.write_all(
        b"HTTP/1.1 200 OK\r\nContent-Type: text/event-stream\r\nTransfer-Encoding: chunked\r\n\r\n",
    );
}

fn piece(out: &mut TcpStream, text: &str) {
    _ = out.write_all(format!("{:x}\r\n{text}\r\n", text.len()).as_bytes());
}

fn word(out: &mut TcpStream, said: &str, end: Value) {
    let event = json!({"choices": [{"delta": {"content": said}, "finish_reason": end}]});
    piece(out, &format!("data: {event}\n\n"));
}

fn finish(out: &mut TcpStream) {
    piece(
        out,
        "data: {\"choices\": [], \"usage\": {\"prompt_tokens\": 5, \"completion_tokens\": 2}}\n\n",
    );
    piece(out, "data: [DONE]\n\n");
    _ = out.write_all(b"0\r\n\r\n");
}

fn headers() -> Headers {
    vec![("Authorization".into(), "Bearer test-key-123".into())]
}

fn stream() -> Value {
    json!({"stream": true, "messages": []})
}

fn ask(
    line: &Kept,
    server: &Server,
    body: &Value,
) -> (Result<Value, xenode_cloud::Trouble>, Vec<String>) {
    let mut heard = Vec::new();
    let result = line.exchange(
        &server.base,
        "/chat/completions",
        &headers(),
        Some(body),
        &mut |text| heard.push(text.to_owned()),
    );
    (result, heard)
}

#[test]
fn the_answer_is_heard_while_it_is_written() {
    let server = Server::new(|_, _, out| {
        begin(out);
        for said in ["now: Open", " it\ncli", "ck Save #5"] {
            word(out, said, Value::Null);
            thread::sleep(Duration::from_millis(40));
        }
        word(out, "", json!("stop"));
        thread::sleep(Duration::from_millis(150));
        finish(out);
        true
    });
    let line = Kept::new(false);
    let (began, mut first, mut last) = (Instant::now(), None, None);
    let mut heard = Vec::new();
    let result = line.exchange(
        &server.base,
        "/chat/completions",
        &headers(),
        Some(&stream()),
        &mut |text| {
            first.get_or_insert(began.elapsed());
            last = Some(began.elapsed());
            heard.push(text.to_owned());
        },
    );
    let whole = began.elapsed();
    let result = result.expect("an answer");
    assert_eq!(
        result["choices"][0]["message"]["content"],
        "now: Open it\nclick Save #5"
    );
    assert_eq!(
        (
            &result["choices"][0]["finish_reason"],
            &result["usage"]["prompt_tokens"]
        ),
        (&json!("stop"), &json!(5))
    );
    assert_eq!(heard[0], "now: Open");
    assert_eq!(
        heard.last().map(String::as_str),
        Some("now: Open it\nclick Save #5\n"),
        "with an end, so that the last line counts too"
    );
    assert!(first.expect("heard") < Duration::from_millis(100));
    assert!(
        whole - last.expect("heard") > Duration::from_millis(100),
        "it did not wait for the bookkeeping"
    );
    // The same line serves the next question
    ask(&line, &server, &stream()).0.expect("an answer");
    assert_eq!((server.lines(), server.asked().len()), (1, 2));
}

#[test]
fn what_is_asked() {
    let server = Server::new(|_, _, out| {
        whole(out, 200, "application/json", "", "{\"a\": 1}");
        true
    });
    let line = Kept::new(false);
    ask(&line, &server, &json!({"b": "ü"}))
        .0
        .expect("an answer");
    Once.exchange(&server.base, "/models?a=b", &headers(), None, &mut |_| {})
        .expect("an answer");
    let asked = server.asked();
    assert_eq!(asked[0].0, "POST /v1/chat/completions HTTP/1.1");
    assert_eq!(asked[0].2, json!({"b": "ü"}));
    assert!(
        asked[0]
            .1
            .contains(&"Authorization: Bearer test-key-123".to_owned())
    );
    assert_eq!(asked[1].0, "GET /v1/models?a=b HTTP/1.1");
    assert!(
        !asked[1]
            .1
            .iter()
            .any(|one| one.to_lowercase().starts_with("content-length"))
    );
}

#[test]
fn a_question_that_got_stuck_is_asked_again() {
    let server = Server::new(|n, _, out| {
        begin(out);
        if n == 1 {
            thread::sleep(Duration::from_secs(2));
            return false;
        }
        word(out, "Ready.", json!("stop"));
        finish(out);
        true
    });
    let line = Kept::new(false).silent(0.2);
    let began = Instant::now();
    let (result, _) = ask(&line, &server, &stream());
    assert_eq!(
        result.expect("an answer")["choices"][0]["message"]["content"],
        "Ready."
    );
    assert!(began.elapsed() < Duration::from_secs(1));
    assert_eq!(server.lines(), 2);
}

#[test]
fn who_thinks_at_length_is_not_disturbed() {
    let server = Server::new(|_, _, out| {
        begin(out);
        word(out, "", Value::Null); // a sign of life: it thinks
        thread::sleep(Duration::from_millis(600));
        word(out, "Ready.", json!("stop"));
        finish(out);
        true
    });
    let (result, heard) = ask(&Kept::new(false).silent(0.2), &server, &stream());
    assert_eq!(
        result.expect("an answer")["choices"][0]["message"]["content"],
        "Ready."
    );
    assert_eq!(heard, ["", "Ready.", "Ready.\n"]);
    assert_eq!(server.asked().len(), 1);
}

#[test]
fn an_answer_that_was_cut_off_is_none() {
    let server = Server::new(|_, _, out| {
        begin(out);
        word(out, "now: Op", Value::Null);
        false
    });
    let (result, _) = ask(&Kept::new(false), &server, &stream());
    let trouble = result.expect_err("no answer");
    assert_eq!((trouble.code, trouble.lost), ("network", true));
}

#[test]
fn a_line_that_was_hung_up_while_it_rested_is_opened_again() {
    let server = Server::new(|n, _, out| {
        whole(out, 200, "application/json", "", &format!("{{\"n\": {n}}}"));
        n != 1
    });
    let line = Kept::new(false);
    assert_eq!(
        ask(&line, &server, &json!({})).0.expect("an answer")["n"],
        1
    );
    thread::sleep(Duration::from_millis(50));
    assert_eq!(
        ask(&line, &server, &json!({})).0.expect("an answer")["n"],
        2
    );
    assert_eq!(server.lines(), 2);
}

#[test]
fn errors_are_told_in_plain_words() {
    for (status, more, body, code, said) in [
        (401, "", "", "no_access", "My access to the planner is gone"),
        (402, "", "", "no_credit", "out of credit"),
        (
            404,
            "",
            "",
            "http_error",
            "Model or endpoint is unavailable.",
        ),
        (
            429,
            "Retry-After: 5\r\n",
            "",
            "rate_limit",
            "Try again in 6 seconds.",
        ),
        (
            302,
            "Location: https://evil.example\r\n",
            "",
            "redirect",
            "Provider redirect blocked.",
        ),
        (503, "", "", "overloaded", "overloaded"),
        (200, "", "not json", "bad_json", "invalid JSON"),
        (200, "", "5", "bad_response", "Unexpected"),
    ] {
        let server = Server::new(move |_, _, out| {
            whole(out, status, "application/json", more, body);
            true
        });
        for trouble in [
            ask(&Kept::new(false), &server, &json!({}))
                .0
                .expect_err("no answer"),
            Once.exchange(
                &server.base,
                "/x",
                &headers(),
                Some(&json!({})),
                &mut |_| {},
            )
            .expect_err("no answer"),
        ] {
            assert_eq!(trouble.code, code);
            assert!(trouble.text.contains(said), "{}", trouble.text);
            assert_eq!(server.lines().min(1), 1);
        }
    }
    // An error in the middle of an answer that comes word by word
    let server = Server::new(|_, _, out| {
        begin(out);
        piece(out, "data: {\"error\": {\"code\": 503}}\n\n");
        false
    });
    assert_eq!(
        ask(&Kept::new(false), &server, &stream())
            .0
            .expect_err("no answer")
            .code,
        "overloaded"
    );
}

#[test]
fn nobody_is_there() {
    let listener = TcpListener::bind("127.0.0.1:0").expect("a place");
    let base = format!("http://{}/v1", listener.local_addr().expect("an address"));
    drop(listener);
    let trouble = Once
        .exchange(&base, "/x", &headers(), None, &mut |_| {})
        .expect_err("nobody");
    assert_eq!((trouble.code, trouble.lost), ("network", true));
    let trouble = Once
        .exchange(
            "http://name.invalid/v1",
            "/x",
            &headers(),
            None,
            &mut |_| {},
        )
        .expect_err("nobody");
    assert_eq!((trouble.code, trouble.lost), ("dns", true));
}

#[test]
fn it_can_be_cut_at_any_time() {
    let server = Server::new(|_, _, out| {
        begin(out);
        word(out, "", Value::Null);
        thread::sleep(Duration::from_secs(5));
        false
    });
    let line = Arc::new(Kept::new(false));
    let other = line.clone();
    let cutter = thread::spawn(move || {
        thread::sleep(Duration::from_millis(200));
        other.cut();
    });
    let began = Instant::now();
    let (result, _) = ask(&line, &server, &stream());
    assert!(
        result.is_err() && began.elapsed() < Duration::from_secs(1),
        "{:?}",
        began.elapsed()
    );
    cutter.join().expect("it went well");
}

// ---- the line for texts

/// As much of the other side of a WebSocket as is needed here.
mod other {
    use super::*;
    use base64::{Engine, engine::general_purpose::STANDARD};
    use sha1::{Digest, Sha1};

    pub fn greet(headers: &[String], out: &mut TcpStream) {
        let key = headers
            .iter()
            .find_map(|one| one.strip_prefix("Sec-WebSocket-Key: "))
            .expect("a key");
        let proof = STANDARD.encode(Sha1::digest(format!(
            "{key}258EAFA5-E914-47DA-95CA-C5AB0DC85B11"
        )));
        let text = format!(
            "HTTP/1.1 101 X\r\nUpgrade: websocket\r\nConnection: Upgrade\r\nSec-WebSocket-Accept: {proof}\r\n\r\n"
        );
        _ = out.write_all(text.as_bytes());
    }

    /// One piece that the other one has sent: its kind and what is in it.
    pub fn frame(from: &mut impl Read) -> Option<(u8, Vec<u8>)> {
        let mut head = [0; 2];
        from.read_exact(&mut head).ok()?;
        assert!(head[1] & 128 != 0, "it is covered");
        let size = match head[1] & 127 {
            126 => {
                let mut more = [0; 2];
                from.read_exact(&mut more).ok()?;
                u16::from_be_bytes(more) as usize
            }
            127 => {
                let mut more = [0; 8];
                from.read_exact(&mut more).ok()?;
                u64::from_be_bytes(more) as usize
            }
            size => size as usize,
        };
        let mut mask = [0; 4];
        from.read_exact(&mut mask).ok()?;
        let mut data = vec![0; size];
        from.read_exact(&mut data).ok()?;
        data.iter_mut()
            .enumerate()
            .for_each(|(n, one)| *one ^= mask[n % 4]);
        Some((head[0] & 15, data))
    }

    pub fn put(out: &mut TcpStream, kind: u8, last: bool, data: &[u8]) {
        let mut all = vec![if last { 128 } else { 0 } | kind];
        if data.len() < 126 {
            all.push(data.len() as u8);
        } else {
            all.push(126);
            all.extend((data.len() as u16).to_be_bytes());
        }
        all.extend(data);
        _ = out.write_all(&all);
    }

    pub fn say(out: &mut TcpStream, event: &Value) {
        let text = event.to_string();
        // In two parts, with a question in between whether the other one is still there
        let (a, b) = text.as_bytes().split_at(text.len() / 2);
        put(out, 1, false, a);
        put(out, 9, true, b"there?");
        put(out, 0, true, b);
    }
}

/// A server with a line for texts. `act` answers one question on it.
fn texts(act: impl Fn(usize, &Value, &mut TcpStream) -> bool + Send + Sync + 'static) -> Server {
    let many = AtomicUsize::new(0);
    Server::new(move |_, (first, headers, _), out| {
        if !first.starts_with("GET /v1/responses") {
            whole(out, 200, "application/json", "", "{\"way\": \"usual\"}");
            return true;
        }
        other::greet(headers, out);
        let mut from = out.try_clone().expect("a second handle");
        while let Some((kind, data)) = other::frame(&mut from) {
            match kind {
                1 => {
                    let n = many.fetch_add(1, Ordering::SeqCst) + 1;
                    let asked = serde_json::from_slice(&data).expect("JSON");
                    if !act(n, &asked, out) {
                        // Whatever is still on its way is read first. Otherwise Windows takes the last words back
                        _ = from.set_read_timeout(Some(Duration::from_millis(150)));
                        while other::frame(&mut from).is_some() {}
                        return false;
                    }
                }
                9 => other::put(out, 10, true, &data),
                8 => return false,
                _ => {}
            }
        }
        false
    })
}

fn respond(
    line: &Kept,
    server: &Server,
    body: &Value,
) -> (Result<Value, xenode_cloud::Trouble>, Vec<String>) {
    let mut heard = Vec::new();
    let result = line.exchange(
        &server.base,
        "/responses",
        &headers(),
        Some(body),
        &mut |text| heard.push(text.to_owned()),
    );
    (result, heard)
}

#[test]
fn over_an_open_line_the_words_come_at_once() {
    let server = texts(|n, asked, out| {
        assert_eq!(
            (&asked["type"], &asked["model"]),
            (&json!("response.create"), &json!("luna"))
        );
        for said in ["now: Save\n", "done: It is saved"] {
            other::say(
                out,
                &json!({"type": "response.output_text.delta", "output_index": 0, "delta": said}),
            );
        }
        other::say(out, &json!({"type": "response.output_text.done"}));
        other::say(
            out,
            &json!({"type": "response.completed", "response": {"status": "completed", "n": n}}),
        );
        true
    });
    let line = Kept::new(true);
    line.open(&server.base, Some(&headers()));
    assert!(line.is_open() && !line.is_opening());
    for n in 1..=3 {
        let (result, heard) = respond(&line, &server, &json!({"model": "luna"}));
        assert_eq!(result.expect("an answer")["n"], n);
        assert_eq!(
            heard,
            [
                "now: Save\n",
                "now: Save\ndone: It is saved",
                "now: Save\ndone: It is saved\n"
            ]
        );
    }
    assert_eq!(server.lines(), 1, "one line for all of them");
}

#[test]
fn without_such_a_line_it_goes_the_usual_way() {
    let server = Server::new(|_, (first, ..), out| {
        if first.starts_with("GET") {
            whole(out, 404, "text/plain", "", "no");
        } else {
            whole(out, 200, "application/json", "", "{\"way\": \"usual\"}");
        }
        true
    });
    let line = Kept::new(true);
    for _ in 0..2 {
        assert_eq!(
            respond(&line, &server, &json!({})).0.expect("an answer")["way"],
            "usual"
        );
    }
    let greetings = server
        .asked()
        .iter()
        .filter(|one| one.0.starts_with("GET"))
        .count();
    assert_eq!(
        greetings, 1,
        "this address has none, and is not asked again"
    );
}

#[test]
fn a_line_that_has_lived_too_long_is_opened_anew() {
    let server = texts(|n, _, out| {
        if n == 2 {
            other::say(
                out,
                &json!({"type": "error", "error": {"code": "websocket_connection_limit_reached"}}),
            );
            return false;
        }
        other::say(
            out,
            &json!({"type": "response.completed", "response": {"n": n}}),
        );
        true
    });
    let line = Kept::new(true);
    assert_eq!(
        respond(&line, &server, &json!({})).0.expect("an answer")["n"],
        1
    );
    assert_eq!(
        respond(&line, &server, &json!({})).0.expect("an answer")["n"],
        3
    );
    assert_eq!(server.lines(), 2);
}

#[test]
fn a_refusal_over_the_open_line() {
    let server = texts(|_, _, out| {
        other::say(
            out,
            &json!({"type": "error", "status": 429, "error": {"code": "rate_limit_exceeded", "message": "slow down"}}),
        );
        false
    });
    let trouble = respond(&Kept::new(true), &server, &json!({}))
        .0
        .expect_err("no answer");
    assert_eq!((trouble.code, trouble.http), ("rate_limit", Some(429)));
}

#[test]
fn a_model_at_home_is_tested_with_a_picture() {
    // It says where the spot is by looking for it: here it only knows the middle of where spots can be
    let server = Server::new(|_, (_, _, body), out| {
        let content = &body["messages"][1]["content"];
        assert!(
            content[1]["image_url"]["url"]
                .as_str()
                .expect("a picture")
                .starts_with("data:image/jpeg;base64,/9j/")
        );
        let said = json!({"choices": [{"message": {"content": "no picture here"}, "finish_reason": "stop"}], "usage": {"prompt_tokens": 7}});
        whole(out, 200, "application/json", "", &said.to_string());
        true
    });
    let client = Client::new("local", &server.base, &Once)
        .expect("a client")
        .with_key("none");
    let found = xenode_cloud::sight::eyesight(&client, "blind").expect("an answer");
    assert_eq!(
        (&found["sight"], &found["usage"]["input"]),
        (&json!("none"), &json!(14))
    );
    let question = Question {
        model: "bad model",
        ..Question::default()
    };
    assert!(client.generate(&question, &mut |_| {}).is_err());
}

/// A new line takes more than a second. Nobody waits for that while one is there: also one that is only being looked at is free. The class `Line` of
/// test_codex.py.
#[test]
fn a_line_that_is_being_checked_is_no_busy_one() {
    let server = Server::new(|_, (_, headers, _), out| {
        thread::sleep(Duration::from_millis(100));
        other::greet(headers, out);
        let mut from = out.try_clone().expect("a second handle");
        while let Some((kind, data)) = other::frame(&mut from) {
            if kind == 9 {
                thread::sleep(Duration::from_millis(400)); // the other side answers after a moment
                other::put(out, 10, true, &data);
            }
        }
        false
    });
    let line = Arc::new(Kept::new(true));
    assert!(line.is_free());
    // Somebody begins to speak, and right after it the task begins
    let both: Vec<_> = (0..2)
        .map(|_| {
            let (line, base) = (line.clone(), server.base.clone());
            thread::spawn(move || line.open(&base, Some(&headers())))
        })
        .collect();
    let (mut seen, mut free) = (0, 0);
    while !both.iter().all(|one| one.is_finished()) {
        let opening = line.is_opening();
        free += usize::from(line.is_free());
        seen += 1;
        assert!(line.is_free() || !opening, "it counts as a busy one");
        thread::sleep(Duration::from_millis(5));
    }
    assert!(seen > 20 && free >= seen - 1, "{free} of {seen}");
    both.into_iter()
        .for_each(|one| one.join().expect("it is open"));
    assert!(line.is_open() && line.is_free() && !line.is_opening());
    assert_eq!(server.lines(), 1, "one line for both");
}
