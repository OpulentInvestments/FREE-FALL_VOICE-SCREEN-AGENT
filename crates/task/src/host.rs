//! One task from its order to its result: a plain command that Windows carries out alone, a single step, or the AI that sees the screen.

use crate::{Order, Step};
use serde_json::{Map, Value};
use std::{any::Any, collections::HashSet, sync::Arc, time::Instant};
use xenode_agent::{Ahead, Beside, Desk, Eyes, LONG, Memo, Start, Ways};
use xenode_hands::{
    Body, Done, Halt, Line, Outcome, dictate,
    forms::{Sign, Told},
    input::How,
    named::{self, Wish},
    playing,
    pointer::{Place, Pointer},
    runner::Runner,
    steps::{Hands, Note},
    unexpected,
    windows::under_small,
    world::World,
};
use xenode_mind::{
    names::request,
    onpage::wish,
    router::{self, reason_code},
    window_actions::{CLARIFY_PREFIX, continuation, plan, unclear},
};
use xenode_py::Str;

/// Looks out for the hand of the user as long as what it gives lives.
pub type Guard = Arc<dyn Fn() -> Box<dyn Any> + Send + Sync>;

pub struct Host {
    pub world: Arc<dyn World>,
    pub line: Arc<dyn Line>,
    pub desk: Arc<dyn Desk>,
    pub beside: Beside,
    pub guard: Guard,
    /// What was seen and opened while the user was still speaking.
    pub ahead: Ahead,
}

/// What can be done in one step.
const STEPS: &[&str] = &[
    "press", "note", "add", "point", "drag", "roll", "dictate", "edit", "login", "secret",
];

/// Who has worked on it, and how much.
#[derive(Default)]
struct Count {
    /// The AI was asked, and so often.
    asked: bool,
    calls: i64,
    actions: i64,
}

/// The words of the user say it, and Windows does it.
fn routed(out: Outcome) -> Outcome {
    out.with("routed", true)
}

impl Host {
    fn body(&self, order: &Order) -> Body {
        Body {
            world: self.world.clone(),
            line: self.line.clone(),
            own: order.own,
        }
    }

    /// Do it, and tell what came of it.
    pub fn run(mut self, order: &Order) -> Map<String, Value> {
        let (began, body) = (Instant::now(), self.body(order));
        body.emit(
            "start",
            [
                ("mode", "drive".into()),
                ("model", order.model.as_str().into()),
            ],
        );
        let mut count = Count::default();
        let done = body.safely(|| match &order.step {
            Some(step) => self.step(&body, order, step),
            None => self.task(&body, order, &mut count),
        });
        let mut out = done.unwrap_or_else(|halt| match halt {
            // Nobody below has made an answer of it, so it is something that nobody has thought of
            Halt::Unexpected { why, .. } => body.broken(Halt::Fault(why)),
            halt => body.broken(halt),
        });
        if self.line.stopped() {
            out = match &order.step {
                Some(_) => Outcome {
                    status: "stopped",
                    summary: "Stopped.".into(),
                    ..out
                },
                // Whoever plays with the mouse ends the task with it. The game goes on, and stays known
                None => {
                    let game = out.more.remove("chess");
                    let out = Outcome::new("stopped", "Stopped.");
                    match game {
                        Some(game) if !game.is_null() => out.with("chess", game),
                        _ => out,
                    }
                }
            };
        }
        let trouble = ["failed", "unverified", "blocked", "error"].contains(&out.status);
        if order.step.is_none() || !out.more.contains_key("routed") {
            let reason = if trouble {
                reason_code(&out.summary).into()
            } else {
                Value::Null
            };
            out.more.entry("reason").or_insert(reason);
        }
        let plain = out.more.contains_key("routed");
        let who = match (count.asked, plain) {
            (true, true) => "mixed",
            (true, false) => "model",
            _ => "windows",
        };
        let took = began.elapsed().as_millis() as i64;
        out = out
            .with("total_ms", took)
            .with("calls", count.calls)
            .with("planned_by", who);
        if count.actions > 0 {
            out = out.with("actions", count.actions);
        }
        out.told()
    }

    fn task(&mut self, body: &Body, order: &Order, count: &mut Count) -> Done<Outcome> {
        // Only what a stray phrase meant was asked: the answer is the request
        let asked = order
            .text
            .contains(&format!("\nYou asked: {CLARIFY_PREFIX}"));
        let text = match order.text.partition("\nThe user answered: ") {
            (_, mark, answer) if asked && !mark.is_empty() => answer.bare(),
            _ => &order.text,
        };
        if let Some(out) = self.ahead.only_that(&*self.world, text) {
            return Ok(out);
        }
        if !order.sees
            && let Some(out) = self.plainly(body, order, text)?
        {
            return Ok(out);
        }
        self.agent(body, order, text, count)
    }

    /// Go to the window that the user worked in, when nothing or the desk itself is in front.
    fn go_back(&self, body: &Body, order: &Order) -> Done<()> {
        let front = self.world.foreground();
        if order.focus != 0 && front.is_none_or(|w| w.pid == order.own) {
            body.focus(order.focus, 1.0)?;
        }
        Ok(())
    }

    fn may_be_used(&self) -> Done<()> {
        if self.world.shut_out() {
            return unexpected("the secure desktop is in front");
        }
        Ok(())
    }

    /// A command that Windows carries out alone. None: somebody has to look at the screen.
    fn plainly(&self, body: &Body, order: &Order, text: &str) -> Done<Option<Outcome>> {
        let route = |kind: &str| body.emit("route", [("kind", kind.into())]);
        let apps = self.world.apps(true);
        let (chain, instead) = continuation(text, Some(&apps));
        if let Some(chain) = chain.or_else(|| plan(text, Some(&apps))) {
            if chain.is_empty() {
                let out = Outcome::done("Okay, I left everything as it was.");
                return Ok(Some(routed(out)));
            }
            // Control of windows for any app, without a picture and without an AI
            route("desktop");
            let _guard = (self.guard)();
            let mut runner = Runner::new(body, order.focus);
            let out = runner.run(&chain, &instead, &|plan| body.run_open(&plan.app));
            if !out.is("defer") {
                return Ok(Some(routed(out)));
            }
        }
        let named = scope(text);
        if let Some(wanted) = wish(text).filter(|wanted| wanted.here) {
            route("play");
            let _guard = (self.guard)();
            self.may_be_used()?;
            self.go_back(body, order)?;
            if let Some(out) = playing::play(body, &wanted, &named)? {
                return Ok(Some(routed(out)));
            }
        }
        if let Some(plan) = router::parse(text, &apps) {
            if plan.kind != "open_app" {
                return Ok(None); // a website or a search: that is for somebody who sees what comes of it
            }
            route("open_app");
            let _guard = (self.guard)();
            self.may_be_used()?;
            return body.run_open(&plan.app).map(|out| Some(routed(out)));
        }
        if let Some((name, what)) = request(text) {
            // “Click Settings”: Windows knows the names on the screen
            route("named");
            let _guard = (self.guard)();
            self.go_back(body, order)?;
            let wish = Wish {
                what,
                wait: 0.3, // the AI finds what has another name
                ..Wish::new(&name, &named)
            };
            if let Some(out) = named::click(body, &wish)? {
                return Ok(Some(routed(out)));
            }
        }
        Ok(unclear(text, &apps)
            .map(|(status, told)| Outcome::new(status, told).with("routed", "clarify")))
    }

    /// The AI that sees the screen.
    fn agent(
        &mut self,
        body: &Body,
        order: &Order,
        text: &str,
        count: &mut Count,
    ) -> Done<Outcome> {
        body.emit("route", [("kind", "agent".into())]);
        let _guard = (self.guard)();
        let memo: Memo = if order.memo.is_null() {
            Memo::default()
        } else {
            serde_json::from_value(order.memo.clone())
                .map_err(|_| Halt::Fault("the memo cannot be read".into()))?
        };
        let mut eyes = Eyes::new(Start {
            world: self.world.clone(),
            line: self.line.clone(),
            desk: self.desk.clone(),
            beside: self.beside.clone(),
            own: order.own,
            focus: order.focus,
            task: text,
            memo,
            ways: Ways {
                asks_first: order.asks_first,
                always: order.picture_always,
                sight: order.sight.clone(),
            },
            ahead: std::mem::take(&mut self.ahead),
        });
        let mut out = eyes.work(LONG)?;
        let calls = out.more.shift_remove("asks");
        let number = |one: Option<&Value>| one.and_then(Value::as_i64).unwrap_or(0);
        *count = Count {
            asked: true,
            calls: number(calls.as_ref()),
            actions: number(out.more.get("actions")),
        };
        Ok(out)
    }

    /// One step that needs no AI.
    fn step(&mut self, body: &Body, order: &Order, step: &Step) -> Done<Outcome> {
        if !STEPS.contains(&&*step.kind) {
            return Err(Halt::Fault("nobody knows this step".into()));
        }
        body.emit("route", [("kind", "step".into())]);
        let _guard = (self.guard)();
        under_small(body)?;
        let mut focus = order.focus;
        if self.ahead.started.is_some()
            && let Some(front) = self.world.foreground().filter(|w| w.pid != order.own)
        {
            focus = front.hwnd; // it was opened for this a moment ago
        }
        let more = Value::Object(step.more.clone());
        if matches!(&*step.kind, "dictate" | "edit") {
            let words = xenode_memory::words();
            let out = dictate::run(body, focus, words, &step.kind, &more);
            return Ok(if out.is("error") { out } else { routed(out) });
        }
        let place = |value: &Value| {
            Place::from(value).ok_or_else(|| Halt::Fault("a place is missing".into()))
        };
        let (pointer, word) = (Pointer { body }, |name: &str| {
            more[name].as_str().unwrap_or("").to_owned()
        });
        let out = body.run(|| match &*step.kind {
            "press" => Hands::new(body.clone(), focus).press(&step.arg),
            "note" => Hands::new(body.clone(), focus).note(&step.arg),
            "add" => {
                let note = Note::from(&more).unwrap_or(Note {
                    hwnd: 0,
                    start: String::new(),
                });
                Hands::new(body.clone(), focus).add(&step.arg, &note)
            }
            "point" => {
                let held = more["hold"].as_array().into_iter().flatten();
                let held: Vec<String> = held
                    .filter_map(|key| Some(key.as_str()?.to_owned()))
                    .collect();
                pointer.point(&place(&more)?, How::named(&word("how")), &held)
            }
            "drag" => pointer.drag(&place(&more["start"])?, &place(&more["end"])?),
            // What goes into a field here may be told nowhere
            "login" => {
                let order: Sign = serde_json::from_value(more.clone())
                    .map_err(|_| Halt::Fault("this order cannot be read".into()))?;
                Hands::new(body.clone(), focus).sign(&order, &|secret| self.desk.hide(secret))
            }
            "secret" => {
                let text = word("text");
                let told = Told {
                    what: &word("what"),
                    place: &word("place"),
                    text: &text,
                    sure: more["sure"] == true,
                };
                let hide = || self.desk.hide(&text);
                Hands::new(body.clone(), focus).secret(&told, more["blind"] == true, &hide)
            }
            _ => pointer.roll(&word("way"), &place(&more)?),
        });
        Ok(if out.is("error") { out } else { routed(out) })
    }
}

/// Chats with an AI are left alone, unless the user names them.
fn scope(text: &str) -> HashSet<String> {
    let text = format!(
        " {} ",
        xenode_py::re!(r"[^a-z0-9.+ ]").sub(" ", &text.low())
    );
    [("claude", "claude.exe"), ("chatgpt", "chatgpt.exe")]
        .into_iter()
        .filter(|(name, _)| text.contains(&format!(" {name} ")))
        .map(|(_, exe)| exe.to_owned())
        .collect()
}
