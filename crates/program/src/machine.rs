//! What runs a program, one step after the other.
//!
//! A function of the program that calls another one needs no room on the stack of the process: each has a frame, and the frames lie in a list. Only
//! functions of the outside that call back, such as `sorted` with a key, go deeper in it, and that is watched.

use crate::{
    calls::{Args, Defaults},
    chance::Chance,
    compare::{self, Cmp},
    dict::Dict,
    kind::Kind,
    lists, number, parts, plain,
    room::room,
    set::Set,
    show, spec,
    streams::{State, Stream},
    syntax::ast::Un,
    tree::{Body, Cell, Fixed, Function, Op, Whole},
    value::{Do, Native, Raised, Row, Space, Stop, Value},
    work,
};
use std::{cell::RefCell, rc::Rc};

/// Asks whether the program may go on. The answer is why not.
pub type Alive<'a> = &'a mut dyn FnMut() -> Result<(), String>;

/// So many functions may call each other.
const DEEPEST: u32 = 990;

/// What a program has while it runs, besides its frames.
pub struct World {
    pub fixed: Vec<Value>,
    pub names: Vec<Rc<str>>,
    pub bodies: Vec<Rc<Body>>,
    /// The variables of the whole program, and what is there when it has none of that name.
    pub globals: RefCell<Vec<Value>>,
    pub plain: Vec<Value>,
    pub called: Vec<String>,
}

impl World {
    pub fn new(whole: &Whole, given: Vec<(&str, Value)>) -> World {
        let (mut globals, mut plain) = (vec![], vec![]);
        for name in &whole.globals {
            let given = given.iter().rev().find(|one| one.0 == name);
            let value = given.map(|one| one.1.clone()).or_else(|| module(name));
            globals.push(value.unwrap_or(Value::Unset));
            plain.push(plain::plain(name).unwrap_or(Value::Unset));
        }
        World {
            fixed: whole.fixed.iter().map(fixed).collect(),
            names: whole.names.iter().map(|one| one.as_str().into()).collect(),
            bodies: whole
                .codes
                .iter()
                .map(|code| Rc::new(Body::new(code.clone())))
                .collect(),
            globals: RefCell::new(globals),
            plain,
            called: whole.globals.clone(),
        }
    }
}

fn fixed(one: &Fixed) -> Value {
    match one {
        Fixed::None => Value::None,
        Fixed::Bool(one) => Value::Bool(*one),
        Fixed::Dots => Value::Ellipsis,
        Fixed::Int(n) => n.clone().into(),
        Fixed::Float(x) => Value::Float(*x),
        Fixed::Imaginary(x) => Value::Complex(Rc::new((0.0, *x))),
        Fixed::Str(text) => text.as_str().into(),
        Fixed::Bytes(all) => Value::Bytes(Rc::new(all.clone())),
        Fixed::Tuple(all) => Value::tuple(all.iter().map(fixed).collect()),
    }
}

/// A module with all that a program may use of it. None: there is no such module.
fn module(name: &str) -> Option<Value> {
    let what: fn(&str) -> Option<Value> = match name {
        "math" => crate::maths::function,
        "random" => crate::chance::function,
        "itertools" => crate::rows::itertools,
        "collections" => crate::rows::collections,
        "heapq" => crate::rows::heapq,
        "re" => crate::patterns::function,
        _ => return None,
    };
    let (_, parts) = crate::clean::MODULES.iter().find(|one| one.0 == name)?;
    let more = (name == "itertools").then_some("count");
    let parts = parts.split(' ').chain(more);
    Some(Space::with_names(
        parts.filter_map(|part| Some((part, what(part)?))),
    ))
}

/// A program that runs. Every sense and hand gets it: to call what the program has given it, and to read values as Python does.
pub struct Run<'a> {
    alive: Alive<'a>,
    world: Rc<World>,
    ticks: u32,
    busy: u32,
    deep: u32,
    /// Errors that an `except` or `finally` is dealing with, the newest last.
    handled: Vec<Stop>,
    /// Why it is over. From then on nothing holds that back.
    over: Option<String>,
    pub(crate) chance: Chance,
    pub(crate) patterns: crate::patterns::Patterns,
    memory: crate::memory::Memory,
}

/// Where to go on when something goes wrong.
struct Block {
    at: u32,
    stack: u32,
    handled: u32,
    whys: u32,
}

/// What `finally` goes on with.
enum Why {
    Calm,
    /// The error that is handled last.
    Error,
    Leave(u32, Option<Value>),
}

/// A function that runs.
pub struct Frame {
    body: Rc<Body>,
    at: usize,
    /// Its variables, then what it is working on.
    stack: Vec<Value>,
    cells: Vec<Rc<Cell>>,
    blocks: Vec<Block>,
    whys: Vec<Why>,
    /// How many errors were handled when it began.
    handled: usize,
}

/// Why the steps of a frame are left.
enum Next {
    Call(Box<Frame>),
    Return(Value),
    Yield(Value),
}

/// What comes out of a frame in the end. One that only gives something comes back, to go on later.
pub enum Gave {
    Return(Value),
    Yield(Value, Box<Frame>),
}

pub fn too_deep() -> Stop {
    Stop::new(Kind::RecursionError, "maximum recursion depth exceeded")
}

impl Frame {
    fn new(body: &Rc<Body>, mut stack: Vec<Value>, from: &[Rc<Cell>]) -> Box<Frame> {
        let code = &body.code;
        stack.resize(code.vars.len(), Value::Unset);
        let mut cells = Vec::with_capacity(code.own_cells + from.len());
        cells.resize_with(code.own_cells, || Cell::new(Value::Unset));
        cells.extend_from_slice(from);
        for (var, cell) in &code.moved {
            let value = std::mem::replace(&mut stack[*var as usize], Value::Unset);
            *cells[*cell as usize].0.borrow_mut() = value;
        }
        Box::new(Frame {
            body: body.clone(),
            at: 0,
            stack,
            cells,
            blocks: vec![],
            whys: vec![],
            handled: 0,
        })
    }

    fn push(&mut self, value: Value) {
        self.stack.push(value);
    }

    fn pop(&mut self) -> Value {
        self.stack.pop().unwrap_or(Value::Unset)
    }

    fn two(&mut self) -> (Value, Value) {
        let b = self.pop();
        (self.pop(), b)
    }

    fn many(&mut self, n: u32) -> Vec<Value> {
        self.stack.split_off(self.stack.len() - n as usize)
    }

    fn deep(&self, n: u32) -> &Value {
        &self.stack[self.stack.len() - 1 - n as usize]
    }
}

impl<'a> Run<'a> {
    pub(crate) fn new(alive: Alive<'a>, world: World) -> Run<'a> {
        Run {
            alive,
            world: Rc::new(world),
            ticks: 0,
            busy: 0,
            deep: 0,
            handled: vec![],
            over: None,
            chance: Chance::new(),
            patterns: crate::patterns::Patterns::default(),
            memory: crate::memory::Memory::new(),
        }
    }

    /// Without a program: whoever wants to call senses and hands one by one.
    pub fn alone(alive: Alive<'a>) -> Run<'a> {
        Run::new(alive, World::new(&Whole::default(), vec![]))
    }

    /// Runs the program itself.
    pub(crate) fn all(&mut self) -> Do<()> {
        let body = self.world.bodies[0].clone();
        let done = self.go(Frame::new(&body, vec![], &[]));
        // Its functions hold on to what it knows, and that holds on to them
        let globals = self.world.globals.take();
        crate::room::bury(globals);
        done.map(|_| ())
    }

    /// Stops here when the program is over: its time is up, or the user wants something.
    pub fn alive(&mut self) -> Do<()> {
        match (self.alive)() {
            Ok(()) => self.memory.look(),
            Err(why) => Err(self.halt(why)),
        }
    }

    fn halt(&mut self, why: String) -> Stop {
        let why = self.over.get_or_insert(why);
        Stop::halt(why.clone())
    }

    /// One step of something that goes on for long without a step of the program.
    pub fn step(&mut self) -> Do<()> {
        self.busy += 1;
        if self.busy & 1023 == 0 {
            return self.alive();
        }
        Ok(())
    }

    /// Many of them at once.
    pub(crate) fn steps(&mut self, many: usize) -> Do<()> {
        let before = self.busy >> 10;
        self.busy = self.busy.wrapping_add(many.min(1 << 20) as u32);
        if self.busy >> 10 != before {
            return self.alive();
        }
        Ok(())
    }

    /// Calls something with these values: a function of the program, one of the outside, a type.
    pub fn call(&mut self, what: &Value, args: Args) -> Do<Value> {
        match what {
            Value::Function(one) => {
                let frame = self.enter(one, args)?;
                match self.go(frame)? {
                    Gave::Return(value) | Gave::Yield(value, _) => Ok(value),
                }
            }
            Value::Native(one) => self.call_native(one, args),
            Value::Kind(kind) => {
                self.deeper()?;
                plain::make(self, *kind, args)
            }
            _ => Err(Stop::kind(format!(
                "'{}' object is not callable",
                what.kind()
            ))),
        }
    }

    fn call_native(&mut self, one: &Native, mut args: Args) -> Do<Value> {
        self.deeper()?;
        match one {
            Native::Given { what, .. } => what(self, args),
            Native::Plain { what, .. } => what(self, args),
            Native::Bound { this, what, .. } => what(self, this, args),
            Native::Loose { name, of, what } => {
                if args.plain.is_empty() {
                    return Err(Stop::kind(format!(
                        "unbound method {}.{name}() needs an argument",
                        of.short()
                    )));
                }
                let this = args.plain.remove(0);
                if !this.sort().is(*of) {
                    return Err(Stop::kind(format!(
                        "descriptor '{name}' for '{}' objects doesn't apply to a '{}' object",
                        of.name(),
                        this.kind()
                    )));
                }
                what(self, &this, args)
            }
        }
    }

    /// With these plain values.
    pub(crate) fn ask(&mut self, what: &Value, plain: Vec<Value>) -> Do<Value> {
        self.call(what, Args::of(plain))
    }

    fn deeper(&self) -> Do<()> {
        if room() { Ok(()) } else { Err(too_deep()) }
    }

    /// `callable(value)`
    pub fn callable(&self, value: &Value) -> bool {
        matches!(
            value,
            Value::Function(_) | Value::Native(_) | Value::Kind(_)
        )
    }

    /// `bool(value)`: whether it counts as true.
    pub fn truth(&self, value: &Value) -> bool {
        work::truth(value)
    }

    /// `str(value)`
    pub fn text(&self, value: &Value) -> Do<String> {
        show::text(value)
    }

    /// `repr(value)`
    pub fn repr(&self, value: &Value) -> Do<String> {
        show::repr(value)
    }

    /// `float(value)`, with its complaints.
    pub fn float(&self, value: &Value) -> Do<f64> {
        plain::float(value)
    }

    /// `int(value)`, with its complaints. What is larger than it can be is as large as it can be.
    pub fn int(&self, value: &Value) -> Do<i64> {
        Ok(match plain::int(value)? {
            Value::Big(n) if n.sign() == num_bigint::Sign::Minus => i64::MIN,
            Value::Big(_) => i64::MAX,
            other => number::small(&other).unwrap_or(0),
        })
    }

    /// A whole number that says how often or which one, and nothing that only looks like one.
    pub fn index(&self, value: &Value) -> Do<i64> {
        crate::takes::index(value)
    }

    /// `list(value)`: everything that it gives, one after the other.
    pub fn list(&mut self, value: &Value) -> Do<Vec<Value>> {
        lists::all_of(self, value)
    }

    /// The next one of something that gives one after the other.
    pub(crate) fn next(&mut self, stream: &Rc<Stream>) -> Do<Option<Value>> {
        stream.next(self)
    }

    // ---- frames

    /// A frame for a function that is called with this.
    fn enter(&mut self, one: &Rc<Function>, args: Args) -> Do<Box<Frame>> {
        let body = &one.body;
        let stack = if body.simple == Some(args.plain.len()) && args.named.is_empty() {
            args.plain
        } else {
            body.params.bind(one.name(), &one.defaults, args)?
        };
        Ok(Frame::new(body, stack, &one.cells))
    }

    /// Lets a frame run, and all that it calls, until it returns or gives something.
    pub(crate) fn go(&mut self, frame: Box<Frame>) -> Do<Gave> {
        self.deeper()?;
        let deep = self.deep;
        let handled = self.handled.len();
        let done = self.go_on(frame);
        self.deep = deep;
        self.handled.truncate(handled);
        done
    }

    fn begin(&mut self, frame: &mut Frame) -> Do<()> {
        if self.deep >= DEEPEST {
            return Err(too_deep());
        }
        self.deep += 1;
        frame.handled = self.handled.len();
        Ok(())
    }

    fn go_on(&mut self, mut frame: Box<Frame>) -> Do<Gave> {
        self.begin(&mut frame)?;
        let world = self.world.clone();
        let mut outer: Vec<Box<Frame>> = vec![];
        loop {
            let mut wrong = match self.work(&world, &mut frame) {
                Ok(Next::Call(mut next)) => match self.begin(&mut next) {
                    Ok(()) => {
                        outer.push(std::mem::replace(&mut frame, next));
                        continue;
                    }
                    Err(stop) => stop,
                },
                Ok(Next::Return(value)) => {
                    self.deep -= 1;
                    match outer.pop() {
                        Some(last) => {
                            frame = last;
                            frame.push(value);
                            continue;
                        }
                        None => return Ok(Gave::Return(value)),
                    }
                }
                Ok(Next::Yield(value)) => return Ok(Gave::Yield(value, frame)),
                Err(stop) => stop,
            };
            // Something went wrong. Whoever deals with it is in this frame, or in one that has called it
            loop {
                match &wrong {
                    Stop::Raise(one) if one.line.get() == 0 => {
                        let at = frame.at.saturating_sub(1);
                        one.line.set(frame.body.code.lines[at]);
                    }
                    Stop::Halt(why) if self.over.is_none() => self.over = Some((**why).clone()),
                    _ => {}
                }
                if let Some(block) = frame.blocks.pop() {
                    let keep = block.stack as usize;
                    let gone = frame.stack.split_off(keep.min(frame.stack.len()));
                    drop(gone);
                    self.handled.truncate(block.handled as usize);
                    self.handled.push(wrong);
                    frame.at = block.at as usize;
                    frame.whys.truncate(block.whys as usize);
                    // `finally` has to know what brought it there. Others do not look at it
                    frame.whys.push(Why::Error);
                    break;
                }
                self.handled.truncate(frame.handled);
                self.deep -= 1;
                match outer.pop() {
                    Some(last) => frame = last,
                    None => {
                        if let Some(why) = &self.over {
                            wrong = Stop::halt(why.clone());
                        }
                        return Err(wrong);
                    }
                }
            }
        }
    }

    /// The steps of one frame, until it calls, returns or gives something, or something goes wrong.
    fn work(&mut self, world: &World, f: &mut Frame) -> Do<Next> {
        let body = f.body.clone();
        let ops = &body.code.ops[..];
        loop {
            let op = ops[f.at];
            f.at += 1;
            match op {
                Op::Const(n) => f.push(world.fixed[n as usize].clone()),
                Op::Var(n) => match &f.stack[n as usize] {
                    Value::Unset => return Err(unset(&body.code.vars[n as usize])),
                    value => {
                        let value = value.clone();
                        f.push(value);
                    }
                },
                Op::SetVar(n) => {
                    let value = f.pop();
                    f.stack[n as usize] = value;
                }
                Op::DelVar(n) => {
                    if matches!(f.stack[n as usize], Value::Unset) {
                        return Err(unset(&body.code.vars[n as usize]));
                    }
                    f.stack[n as usize] = Value::Unset;
                }
                Op::Clear(n) => f.stack[n as usize] = Value::Unset,
                Op::Cell(n) | Op::DelCell(n) => {
                    let value = f.cells[n as usize].0.borrow().clone();
                    if matches!(value, Value::Unset) {
                        let name = &body.code.cells[n as usize];
                        if (n as usize) < body.code.own_cells {
                            return Err(unset(name));
                        }
                        let why = format!(
                            "cannot access free variable '{name}' where it is not associated with a value in enclosing scope"
                        );
                        return Err(Raised::about(Kind::NameError, why, name));
                    }
                    if op == Op::DelCell(n) {
                        f.cells[n as usize].0.replace(Value::Unset);
                    } else {
                        f.push(value);
                    }
                }
                Op::SetCell(n) => {
                    let value = f.pop();
                    let old = f.cells[n as usize].0.replace(value);
                    drop(old);
                }
                Op::NewCell(n) => f.cells[n as usize] = Cell::new(Value::Unset),
                Op::Global(n) => {
                    let mut value = world.globals.borrow()[n as usize].clone();
                    if matches!(value, Value::Unset) {
                        value = world.plain[n as usize].clone();
                        if matches!(value, Value::Unset) {
                            return Err(no_name(&world.called[n as usize]));
                        }
                    }
                    f.push(value);
                }
                Op::SetGlobal(n) => {
                    let value = f.pop();
                    let old = std::mem::replace(&mut world.globals.borrow_mut()[n as usize], value);
                    drop(old);
                }
                Op::DelGlobal(n) => {
                    let old = std::mem::replace(
                        &mut world.globals.borrow_mut()[n as usize],
                        Value::Unset,
                    );
                    if matches!(old, Value::Unset) {
                        return Err(no_name(&world.called[n as usize]));
                    }
                }
                Op::Pop => drop(f.pop()),
                Op::Dup => {
                    let value = f.deep(0).clone();
                    f.push(value);
                }
                Op::Dup2 => {
                    let (a, b) = (f.deep(1).clone(), f.deep(0).clone());
                    f.push(a);
                    f.push(b);
                }
                Op::Swap => {
                    let n = f.stack.len();
                    f.stack.swap(n - 1, n - 2);
                }
                Op::Down => {
                    let n = f.stack.len();
                    f.stack[n - 3..].rotate_right(1);
                }
                Op::Unary(Un::Not) => {
                    let value = f.pop();
                    f.push(Value::Bool(!work::truth(&value)));
                }
                Op::Unary(how) => {
                    let value = f.pop();
                    f.push(work::unary(how, &value)?);
                }
                Op::Binary(how) => {
                    let (a, b) = f.two();
                    let quick = match (how, &a, &b) {
                        (number::Op::Add, Value::Int(x), Value::Int(y)) => x.checked_add(*y),
                        (number::Op::Sub, Value::Int(x), Value::Int(y)) => x.checked_sub(*y),
                        _ => None,
                    };
                    let done = match quick {
                        Some(n) => Value::Int(n),
                        None => work::binary(self, how, &a, &b, false)?,
                    };
                    f.push(done);
                }
                Op::Into(how) => {
                    let (a, b) = f.two();
                    let done = work::into(self, how, a, &b)?;
                    f.push(done);
                }
                Op::Times => {
                    let (a, b) = f.two();
                    f.push(work::times(self, &a, &b)?);
                }
                Op::Power => {
                    let (a, b) = f.two();
                    f.push(work::power(self, &a, &b)?);
                }
                Op::Shift => {
                    let (a, b) = f.two();
                    f.push(work::shift(self, &a, &b)?);
                }
                Op::Same(is) => {
                    let (a, b) = f.two();
                    f.push(Value::Bool(compare::same(&a, &b)? == is));
                }
                Op::Compare(how) => {
                    let (a, b) = f.two();
                    let done = match (&a, &b) {
                        (Value::Int(x), Value::Int(y)) => match how {
                            Cmp::Lt => x < y,
                            Cmp::Le => x <= y,
                            Cmp::Gt => x > y,
                            Cmp::Ge => x >= y,
                        },
                        _ => compare::compare(how, &a, &b)?,
                    };
                    f.push(Value::Bool(done));
                }
                Op::Is(is) => {
                    let (a, b) = f.two();
                    f.push(Value::Bool(a.is(&b) == is));
                }
                Op::In(is) => {
                    let (a, b) = f.two();
                    f.push(Value::Bool(work::has(self, &b, &a)? == is));
                }
                Op::Jump(to) => f.at = to as usize,
                Op::JumpIf(to) | Op::JumpUnless(to) => {
                    let value = f.pop();
                    let so = match value {
                        Value::Bool(so) => so,
                        value => work::truth(&value),
                    };
                    if so == matches!(op, Op::JumpIf(_)) {
                        f.at = to as usize;
                    }
                }
                Op::Or(to) | Op::And(to) => {
                    if work::truth(f.deep(0)) == matches!(op, Op::Or(_)) {
                        f.at = to as usize;
                    } else {
                        f.pop();
                    }
                }
                Op::List(n) => {
                    let all = f.many(n);
                    f.push(Value::list(all));
                }
                Op::Tuple(n) => {
                    let all = f.many(n);
                    f.push(Value::tuple(all));
                }
                Op::Set(n) => {
                    let all = f.many(n);
                    f.push(Value::Set(Rc::new(Set::of(all, false)?)));
                }
                Op::Dict(n) => {
                    let dict = Dict::default();
                    if n == 1 {
                        let (key, value) = f.two();
                        dict.put(key, value)?;
                    }
                    f.push(Value::Dict(Rc::new(dict)));
                }
                Op::Slice => {
                    let all = f.many(3);
                    f.push(Value::Slice(Rc::new(Row(all))));
                }
                Op::Append(deep) => {
                    let value = f.pop();
                    if let Value::List(all) = f.deep(deep) {
                        all.0.borrow_mut().push(value);
                    }
                }
                Op::Enter(deep) => {
                    let value = f.pop();
                    if let Value::Set(all) = f.deep(deep) {
                        all.add(value)?;
                    }
                }
                Op::Put(deep) => {
                    let (key, value) = f.two();
                    if let Value::Dict(all) = f.deep(deep) {
                        all.put(key, value)?;
                    }
                }
                Op::Extend => {
                    let value = f.pop();
                    if !work::goes(&value) {
                        return Err(Stop::kind(format!(
                            "Value after * must be an iterable, not {}",
                            value.kind()
                        )));
                    }
                    let more = lists::all_of(self, &value)?;
                    if let Value::List(all) = f.deep(0) {
                        all.extend(more)?;
                    }
                }
                Op::Merge => {
                    let value = f.pop();
                    let more = lists::all_of(self, &value)?;
                    if let Value::Set(all) = f.deep(0) {
                        more.into_iter().try_for_each(|one| all.add(one))?;
                    }
                }
                Op::MergeSet => {
                    if let (Value::Tuple(more), Value::Set(all)) = (f.pop(), f.deep(0)) {
                        all.merge(&Set::of(more.iter().cloned(), true)?)?;
                    }
                }
                Op::Update => {
                    let value = f.pop();
                    let Value::Dict(more) = &value else {
                        return Err(Stop::kind(format!(
                            "'{}' object is not a mapping",
                            value.kind()
                        )));
                    };
                    if let Value::Dict(all) = f.deep(0) {
                        for (key, value) in more.pairs() {
                            all.put(key, value)?;
                        }
                    }
                }
                Op::More => {
                    let value = f.pop();
                    let func = f.deep(2);
                    let Value::Dict(more) = &value else {
                        return Err(Stop::kind(format!(
                            "{} argument after ** must be a mapping, not {}",
                            parts::called(func),
                            value.kind()
                        )));
                    };
                    if let Value::Dict(all) = f.deep(0) {
                        for (key, value) in more.pairs() {
                            if all.has(&key)? {
                                return Err(Stop::kind(match key.as_str() {
                                    Some(key) => format!(
                                        "{} got multiple values for keyword argument '{key}'",
                                        parts::called(func)
                                    ),
                                    None => "keywords must be strings".into(),
                                }));
                            }
                            all.put(key, value)?;
                        }
                    }
                }
                Op::ToTuple => {
                    if let Value::List(all) = f.pop() {
                        f.push(Value::tuple(all.0.take()));
                    }
                }
                Op::Spread => {
                    let value = f.pop();
                    if matches!(value, Value::Tuple(_)) {
                        f.push(value);
                        continue;
                    }
                    if !work::goes(&value) {
                        return Err(Stop::kind(format!(
                            "{} argument after * must be an iterable, not {}",
                            parts::called(f.deep(0)),
                            value.kind()
                        )));
                    }
                    let all = lists::all_of(self, &value)?;
                    f.push(Value::tuple(all));
                }
                Op::Unpack(n) => {
                    let value = f.pop();
                    self.unpack(f, &value, n as usize)?;
                }
                Op::UnpackMore(before, after) => {
                    let value = f.pop();
                    let (before, after) = (before as usize, after as usize);
                    if !work::goes(&value) {
                        return Err(cannot_unpack(&value));
                    }
                    let mut all = lists::all_of(self, &value)?;
                    if all.len() < before + after {
                        return Err(Stop::value(format!(
                            "not enough values to unpack (expected at least {}, got {})",
                            before + after,
                            all.len()
                        )));
                    }
                    let last = all.split_off(all.len() - after);
                    let middle = all.split_off(before);
                    f.stack.extend(last.into_iter().rev());
                    f.push(Value::list(middle));
                    f.stack.extend(all.into_iter().rev());
                }
                Op::Iter => {
                    let value = f.pop();
                    f.push(Value::Stream(work::iter(&value)?));
                }
                Op::Next(over) => {
                    let Value::Stream(stream) = f.deep(0) else {
                        return Err(Stop::kind("this cannot be gone through"));
                    };
                    let value = match stream.quick() {
                        Some(value) => value,
                        None => {
                            let stream = stream.clone();
                            stream.next(self)?
                        }
                    };
                    match value {
                        Some(value) => f.push(value),
                        None => {
                            f.pop();
                            f.at = over as usize;
                        }
                    }
                }
                Op::Part(n) => {
                    let value = f.pop();
                    f.push(parts::part(&value, &world.names[n as usize])?);
                }
                Op::SetPart(n) => {
                    let (value, one) = f.two();
                    parts::set_part(&one, &world.names[n as usize], Some(value))?;
                }
                Op::DelPart(n) => {
                    let one = f.pop();
                    parts::set_part(&one, &world.names[n as usize], None)?;
                }
                Op::At => {
                    let (one, at) = f.two();
                    let quick = match (&one, &at) {
                        (Value::List(all), Value::Int(n)) if *n >= 0 => {
                            all.0.borrow().get(*n as usize).cloned()
                        }
                        _ => None,
                    };
                    let value = match quick {
                        Some(value) => value,
                        None => lists::at(self, &one, &at)?,
                    };
                    f.push(value);
                }
                Op::SetAt => {
                    let (one, at) = f.two();
                    let value = f.pop();
                    lists::set_at(self, &one, &at, value)?;
                }
                Op::DelAt => {
                    let (one, at) = f.two();
                    lists::del_at(&one, &at)?;
                }
                Op::Shown(how) => {
                    let value = f.pop();
                    let text = match how {
                        'r' => show::repr(&value)?,
                        'a' => show::ascii(&value)?,
                        _ => show::text(&value)?,
                    };
                    f.push(text.into());
                }
                Op::Plain => {
                    if !matches!(f.deep(0), Value::Str(_)) {
                        let value = f.pop();
                        f.push(show::text(&value)?.into());
                    }
                }
                Op::Format => {
                    let (value, wish) = f.two();
                    f.push(spec::format(&value, wish.as_str().unwrap_or(""))?.into());
                }
                Op::Join(n) => {
                    let all = f.many(n);
                    let size = all.iter().filter_map(Value::as_str).map(str::len).sum();
                    work::roomy(size)?;
                    let mut out = String::with_capacity(size);
                    for one in &all {
                        out.push_str(one.as_str().unwrap_or(""));
                    }
                    f.push(out.into());
                }
                Op::Call(n) => {
                    let args = f.many(n);
                    let func = f.pop();
                    match self.start(&func, Args::of(args))? {
                        Ok(frame) => return Ok(Next::Call(frame)),
                        Err(value) => f.push(value),
                    }
                }
                Op::CallNamed(n, names) => {
                    let mut plain = f.many(n);
                    let func = f.pop();
                    let mut named = vec![];
                    if let Value::Tuple(names) = &world.fixed[names as usize] {
                        let values = plain.split_off(plain.len() - names.len());
                        let names = names.iter().map(|one| one.as_str().unwrap_or("").into());
                        named = names.zip(values).collect();
                    }
                    match self.start(&func, Args { plain, named })? {
                        Ok(frame) => return Ok(Next::Call(frame)),
                        Err(value) => f.push(value),
                    }
                }
                Op::CallAll(has_named) => {
                    let mut named = vec![];
                    if has_named && let Value::Dict(all) = f.pop() {
                        for (key, value) in all.pairs() {
                            let Some(name) = key.as_str() else {
                                return Err(Stop::kind("keywords must be strings"));
                            };
                            named.push((name.into(), value));
                        }
                    }
                    let (func, plain) = f.two();
                    let plain = match plain {
                        Value::Tuple(all) => all.to_vec(),
                        _ => vec![],
                    };
                    match self.start(&func, Args { plain, named })? {
                        Ok(frame) => return Ok(Next::Call(frame)),
                        Err(value) => f.push(value),
                    }
                }
                Op::Function(n) => {
                    let body = &world.bodies[n as usize];
                    let code = &body.code;
                    let many = code.named_defaults.iter().filter(|one| **one).count();
                    let mut named = f.many(many as u32).into_iter();
                    let named = code
                        .named_defaults
                        .iter()
                        .map(|one| one.then(|| named.next()).flatten());
                    let named = named.collect();
                    let plain = f.many(code.defaults as u32);
                    let cells = code.from.iter().map(|n| f.cells[*n as usize].clone());
                    f.push(Value::Function(Rc::new(Function {
                        body: body.clone(),
                        defaults: Defaults { plain, named },
                        cells: cells.collect(),
                        parts: RefCell::default(),
                    })));
                }
                Op::Generator(n) => {
                    let body = &world.bodies[n as usize];
                    let first = f.pop();
                    let cells: Vec<Rc<Cell>> = body
                        .code
                        .from
                        .iter()
                        .map(|n| f.cells[*n as usize].clone())
                        .collect();
                    let frame = Frame::new(body, vec![first], &cells);
                    let name = body.code.name.clone();
                    f.push(Stream::generator(name, State::Frame(frame)));
                }
                Op::Return => return Ok(Next::Return(f.pop())),
                Op::Yield => {
                    let value = f.pop();
                    return Ok(Next::Yield(value));
                }
                Op::Raise(how) => return Err(self.raise(f, how)?),
                Op::Try(at) => f.blocks.push(Block {
                    at,
                    stack: f.stack.len() as u32,
                    handled: self.handled.len() as u32,
                    whys: f.whys.len() as u32,
                }),
                Op::EndTry => drop(f.blocks.pop()),
                Op::Fits => {
                    let kind = f.pop();
                    let fits = self.fits(&kind)?;
                    if fits {
                        f.whys.pop();
                    }
                    f.push(Value::Bool(fits));
                }
                Op::Caught => {
                    let value = match self.handled.last() {
                        Some(Stop::Raise(one)) => Value::Raised(one.clone()),
                        _ => Value::None,
                    };
                    f.push(value);
                }
                Op::Settled => drop(self.handled.pop()),
                Op::Again => {
                    f.whys.pop();
                    return Err(self.handled.pop().unwrap_or_else(too_deep));
                }
                Op::Calm => f.whys.push(Why::Calm),
                Op::Leave(way, holds) => {
                    let value = holds.then(|| f.pop());
                    f.whys.push(Why::Leave(way, value));
                }
                Op::Finally => match f.whys.pop() {
                    Some(Why::Error) => return Err(self.handled.pop().unwrap_or_else(too_deep)),
                    Some(Why::Leave(way, value)) => {
                        f.stack.extend(value);
                        f.at = way as usize;
                    }
                    _ => {}
                },
                Op::Forget => {
                    if let Some(Why::Error) = f.whys.pop() {
                        // Nothing holds it back when the program is over
                        match self.handled.pop() {
                            Some(stop @ Stop::Halt(_)) => return Err(stop),
                            other => drop(other),
                        }
                    }
                }
                Op::Tick => {
                    self.ticks = self.ticks.wrapping_add(1);
                    if self.ticks & 63 == 0 {
                        self.alive()?;
                    }
                }
            }
        }
    }

    /// A frame when this is a function of the program, else what came of the call.
    fn start(&mut self, func: &Value, args: Args) -> Do<Result<Box<Frame>, Value>> {
        match func {
            Value::Function(one) => self.enter(one, args).map(Ok),
            Value::Native(one) => self.call_native(one, args).map(Err),
            other => self.call(other, args).map(Err),
        }
    }

    fn unpack(&mut self, f: &mut Frame, value: &Value, n: usize) -> Do<()> {
        let too_many = || Stop::value(format!("too many values to unpack (expected {n})"));
        let few = |got: usize| {
            Stop::value(format!(
                "not enough values to unpack (expected {n}, got {got})"
            ))
        };
        let check = |got: usize| match got.cmp(&n) {
            std::cmp::Ordering::Less => Err(few(got)),
            std::cmp::Ordering::Equal => Ok(()),
            std::cmp::Ordering::Greater => Err(too_many()),
        };
        match value {
            Value::Tuple(all) => {
                check(all.len())?;
                f.stack.extend(all.iter().rev().cloned());
            }
            Value::List(all) => {
                let all = all.0.borrow();
                check(all.len())?;
                f.stack.extend(all.iter().rev().cloned());
            }
            _ => {
                if !work::goes(value) {
                    return Err(cannot_unpack(value));
                }
                let stream = work::iter(value)?;
                let mut all = vec![];
                while let Some(one) = stream.next(self)? {
                    if all.len() == n {
                        return Err(too_many());
                    }
                    all.push(one);
                }
                check(all.len())?;
                f.stack.extend(all.into_iter().rev());
            }
        }
        Ok(())
    }

    /// The error that `raise` makes.
    fn raise(&mut self, f: &mut Frame, how: u8) -> Do<Stop> {
        const NO: &str = "exceptions must derive from BaseException";
        const NO_CAUSE: &str = "exception causes must derive from BaseException";
        if how >= 3 {
            let args = if how == 4 { vec![f.pop()] } else { vec![] };
            return Ok(Stop::Raise(Raised::new(Kind::AssertionError, args)));
        }
        if how == 0 {
            return Ok(match self.handled.last() {
                Some(stop) => stop.clone(),
                None => Stop::new(Kind::RuntimeError, "No active exception to reraise"),
            });
        }
        let cause = (how == 2).then(|| f.pop());
        let mut error = |value: Value, why| match value {
            Value::Raised(one) => Ok(one),
            Value::Kind(kind) if kind.is(Kind::BaseException) => {
                match plain::make(self, kind, Args::default())? {
                    Value::Raised(one) => Ok(one),
                    _ => Err(Stop::kind(why)),
                }
            }
            _ => Err(Stop::kind(why)),
        };
        let one = error(f.pop(), NO)?;
        match cause {
            None | Some(Value::None) => {}
            Some(cause) => drop(error(cause, NO_CAUSE)?),
        }
        Ok(Stop::Raise(one))
    }

    /// Whether the error that is handled is one of these.
    fn fits(&self, kind: &Value) -> Do<bool> {
        const NO: &str = "catching classes that do not inherit from BaseException is not allowed";
        let is_error = |one: &Value| match one {
            Value::Kind(kind) if kind.is(Kind::BaseException) => Ok(*kind),
            _ => Err(Stop::kind(NO)),
        };
        let kinds = match kind {
            Value::Tuple(all) => all.iter().map(is_error).collect::<Do<Vec<Kind>>>()?,
            one => vec![is_error(one)?],
        };
        Ok(match self.handled.last() {
            Some(Stop::Raise(one)) => kinds.into_iter().any(|kind| one.kind.is(kind)),
            _ => false,
        })
    }
}

fn cannot_unpack(value: &Value) -> Stop {
    Stop::kind(format!(
        "cannot unpack non-iterable {} object",
        value.kind()
    ))
}

fn unset(name: &str) -> Stop {
    let why =
        format!("cannot access local variable '{name}' where it is not associated with a value");
    Raised::about(Kind::UnboundLocalError, why, name)
}

fn no_name(name: &str) -> Stop {
    Raised::about(
        Kind::NameError,
        format!("name '{name}' is not defined"),
        name,
    )
}
