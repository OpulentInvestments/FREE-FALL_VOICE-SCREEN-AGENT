//! The line to the desk, as the task sees it: what it tells, what the user says meanwhile, and the answers of the AI.

use crate::{Order, runs::Runs};
use base64::{Engine, engine::general_purpose::STANDARD};
use serde_json::{Map, Value, json};
use std::{
    collections::HashMap,
    io::Write,
    sync::{
        Arc, Condvar, Mutex, MutexGuard, PoisonError,
        atomic::{AtomicBool, AtomicU64, Ordering::SeqCst},
    },
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};
use xenode_agent::{Desk, Question, Secret, Silence, desk::Early};
use xenode_hands::{Halt, Line, said, watch::Place, world::World};
use xenode_mind::veil::Veil;
use xenode_py::Str;

/// Seconds that somebody waits for the AI.
const ANSWER: f64 = 110.0;
/// For an answer to a question that the user has spoken into.
const LATE: f64 = 6.0;
/// For a yes or a no.
const YES: f64 = 330.0;
/// For the drawn pointer, until it has arrived.
const FLIGHT: f64 = 3.0;

#[derive(Default)]
struct State {
    /// What the user has answered to a question with yes or no.
    answers: HashMap<String, bool>,
    replies: HashMap<String, Value>,
    /// Questions that the user has spoken into, with their answers once these come.
    dropped: HashMap<String, Option<Value>>,
    /// What the user has read out for a field while the task runs. It goes into that field and nowhere else.
    secrets: Vec<Secret>,
    /// Answers that are still being written, as far as they have come.
    parts: HashMap<String, String>,
    talking: bool,
    speaking: bool,
    words: Vec<String>,
    heard: usize,
    landings: HashMap<String, bool>,
}

pub struct Control {
    now: Mutex<State>,
    changed: Condvar,
    stopped: AtomicBool,
    out: Mutex<Box<dyn Write + Send>>,
    runs: Mutex<Option<Runs>>,
    world: Arc<dyn World>,
    count: AtomicU64,
    /// The desk, for its own question: a click there is the answer to it, and no hand that takes over.
    own: AtomicU64,
    asks: AtomicBool,
    flies: AtomicBool,
    veil: Mutex<Veil>,
    /// Where the user plays with the mouse while the task looks on: a click there does not end it.
    board: Mutex<Option<[i32; 4]>>,
}

fn text(message: &Value, name: &str) -> String {
    message[name].as_str().unwrap_or("").to_owned()
}

impl Control {
    pub fn new(world: Arc<dyn World>, out: Box<dyn Write + Send>) -> Arc<Control> {
        Arc::new(Control {
            now: Mutex::default(),
            changed: Condvar::new(),
            stopped: AtomicBool::new(false),
            out: Mutex::new(out),
            runs: Mutex::new(None),
            world,
            count: AtomicU64::new(0),
            own: AtomicU64::new(0),
            asks: AtomicBool::new(false),
            flies: AtomicBool::new(false),
            veil: Mutex::default(),
            board: Mutex::default(),
        })
    }

    /// The task is here.
    pub fn begin(&self, order: &Order) {
        self.own.store(order.own.into(), SeqCst);
        self.flies.store(order.flight, SeqCst);
        lock(&self.veil).clone_from(&order.veil);
        self.world.veil(&order.veil);
        if order.log {
            *lock(&self.runs) = Runs::begin();
        }
    }

    fn state(&self) -> MutexGuard<'_, State> {
        lock(&self.now)
    }

    fn token(&self) -> String {
        format!("{}-{}", std::process::id(), self.count.fetch_add(1, SeqCst))
    }

    /// Everything ends now.
    pub fn stop(&self) {
        self.stopped.store(true, SeqCst);
        drop(self.state()); // whoever has just looked is waiting by now
        self.changed.notify_all();
    }

    /// One line from the desk.
    pub fn take(&self, message: &Value) {
        let id = text(message, "id");
        let command = text(message, "cmd");
        if command == "stop" {
            return self.stop();
        }
        let mut now = self.state();
        let quiet = |now: &mut State| (now.talking, now.speaking) = (false, false);
        match &*command {
            "landed" => _ = now.landings.insert(id, message["ok"] == true),
            "confirm" => _ = now.answers.insert(id, message["ok"] == true),
            // The answer to a question from before the user spoke counts only when their words change nothing
            "reply" => match now.dropped.get_mut(&id) {
                Some(late) => *late = Some(message.clone()),
                None => _ = now.replies.insert(id, message.clone()),
            },
            "secret" => {
                now.secrets
                    .push(serde_json::from_value(message.clone()).unwrap_or_default());
                quiet(&mut now);
            }
            "part" => _ = now.parts.insert(id, text(message, "text")),
            "hold" | "go" => {
                now.talking = command == "hold";
                now.speaking = now.talking && (message["words"] == true || now.speaking);
            }
            "said" => {
                now.words.push(text(message, "text"));
                quiet(&mut now);
            }
            _ => {}
        }
        drop(now);
        self.changed.notify_all();
    }

    /// Wait until something is so, a stop, or the end of the time. Gives back the state as it is then.
    fn until(
        &self,
        end: Instant,
        mut is_so: impl FnMut(&mut State) -> bool,
    ) -> MutexGuard<'_, State> {
        let mut now = self.state();
        while !is_so(&mut now) && !self.stopped() {
            let left = end.saturating_duration_since(Instant::now());
            if left.is_zero() {
                break;
            }
            now = self
                .changed
                .wait_timeout(now, left)
                .unwrap_or_else(PoisonError::into_inner)
                .0;
        }
        now
    }

    /// The end of the task.
    pub fn result(&self, more: Map<String, Value>) {
        self.emit("result", more);
    }
}

fn lock<T>(what: &Mutex<T>) -> MutexGuard<'_, T> {
    what.lock().unwrap_or_else(PoisonError::into_inner)
}

fn seconds(many: f64) -> Instant {
    Instant::now() + Duration::from_secs_f64(many)
}

fn millis(since: Instant) -> i64 {
    since.elapsed().as_millis() as i64
}

impl Line for Control {
    fn emit(&self, event: &str, mut more: Map<String, Value>) {
        let veil = lock(&self.veil).clone();
        if !veil.is_empty() {
            for (name, value) in &mut more {
                if name != "image" {
                    cover(&veil, value);
                }
            }
        }
        let now = SystemTime::now().duration_since(UNIX_EPOCH);
        let now = now.unwrap_or_default().as_millis() as f64 / 1000.0;
        more.insert("t".into(), now.into());
        if let Some(runs) = &mut *lock(&self.runs) {
            runs.write(event, &more);
        }
        more.insert("ev".into(), event.into());
        let mut line = Value::Object(more).to_string();
        line.push('\n');
        let mut out = lock(&self.out);
        // When nobody reads it any more, the other end of the line is closed as well, and that is a stop
        _ = out.write_all(line.as_bytes()).and_then(|()| out.flush());
    }

    fn stopped(&self) -> bool {
        self.stopped.load(SeqCst)
    }

    fn flight(&self, x: i32, y: i32, verb: &str) -> bool {
        let mut more = said([("x", x.into()), ("y", y.into()), ("verb", verb.into())]);
        if !self.flies.load(SeqCst) {
            self.emit("target", more);
            return true;
        }
        let token = self.token();
        more.insert("flight".into(), token.clone().into());
        self.emit("target", more);
        let mut now = self.until(seconds(FLIGHT), |now| now.landings.contains_key(&token));
        now.landings.remove(&token).unwrap_or(false)
    }

    fn permit(&self, what: &str, why: &str) -> bool {
        let token = self.token();
        let front = self.world.foreground();
        self.asks.store(true, SeqCst);
        self.emit(
            "confirm",
            said([
                ("id", token.clone().into()),
                ("summary", what.into()),
                ("reason", why.into()),
                ("app", front.map_or("".into(), |w| w.app().into())),
            ]),
        );
        let yes = self
            .until(seconds(YES), |now| now.answers.contains_key(&token))
            .answers
            .remove(&token);
        self.asks.store(false, SeqCst);
        yes == Some(true) && !self.stopped()
    }

    fn message(&self, name: &str) -> Option<Value> {
        self.state().replies.remove(name)
    }
}

impl Desk for Control {
    fn talking(&self) -> bool {
        self.state().talking
    }

    fn speaking(&self) -> bool {
        self.state().speaking
    }

    fn hush(&self) {
        self.state().talking = false;
    }

    fn has_words(&self) -> bool {
        !self.state().words.is_empty()
    }

    fn has_secrets(&self) -> bool {
        !self.state().secrets.is_empty()
    }

    fn wait(&self, many: f64) {
        let now = self.state();
        let end = Duration::from_secs_f64(many);
        drop(self.changed.wait_timeout(now, end));
    }

    fn taken(&self) -> Vec<String> {
        let mut now = self.state();
        let words = std::mem::take(&mut now.words);
        now.heard += words.len();
        words
    }

    fn handed(&self) -> Vec<Secret> {
        std::mem::take(&mut self.state().secrets)
    }

    fn heard(&self) -> usize {
        self.state().heard
    }

    /// When the user says something meanwhile, the answer to “see” is about how things were before, and nobody waits for it.
    fn ask(&self, q: &Question, mut early: Option<Early>) -> Result<String, Silence> {
        let (token, began, sees) = (self.token(), Instant::now(), q.kind == "see");
        let mut more = said([
            ("id", token.clone().into()),
            ("text", q.text.into()),
            ("use", q.kind.into()),
            ("effort", q.effort.into()),
        ]);
        if let Some(photo) = q.photo {
            more.insert("image".into(), STANDARD.encode(&photo.jpeg).into());
        }
        if let Some(parts) = &q.parts {
            more.insert("parts".into(), json!(parts));
        }
        self.emit("ask", more);
        let spoken = |now: &State| sees && !(now.words.is_empty() && now.secrets.is_empty());
        let end = began + Duration::from_secs_f64(ANSWER);
        let mut first = 0; // after how many milliseconds the first line of the answer was there
        let (reply, broken) = loop {
            let mut now = self.until(end, |now| {
                now.replies.contains_key(&token)
                    || spoken(now)
                    || early.is_some() && now.parts.contains_key(&token)
            });
            let part = now.parts.remove(&token).unwrap_or_default();
            let over = now.replies.contains_key(&token) || spoken(&now) || self.stopped();
            if over || part.is_empty() {
                now.parts.clear();
                let reply = now.replies.remove(&token);
                if reply.is_none() {
                    now.dropped = HashMap::from([(token.clone(), None)]);
                }
                break (reply, spoken(&now));
            }
            drop(now);
            if first == 0 {
                first = millis(began);
            }
            if let Some(early) = &mut early {
                early(&part)?;
            }
        };
        let calls = reply.as_ref().and_then(|reply| reply["tool"].as_i64());
        self.emit(
            "infer",
            said([
                ("ms", millis(began).into()),
                ("start", first.into()),
                ("role", "controls".into()),
                ("calls", calls.unwrap_or(0).into()),
            ]),
        );
        if self.stopped() {
            return Err(Halt::Stopped.into());
        }
        let Some(reply) = reply else {
            if broken {
                return Err(Silence::Spoken(token));
            }
            return Err(silent(""));
        };
        match text(&reply, "text") {
            answer if answer.is_empty() => Err(silent(&text(&reply, "error"))),
            answer => Ok(answer),
        }
    }

    fn later(&self, token: &str) -> String {
        let there = |now: &State| now.dropped.get(token).is_some_and(Option::is_some);
        let mut now = self.until(seconds(LATE), |now| there(now) || !now.words.is_empty());
        let reply = now.dropped.remove(token).flatten();
        reply.map_or(String::new(), |reply| text(&reply, "text"))
    }

    fn hide(&self, secret: &str) {
        let mut veil = lock(&self.veil);
        veil.hide(secret);
        self.world.veil(&veil);
    }

    fn leaves(&self, board: Option<[i32; 4]>) {
        *lock(&self.board) = board;
    }
}

/// Nothing goes over the line with something in it that the user has read out for a field.
fn cover(veil: &Veil, value: &mut Value) {
    match value {
        Value::String(text) => *text = veil.cover(text),
        Value::Array(all) => all.iter_mut().for_each(|one| cover(veil, one)),
        Value::Object(all) => all.values_mut().for_each(|one| cover(veil, one)),
        _ => {}
    }
}

fn silent(why: &str) -> Silence {
    let why = if why.is_empty() {
        "the model did not answer"
    } else {
        why
    };
    Halt::Unexpected {
        why: why.rstrip(".").to_owned(),
        sign_in: false,
    }
    .into()
}

/// For the watch over the mouse and the keyboard: the own question of the desk may be answered.
pub struct Own(pub Arc<Control>);

impl Own {
    fn mine(&self, pid: impl FnOnce() -> Option<u32>) -> bool {
        let own = self.0.own.load(SeqCst);
        self.0.asks.load(SeqCst) && own != 0 && pid().is_some_and(|pid| u64::from(pid) == own)
    }
}

impl Place for Own {
    fn mouse_allowed(&self) -> bool {
        let (x, y) = self.0.world.cursor();
        let inside = |[l, t, r, b]: &[i32; 4]| (*l..*r).contains(&x) && (*t..*b).contains(&y);
        self.mine(|| Some(self.0.world.window_at(x, y)?.pid))
            || lock(&self.0.board).as_ref().is_some_and(inside)
    }

    fn keys_allowed(&self) -> bool {
        self.mine(|| Some(self.0.world.foreground()?.pid))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use xenode_hands::watch::{Act, Judge};
    use xenode_theatre::{Effect, Piece, Theatre};

    /// The user makes their moves with their own mouse while an arrow is shown: a click on the board ends nothing. Everything else does.
    #[test]
    fn a_click_on_the_board_does_not_end_the_task() {
        let piece: Piece = serde_json::from_value(json!({
            "windows": [{"hwnd": 5, "title": "Chess", "exe": "chess.exe", "cls": "Chess", "pid": 50, "rect": [0, 0, 1000, 700], "page": "none"}],
            "front": 5, "cursor": [210, 110], "screen": [0, 0, 1280, 800], "pages": {"none": {"rows": []}},
        }))
        .expect("a piece");
        let stage = Arc::new(Theatre::new(piece));
        let control = Control::new(stage.clone(), Box::new(std::io::sink()));
        let mut judge = Judge::new(Box::new(Own(control.clone())));
        let mut click = |x, y| {
            stage.stage().happens(Effect::Pointer(x, y));
            judge.heard(Act::Button, false, 0.0).is_some()
        };
        assert!(click(400, 300), "no board is played on");
        control.leaves(Some([210, 110, 722, 622]));
        for (x, y, ends) in [
            (210, 110, false),
            (721, 621, false),
            (722, 300, true),
            (400, 622, true),
            (209, 300, true),
        ] {
            assert_eq!(click(x, y), ends, "{x} {y}");
        }
        control.leaves(None);
        assert!(click(400, 300), "the arrow is gone");
        control.leaves(Some([210, 110, 722, 622]));
        assert!(!click(400, 300));
        let key = Act::Key {
            code: 0x41,
            flags: 0,
        };
        assert!(judge.heard(key, false, 0.0).is_some());
        assert!(judge.heard(Act::Wheel, false, 0.0).is_some());
    }
}
