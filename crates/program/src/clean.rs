//! Lets the plain parts of Python through, and nothing else. Every value has only the parts in a fixed list, no name begins with an underline, and
//! a module is only what is there anyway.

use crate::{
    number::Op,
    syntax::{
        Wrong,
        ast::{Block, Comp, E, Ex, Expr, Handler, Keyword, Param, Params, S, St, Stmt},
    },
};
use std::{collections::HashSet, rc::Rc};

/// Modules as far as a program may need them. They are there without an import.
pub const MODULES: &[(&str, &str)] = &[
    (
        "math",
        "sqrt hypot sin cos tan asin acos atan atan2 pi tau e floor ceil inf nan log log2 log10 exp degrees radians dist comb perm factorial gcd lcm prod isqrt trunc copysign fabs isclose isinf isnan",
    ),
    (
        "random",
        "random randint choice shuffle uniform sample randrange seed choices gauss",
    ),
    (
        "itertools",
        "product permutations combinations combinations_with_replacement chain islice accumulate groupby pairwise zip_longest starmap takewhile dropwhile batched",
    ),
    ("collections", "deque Counter defaultdict OrderedDict"),
    (
        "heapq",
        "heappush heappop heapify heappushpop heapreplace nlargest nsmallest",
    ),
    (
        "re",
        "findall search match fullmatch sub split finditer escape I IGNORECASE",
    ),
];

/// The parts that a value may be asked for.
const PARTS: &str = "append extend insert remove pop index count sort reverse clear copy get keys values items setdefault update popitem add discard union intersection difference issubset issuperset isdisjoint \
symmetric_difference lower upper strip lstrip rstrip split rsplit splitlines join replace startswith endswith find rfind isdigit isdecimal isnumeric isalpha isalnum isspace isupper islower title \
capitalize casefold swapcase zfill ljust rjust center partition rpartition removeprefix removesuffix appendleft popleft extendleft rotate most_common elements total move_to_end \
fromkeys group groups start end span bit_length real imag is_integer from_iterable \
x y w h width height left top right bottom color text size t box middle center r g b name time sleep monotonic perf_counter";

/// Whether a value may be asked for this part.
pub fn is_part(name: &str) -> bool {
    thread_local!(static ALL: HashSet<&'static str> = MODULES
        .iter()
        .flat_map(|one| one.1.split(' '))
        .chain(PARTS.split(' '))
        .collect());
    ALL.with(|all| all.contains(name))
}

fn is_module(name: &str) -> bool {
    name == "time" || MODULES.iter().any(|one| one.0 == name)
}

struct Clean<'g> {
    /// The names of the senses and hands.
    given: &'g [&'g str],
    /// Functions of the program.
    own: HashSet<Rc<str>>,
    /// Variables of the program with the name of a sense: `spots = spots(box)`.
    kept: HashSet<Rc<str>>,
}

type Read<T> = Result<T, Wrong>;

fn fail<T>(line: u32, why: impl Into<String>) -> Read<T> {
    Err(Wrong {
        line,
        why: why.into(),
    })
}

/// The program with its own names, once it is sure that there is nothing in it that may not be.
pub fn clean(all: &Block, given: &[&str]) -> Read<Block> {
    let mut clean = Clean {
        given,
        own: HashSet::new(),
        kept: HashSet::new(),
    };
    clean.look(all);
    let Clean { own, kept, .. } = &mut clean;
    kept.retain(|name| !own.contains(name));
    clean.block(all)
}

impl Clean<'_> {
    // ---- which names the program uses for itself

    fn is_given(&self, name: &str) -> bool {
        self.given.contains(&name)
    }

    fn keep(&mut self, name: &Rc<str>) {
        if self.is_given(name) {
            self.kept.insert(name.clone());
        }
    }

    fn look(&mut self, all: &Block) {
        for one in all {
            match &one.what {
                St::Expr(e) | St::Return(Some(e)) => self.look_at(e),
                St::Assign(targets, value) => {
                    targets.iter().for_each(|one| self.look_target(one));
                    self.look_at(value);
                }
                St::Augment(target, _, value) => {
                    self.look_target(target);
                    self.look_at(value);
                }
                St::Annotated(target, value) => {
                    self.look_target(target);
                    value.iter().for_each(|one| self.look_at(one));
                }
                St::For(target, iter, body, orelse) => {
                    self.look_target(target);
                    self.look_at(iter);
                    self.look(body);
                    self.look(orelse);
                }
                St::While(test, body, orelse) | St::If(test, body, orelse) => {
                    self.look_at(test);
                    self.look(body);
                    self.look(orelse);
                }
                St::Def {
                    name, params, body, ..
                } => {
                    self.own.insert(name.clone());
                    self.look_params(params);
                    self.look(body);
                }
                St::Try {
                    body,
                    handlers,
                    orelse,
                    finally,
                } => {
                    self.look(body);
                    for one in handlers {
                        one.kind.iter().for_each(|one| self.look_at(one));
                        self.look(&one.body);
                    }
                    self.look(orelse);
                    self.look(finally);
                }
                St::Assert(test, more) => {
                    self.look_at(test);
                    more.iter().for_each(|one| self.look_at(one));
                }
                St::Raise(what, from) => {
                    what.iter().chain(from).for_each(|one| self.look_at(one));
                }
                St::Delete(all) => all.iter().for_each(|one| self.look_at(one)),
                _ => {}
            }
        }
    }

    fn look_params(&mut self, params: &Params) {
        let names = params.nameless.iter().chain(&params.plain);
        let more = params.all.iter().chain(&params.named).chain(&params.more);
        names.chain(more).for_each(|one| self.keep(&one.name));
        let given = params.defaults.iter();
        given
            .chain(params.named_defaults.iter().flatten())
            .for_each(|one| self.look_at(one));
    }

    fn look_target(&mut self, one: &E) {
        match &one.what {
            Ex::Name(name) => self.keep(name),
            Ex::List(all) | Ex::Tuple(all) => all.iter().for_each(|one| self.look_target(one)),
            Ex::Starred(inner) => self.look_target(inner),
            _ => self.look_at(one),
        }
    }

    fn look_comps(&mut self, all: &[Comp]) {
        for one in all {
            self.look_target(&one.target);
            self.look_at(&one.iter);
            one.ifs.iter().for_each(|one| self.look_at(one));
        }
    }

    fn look_at(&mut self, one: &E) {
        match &one.what {
            Ex::Named(target, value) => {
                self.look_target(target);
                self.look_at(value);
            }
            Ex::Lambda(params, body) => {
                self.look_params(params);
                self.look_at(body);
            }
            Ex::ListComp(elt, comps) | Ex::SetComp(elt, comps) | Ex::Gen(elt, comps) => {
                self.look_comps(comps);
                self.look_at(elt);
            }
            Ex::DictComp(key, value, comps) => {
                self.look_comps(comps);
                self.look_at(key);
                self.look_at(value);
            }
            _ => one.parts().into_iter().for_each(|one| self.look_at(one)),
        }
    }

    // ---- what may be

    /// The name that the program gets for this one.
    fn named(&self, line: u32, name: &Rc<str>) -> Read<Rc<str>> {
        if name.starts_with('_') && name.contains(|c| c != '_') {
            return fail(
                line,
                format!("the name {name} is not possible, take one without _ in front"),
            );
        }
        Ok(if self.kept.contains(name) {
            format!("{name}_").into()
        } else {
            name.clone()
        })
    }

    fn block(&self, all: &Block) -> Read<Block> {
        let mut out = vec![];
        for one in all {
            self.stmt(one, &mut out)?;
        }
        Ok(out)
    }

    fn stmt(&self, one: &S, out: &mut Block) -> Read<()> {
        let line = one.line;
        let what = match &one.what {
            St::Not(what) => {
                return fail(line, format!("{what} is not possible in such a program"));
            }
            St::Expr(e) => St::Expr(self.expr(e)?),
            St::Assign(targets, value) => St::Assign(self.all(targets)?, self.expr(value)?),
            St::Augment(target, op, value) => {
                if matches!(op, Op::Pow | Op::Left) {
                    return fail(line, "write that as x = x ** y");
                }
                St::Augment(self.expr(target)?, *op, self.expr(value)?)
            }
            St::Annotated(_, None) => St::Pass,
            St::Annotated(target, Some(value)) => {
                St::Assign(vec![self.expr(target)?], self.expr(value)?)
            }
            St::For(target, iter, body, orelse) => St::For(
                self.expr(target)?,
                self.expr(iter)?,
                self.block(body)?,
                self.block(orelse)?,
            ),
            St::While(test, body, orelse) => {
                St::While(self.expr(test)?, self.block(body)?, self.block(orelse)?)
            }
            St::If(test, body, orelse) => {
                St::If(self.expr(test)?, self.block(body)?, self.block(orelse)?)
            }
            St::Break => St::Break,
            St::Continue => St::Continue,
            St::Pass => St::Pass,
            St::Def {
                name,
                params,
                body,
                decorated,
                types,
            } => {
                if *decorated {
                    return fail(line, "decorators are not possible");
                }
                self.named(line, name)?;
                let params = self.params(params)?;
                let body = self.block(body)?;
                if let Some((line, what)) = types {
                    return fail(*line, format!("{what} is not possible in such a program"));
                }
                St::Def {
                    name: name.clone(),
                    params: Rc::new(params),
                    body,
                    decorated: false,
                    types: None,
                }
            }
            St::Return(value) => St::Return(self.may(value)?),
            St::Global(names) => St::Global(self.names(line, names)?),
            St::Nonlocal(names) => St::Nonlocal(self.names(line, names)?),
            St::Try {
                body,
                handlers,
                orelse,
                finally,
            } => {
                let body = self.block(body)?;
                let handlers = handlers.iter().map(|one| self.handler(one));
                St::Try {
                    body,
                    handlers: handlers.collect::<Read<_>>()?,
                    orelse: self.block(orelse)?,
                    finally: self.block(finally)?,
                }
            }
            St::Assert(test, more) => St::Assert(self.expr(test)?, self.may(more)?),
            St::Raise(what, from) => St::Raise(self.may(what)?, self.may(from)?),
            St::Delete(all) => St::Delete(self.all(all)?),
            St::Import(all) => {
                // What is there anyway may be imported all the same: that is what one is used to write
                for one in all {
                    if !is_module(&one.name) {
                        return no_module(line, &one.name);
                    }
                    if let Some(other) = &one.other {
                        let name = self.named(line, other)?;
                        out.push(assign(line, name, name_of(line, &one.name)));
                    }
                }
                return Ok(());
            }
            St::ImportFrom(module, all, level) => {
                let module = match module {
                    Some(name) if is_module(name) && *level == 0 => name,
                    Some(name) => return no_module(line, name),
                    None => return no_module(line, "None"),
                };
                for one in all {
                    if !is_part(&one.name) {
                        return fail(line, format!("{module}.{} is not there", one.name));
                    }
                    let name = one.other.as_ref().unwrap_or(&one.name);
                    if !self.is_given(name) {
                        let what = Ex::Attribute(name_of(line, module), one.name.clone());
                        out.push(assign(line, self.named(line, name)?, new(line, line, what)));
                    }
                }
                return Ok(());
            }
        };
        out.push(Rc::new(Stmt { line, what }));
        Ok(())
    }

    fn names(&self, line: u32, all: &[Rc<str>]) -> Read<Vec<Rc<str>>> {
        all.iter().map(|one| self.named(line, one)).collect()
    }

    fn handler(&self, one: &Handler) -> Read<Rc<Handler>> {
        let line = one.line;
        let name = one.name.as_ref().map(|name| self.named(line, name));
        let name = name.transpose()?;
        let kind = match &one.kind {
            Some(kind) => self.expr(kind)?,
            None => name_of(line, "Exception"),
        };
        Ok(Rc::new(Handler {
            line,
            kind: Some(kind),
            name,
            body: self.block(&one.body)?,
        }))
    }

    fn param(&self, one: &Param) -> Read<Param> {
        Ok(Param {
            name: self.named(one.line, &one.name)?,
            line: one.line,
        })
    }

    fn params(&self, all: &Params) -> Read<Params> {
        let some = |all: &[Param]| all.iter().map(|one| self.param(one)).collect::<Read<_>>();
        let one = |one: &Option<Param>| one.as_ref().map(|one| self.param(one)).transpose();
        Ok(Params {
            nameless: some(&all.nameless)?,
            plain: some(&all.plain)?,
            all: one(&all.all)?,
            named: some(&all.named)?,
            named_defaults: all
                .named_defaults
                .iter()
                .map(|one| self.may(one))
                .collect::<Read<_>>()?,
            more: one(&all.more)?,
            defaults: self.all(&all.defaults)?,
        })
    }

    fn all(&self, all: &[E]) -> Read<Vec<E>> {
        all.iter().map(|one| self.expr(one)).collect()
    }

    fn may(&self, one: &Option<E>) -> Read<Option<E>> {
        one.as_ref().map(|one| self.expr(one)).transpose()
    }

    fn comps(&self, all: &[Comp]) -> Read<Vec<Comp>> {
        let one = |one: &Comp| {
            Ok(Comp {
                target: self.expr(&one.target)?,
                iter: self.expr(&one.iter)?,
                ifs: self.all(&one.ifs)?,
                is_async: one.is_async,
            })
        };
        all.iter().map(one).collect()
    }

    fn keywords(&self, all: &[Keyword]) -> Read<Vec<Keyword>> {
        let one = |one: &Keyword| {
            if let Some(name) = one.name.as_ref().filter(|name| name.starts_with('_')) {
                return fail(one.value.line, format!("{name} is not possible"));
            }
            Ok(Keyword {
                value: self.expr(&one.value)?,
                ..one.clone()
            })
        };
        all.iter().map(one).collect()
    }

    fn call(&self, line: u32, func: &E, plain: &[E], named: &[Keyword]) -> Read<Ex> {
        let mut named = named.to_vec();
        if let Ex::Name(name) = &func.what {
            if self.own.contains(name) {
                // A function of the program, and its own names for what it takes
                for one in &mut named {
                    if let Some(key) = &one.name {
                        one.name = Some(self.named(line, key)?);
                    }
                }
            }
            if self.kept.contains(name) {
                // They mean the sense, not their variable of the same name
                return Ok(Ex::Call(
                    func.clone(),
                    self.all(plain)?,
                    self.keywords(&named)?,
                ));
            }
        }
        Ok(Ex::Call(
            self.expr(func)?,
            self.all(plain)?,
            self.keywords(&named)?,
        ))
    }

    fn expr(&self, one: &E) -> Read<E> {
        let line = one.line;
        let what = match &one.what {
            Ex::Not(what) => {
                return fail(line, format!("{what} is not possible in such a program"));
            }
            Ex::Const(_) => return Ok(one.clone()),
            Ex::Name(name) => Ex::Name(self.named(line, name)?),
            Ex::Binary(a, op, b) => Ex::Binary(self.expr(a)?, *op, self.expr(b)?),
            Ex::Unary(op, a) => Ex::Unary(*op, self.expr(a)?),
            Ex::And(all) => Ex::And(self.all(all)?),
            Ex::Or(all) => Ex::Or(self.all(all)?),
            Ex::Compare(first, more) => {
                let first = self.expr(first)?;
                let more = more.iter().map(|(how, one)| Ok((*how, self.expr(one)?)));
                Ex::Compare(first, more.collect::<Read<_>>()?)
            }
            Ex::If(test, body, orelse) => {
                Ex::If(self.expr(test)?, self.expr(body)?, self.expr(orelse)?)
            }
            Ex::List(all) => Ex::List(self.all(all)?),
            Ex::Tuple(all) => Ex::Tuple(self.all(all)?),
            Ex::Set(all) => Ex::Set(self.all(all)?),
            Ex::Dict(all) => {
                let keys = all.iter().map(|one| self.may(&one.0));
                let keys: Vec<_> = keys.collect::<Read<_>>()?;
                let values = all.iter().map(|one| self.expr(&one.1));
                let values: Vec<_> = values.collect::<Read<_>>()?;
                Ex::Dict(keys.into_iter().zip(values).collect())
            }
            Ex::ListComp(elt, comps) => Ex::ListComp(self.expr(elt)?, self.comps(comps)?),
            Ex::SetComp(elt, comps) => Ex::SetComp(self.expr(elt)?, self.comps(comps)?),
            Ex::Gen(elt, comps) => Ex::Gen(self.expr(elt)?, self.comps(comps)?),
            Ex::DictComp(key, value, comps) => {
                Ex::DictComp(self.expr(key)?, self.expr(value)?, self.comps(comps)?)
            }
            Ex::Subscript(a, b) => Ex::Subscript(self.expr(a)?, self.expr(b)?),
            Ex::Slice(a, b, c) => Ex::Slice(self.may(a)?, self.may(b)?, self.may(c)?),
            Ex::Starred(a) => Ex::Starred(self.expr(a)?),
            Ex::Attribute(a, name) => {
                if !is_part(name) {
                    let more = if name.starts_with("format") {
                        ", take an f-string"
                    } else {
                        ""
                    };
                    return fail(line, format!(".{name} is not there{more}"));
                }
                Ex::Attribute(self.expr(a)?, name.clone())
            }
            Ex::Joined(all) => Ex::Joined(self.all(all)?),
            Ex::Formatted(a, how, spec) => Ex::Formatted(self.expr(a)?, *how, self.may(spec)?),
            Ex::Named(a, b) => Ex::Named(self.expr(a)?, self.expr(b)?),
            Ex::Lambda(params, body) => {
                Ex::Lambda(Rc::new(self.params(params)?), self.expr(body)?)
            }
            Ex::Call(func, plain, named) => self.call(line, func, plain, named)?,
        };
        Ok(new(line, one.end, what))
    }
}

fn no_module<T>(line: u32, name: &str) -> Read<T> {
    fail(
        line,
        format!("{name} is not there. Use the functions that see and act here"),
    )
}

fn new(line: u32, end: u32, what: Ex) -> E {
    Rc::new(Expr { line, end, what })
}

fn name_of(line: u32, name: &str) -> E {
    new(line, line, Ex::Name(name.into()))
}

fn assign(line: u32, name: Rc<str>, value: E) -> S {
    let target = new(line, line, Ex::Name(name));
    Rc::new(Stmt {
        line,
        what: St::Assign(vec![target], value),
    })
}
