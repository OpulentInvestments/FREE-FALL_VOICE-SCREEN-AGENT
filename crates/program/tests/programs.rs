//! Runs the programs of `migration/programs.py` and compares what they print, what is wrong with them and why they ended with the live Python app.
//! `XENODE_ONLY=part of a title` runs some of them, `XENODE_ALL=1` shows every difference.

use serde::Deserialize;
use std::{
    cell::{Cell, RefCell},
    rc::Rc,
    time::{Duration, Instant},
};
use xenode_program::{Args, Do, End, Kind, Program, Run, Stop, Takes, Thing, Value, clock};

#[derive(Deserialize)]
struct Case {
    title: String,
    code: String,
    said: Vec<String>,
    #[serde(default)]
    wrong: String,
    #[serde(default)]
    over: String,
}

struct Color([i64; 3]);

impl Color {
    fn name(&self) -> &'static str {
        if self.0[0] > self.0[1] {
            "red"
        } else {
            "green"
        }
    }
}

impl Thing for Color {
    fn kind(&self) -> &'static str {
        "Color"
    }

    fn part(&self, name: &str) -> Do<Option<Value>> {
        Ok(Some(match name {
            "r" => self.0[0].into(),
            "g" => self.0[1].into(),
            "b" => self.0[2].into(),
            "name" => self.name().into(),
            _ => return Ok(None),
        }))
    }

    fn shown(&self) -> String {
        let [r, g, b] = self.0;
        format!("{} #{r:02x}{g:02x}{b:02x}", self.name())
    }

    fn parts(&self) -> Option<Vec<Value>> {
        Some(self.0.map(Value::from).into())
    }

    fn is_tuple(&self) -> bool {
        true
    }

    fn same(&self, other: &Value) -> Do<Option<bool>> {
        if let Some(name) = other.as_str() {
            return Ok(Some(name == self.name()));
        }
        let near = |(own, other): (i64, &Value)| {
            other
                .as_float()
                .is_some_and(|other| (own as f64 - other).abs() <= 24.0)
        };
        let all = other.items().filter(|all| all.len() == 3);
        Ok(Some(
            all.is_some_and(|all| self.0.into_iter().zip(&all).all(near)),
        ))
    }
}

struct Spot([i64; 4]);

impl Thing for Spot {
    fn kind(&self) -> &'static str {
        "Spot"
    }

    fn part(&self, name: &str) -> Do<Option<Value>> {
        let [x, y, w, h] = self.0;
        Ok(Some(match name {
            "x" => x.into(),
            "y" => y.into(),
            "w" => w.into(),
            "h" => h.into(),
            "size" => (w * h).into(),
            "box" => Value::tuple([x, y, x + w, y + h].map(Value::from).into()),
            "color" => Value::thing(Color([x, y, w])),
            "text" => return Err(Stop::new(Kind::RuntimeError, "nothing can be read here")),
            _ => return Ok(None),
        }))
    }

    fn shown(&self) -> String {
        let [x, y, w, h] = self.0;
        format!("({x},{y} {w}x{h})")
    }

    fn parts(&self) -> Option<Vec<Value>> {
        Some(vec![self.0[0].into(), self.0[1].into()])
    }

    fn same(&self, other: &Value) -> Do<Option<bool>> {
        let other = other.as_thing::<Spot>();
        Ok(Some(
            other.is_some_and(|other| (self.0[0] - other.0[0]).abs() <= 6),
        ))
    }

    fn hash(&self) -> Option<i64> {
        Some(0)
    }
}

type Said = Rc<RefCell<Vec<String>>>;
type What = Box<dyn Fn(&mut Run<'_>, Vec<Value>) -> Do<Value>>;

fn joined(run: &Run<'_>, all: &Value, by: &str) -> Do<String> {
    let all = all.items().unwrap_or_default();
    let all: Do<Vec<String>> = all.iter().map(|one| run.text(one)).collect();
    Ok(all?.join(by))
}

fn given(said: &Said) -> Vec<(&'static str, Value)> {
    let now = Rc::new(Cell::new(0.0));
    let mut out = vec![];
    let mut add = |name: &'static str, says: &str, what: What| {
        let long = format!("Reflex.{name}");
        let takes = Takes::new(&long, says);
        let what = move |run: &mut Run<'_>, args: Args| what(run, takes.bind(args)?);
        out.push((name, Value::method(&long, what)));
    };
    let to = said.clone();
    add(
        "print",
        "self, *words, sep=' ', end='\\n'",
        Box::new(move |run, all| {
            let by = run.text(&all[0])?;
            let line = joined(run, &all[2], &by)?;
            to.borrow_mut().push(line);
            Ok(Value::None)
        }),
    );
    add(
        "stop",
        "self, *why",
        Box::new(|run, all| {
            let why = joined(run, &all[0], " ")?;
            Err(Stop::halt(if why.is_empty() { "stop".into() } else { why }))
        }),
    );
    add(
        "spot",
        "self, x, y=2, w=3, h=4",
        Box::new(|run, all| {
            let mut four = [0; 4];
            for (to, one) in four.iter_mut().zip(&all) {
                *to = run.int(one)?.clamp(-10000, 10000);
            }
            Ok(Value::thing(Spot(four)))
        }),
    );
    add(
        "color",
        "self, *where",
        Box::new(|run, all| {
            let mut three = [0; 3];
            for (to, one) in three.iter_mut().zip(all[0].items().unwrap_or_default()) {
                *to = run.int(&one)? & 255;
            }
            Ok(Value::thing(Color(three)))
        }),
    );
    let time = now.clone();
    add(
        "wait",
        "self, seconds=0.05",
        Box::new(move |run, all| {
            time.set(time.get() + run.float(&all[0])?);
            Ok(Value::None)
        }),
    );
    let time = now.clone();
    add(
        "until",
        "self, test, seconds=10",
        Box::new(move |run, all| {
            let end = time.get() + run.float(&all[1])?;
            loop {
                let came = run.call(&all[0], Args::default())?;
                if run.truth(&came) {
                    return Ok(came);
                }
                time.set(time.get() + 0.25);
                if time.get() > end {
                    return Ok(Value::None);
                }
            }
        }),
    );
    let to = said.clone();
    add(
        "click",
        "self, *where, hold=0.0, button='left', times=1",
        Box::new(move |run, all| {
            let two = all[3].items().unwrap_or_default();
            let [x, y] = &two[..] else {
                return Err(Stop::value("two numbers are needed"));
            };
            let (x, y) = (run.float(x)?, run.float(y)?);
            let (x, y) = (run.repr(&x.into())?, run.repr(&y.into())?);
            let (button, times) = (run.text(&all[1])?, run.int(&all[2])?);
            let line = format!("click {x} {y} {button} {times}");
            to.borrow_mut().push(line);
            Ok(Value::None)
        }),
    );
    let wait = out.iter().find(|one| one.0 == "wait").unwrap().1.clone();
    out.push(("time", clock(move || now.get(), wait)));
    out
}

const NAMES: &[&str] = &[
    "print", "stop", "spot", "color", "wait", "until", "click", "time",
];

/// (what it said, what is wrong, why it is over)
fn run(code: &str, seconds: f64) -> (Vec<String>, String, String) {
    let said = Said::default();
    let program = match Program::new(code, NAMES) {
        Ok(program) => program,
        Err(wrong) => return (vec![], wrong, String::new()),
    };
    let end = Instant::now() + Duration::from_secs_f64(seconds);
    let mut alive = || match Instant::now() > end {
        true => Err("its time is up".to_owned()),
        false => Ok(()),
    };
    let done = program.run(given(&said), &mut alive);
    let said = said.take();
    match done {
        Ok(()) => (said, String::new(), String::new()),
        Err(End::Wrong(why)) => (said, why, String::new()),
        Err(End::Halt(why)) => (said, String::new(), why),
    }
}

/// Without the places in the memory.
fn bare(text: &str) -> String {
    let mut out = String::new();
    let mut rest = text;
    while let Some(at) = rest.find("0x") {
        out += &rest[..at + 2];
        rest = &rest[at + 2..];
        let is = |b: &u8| b.is_ascii_digit() || (b'A'..=b'F').contains(b);
        if rest.bytes().take_while(is).count() == 16 {
            rest = &rest[16..];
        }
    }
    out + rest
}

#[test]
fn the_same_as_in_python() {
    let text = include_str!("../../../migration/fixtures/programs.json");
    let cases: Vec<Case> = serde_json::from_str(text).unwrap();
    let only = std::env::var("XENODE_ONLY").unwrap_or_default();
    let every = std::env::var("XENODE_ALL").is_ok();
    let (mut wrong, mut many) = (0, 0);
    for case in cases.iter().filter(|case| case.title.contains(&only)) {
        let is_time = case.over == "its time is up";
        let began = Instant::now();
        let (said, fault, over) = run(&case.code, if is_time { 0.3 } else { 30.0 });
        if began.elapsed().as_secs() > 1 {
            println!("{} took {:?}", case.title, began.elapsed());
        }
        let said: Vec<String> = said.iter().map(|one| bare(one)).collect();
        many += 1;
        let mut out = vec![];
        for n in 0..said.len().max(case.said.len()) {
            let (ours, theirs) = (said.get(n), case.said.get(n));
            if ours != theirs {
                // In lines that are tried one by one it is known which one it is
                let mut lines = case.code.lines().filter(|line| line.starts_with("t("));
                let line = lines.nth(n).unwrap_or("");
                out.push(format!(
                    "  {line}\n    python {theirs:?}\n    rust   {ours:?}"
                ));
            }
        }
        if bare(&fault) != case.wrong || over != case.over {
            out.push(format!(
                "  python {:?} {:?}\n  rust   {fault:?} {over:?}",
                case.wrong, case.over
            ));
        }
        if !out.is_empty() {
            wrong += 1;
            let most = if every { usize::MAX } else { 4 };
            let code = if out[0].starts_with("  t(") {
                ""
            } else {
                &case.code
            };
            let shown = out[..out.len().min(most)].join("\n");
            println!("== {}\n{code}\n{shown}", case.title);
        }
    }
    assert_eq!(wrong, 0, "of {many} programs so many are not the same");
}
