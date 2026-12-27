//! One question to a provider, and what came back. Over a new line each time, or over one that stays open: a new secure line costs up to a
//! second, so it can be opened as soon as somebody begins to speak.

use crate::{
    error::Trouble,
    http::{self, Reply},
    line::{Line, Scissors, unknown, untrusted},
    socket::{No, Said, Socket},
};
use serde_json::{Value, json};
use std::{
    io::{self, ErrorKind},
    sync::{
        Mutex, MutexGuard, PoisonError,
        atomic::{AtomicBool, AtomicUsize, Ordering},
    },
    time::{Duration, Instant},
};
use xenode_py::{json::plain, re, url::Url};

/// Seconds. Measured on 2026-12-22: Gemini answered a valid request with a picture after 74 s under load. Giving up earlier throws away an
/// answer that was already paid for. Stop never waits for this.
const GENERATION: u64 = 100;
/// For a model at home, which may have to be loaded first.
const PATIENT: u64 = 300;
/// For a question that costs nothing.
const SHORT: u64 = 12;
const MOST: usize = 4 * 1024 * 1024;

pub type Headers = Vec<(String, String)>;
/// Is told the answer so far, whenever more of it has come.
pub type Hear<'a> = &'a mut dyn FnMut(&str);

pub trait Transport: Send + Sync {
    fn exchange(
        &self,
        base: &str,
        path: &str,
        headers: &Headers,
        body: Option<&Value>,
        hear: Hear,
    ) -> Result<Value, Trouble>;
    /// It takes an answer word by word.
    fn streams(&self) -> bool {
        false
    }
}

pub fn agent() -> String {
    format!("{}/{}", xenode_home::name(), env!("CARGO_PKG_VERSION"))
}

/// Turn the details of a refusal for too many questions into plain words. Only fields that are known are read.
pub fn quota(raw: &[u8], after: Option<&str>) -> (String, &'static str, Option<u64>) {
    let whole = |text: &str| {
        text.split('.')
            .next()
            .and_then(|one| one.parse::<u64>().ok())
    };
    let mut seconds = after
        .filter(|one| re!(r"\d{1,7}(?:\.\d+)?").is(one))
        .and_then(whole)
        .map(|one| one + 1);
    let (mut daily, mut limit): (Option<&str>, Option<u64>) = (None, None);
    let error = serde_json::from_slice::<Value>(raw)
        .map(|all| all["error"].clone())
        .unwrap_or_default();
    if re!(r"\((?:TPD|RPD)\)").has(error["message"].as_str().unwrap_or("")) {
        daily = Some(""); // Groq
    }
    for detail in error["details"].as_array().into_iter().flatten() {
        for item in detail["violations"].as_array().into_iter().flatten() {
            let name = item["quotaId"].as_str().unwrap_or("");
            if name.contains("PerDay") {
                daily = Some(if name.contains("FreeTier") {
                    "free "
                } else {
                    ""
                });
                let value = &item["quotaValue"];
                limit = value
                    .as_str()
                    .and_then(|one| one.parse().ok())
                    .or(value.as_u64());
            }
        }
        let wait = detail["retryDelay"].as_str().unwrap_or("");
        if let Some(found) = re!(r"(\d{1,7})(?:\.\d+)?s").full(wait) {
            seconds = found.g(1).parse().ok();
        }
    }
    let round = |value: u64, by: f64| (value as f64 / by).round_ties_even() as u64;
    let again = match seconds {
        None => "Try again later.".to_owned(),
        Some(one) if one < 120 => format!("Try again in {one} seconds."),
        Some(one) if one < 7200 => format!("Try again in about {} minutes.", round(one, 60.0)),
        Some(one) => format!("It resets in about {} hours.", round(one, 3600.0)),
    };
    let Some(daily) = daily else {
        return (
            format!("Provider rate limit reached. {again}"),
            "rate_limit",
            seconds,
        );
    };
    let size = limit
        .filter(|one| *one > 0)
        .map_or(String::new(), |one| format!(" of {one} requests"));
    (
        format!("Today's {daily}limit{size} for this model is used up. {again}"),
        "daily_quota",
        seconds,
    )
}

/// What to tell the user about an answer that is none.
pub fn refusal(status: u16, detail: &[u8], after: Option<&str>) -> Trouble {
    use crate::error::NO_ACCESS;
    let begin = String::from_utf8_lossy(&detail[..detail.len().min(4096)]).into_owned();
    let mut trouble = match status {
        429 => {
            let (text, code, wait) = quota(detail, after);
            Trouble {
                retry: wait,
                ..Trouble::new(&text, code)
            }
        }
        401 => Trouble::new(NO_ACCESS, "no_access").detail("Credentials were rejected."),
        403 => Trouble::new(NO_ACCESS, "no_access").detail("Access is forbidden."),
        402 => Trouble::new(
            "Your account at the AI provider is out of credit. Add some on their website, or choose another AI in the settings.",
            "no_credit",
        ),
        300..=399 => Trouble::new("Provider redirect blocked.", "redirect"),
        400 if begin.contains("prompt_cache") => {
            Trouble::new("Request or model is incompatible.", "cache_option")
        }
        400 if re!(r"content_(?:filter|policy)").has(&begin) => {
            Trouble::new("The provider blocked this request.", "provider_blocked")
        }
        400 => Trouble::new("Request or model is incompatible.", "http_error"),
        404 => Trouble::new("Model or endpoint is unavailable.", "http_error"),
        503 => Trouble::new(
            "The model is overloaded at the provider. Try again shortly.",
            "overloaded",
        ),
        _ => Trouble::new(&format!("Provider HTTP error ({status})."), "http_error"),
    };
    trouble.http = Some(status);
    trouble
}

pub fn unreachable(cause: &io::Error) -> Trouble {
    if untrusted(cause) {
        return Trouble::new("The provider TLS certificate could not be verified.", "tls");
    }
    let (text, code) = if unknown(cause) {
        ("Could not resolve the provider's hostname.", "dns")
    } else if cause.kind() == ErrorKind::TimedOut {
        ("The provider connection timed out.", "timeout")
    } else {
        ("Could not reach the provider over HTTPS.", "network")
    };
    Trouble {
        lost: true,
        ..Trouble::new(text, code)
    }
}

/// The host with its port, the path before everything that is asked there, and whether it is encrypted.
fn place(base: &str) -> (String, String, bool) {
    let url = Url::split(base).unwrap_or_default();
    (url.netloc.clone(), url.path.clone(), url.scheme != "http")
}

fn send(
    line: &mut Line,
    base: &str,
    path: &str,
    headers: &Headers,
    body: Option<&[u8]>,
) -> io::Result<()> {
    let (host, before, _) = place(base);
    let agent = agent();
    let mut all = vec![
        ("Accept", "application/json"),
        ("Content-Type", "application/json"),
        ("User-Agent", &agent),
    ];
    all.extend(
        headers
            .iter()
            .map(|(name, value)| (name.as_str(), value.as_str())),
    );
    let how = if body.is_some() { "POST" } else { "GET" };
    http::ask(line, how, &host, &format!("{before}{path}"), &all, body)
}

/// What an answer says, or why it says nothing.
fn read(raw: &[u8]) -> Result<Value, Trouble> {
    let value = serde_json::from_slice::<Value>(raw)
        .map_err(|_| Trouble::new("Provider returned invalid JSON.", "bad_json"))?;
    if value.is_object() || value.is_array() {
        Ok(value)
    } else {
        Err(Trouble::new(
            "Unexpected provider response.",
            "bad_response",
        ))
    }
}

/// Over a new line, which is closed afterwards.
#[derive(Clone, Copy, Debug, Default)]
pub struct Once;

impl Transport for Once {
    fn exchange(
        &self,
        base: &str,
        path: &str,
        headers: &Headers,
        body: Option<&Value>,
        _: Hear,
    ) -> Result<Value, Trouble> {
        let (host, _, encrypted) = place(base);
        let wait = match body {
            None => SHORT,
            Some(_) if encrypted => GENERATION,
            Some(_) => PATIENT,
        };
        let data = body.map(|one| plain(one).into_bytes());
        let ask = || -> io::Result<(Reply, Vec<u8>)> {
            let mut line = Line::connect(&host, encrypted, Duration::from_secs(wait))?;
            send(&mut line, base, path, headers, data.as_deref())?;
            let mut reply = http::answer(&mut line, false)?;
            // Of a refusal only the one for too many questions is looked at
            let raw = match reply.status {
                200..=299 => reply.read(&mut line, MOST)?,
                429 => reply.read(&mut line, 65536).unwrap_or_default(),
                _ => Vec::new(),
            };
            Ok((reply, raw))
        };
        match ask() {
            Err(error) if error.kind() == ErrorKind::FileTooLarge => Err(Trouble::new(
                "Provider response exceeded the size limit.",
                "too_large",
            )),
            Err(error) => Err(unreachable(&error)),
            Ok((reply, raw)) if (200..300).contains(&reply.status) => read(&raw),
            Ok((reply, raw)) => Err(refusal(reply.status, &raw, reply.header("retry-after"))),
        }
    }
}

struct Open {
    line: Line,
    host: String,
    encrypted: bool,
    used: Instant,
}

struct Wire {
    socket: Socket,
    base: String,
    born: Instant,
}

#[derive(Default)]
struct Lines {
    kept: Option<Open>,
    /// The open line for texts, for those who have one.
    wire: Option<Wire>,
    asked: Option<Instant>,
}

/// Over a line that stays open between two questions. With `words` it is a WebSocket when the other side has one: there a question needs no new
/// greeting, and the answer comes word by word. That is a tenth of a second less for each question. Whatever that line cannot do goes the normal
/// way.
///
/// Nothing is asked to be stored. The other side remembers the last answer of a line as long as it is open, so it is closed after a few minutes
/// without a question, and opened again as soon as somebody begins to speak.
pub struct Kept {
    lines: Mutex<Lines>,
    words: bool,
    /// This address has a line for texts.
    able: AtomicBool,
    /// So many are just opening it, or looking whether it is still there. A question may wait for that: a new line takes ten times as long.
    opening: AtomicUsize,
    /// A question is on its way over it.
    pub taken: AtomicBool,
    cut: Mutex<Option<Scissors>>,
    /// Seconds until the first sign of life of an answer that is written word by word. Of a thousand three never came, while the same question on
    /// a new line took one second.
    silent: f64,
}

/// Seconds after which the other side may have hung up already.
const REST: f64 = 50.0;
/// The other side ends a line for texts after an hour.
const LIFE: f64 = 50.0 * 60.0;
/// Seconds without a question, after which it is closed.
const QUIET: f64 = 240.0;
/// Seconds that connecting to it may take.
const DIAL: u64 = 30;

enum Way {
    Done(Value),
    Failed(Trouble),
    /// The normal way is to be taken.
    Other,
}

impl Kept {
    pub fn new(words: bool) -> Kept {
        Kept {
            lines: Mutex::default(),
            words,
            able: AtomicBool::new(true),
            opening: AtomicUsize::new(0),
            taken: AtomicBool::new(false),
            cut: Mutex::default(),
            silent: 6.0,
        }
    }

    /// For tests: another patience.
    pub fn silent(mut self, seconds: f64) -> Kept {
        self.silent = seconds;
        self
    }

    fn lines(&self) -> MutexGuard<'_, Lines> {
        self.lines.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// When somebody begins to speak and when the task begins, the same line is opened. The first one to be done must not say that it is ready
    /// for both.
    pub fn is_opening(&self) -> bool {
        self.opening.load(Ordering::SeqCst) > 0
    }

    /// It has a line for texts beside the normal one.
    pub fn has_words(&self) -> bool {
        self.words
    }

    /// Nobody waits for an answer on it. One that is just being opened, or looked at, is free as well.
    pub fn is_free(&self) -> bool {
        !self.taken.load(Ordering::SeqCst) && (self.is_opening() || self.lines.try_lock().is_ok())
    }

    /// Whether a question could go at once.
    pub fn is_open(&self) -> bool {
        self.lines
            .try_lock()
            .is_ok_and(|lines| lines.wire.is_some() || lines.kept.is_some())
    }

    /// Connect ahead of time. `headers`: with the key, without which only the normal way can be opened.
    pub fn open(&self, base: &str, headers: Option<&Headers>) {
        self.opening.fetch_add(1, Ordering::SeqCst);
        let mut lines = self.lines();
        match headers.filter(|_| self.words && self.able.load(Ordering::SeqCst)) {
            Some(headers) => {
                let new = self.dial(&mut lines, base, headers);
                let there = |lines: &mut Lines| {
                    lines
                        .wire
                        .as_mut()
                        .is_some_and(|one| one.socket.answers(Duration::from_secs(1)))
                };
                if matches!(new, Ok(false)) && !there(&mut lines) {
                    self.hang_up(&mut lines);
                    _ = self.dial(&mut lines, base, headers); // the question itself will report it
                }
                lines.asked = Some(Instant::now());
            }
            None => {
                let (host, _, encrypted) = place(base);
                if self.line(&mut lines, &host, encrypted).is_err() {
                    lines.kept = None;
                }
            }
        }
        drop(lines);
        self.opening.fetch_sub(1, Ordering::SeqCst);
    }

    /// Nobody waits for the answer any more. Whoever reads it hears that at once.
    pub fn cut(&self) {
        if let Some(scissors) = self
            .cut
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .take()
        {
            scissors.cut();
        }
    }

    /// To be called now and then: a line for texts that nobody has used for a while is closed.
    pub fn tidy(&self) {
        if let Ok(mut lines) = self.lines.try_lock()
            && lines
                .asked
                .is_some_and(|one| one.elapsed().as_secs_f64() > QUIET)
        {
            self.hang_up(&mut lines);
            lines.asked = None;
        }
    }

    pub fn close(&self) {
        let mut lines = self.lines();
        lines.kept = None;
        self.hang_up(&mut lines);
    }

    fn hang_up(&self, lines: &mut Lines) {
        if let Some(wire) = lines.wire.take() {
            wire.socket.close();
        }
    }

    fn hold(&self, scissors: io::Result<Scissors>) {
        *self.cut.lock().unwrap_or_else(PoisonError::into_inner) = scissors.ok();
    }

    /// Whether the line is new.
    fn line(&self, lines: &mut Lines, host: &str, encrypted: bool) -> io::Result<bool> {
        if let Some(one) = &lines.kept
            && one.host == host
            && one.encrypted == encrypted
            && one.used.elapsed().as_secs_f64() < REST
        {
            return Ok(false);
        }
        lines.kept = None;
        let wait = Duration::from_secs(if encrypted { GENERATION } else { PATIENT });
        lines.kept = Some(Open {
            line: Line::connect(host, encrypted, wait)?,
            host: host.to_owned(),
            encrypted,
            used: Instant::now(),
        });
        Ok(true)
    }

    // ---- the line for texts

    /// Whether the line is new.
    fn dial(&self, lines: &mut Lines, base: &str, headers: &Headers) -> Result<bool, No> {
        if let Some(one) = &mut lines.wire
            && one.base == base
            && one.born.elapsed().as_secs_f64() < LIFE
            && one.socket.alive()
        {
            return Ok(false);
        }
        self.hang_up(lines);
        let (host, before, encrypted) = place(base);
        let agent = agent();
        let mut all = vec![("User-Agent", agent.as_str())];
        all.extend(
            headers
                .iter()
                .map(|(name, value)| (name.as_str(), value.as_str())),
        );
        let path = format!("{before}/responses");
        let socket = Socket::open(&host, &path, encrypted, &all, Duration::from_secs(DIAL))?;
        lines.wire = Some(Wire {
            socket,
            base: base.to_owned(),
            born: Instant::now(),
        });
        Ok(true)
    }

    fn talk(
        &self,
        lines: &mut Lines,
        base: &str,
        headers: &Headers,
        body: &Value,
        hear: Hear,
    ) -> Way {
        let mut body = body.clone();
        body["type"] = json!("response.create");
        let text = plain(&body);
        loop {
            let new = match self.dial(lines, base, headers) {
                Ok(new) => new,
                Err(No::Refused(status)) => {
                    // A wrong key, or a server that is too busy, may be over the next time
                    let again =
                        matches!(status, 301 | 302 | 303 | 307 | 308 | 401 | 403 | 408 | 429)
                            || status >= 500;
                    self.able.store(again, Ordering::SeqCst);
                    return Way::Other;
                }
                Err(_) => return Way::Other, // the normal way tells what is wrong
            };
            let Some(wire) = &mut lines.wire else {
                return Way::Other;
            };
            self.hold(wire.socket.scissors());
            wire.socket.set_wait(Duration::from_secs(DIAL));
            let result = wire
                .socket
                .say(&text)
                .and_then(|()| listen(&mut wire.socket, hear));
            match result {
                Ok(way) => {
                    if !matches!(way, Way::Done(_)) {
                        self.hang_up(lines); // after an error the other side closes it as well
                    }
                    return way;
                }
                Err(No::Broken(error)) if error.kind() == ErrorKind::TimedOut => {
                    self.hang_up(lines);
                    return Way::Failed(unreachable(&error));
                }
                // It hung up while it was resting: then the question goes over a new line
                Err(_) => {
                    self.hang_up(lines);
                    if new {
                        return Way::Other;
                    }
                }
            }
        }
    }

    // ---- the normal way

    fn usual(
        &self,
        lines: &mut Lines,
        base: &str,
        path: &str,
        headers: &Headers,
        body: Option<&Value>,
        hear: Hear,
    ) -> Result<Value, Trouble> {
        let (host, _, encrypted) = place(base);
        let data = body.map(|one| plain(one).into_bytes());
        // A model at home may have to be loaded first
        let mut hurry =
            body.is_some_and(|one| one["stream"] == true) && (encrypted || self.silent < 1.0);
        let lost = |lines: &mut Lines, error: &io::Error| {
            lines.kept = None;
            unreachable(error)
        };
        loop {
            let new = match self.line(lines, &host, encrypted) {
                Ok(new) => new,
                Err(error) => return Err(lost(lines, &error)),
            };
            let Some(one) = &mut lines.kept else { continue };
            let usual = Duration::from_secs(if encrypted { GENERATION } else { PATIENT });
            one.line.set_wait(if hurry {
                Duration::from_secs_f64(self.silent)
            } else {
                usual
            });
            self.hold(one.line.scissors());
            let answered = send(&mut one.line, base, path, headers, data.as_deref())
                .and_then(|()| http::answer(&mut one.line, false))
                .and_then(|mut reply| {
                    let words = reply
                        .header("content-type")
                        .is_some_and(|one| one.contains("event-stream"));
                    if reply.status == 200 && words {
                        return written(&mut reply, &mut one.line, usual, hear)
                            .map(|found| (reply, found));
                    }
                    one.line.set_wait(usual);
                    let raw = reply.read(&mut one.line, MOST + 1)?;
                    Ok((reply, Ok(Found::Raw(raw))))
                });
            match answered {
                Ok((reply, found)) => {
                    one.used = Instant::now();
                    let raw = match found {
                        Ok(Found::Written(value)) => {
                            if reply.closes || !reply.over() {
                                lines.kept = None;
                            }
                            return Ok(value);
                        }
                        Err(trouble) => {
                            lines.kept = None;
                            return Err(trouble);
                        }
                        Ok(Found::Raw(raw)) => raw,
                    };
                    let status = reply.status;
                    let after = reply.header("retry-after").map(str::to_owned);
                    if reply.closes {
                        lines.kept = None;
                    }
                    if status != 200 {
                        return Err(refusal(
                            status,
                            &raw[..raw.len().min(65536)],
                            after.as_deref(),
                        ));
                    }
                    if raw.len() > MOST {
                        return Err(Trouble::new(
                            "Unexpected provider response.",
                            "bad_response",
                        ));
                    }
                    return read(&raw);
                }
                Err(error) if error.kind() == ErrorKind::TimedOut && hurry => {
                    lines.kept = None;
                    hurry = false; // it got stuck there, and nothing of it was heard: once more, on a new line
                }
                // Hung up while it was resting: the request was never read, so it may be sent once more
                Err(error) if error.kind() != ErrorKind::TimedOut && !new => lines.kept = None,
                Err(error) => return Err(lost(lines, &error)),
            }
        }
    }
}

impl Transport for Kept {
    fn exchange(
        &self,
        base: &str,
        path: &str,
        headers: &Headers,
        body: Option<&Value>,
        hear: Hear,
    ) -> Result<Value, Trouble> {
        let mut lines = self.lines();
        if let Some(body) =
            body.filter(|_| self.words && path == "/responses" && self.able.load(Ordering::SeqCst))
        {
            let way = self.talk(&mut lines, base, headers, body, hear);
            lines.asked = Some(Instant::now());
            match way {
                Way::Done(value) => return Ok(value),
                Way::Failed(trouble) => return Err(trouble),
                Way::Other => {}
            }
        }
        let result = self.usual(&mut lines, base, path, headers, body, hear);
        *self.cut.lock().unwrap_or_else(PoisonError::into_inner) = None;
        result
    }

    fn streams(&self) -> bool {
        true
    }
}

enum Found {
    Written(Value),
    Raw(Vec<u8>),
}

/// An answer that comes word by word. It ends up the same as if it had come at once.
fn written(
    reply: &mut Reply,
    line: &mut Line,
    usual: Duration,
    hear: Hear,
) -> io::Result<Result<Found, Trouble>> {
    let (mut text, mut used, mut end, mut size, mut alive) =
        (String::new(), json!({}), Value::Null, 0, false);
    let wrong = || {
        Ok(Err(Trouble::new(
            "Provider returned invalid JSON.",
            "bad_json",
        )))
    };
    while let Some(one) = match reply.line(line, 1024 * 1024) {
        Err(error) if error.kind() == ErrorKind::FileTooLarge => return wrong(),
        other => other?,
    } {
        size += one.len();
        let data = one.strip_prefix(b"data:").map(<[u8]>::trim_ascii);
        if !alive && data.is_some() {
            alive = true;
            line.set_wait(usual);
        }
        if size > 32 * 1024 * 1024 {
            return Ok(Err(Trouble::new(
                "Provider response exceeded the size limit.",
                "too_large",
            )));
        }
        let Some(data) = data else { continue };
        if data == b"[DONE]" {
            _ = reply.read(line, 4096); // up to its end, so that the line can be used again
            break;
        }
        let Ok(event) = serde_json::from_slice::<Value>(data) else {
            return wrong();
        };
        if !event["error"].is_null() {
            let code = event["error"]["code"]
                .as_u64()
                .filter(|code| (400..600).contains(code));
            return Ok(Err(refusal(code.unwrap_or(500) as u16, b"", None)));
        }
        if event["usage"]
            .as_object()
            .is_some_and(|one| !one.is_empty())
        {
            used = event["usage"].clone();
        }
        if let Some(choice) = event["choices"].get(0) {
            let more = choice["delta"]["content"].as_str().unwrap_or("");
            text += more;
            let reason = &choice["finish_reason"];
            let ends = reason.as_str().is_some_and(|one| !one.is_empty());
            if ends {
                end = reason.clone();
            }
            if !more.is_empty() || text.is_empty() {
                hear(&text); // a thought has no words of the answer, but it is a sign of life
            }
            if ends && !text.is_empty() {
                hear(&format!("{text}\n")); // all of its lines are there. What is only bookkeeping follows
            }
        }
    }
    let whole =
        json!({"choices": [{"message": {"content": text}, "finish_reason": end}], "usage": used});
    Ok(Ok(Found::Written(whole)))
}

/// The answer over a line for texts.
fn listen(socket: &mut Socket, hear: Hear) -> Result<Way, No> {
    let (mut text, mut part) = (String::new(), None);
    loop {
        let Said::Text(event) = socket.hear()? else {
            continue;
        };
        let event: Value = serde_json::from_str(&event).map_err(|_| No::Closed)?;
        match event["type"].as_str().unwrap_or("") {
            "response.output_text.delta" => {
                let index = event["output_index"].as_i64();
                if part != Some(index) {
                    part = Some(index);
                    if !text.is_empty() {
                        text.push('\n');
                    }
                }
                text += event["delta"].as_str().unwrap_or("");
                hear(&text);
            }
            // All of its lines are there. What is only bookkeeping follows up to a second later
            "response.output_text.done" if !text.is_empty() => hear(&format!("{text}\n")),
            "response.completed" | "response.incomplete" => {
                return Ok(Way::Done(event["response"].clone()));
            }
            "response.failed" | "error" => return problem(&event),
            _ => {}
        }
    }
}

fn problem(event: &Value) -> Result<Way, No> {
    let error = [&event["error"], &event["response"]["error"]]
        .into_iter()
        .find(|one| one.is_object())
        .cloned()
        .unwrap_or(json!({}));
    let code = format!(
        "{} {}",
        error["code"].as_str().unwrap_or(""),
        error["type"].as_str().unwrap_or("")
    );
    if code.contains("websocket") {
        return Err(No::Closed); // it has lived for too long
    }
    let status = event["status"]
        .as_u64()
        .filter(|one| *one >= 400)
        .unwrap_or_else(|| {
            if re!("rate|quota|too_many", "i").has(&code) {
                429
            } else if re!("not_?found", "i").has(&code) {
                404
            } else if code.contains("invalid") {
                400
            } else {
                500
            }
        });
    let detail = plain(&json!({ "error": error }));
    Ok(Way::Failed(refusal(status as u16, detail.as_bytes(), None)))
}
