//! A program as Python reads it: its syntax tree, with the names and lines of Python's own (`ast`).

use crate::number::Op;
use num_bigint::BigInt;
use std::rc::Rc;

pub type E = Rc<Expr>;

/// Something that has a value.
#[derive(Debug)]
pub struct Expr {
    /// Its first line, and its last one.
    pub line: u32,
    pub end: u32,
    pub what: Ex,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Constant {
    None,
    True,
    False,
    Dots,
    Int(BigInt),
    Float(f64),
    /// `2j`
    Imaginary(f64),
    Str(Rc<str>),
    Bytes(Rc<Vec<u8>>),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Un {
    Plus,
    Minus,
    Invert,
    Not,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Than {
    Eq,
    NotEq,
    Lt,
    LtE,
    Gt,
    GtE,
    Is,
    IsNot,
    In,
    NotIn,
}

#[derive(Debug)]
pub enum Ex {
    Name(Rc<str>),
    Const(Constant),
    Binary(E, Op, E),
    Unary(Un, E),
    And(Vec<E>),
    Or(Vec<E>),
    Compare(E, Vec<(Than, E)>),
    /// test, body, orelse
    If(E, E, E),
    List(Vec<E>),
    Tuple(Vec<E>),
    Set(Vec<E>),
    /// Without a key it is `**value`.
    Dict(Vec<(Option<E>, E)>),
    ListComp(E, Vec<Comp>),
    SetComp(E, Vec<Comp>),
    DictComp(E, E, Vec<Comp>),
    Gen(E, Vec<Comp>),
    Subscript(E, E),
    Slice(Option<E>, Option<E>, Option<E>),
    Starred(E),
    Attribute(E, Rc<str>),
    /// A text with values in it.
    Joined(Vec<E>),
    /// The value, `r`, `s` or `a`, and how it is written.
    Formatted(E, Option<char>, Option<E>),
    Named(E, E),
    Lambda(Rc<Params>, E),
    Call(E, Vec<E>, Vec<Keyword>),
    /// Something that no program may use. What stands in it does not matter.
    Not(&'static str),
}

/// `for target in iter if … if …`
#[derive(Debug)]
pub struct Comp {
    pub target: E,
    pub iter: E,
    pub ifs: Vec<E>,
    pub is_async: bool,
}

/// `name=value`, or `**value` without a name.
#[derive(Debug, Clone)]
pub struct Keyword {
    pub name: Option<Rc<str>>,
    pub value: E,
    pub line: u32,
}

#[derive(Debug, Clone)]
pub struct Param {
    pub name: Rc<str>,
    pub line: u32,
}

/// What a function takes, in the order of Python: `posonlyargs`, `args`, `vararg`, `kwonlyargs`, `kw_defaults`, `kwarg`, `defaults`.
#[derive(Debug, Default, Clone)]
pub struct Params {
    pub nameless: Vec<Param>,
    pub plain: Vec<Param>,
    pub all: Option<Param>,
    pub named: Vec<Param>,
    pub named_defaults: Vec<Option<E>>,
    pub more: Option<Param>,
    pub defaults: Vec<E>,
}

#[derive(Debug)]
pub struct Stmt {
    pub line: u32,
    pub what: St,
}

pub type S = Rc<Stmt>;
pub type Block = Vec<S>;

#[derive(Debug)]
pub struct Handler {
    pub line: u32,
    pub kind: Option<E>,
    pub name: Option<Rc<str>>,
    pub body: Block,
}

/// `name as other`
#[derive(Debug, Clone)]
pub struct Alias {
    pub name: Rc<str>,
    pub other: Option<Rc<str>>,
}

#[derive(Debug)]
pub enum St {
    Expr(E),
    Assign(Vec<E>, E),
    Augment(E, Op, E),
    /// target, value. What it is said to be does not matter.
    Annotated(E, Option<E>),
    For(E, E, Block, Block),
    While(E, Block, Block),
    If(E, Block, Block),
    Break,
    Continue,
    Pass,
    Def {
        name: Rc<str>,
        params: Rc<Params>,
        body: Block,
        decorated: bool,
        /// The line of its first type parameter, and what that is.
        types: Option<(u32, &'static str)>,
    },
    Return(Option<E>),
    Global(Vec<Rc<str>>),
    Nonlocal(Vec<Rc<str>>),
    Try {
        body: Block,
        handlers: Vec<Rc<Handler>>,
        orelse: Block,
        finally: Block,
    },
    Assert(E, Option<E>),
    Raise(Option<E>, Option<E>),
    Delete(Vec<E>),
    Import(Vec<Alias>),
    /// `from name import …`, and how many points stand before the name.
    ImportFrom(Option<Rc<str>>, Vec<Alias>, usize),
    Not(&'static str),
}

impl Expr {
    /// What it is called in the complaints of Python.
    pub fn called(&self) -> &'static str {
        match &self.what {
            Ex::Name(_) => "name",
            Ex::Const(Constant::None) => "None",
            Ex::Const(Constant::True) => "True",
            Ex::Const(Constant::False) => "False",
            Ex::Const(Constant::Dots) => "ellipsis",
            Ex::Const(_) => "literal",
            Ex::Binary(..) | Ex::Unary(..) | Ex::And(_) | Ex::Or(_) => "expression",
            Ex::Compare(..) => "comparison",
            Ex::If(..) => "conditional expression",
            Ex::List(_) => "list",
            Ex::Tuple(_) => "tuple",
            Ex::Set(_) => "set display",
            Ex::Dict(_) => "dict literal",
            Ex::ListComp(..) => "list comprehension",
            Ex::SetComp(..) => "set comprehension",
            Ex::DictComp(..) => "dict comprehension",
            Ex::Gen(..) => "generator expression",
            Ex::Subscript(..) => "subscript",
            Ex::Slice(..) => "slice",
            Ex::Starred(_) => "starred",
            Ex::Attribute(..) => "attribute",
            Ex::Joined(_) | Ex::Formatted(..) => "f-string expression",
            Ex::Named(..) => "named expression",
            Ex::Lambda(..) => "lambda",
            Ex::Call(..) => "function call",
            Ex::Not("Await") => "await expression",
            Ex::Not(_) => "yield expression",
        }
    }
}

impl Expr {
    /// The parts of something without variables of its own.
    pub fn parts(&self) -> Vec<&E> {
        match &self.what {
            Ex::Binary(a, _, b) | Ex::Subscript(a, b) | Ex::Named(a, b) => vec![a, b],
            Ex::Unary(_, a) | Ex::Starred(a) | Ex::Attribute(a, _) => vec![a],
            Ex::And(all) | Ex::Or(all) => all.iter().collect(),
            Ex::List(all) | Ex::Tuple(all) | Ex::Set(all) | Ex::Joined(all) => all.iter().collect(),
            Ex::Compare(first, more) => {
                let mut all = vec![first];
                all.extend(more.iter().map(|one| &one.1));
                all
            }
            Ex::If(a, b, c) => vec![a, b, c],
            Ex::Dict(all) => {
                let keys = all.iter().filter_map(|one| one.0.as_ref());
                keys.chain(all.iter().map(|one| &one.1)).collect()
            }
            Ex::Slice(a, b, c) => [a, b, c].into_iter().flatten().collect(),
            Ex::Formatted(a, _, spec) => {
                let mut all = vec![a];
                all.extend(spec);
                all
            }
            Ex::Call(func, plain, named) => {
                let mut all = vec![func];
                all.extend(plain);
                all.extend(named.iter().map(|one| &one.value));
                all
            }
            _ => vec![],
        }
    }
}
