//! The process as it runs: it waits with everything loaded, looks at the screen while the user still speaks, and then does its one task.

use crate::{Control, Host, Order, control::Own, host::Guard};
use serde_json::Value;
use std::{
    collections::VecDeque,
    io::{BufRead, BufReader, Read, Write},
    sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError},
    thread,
};
use xenode_agent::{Ahead, ready::warm};
use xenode_hands::{Body, Line, fault, real::Real, said, watch::Watch, world::World};
use xenode_mind::mind::only_opens;

/// What comes before the control lines of a task.
enum Next {
    /// The user begins to speak, or pauses: look at the window in front already.
    Look {
        own: u32,
        again: bool,
    },
    /// They are still speaking, and it is clear what is to be opened.
    Open {
        own: u32,
        name: String,
        said: String,
    },
    Task(Box<Order>),
    /// The desk is gone.
    Over,
}

fn read(line: &Value) -> Option<Next> {
    let text = |name: &str| line[name].as_str().unwrap_or("").to_owned();
    let number = |name: &str| line[name].as_u64().unwrap_or(0) as u32;
    if line["task"].is_object() {
        let order = serde_json::from_value(line["task"].clone()).ok()?;
        Some(Next::Task(Box::new(order)))
    } else if line["start"].is_string() {
        Some(Next::Open {
            own: number("own"),
            name: text("start"),
            said: text("said"),
        })
    } else if line["prepare"].is_number() {
        Some(Next::Look {
            own: number("prepare"),
            again: line["again"] == true,
        })
    } else {
        None
    }
}

#[derive(Default)]
struct Queue {
    orders: Mutex<VecDeque<Next>>,
    came: Condvar,
}

impl Queue {
    fn all(&self) -> MutexGuard<'_, VecDeque<Next>> {
        self.orders.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn put(&self, next: Next) {
        self.all().push_back(next);
        self.came.notify_all();
    }

    fn next(&self) -> Next {
        let mut all = self.all();
        loop {
            if let Some(next) = all.pop_front() {
                return next;
            }
            all = self.came.wait(all).unwrap_or_else(PoisonError::into_inner);
        }
    }

    /// The task has come meanwhile, or the desk is gone.
    fn task_waits(&self) -> bool {
        let last = |one: &Next| matches!(one, Next::Task(_) | Next::Over);
        self.all().iter().any(last)
    }

    /// That task has more to do than only to open something.
    fn hurries(&self, world: &dyn World) -> bool {
        let text = self.all().iter().find_map(|one| match one {
            Next::Task(order) if order.step.is_none() => Some(order.text.clone()),
            _ => None,
        });
        text.is_some_and(|text| !only_opens(&text, &world.apps(false)))
    }
}

/// Wait for the task and do it. Gives how the process ends. `guard`: what looks out for the hand of the user.
pub fn serve(
    world: Arc<dyn World>,
    input: impl Read + Send + 'static,
    output: Box<dyn Write + Send>,
    guard: impl Fn(&Arc<Control>) -> Guard,
) -> i32 {
    let control = Control::new(world.clone(), output);
    let queue = Arc::new(Queue::default());
    let (desk, orders) = (control.clone(), queue.clone());
    thread::spawn(move || {
        for line in BufReader::new(input).lines() {
            let Ok(line) = line else { break };
            let Ok(line) = serde_json::from_str::<Value>(&line) else {
                continue;
            };
            if line["cmd"].is_string() {
                desk.take(&line);
            } else if let Some(next) = read(&line) {
                orders.put(next);
            }
        }
        // The desk went away. Everything ends
        desk.stop();
        orders.put(Next::Over);
    });
    let mut ahead = Ahead::default();
    _ = fault::caught(|| warm(&*world));
    let order = loop {
        let next = queue.next();
        let outlived = fault::caught(|| match &next {
            Next::Look { own, again } => {
                if !(*again && queue.task_waits()) {
                    ahead.prepare(&world, *own, *again);
                }
            }
            Next::Open { own, name, said } => {
                let (orders, around) = (queue.clone(), world.clone());
                let hurried = Arc::new(move || orders.hurries(&*around));
                ahead.begin(&world, *own, name, said, hurried);
                if !queue.task_waits() {
                    ahead.prepare(&world, *own, false);
                }
            }
            Next::Task(_) | Next::Over => {}
        });
        if outlived.is_err() {
            ahead = Ahead::default(); // the task looks for itself
            let_go(&world);
        }
        match next {
            Next::Task(order) => break order,
            Next::Over => return 0,
            _ => {}
        }
    };
    control.begin(&order);
    let host = Host {
        world: world.clone(),
        line: control.clone(),
        desk: control.clone(),
        beside: Arc::new(|act| _ = thread::spawn(act)),
        guard: guard(&control),
        ahead,
    };
    let result = host.run(&order);
    let done = result.get("status").is_some_and(|status| status == "done");
    control.result(result);
    if done { 0 } else { 1 }
}

/// Let go of every key and button that is down, whoever has pressed it.
pub fn let_go(world: &Arc<dyn World>) {
    struct Nobody;
    impl Line for Nobody {
        fn emit(&self, _: &str, _: serde_json::Map<String, Value>) {}
        fn stopped(&self) -> bool {
            false
        }
    }
    Body {
        world: world.clone(),
        line: Arc::new(Nobody),
        own: 0,
    }
    .let_go();
}

/// The hand of the user stops the task at once.
fn hooks(control: &Arc<Control>) -> Guard {
    let control = control.clone();
    Arc::new(move || {
        let (own, line) = (Own(control.clone()), control.clone());
        let stop = Arc::new(move |why: &'static str| {
            line.stop();
            line.emit("log", said([("msg", why.into())]));
        });
        match Watch::start(Box::new(own), stop) {
            Ok(watch) => Box::new(watch),
            Err(why) => {
                // Nobody could stop it, so nothing is done
                let told = format!("input monitor failed: {why}; refusing to act");
                control.emit("log", said([("msg", told.into())]));
                control.stop();
                Box::new(())
            }
        }
    })
}

/// The task process on the real screen.
pub fn run() -> i32 {
    fault::quiet(|_| {});
    let world: Arc<dyn World> = Arc::new(Real::new());
    if world.reader().is_some() {
        thread::spawn(|| {
            let _ = xenode_reflex::warm();
        });
    }
    serve(world, std::io::stdin(), Box::new(std::io::stdout()), hooks)
}
