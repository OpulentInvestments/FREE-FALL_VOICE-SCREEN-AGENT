//! What is made of a rule of the grammar that fits.

use super::{
    ast::{
        Alias, Block, Comp, Constant, E, Ex, Expr, Handler, Keyword, Param, Params, S, St, Stmt,
        Than, Un,
    },
    parse::{Parser, Read},
    text,
    token::Tok,
    wrong,
};
use crate::number::Op;
use std::rc::Rc;

/// What a rule gives.
#[derive(Clone, Debug)]
pub enum Got {
    /// Something that need not be there, and is not.
    No,
    /// It fits, and that is all.
    Yes,
    Token(usize),
    Many(Rc<Vec<Got>>),
    E(E),
    S(S),
    Block(Rc<Block>),
    Param(Param),
    Params(Rc<Params>),
    Pair(Rc<(Got, Got)>),
    Than(Than, E),
    Comp(Rc<Comp>),
    Key(Rc<Keyword>),
    /// One of a dict. Without a key it is `**value`.
    Item(Option<E>, E),
    Args(Rc<(Vec<E>, Vec<Keyword>)>),
    Handler(Rc<Handler>),
    Alias(Rc<Alias>),
    Name(Rc<str>),
    /// What an f-string does with a value, and the text of the value.
    Shown(Box<Got>, Option<Rc<str>>),
}

/// (the parser, where the rule began, what has a name in it)
pub type Act = fn(&mut Parser, usize, &[Got]) -> Read<Option<Got>>;

fn wrong_kind(got: &Got) -> ! {
    unreachable!("the grammar gives something else here: {got:?}")
}

pub fn e(got: &Got) -> E {
    match got {
        Got::E(e) => e.clone(),
        other => wrong_kind(other),
    }
}

fn may(got: &Got) -> Option<E> {
    match got {
        Got::No => None,
        other => Some(e(other)),
    }
}

/// All of several, nothing when there are none.
pub fn many(got: &Got) -> &[Got] {
    match got {
        Got::Many(all) => all,
        Got::No => &[],
        other => wrong_kind(other),
    }
}

pub fn es(got: &Got) -> Vec<E> {
    many(got).iter().map(e).collect()
}

fn block(got: &Got) -> Block {
    match got {
        Got::Block(all) => all.to_vec(),
        Got::Many(all) => all
            .iter()
            .flat_map(|one| match one {
                Got::S(s) => vec![s.clone()],
                other => block(other),
            })
            .collect(),
        Got::S(s) => vec![s.clone()],
        Got::No => vec![],
        other => wrong_kind(other),
    }
}

impl Parser {
    /// The text of a token.
    pub fn said(&self, got: &Got) -> Rc<str> {
        match got {
            Got::Token(n) => self.tokens[*n].text.clone(),
            Got::Name(name) => name.clone(),
            other => wrong_kind(other),
        }
    }

    /// Where something stands.
    pub fn line(&self, got: &Got) -> u32 {
        match got {
            Got::Token(n) => self.tokens[*n].line,
            Got::E(e) => e.line,
            Got::Param(one) => one.line,
            Got::Many(all) => all.first().map_or(1, |one| self.line(one)),
            other => wrong_kind(other),
        }
    }

    /// The lines from the token with this number to the last one that was taken.
    fn lines(&self, start: usize) -> (u32, u32) {
        let blank = [Tok::Newline, Tok::Indent, Tok::Dedent, Tok::End];
        let last = self.tokens[start..self.mark.max(start + 1)]
            .iter()
            .rfind(|token| !blank.contains(&token.kind));
        let line = self.tokens[start].line;
        (line, last.map_or(line, |token| token.end_line))
    }

    fn expr(&self, start: usize, what: Ex) -> Read<Option<Got>> {
        let (line, end) = self.lines(start);
        Ok(Some(Got::E(Rc::new(Expr { line, end, what }))))
    }

    fn stmt(&self, start: usize, what: St) -> Read<Option<Got>> {
        let line = self.tokens[start].line;
        Ok(Some(Got::S(Rc::new(Stmt { line, what }))))
    }

    /// A name as Python keeps it.
    fn name(&self, got: &Got) -> Rc<str> {
        let name = self.said(got);
        if name.is_ascii() {
            return name;
        }
        xenode_py::text::normal::nfkc(&name).into()
    }

    /// The name that a token is, as something that has a value.
    fn name_expr(&self, got: &Got) -> E {
        let Got::Token(n) = got else { return e(got) };
        let token = &self.tokens[*n];
        Rc::new(Expr {
            line: token.line,
            end: token.end_line,
            what: Ex::Name(self.name(got)),
        })
    }
}

fn operator(sign: &str) -> Op {
    match sign {
        "+" => Op::Add,
        "-" => Op::Sub,
        "*" => Op::Mul,
        "@" => Op::MatMul,
        "/" => Op::Div,
        "//" => Op::Floor,
        "%" => Op::Mod,
        "**" => Op::Pow,
        "<<" => Op::Left,
        ">>" => Op::Right,
        "&" => Op::And,
        "|" => Op::Or,
        _ => Op::Xor,
    }
}

fn first_and(a: &Got, more: &[Got]) -> Vec<E> {
    let mut all = vec![e(a)];
    all.extend(more.iter().map(e));
    all
}

/// The parameters of a function, from the parts that a rule found. The part before a `/` comes as a pair.
fn parameters(parts: &[Got]) -> Params {
    let mut out = Params::default();
    for part in parts {
        match part {
            Got::Params(star) => {
                out.all.clone_from(&star.all);
                out.named.clone_from(&star.named);
                out.named_defaults.clone_from(&star.named_defaults);
                out.more.clone_from(&star.more);
            }
            Got::Pair(two) => {
                for one in many(&two.0).iter().chain(many(&two.1)) {
                    let (param, default) = with_default(one);
                    out.nameless.push(param);
                    out.defaults.extend(default);
                }
            }
            other => {
                for one in many(other) {
                    let (param, default) = with_default(one);
                    out.plain.push(param);
                    out.defaults.extend(default);
                }
            }
        }
    }
    out
}

fn with_default(got: &Got) -> (Param, Option<E>) {
    match got {
        Got::Param(one) => (one.clone(), None),
        Got::Pair(two) => match &two.0 {
            Got::Param(one) => (one.clone(), may(&two.1)),
            other => wrong_kind(other),
        },
        other => wrong_kind(other),
    }
}

fn star(all: Option<&Got>, named: &Got, more: &Got) -> Got {
    let param = |got: &Got| match got {
        Got::Param(one) => Some(one.clone()),
        _ => None,
    };
    let (names, defaults) = many(named).iter().map(with_default).unzip();
    Got::Params(Rc::new(Params {
        all: all.and_then(param),
        named: names,
        named_defaults: defaults,
        more: param(more),
        ..Params::default()
    }))
}

fn params(got: &Got) -> Rc<Params> {
    match got {
        Got::Params(all) => all.clone(),
        _ => Rc::default(),
    }
}

/// What stands in the brackets of a call: `*all` counts as a plain one, wherever it stands.
fn arguments(plain: &[Got], named: &[Got]) -> Got {
    let mut all: Vec<E> = plain.iter().map(e).collect();
    let mut keys = vec![];
    for one in named {
        match one {
            Got::Key(key) => keys.push((**key).clone()),
            other => all.push(e(other)),
        }
    }
    Got::Args(Rc::new((all, keys)))
}

fn alias(p: &Parser, name: &Got, other: &Got) -> Got {
    let other = match other {
        Got::No => None,
        other => Some(p.name(other)),
    };
    let name = match name {
        Got::Name(name) => name.clone(),
        name => p.name(name),
    };
    Got::Alias(Rc::new(Alias { name, other }))
}

fn aliases(got: &Got) -> Vec<Alias> {
    let one = |got: &Got| match got {
        Got::Alias(one) => (**one).clone(),
        other => wrong_kind(other),
    };
    many(got).iter().map(one).collect()
}

fn from(
    p: &Parser,
    start: usize,
    dots: &Got,
    name: Option<Rc<str>>,
    all: &Got,
) -> Read<Option<Got>> {
    let level = many(dots).iter().map(|one| p.said(one).len()).sum();
    p.stmt(start, St::ImportFrom(name, aliases(all), level))
}

fn comps(got: &Got) -> Vec<Comp> {
    let one = |got: &Got| match got {
        Got::Comp(one) => Comp {
            target: one.target.clone(),
            iter: one.iter.clone(),
            ifs: one.ifs.clone(),
            is_async: one.is_async,
        },
        other => wrong_kind(other),
    };
    many(got).iter().map(one).collect()
}

fn clause(g: &[Got], is_async: bool) -> Got {
    Got::Comp(Rc::new(Comp {
        target: e(&g[0]),
        iter: e(&g[1]),
        ifs: es(&g[2]),
        is_async,
    }))
}

fn handler(p: &Parser, start: usize, kind: Option<E>, name: &Got, body: &Got) -> Got {
    Got::Handler(Rc::new(Handler {
        line: p.tokens[start].line,
        kind,
        name: match name {
            Got::No => None,
            name => Some(p.name(name)),
        },
        body: block(body),
    }))
}

fn give(got: Got) -> Read<Option<Got>> {
    Ok(Some(got))
}

macro_rules! no {
    ($what:literal) => {
        |p, s, _| p.stmt(s, St::Not($what))
    };
    (expr $what:literal) => {
        |p, s, _| p.expr(s, Ex::Not($what))
    };
}

/// The action with this name in the grammar.
pub fn act(name: &str) -> Act {
    match name {
        "module" => |_, _, g| give(Got::Block(Rc::new(block(&g[0])))),
        "flat" => |_, _, g| give(Got::Block(Rc::new(block(&g[0])))),
        "alone" => |_, _, g| give(Got::Many(Rc::new(vec![g[0].clone()]))),
        "expr_stmt" => |p, s, g| p.stmt(s, St::Expr(e(&g[0]))),
        "pass" => |p, s, _| p.stmt(s, St::Pass),
        "break" => |p, s, _| p.stmt(s, St::Break),
        "continue" => |p, s, _| p.stmt(s, St::Continue),
        "annotated" => |p, s, g| {
            let target = p.name_expr(&g[0]);
            p.stmt(s, St::Annotated(target, may(&g[2])))
        },
        "assign" => |p, s, g| p.stmt(s, St::Assign(es(&g[0]), e(&g[1]))),
        "augment" => |p, s, g| {
            let sign = p.said(&g[1]);
            p.stmt(
                s,
                St::Augment(e(&g[0]), operator(sign.trim_end_matches('=')), e(&g[2])),
            )
        },
        "return" => |p, s, g| p.stmt(s, St::Return(may(&g[0]))),
        "raise" => |p, s, g| p.stmt(s, St::Raise(may(&g[0]), may(&g[1]))),
        "raise_again" => |p, s, _| p.stmt(s, St::Raise(None, None)),
        "global" => |p, s, g| {
            let names = many(&g[0]).iter().map(|one| p.name(one)).collect();
            p.stmt(s, St::Global(names))
        },
        "nonlocal" => |p, s, g| {
            let names = many(&g[0]).iter().map(|one| p.name(one)).collect();
            p.stmt(s, St::Nonlocal(names))
        },
        "delete" => |p, s, g| p.stmt(s, St::Delete(es(&g[0]))),
        "assert" => |p, s, g| p.stmt(s, St::Assert(e(&g[0]), may(&g[1]))),
        "import" => |p, s, g| p.stmt(s, St::Import(aliases(&g[0]))),
        "import_from" => |p, s, g| from(p, s, &g[0], Some(p.said(&g[1])), &g[2]),
        "import_here" => |p, s, g| from(p, s, &g[0], None, &g[1]),
        "import_all" => |p, _, _| {
            let all = alias(p, &Got::Name("*".into()), &Got::No);
            give(Got::Many(Rc::new(vec![all])))
        },
        "alias" => |p, _, g| give(alias(p, &g[0], &g[1])),
        "dotted" => |p, _, g| {
            let name = format!("{}.{}", p.said(&g[0]), p.name(&g[1]));
            give(Got::Name(name.into()))
        },
        "no_ClassDef" => no!("ClassDef"),
        "no_AsyncFunctionDef" => no!("AsyncFunctionDef"),
        "no_AsyncFor" => no!("AsyncFor"),
        "no_With" => no!("With"),
        "no_AsyncWith" => no!("AsyncWith"),
        "no_TryStar" => no!("TryStar"),
        "no_Match" => no!("Match"),
        "no_TypeAlias" => no!("TypeAlias"),
        "no_TypeVar" => no!(expr "TypeVar"),
        "no_TypeVarTuple" => no!(expr "TypeVarTuple"),
        "no_ParamSpec" => no!(expr "ParamSpec"),
        "no_YieldFrom" => no!(expr "YieldFrom"),
        "no_Yield" => no!(expr "Yield"),
        "no_Await" => no!(expr "Await"),
        "decorated" => |_, _, g| {
            let Got::S(def) = &g[1] else {
                return give(g[1].clone());
            };
            let what = match &def.what {
                St::Def {
                    name,
                    params,
                    body,
                    types,
                    ..
                } => St::Def {
                    name: name.clone(),
                    params: params.clone(),
                    body: body.clone(),
                    decorated: true,
                    types: *types,
                },
                _ => return give(g[1].clone()),
            };
            give(Got::S(Rc::new(Stmt {
                line: def.line,
                what,
            })))
        },
        "def" => |p, s, g| {
            let types = match many(&g[1]).first() {
                Some(Got::E(one)) => match one.what {
                    Ex::Not(what) => Some((one.line, what)),
                    _ => None,
                },
                _ => None,
            };
            let what = St::Def {
                name: p.name(&g[0]),
                params: params(&g[2]),
                body: block(&g[3]),
                decorated: false,
                types,
            };
            p.stmt(s, what)
        },
        "parameters" => |_, _, g| give(Got::Params(Rc::new(parameters(g)))),
        "before_slash" => |_, _, g| {
            let more = g.get(1).cloned().unwrap_or(Got::No);
            give(Got::Pair(Rc::new((g[0].clone(), more))))
        },
        "star_all" => |_, _, g| give(star(Some(&g[0]), &g[1], &g[2])),
        "star_only" => |_, _, g| give(star(None, &g[0], &g[1])),
        "star_named" => |_, _, g| give(star(None, &Got::No, &g[0])),
        "with_default" => |_, _, g| give(Got::Pair(Rc::new((g[0].clone(), g[1].clone())))),
        "param" => |p, _, g| {
            let (name, line) = (p.name(&g[0]), p.line(&g[0]));
            give(Got::Param(Param { name, line }))
        },
        "if_elif" | "if" => |p, s, g| p.stmt(s, St::If(e(&g[0]), block(&g[1]), block(&g[2]))),
        "while" => |p, s, g| p.stmt(s, St::While(e(&g[0]), block(&g[1]), block(&g[2]))),
        "for" => |p, s, g| p.stmt(s, St::For(e(&g[0]), e(&g[1]), block(&g[2]), block(&g[3]))),
        "try_finally" => |p, s, g| {
            let what = St::Try {
                body: block(&g[0]),
                handlers: vec![],
                orelse: vec![],
                finally: block(&g[1]),
            };
            p.stmt(s, what)
        },
        "try" => |p, s, g| {
            let one = |got: &Got| match got {
                Got::Handler(one) => one.clone(),
                other => wrong_kind(other),
            };
            let what = St::Try {
                body: block(&g[0]),
                handlers: many(&g[1]).iter().map(one).collect(),
                orelse: block(&g[2]),
                finally: block(&g[3]),
            };
            p.stmt(s, what)
        },
        "except" => |p, s, g| give(handler(p, s, Some(e(&g[0])), &g[1], &g[2])),
        "except_all" => |p, s, g| give(handler(p, s, None, &Got::No, &g[0])),
        "real" => |p, s, g| wrong::real(p, s, g),
        "imaginary" => |p, s, g| wrong::imaginary(p, s, g),
        "tuple" => |p, s, g| {
            let more = g.get(1).map_or(&[][..], many);
            p.expr(s, Ex::Tuple(first_and(&g[0], more)))
        },
        "if_expr" => |p, s, g| p.expr(s, Ex::If(e(&g[1]), e(&g[0]), e(&g[2]))),
        "starred" => |p, s, g| p.expr(s, Ex::Starred(e(&g[0]))),
        "named" => |p, s, g| {
            let target = p.name_expr(&g[0]);
            p.expr(s, Ex::Named(target, e(&g[1])))
        },
        "or" => |p, s, g| p.expr(s, Ex::Or(first_and(&g[0], many(&g[1])))),
        "and" => |p, s, g| p.expr(s, Ex::And(first_and(&g[0], many(&g[1])))),
        "not" => |p, s, g| p.expr(s, Ex::Unary(Un::Not, e(&g[0]))),
        "compare" => |p, s, g| {
            let one = |got: &Got| match got {
                Got::Than(how, other) => (*how, other.clone()),
                other => wrong_kind(other),
            };
            let more = many(&g[1]).iter().map(one).collect();
            p.expr(s, Ex::Compare(e(&g[0]), more))
        },
        "pair" => |p, _, g| {
            let how = match &*p.said(&g[0]) {
                "==" => Than::Eq,
                "!=" => Than::NotEq,
                "<" => Than::Lt,
                "<=" => Than::LtE,
                ">" => Than::Gt,
                ">=" => Than::GtE,
                "in" => Than::In,
                _ => Than::Is,
            };
            give(Got::Than(how, e(&g[1])))
        },
        "not_in" => |_, _, g| give(Got::Than(Than::NotIn, e(&g[0]))),
        "is_not" => |_, _, g| give(Got::Than(Than::IsNot, e(&g[0]))),
        "barry" => |p, _, _| p.wrong_last("invalid syntax.  Maybe you meant '!=' instead of '<>'?"),
        "binary" => |p, s, g| {
            let how = operator(&p.said(&g[1]));
            p.expr(s, Ex::Binary(e(&g[0]), how, e(&g[2])))
        },
        "unary" => |p, s, g| {
            let how = match &*p.said(&g[0]) {
                "+" => Un::Plus,
                "-" => Un::Minus,
                _ => Un::Invert,
            };
            p.expr(s, Ex::Unary(how, e(&g[1])))
        },
        "attribute" => |p, s, g| {
            let name = p.name(&g[1]);
            p.expr(s, Ex::Attribute(e(&g[0]), name))
        },
        "call_gen" => |p, s, g| p.expr(s, Ex::Call(e(&g[0]), vec![e(&g[1])], vec![])),
        "call" => |p, s, g| {
            let (plain, named) = match &g[1] {
                Got::Args(all) => (**all).clone(),
                _ => (vec![], vec![]),
            };
            p.expr(s, Ex::Call(e(&g[0]), plain, named))
        },
        "subscript" => |p, s, g| p.expr(s, Ex::Subscript(e(&g[0]), e(&g[1]))),
        "tuple_of" => |p, s, g| p.expr(s, Ex::Tuple(es(&g[0]))),
        "slice" => |p, s, g| p.expr(s, Ex::Slice(may(&g[0]), may(&g[1]), may(&g[2]))),
        "name" => |p, _, g| give(Got::E(p.name_expr(&g[0]))),
        "true" => |p, s, _| p.expr(s, Ex::Const(Constant::True)),
        "false" => |p, s, _| p.expr(s, Ex::Const(Constant::False)),
        "none" => |p, s, _| p.expr(s, Ex::Const(Constant::None)),
        "dots" => |p, s, _| p.expr(s, Ex::Const(Constant::Dots)),
        "number" => |p, s, g| {
            let said = p.said(&g[0]);
            let n = text::number(p, &said)?;
            p.expr(s, Ex::Const(n))
        },
        "lambda" => |p, s, g| p.expr(s, Ex::Lambda(params(&g[0]), e(&g[1]))),
        "text_part" => text::part,
        "formatted" => text::formatted,
        "conversion" => text::conversion,
        "format_spec" => text::format_spec,
        "format_part" => text::format_part,
        "joined" => text::joined,
        "string" => text::string,
        "strings" => text::strings,
        "list" => |p, s, g| p.expr(s, Ex::List(es(&g[0]))),
        "in_front" => |_, _, g| {
            let mut all = vec![g[0].clone()];
            all.extend_from_slice(many(&g[1]));
            give(Got::Many(Rc::new(all)))
        },
        "tuple_or_none" => |p, s, g| p.expr(s, Ex::Tuple(es(&g[0]))),
        "set" => |p, s, g| p.expr(s, Ex::Set(es(&g[0]))),
        "dict" => |p, s, g| {
            let one = |got: &Got| match got {
                Got::Item(key, value) => (key.clone(), value.clone()),
                other => wrong_kind(other),
            };
            let all = many(&g[0]).iter().map(one).collect();
            p.expr(s, Ex::Dict(all))
        },
        "merged" => |_, _, g| give(Got::Item(None, e(&g[0]))),
        "key_value" => |_, _, g| give(Got::Item(Some(e(&g[0])), e(&g[1]))),
        "clause" => |_, _, g| give(clause(g, false)),
        "clause_async" => |_, _, g| give(clause(g, true)),
        "listcomp" => |p, s, g| p.expr(s, Ex::ListComp(e(&g[0]), comps(&g[1]))),
        "setcomp" => |p, s, g| p.expr(s, Ex::SetComp(e(&g[0]), comps(&g[1]))),
        "genexp" => |p, s, g| p.expr(s, Ex::Gen(e(&g[0]), comps(&g[1]))),
        "dictcomp" => |p, s, g| {
            let Got::Item(Some(key), value) = &g[0] else {
                wrong_kind(&g[0])
            };
            p.expr(s, Ex::DictComp(key.clone(), value.clone(), comps(&g[1])))
        },
        "args" => |_, _, g| give(arguments(many(&g[0]), many(&g[1]))),
        "args_named" => |_, _, g| give(arguments(&[], many(&g[0]))),
        "both" => |_, _, g| {
            let all = [many(&g[0]), many(&g[1])].concat();
            give(Got::Many(Rc::new(all)))
        },
        "keyword" => |p, _, g| {
            give(Got::Key(Rc::new(Keyword {
                name: Some(p.name(&g[0])),
                value: e(&g[1]),
                line: p.line(&g[0]),
            })))
        },
        "keyword_all" => |p, s, g| {
            give(Got::Key(Rc::new(Keyword {
                name: None,
                value: e(&g[0]),
                line: p.tokens[s].line,
            })))
        },
        name => wrong::act(name),
    }
}
