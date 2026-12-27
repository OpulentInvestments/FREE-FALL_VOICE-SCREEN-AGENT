//! A program as it is run: one small step after the other.

use crate::{
    calls::{Defaults, Params},
    compare::Cmp,
    number,
    syntax::ast::Un,
    value::{Names, Value},
};
use num_bigint::BigInt;
use std::{cell::RefCell, rc::Rc};

/// One step. What it works on lies on a stack: `a + b` puts `a` there, then `b`, and `Binary` makes one of the two.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Op {
    Const(u32),
    /// A variable of the function.
    Var(u32),
    SetVar(u32),
    DelVar(u32),
    /// Takes its value away, if it has one.
    Clear(u32),
    /// A variable that functions in it can reach as well.
    Cell(u32),
    SetCell(u32),
    DelCell(u32),
    /// Another variable of the same name, without a value.
    NewCell(u32),
    Global(u32),
    SetGlobal(u32),
    DelGlobal(u32),
    Pop,
    Dup,
    /// `a b` → `a b a b`
    Dup2,
    /// `a b` → `b a`
    Swap,
    /// `a b c` → `c a b`
    Down,
    Unary(Un),
    Binary(number::Op),
    /// `a += b`
    Into(number::Op),
    /// These look first whether the result becomes too large.
    Times,
    Power,
    Shift,
    Same(bool),
    Compare(Cmp),
    Is(bool),
    In(bool),
    Jump(u32),
    JumpIf(u32),
    JumpUnless(u32),
    /// Goes there and keeps the value when it is true, else throws it away.
    Or(u32),
    And(u32),
    List(u32),
    Tuple(u32),
    Set(u32),
    Dict(u32),
    Slice,
    /// These put the value on top into something that lies so deep.
    Append(u32),
    Enter(u32),
    Put(u32),
    /// `[*a]`, `{*a}`, `{**a}`, `f(**a)`
    Extend,
    Merge,
    /// Those of a tuple, which become a set of their own before.
    MergeSet,
    Update,
    More,
    ToTuple,
    /// `f(*a)`: `a` as a tuple.
    Spread,
    Unpack(u32),
    /// `a, *b, c = all`: so many before the star, and so many behind it.
    UnpackMore(u16, u16),
    Iter,
    /// The next one, or there when there is none.
    Next(u32),
    Part(u32),
    SetPart(u32),
    DelPart(u32),
    At,
    SetAt,
    DelAt,
    /// `!r`, `!s`, `!a`
    Shown(char),
    Format,
    /// As it is, without any wish.
    Plain,
    Join(u32),
    Call(u32),
    /// So many values, the last of them with names: a constant.
    CallNamed(u32, u32),
    /// A tuple, and a dict when it is true.
    CallAll(bool),
    /// The code with this number becomes a function. Its defaults lie on the stack.
    Function(u32),
    Generator(u32),
    Return,
    Yield,
    /// `raise`, `raise a`, `raise a from b`
    Raise(u8),
    /// What goes wrong from here on is dealt with there.
    Try(u32),
    EndTry,
    /// Whether the error is one of these.
    Fits,
    /// The error, as something to hold.
    Caught,
    /// It is dealt with.
    Settled,
    /// It goes on.
    Again,
    /// `finally` comes next, and then nothing special, or a way out of it: the place in the list of ways, and whether a value goes with it.
    Calm,
    Leave(u32, bool),
    /// The end of `finally`: goes on with whatever led there.
    Finally,
    /// Somebody leaves in the middle of `finally`.
    Forget,
    /// Looks at the clock.
    Tick,
}

/// Something that a program has written down as it is.
#[derive(Clone, Debug, PartialEq)]
pub enum Fixed {
    None,
    Bool(bool),
    Dots,
    Int(BigInt),
    Float(f64),
    Imaginary(f64),
    Str(String),
    Bytes(Vec<u8>),
    Tuple(Vec<Fixed>),
}

/// A function as it is written.
#[derive(Clone, Debug, Default)]
pub struct Code {
    /// `outer.<locals>.inner`
    pub name: String,
    pub ops: Vec<Op>,
    /// The line of each step.
    pub lines: Vec<u32>,
    pub vars: Vec<String>,
    pub cells: Vec<String>,
    pub own_cells: usize,
    /// Which cells of the function around it become its last ones.
    pub from: Vec<u32>,
    /// Parameters that lie in a cell: (parameter, cell).
    pub moved: Vec<(u32, u32)>,
    pub is_generator: bool,
    /// What it takes.
    pub names: Vec<String>,
    pub nameless: usize,
    pub plain: usize,
    pub all: Option<String>,
    pub more: Option<String>,
    /// So many of the plain ones have a default, and which of the others.
    pub defaults: usize,
    pub named_defaults: Vec<bool>,
}

/// All of a program.
#[derive(Debug, Default)]
pub struct Whole {
    /// The first one is the program itself.
    pub codes: Vec<Code>,
    pub fixed: Vec<Fixed>,
    /// Names of parts and of what is given by name.
    pub names: Vec<String>,
    pub globals: Vec<String>,
}

/// A function as it is written, ready to run.
pub struct Body {
    pub code: Code,
    pub params: Params,
    /// It takes so many plain values, and nothing else.
    pub simple: Option<usize>,
}

impl Body {
    pub fn new(code: Code) -> Body {
        let text = |one: &String| Rc::from(one.as_str());
        let params = Params {
            names: code.names.iter().map(text).collect(),
            nameless: code.nameless,
            plain: code.plain,
            all: code.all.as_ref().map(text),
            more: code.more.as_ref().map(text),
        };
        let simple = params.size() == params.plain && code.moved.is_empty();
        Body {
            simple: simple.then_some(params.plain),
            params,
            code,
        }
    }
}

/// A variable that several functions share.
pub struct Cell(pub RefCell<Value>);

impl Cell {
    pub fn new(value: Value) -> Rc<Cell> {
        Rc::new(Cell(RefCell::new(value)))
    }
}

impl Drop for Cell {
    fn drop(&mut self) {
        crate::room::bury(vec![self.0.replace(Value::Unset)]);
    }
}

/// A function of the program.
pub struct Function {
    pub body: Rc<Body>,
    pub defaults: Defaults,
    pub cells: Vec<Rc<Cell>>,
    /// What the program has noted on it: `f.count = 0`.
    pub parts: RefCell<Names>,
}

impl Function {
    pub fn name(&self) -> &str {
        &self.body.code.name
    }
}

impl Drop for Function {
    fn drop(&mut self) {
        let mut gone = std::mem::take(&mut self.defaults.plain);
        gone.extend(self.defaults.named.drain(..).flatten());
        gone.extend(self.parts.take().into_iter().map(|one| one.1));
        crate::room::bury(gone);
    }
}
