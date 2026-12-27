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
mod chance;
mod clean;
pub mod compare;
pub mod dict;
mod dicts;
pub mod kind;
mod lists;
pub mod machine;
mod maths;
mod memory;
pub mod number;
mod parts;
mod pattern;
mod patterns;
mod plain;
mod room;
mod rows;
mod scope;
pub mod set;
mod sets;
pub mod show;
mod signs;
mod spec;
mod steps;
pub mod streams;
mod syntax;
mod takes;
mod texts;
pub mod tree;
pub mod value;
mod work;

pub use calls::{Args, Takes};
pub use kind::Kind;
pub use machine::{Alive, Run};
pub use value::{Do, Stop, Thing, Value};

use xenode_py::Str;

/// Why a program did not come to its end by itself.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum End {
    /// It cannot run as it is written, or something went wrong in it: `line 2, "y = [][3]": list index out of range`.
    Wrong(String),
    /// It is over: it said so itself, its time is up, or the user wants something.
    Halt(String),
}

/// More letters than that no program has.
const LONGEST: usize = 12000;
/// The stack of the thread that reads a program: thousands of brackets may lie in each other.
const STACK: usize = 256 << 20;

/// One program of the AI, ready to run.
pub struct Program {
    lines: Vec<String>,
    whole: tree::Whole,
}

impl Program {
    /// `given`: the names of the senses and hands, and of what else it is given. The error says in words for the AI why it cannot run.
    pub fn new(code: &str, given: &[&str]) -> Result<Program, String> {
        let code = tidy(code);
        if code.size() > LONGEST {
            return Err("this program is too long".into());
        }
        let whole = std::thread::scope(|scope| {
            let thread = std::thread::Builder::new().stack_size(STACK);
            let thread = thread.spawn_scoped(scope, || read(&code, given)).ok()?;
            thread.join().ok()
        });
        Ok(Program {
            whole: whole.unwrap_or_else(|| Err("line 1: this program is too complex".into()))?,
            lines: code.splitlines().into_iter().map(str::to_owned).collect(),
        })
    }

    /// Runs it to its end. `given`: the senses and hands by their names. `alive` is asked all the time, and answers with why it is over.
    pub fn run(&self, given: Vec<(&str, Value)>, alive: Alive<'_>) -> Result<(), End> {
        let world = machine::World::new(&self.whole, given);
        match Run::new(alive, world).all() {
            Ok(()) => Ok(()),
            Err(Stop::Halt(why)) => Err(End::Halt(*why)),
            Err(Stop::Raise(one)) if one.kind.is(Kind::RecursionError) => Err(End::Wrong(
                "a function of it calls itself without an end".into(),
            )),
            Err(Stop::Raise(one)) => Err(End::Wrong(self.place(&one))),
        }
    }

    /// Where it broke off, and why, in words that help to put it right.
    fn place(&self, one: &value::Raised) -> String {
        let mut said = show::error(one).unwrap_or_default();
        if said.is_empty() {
            said = one.kind.short().into();
        }
        if one.kind.is(Kind::KeyError) {
            said += " is not in it";
        }
        let line = one.line.get() as usize;
        let text = line.checked_sub(1).and_then(|n| self.lines.get(n));
        let text = text.map_or("", |text| text.bare());
        format!("line {line}, \"{}\": {}", text.head(90), said.head(200))
    }
}

fn read(code: &str, given: &[&str]) -> Result<tree::Whole, String> {
    use syntax::ast::St;
    let wrong = |wrong: syntax::Wrong| format!("line {}: {}", wrong.line.max(1), wrong.why);
    let tree = syntax::parse(code).map_err(wrong)?;
    if tree
        .iter()
        .all(|one| matches!(one.what, St::Import(_) | St::ImportFrom(..)))
    {
        return Err("line 1: there is nothing to do in it".into());
    }
    let tree = clean::clean(&tree, given).map_err(wrong)?;
    steps::steps(&tree).map_err(wrong)
}

/// Without the marks around it, and with its first line at the edge.
pub fn tidy(code: &str) -> String {
    let code = code.replace('\r', "").replace('\t', "    ");
    let mut lines: Vec<&str> = code
        .split('\n')
        .filter(|line| !line.lbare().starts_with("```"))
        .map(|line| line.rbare())
        .collect();
    let first = lines
        .iter()
        .position(|line| !line.is_empty())
        .unwrap_or(lines.len());
    lines.drain(..first);
    while lines.last().is_some_and(|line| line.is_empty()) {
        lines.pop();
    }
    let edge = |line: &&str| line.size() - line.lbare().size();
    let edge = lines
        .iter()
        .filter(|line| !line.is_empty())
        .map(edge)
        .min()
        .unwrap_or(0);
    let lines: Vec<&str> = lines
        .iter()
        .map(|line| line.cut(edge as isize, isize::MAX))
        .collect();
    lines.join("\n")
}

/// `time`, as far as a program may use it. `wait` is its `sleep`, which can be broken off. `now`: seconds that only grow.
pub fn clock(now: impl Fn() -> f64 + Clone + 'static, wait: Value) -> Value {
    let read = |name| {
        let now = now.clone();
        Value::builtin(name, move |_, args| {
            takes::nothing(&format!("time.{name}"), &args)?;
            Ok(now().into())
        })
    };
    value::Space::with_names([
        ("time", read("perf_counter")),
        ("monotonic", read("monotonic")),
        ("perf_counter", read("perf_counter")),
        ("sleep", wait),
    ])
}
