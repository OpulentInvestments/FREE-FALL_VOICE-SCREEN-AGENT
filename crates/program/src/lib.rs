//! Small programs that the AI writes and that run here. They are its reflexes: it looks once, understands what is going on, and writes down how to
//! go on. The PC does that sixty times a second, without asking again.
//!
//! What stands on a screen can try to talk the AI into something, so a program can do no more than what it is given: to look at the window in
//! front, and to click and type there. Only the plain parts of Python get through: no imports, no classes, no names with an underline in front, and
//! of every value only the parts in a fixed list. So there is no way to a file, the network or another program. Every loop looks whether the user
//! wants it to end.
//!
//! Results and errors are those of Python 3.13, word by word: the AI reads the errors and puts its program right.
//!
//! What a program is given comes from outside as [`Value`]s: functions ([`Value::method`], [`Value::function`]) and things ([`Thing`]). A function
//! gets the [`Run`] that called it and its [`Args`]. [`Takes`] binds these as Python would, with the same complaints.

pub mod calls;
pub mod compare;
pub mod dict;
pub mod kind;
pub mod machine;
pub mod number;
pub mod set;
pub mod show;
mod signs;
pub mod streams;
mod syntax;
pub mod tree;
pub mod value;

pub use calls::{Args, Takes};
pub use kind::Kind;
pub use machine::{Alive, Run};
pub use value::{Do, Stop, Thing, Value};

/// Why a program did not come to its end by itself.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum End {
    /// It cannot run as it is written, or something went wrong in it: `line 2, "y = [][3]": list index out of range`.
    Wrong(String),
    /// It is over: it said so itself, its time is up, or the user wants something.
    Halt(String),
}

/// One program of the AI, ready to run.
pub struct Program {
    lines: Vec<String>,
}

impl Program {
    /// `given`: the names of the senses and hands, and of what else it is given. The error says in words for the AI why it cannot run.
    pub fn new(_code: &str, _given: &[&str]) -> Result<Program, String> {
        todo!()
    }

    /// Runs it to its end. `given`: the senses and hands by their names. `alive` is asked all the time, and answers with why it is over.
    pub fn run(&self, _given: Vec<(&str, Value)>, _alive: Alive<'_>) -> Result<(), End> {
        _ = &self.lines;
        todo!()
    }
}

/// `time`, as far as a program may use it. `wait` is its `sleep`, which can be broken off. `now`: seconds that only grow.
pub fn clock(now: impl Fn() -> f64 + Clone + 'static, wait: Value) -> Value {
    let read = |name| {
        let now = now.clone();
        Value::function(name, move |_, args| {
            Takes::new(name, "").bind(args)?;
            Ok(now().into())
        })
    };
    Value::Space(std::rc::Rc::new(value::Space(vec![
        ("time", read("time")),
        ("monotonic", read("monotonic")),
        ("perf_counter", read("perf_counter")),
        ("sleep", wait),
    ])))
}
