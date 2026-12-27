//! What dicts can do, and those that count or make what is missing.

use crate::{
    calls::Args,
    compare::{Cmp, compare},
    dict::{Dict, Extra, no_key},
    kind::Kind,
    lists::{self, all_of},
    machine::Run,
    number::{Op, small},
    streams::{State, Stream},
    takes,
    value::{Do, Stop, Value, View, Way},
    work::{self, binary},
};
use std::rc::Rc;

pub fn dict(this: &Value) -> Do<&Rc<Dict>> {
    match this {
        Value::Dict(one) => Ok(one),
        _ => Err(Stop::kind("this is no dict")),
    }
}

fn key_error(why: &str) -> Stop {
    no_key(&why.into())
}

/// Takes in what is in another one, or pairs.
pub fn update(run: &mut Run<'_>, to: &Dict, from: &Value) -> Do<()> {
    if let Value::Dict(from) = from {
        for (key, value) in from.pairs() {
            to.put(key, value)?;
        }
        return Ok(());
    }
    let stream = work::iter(from)?;
    let mut n = 0;
    while let Some(one) = stream.next(run)? {
        run.step()?;
        if to.kind() == Kind::OrderedDict {
            let mut two = all_of(run, &one)?;
            match two.len() {
                0 => return Err(Stop::value("need more than 0 values to unpack")),
                1 => return Err(Stop::value("need more than 1 value to unpack")),
                2 => {}
                _ => return Err(Stop::value("too many values to unpack (expected 2)")),
            }
            let value = two.pop().unwrap_or(Value::None);
            to.put(two.remove(0), value)?;
            continue;
        }
        if !work::goes(&one) {
            return Err(Stop::kind(format!(
                "cannot convert dictionary update sequence element #{n} to a sequence"
            )));
        }
        let mut two = all_of(run, &one)?;
        if two.len() != 2 {
            return Err(Stop::value(format!(
                "dictionary update sequence element #{n} has length {}; 2 is required",
                two.len()
            )));
        }
        let value = two.pop().unwrap_or(Value::None);
        to.put(two.remove(0), value)?;
        n += 1;
    }
    Ok(())
}

fn name_all(to: &Dict, named: Vec<(Rc<str>, Value)>) -> Do<()> {
    named
        .into_iter()
        .try_for_each(|(key, value)| to.put((&*key).into(), value))
}

/// `dict(…)`, `OrderedDict(…)`, `defaultdict(make, …)`, `Counter(…)`
pub fn make(run: &mut Run<'_>, kind: Kind, mut args: Args) -> Do<Value> {
    let extra = match kind {
        Kind::Counter => Extra::Counter,
        Kind::OrderedDict => Extra::Ordered,
        Kind::DefaultDict => {
            let make = if args.plain.is_empty() {
                Value::None
            } else {
                args.plain.remove(0)
            };
            if !make.is_none() && !run.callable(&make) {
                return Err(Stop::kind("first argument must be callable or None"));
            }
            Extra::Default(make)
        }
        _ => Extra::None,
    };
    let new = Dict::new(extra);
    if kind == Kind::Counter {
        if args.plain.len() > 1 {
            return Err(Stop::kind(format!(
                "Counter.__init__() takes from 1 to 2 positional arguments but {} were given",
                args.plain.len() + 1
            )));
        }
        count_more(run, &new, args)?;
    } else {
        at_most_one(kind, "dict", &args)?;
        if let Some(from) = args.plain.first() {
            update(run, &new, from)?;
        }
        name_all(&new, args.named)?;
    }
    Ok(Value::Dict(Rc::new(new)))
}

fn at_most_one(kind: Kind, name: &str, args: &Args) -> Do<()> {
    let many = args.plain.len();
    if kind == Kind::OrderedDict && many > 1 {
        return Err(Stop::kind(format!(
            "expected at most 1 argument, got {many}"
        )));
    }
    takes::count(name, many, 0, 1)
}

// ---- counting

fn count_of(dict: &Dict, key: &Value) -> Do<Value> {
    Ok(dict.get(key)?.unwrap_or(Value::Int(0)))
}

/// `Counter.update`: counts what comes, or adds the numbers of another one.
fn count_more(run: &mut Run<'_>, to: &Dict, args: Args) -> Do<()> {
    let named = Dict::default();
    name_all(&named, args.named)?;
    let mut all = args.plain;
    if named.size() > 0 {
        all.push(Value::Dict(Rc::new(named)));
    }
    for from in all {
        match &from {
            Value::None => {}
            Value::Dict(from) => {
                for (key, value) in from.pairs() {
                    let sum = match to.get(&key)? {
                        Some(there) => binary(run, Op::Add, &value, &there, false)?,
                        None => value,
                    };
                    to.put(key, sum)?;
                }
            }
            from => {
                let stream = work::iter(from)?;
                while let Some(key) = stream.next(run)? {
                    run.step()?;
                    let n = count_of(to, &key)?;
                    let n = match small(&n) {
                        Some(n) if n < i64::MAX => Value::Int(n + 1),
                        _ => binary(run, Op::Add, &n, &Value::Int(1), false)?,
                    };
                    to.put(key, n)?;
                }
            }
        }
    }
    Ok(())
}

fn over_zero(value: &Value) -> Do<bool> {
    compare(Cmp::Gt, value, &Value::Int(0))
}

/// `+counter` and `-counter`: only what counts more than nothing.
pub fn positive(one: &Dict, minus: bool) -> Do<Value> {
    let new = Dict::new(Extra::Counter);
    for (key, value) in one.pairs() {
        if minus {
            if compare(Cmp::Lt, &value, &Value::Int(0))? {
                new.put(key, work::unary(crate::syntax::ast::Un::Minus, &value)?)?;
            }
        } else if over_zero(&value)? {
            new.put(key, value)?;
        }
    }
    Ok(Value::Dict(Rc::new(new)))
}

/// `a + b`, `a - b`, `a & b`, `a | b` of two that count.
pub fn count_both(run: &mut Run<'_>, how: Op, a: &Dict, b: &Dict) -> Do<Value> {
    let new = Dict::new(Extra::Counter);
    for (key, n) in a.pairs() {
        run.step()?;
        let other = count_of(b, &key)?;
        let done = match how {
            Op::Add | Op::Sub => binary(run, how, &n, &other, false)?,
            _ => {
                let less = compare(Cmp::Lt, &n, &other)?;
                if less == (how == Op::And) { n } else { other }
            }
        };
        if over_zero(&done)? {
            new.put(key, done)?;
        }
    }
    if how != Op::And {
        for (key, n) in b.pairs() {
            run.step()?;
            if a.has(&key)? {
                continue;
            }
            let n = match how {
                Op::Sub => binary(run, Op::Sub, &Value::Int(0), &n, false)?,
                _ => n,
            };
            if over_zero(&n)? {
                new.put(key, n)?;
            }
        }
    }
    Ok(Value::Dict(Rc::new(new)))
}

/// `a += b` and its sisters for one that counts. False: that is none of them.
pub fn count_into(run: &mut Run<'_>, how: Op, a: &Dict, b: &Value) -> Do<bool> {
    if !matches!(how, Op::Add | Op::Sub | Op::And | Op::Or) {
        return Ok(false);
    }
    let Value::Dict(b) = b else {
        if how == Op::And {
            return Err(Stop::kind(format!(
                "'{}' object is not subscriptable",
                b.kind()
            )));
        }
        return Err(crate::parts::no_part(b, "items"));
    };
    if how == Op::And {
        for (key, n) in a.pairs() {
            let other = match b.get(&key)? {
                Some(other) => other,
                None if b.kind() == Kind::Counter => Value::Int(0),
                None => return Err(no_key(&key)),
            };
            if compare(Cmp::Lt, &other, &n)? {
                a.put(key, other)?;
            }
        }
    } else {
        for (key, other) in b.pairs() {
            let n = count_of(a, &key)?;
            if how == Op::Or {
                if compare(Cmp::Gt, &other, &n)? {
                    a.put(key, other)?;
                }
            } else {
                let n = binary(run, how, &n, &other, true)?;
                a.put(key, n)?;
            }
        }
    }
    for (key, n) in a.pairs() {
        if !over_zero(&n)? {
            a.take(&key)?;
        }
    }
    Ok(true)
}

fn most_common(run: &mut Run<'_>, this: &Value, args: Args) -> Do<Value> {
    let takes = crate::calls::Takes::new("Counter.most_common", "self, n=None");
    let n = takes.bind(args)?.remove(0);
    let pairs = dict(this)?.pairs();
    let mut all: Vec<Value> = pairs
        .into_iter()
        .map(|(k, v)| Value::tuple(vec![k, v]))
        .collect();
    let by = Value::Native(Rc::new(crate::value::Native::Plain {
        name: "itemgetter",
        kind: Kind::Builtin,
        what: |run, args| lists::at(run, &args.plain[0], &Value::Int(1)),
    }));
    lists::sort(run, &mut all, Some(&by), true)?;
    if !n.is_none() {
        let n =
            takes::index(&n).map_err(|_| crate::compare::unordered(">=", &n, &Value::Int(0)))?;
        all.truncate(usize::try_from(n).unwrap_or(0));
    }
    Ok(Value::list(all))
}

fn elements(run: &mut Run<'_>, this: &Value, args: Args) -> Do<Value> {
    crate::calls::Takes::new("Counter.elements", "self").bind(args)?;
    let mut all = vec![];
    for (key, n) in dict(this)?.pairs() {
        let n = usize::try_from(takes::index(&n)?).unwrap_or(0);
        work::roomy_for(all.len().saturating_add(n))?;
        run.steps(n)?;
        all.resize(all.len() + n, key);
    }
    Ok(Stream::value(Kind::Chain, State::Ready(all.into_iter())))
}

// ---- what a dict can do

fn view(name: &'static str, what: Kind, this: &Value, args: &Args) -> Do<Value> {
    takes::nothing(name, args)?;
    Ok(Value::View(Rc::new(View {
        what,
        dict: dict(this)?.clone(),
    })))
}

pub fn dict_way(kind: Kind, name: &str) -> Option<(&'static str, Way)> {
    Some(match (kind, name) {
        (Kind::Counter, "most_common") => ("most_common", most_common),
        (Kind::Counter, "elements") => ("elements", elements),
        (Kind::Counter, "total") => ("total", |run, this, args| {
            crate::calls::Takes::new("Counter.total", "self").bind(args)?;
            let all = dict(this)?.pairs().into_iter().map(|one| one.1).collect();
            crate::plain::sum(run, &Value::list(all), Value::Int(0))
        }),
        (Kind::Counter, "update") => ("update", |run, this, args| {
            if args.plain.len() > 1 {
                return Err(Stop::kind(format!(
                    "Counter.update() takes from 1 to 2 positional arguments but {} were given",
                    args.plain.len() + 1
                )));
            }
            count_more(run, dict(this)?, args)?;
            Ok(Value::None)
        }),
        (Kind::Counter, "fromkeys") => ("fromkeys", |_, _, _| {
            Err(Stop::new(
                Kind::RuntimeError,
                "Counter.fromkeys() is undefined.  Use Counter(iterable) instead.",
            ))
        }),
        (Kind::OrderedDict, "move_to_end") => ("move_to_end", |_, this, args| {
            let all = takes::clinic("move_to_end", &["key", "last"], 0, 1, 2, args)?;
            let one = dict(this)?;
            let key = all[0].clone().unwrap_or(Value::None);
            let last = all[1].as_ref().is_none_or(work::truth);
            if last {
                match one.take(&key)? {
                    Some(value) => one.put(key, value)?,
                    None => return Err(no_key(&key)),
                }
            } else if !one.put_first(&key)? {
                return Err(no_key(&key));
            }
            Ok(Value::None)
        }),
        (Kind::OrderedDict, "popitem") => ("popitem", |_, this, args| {
            let all = takes::clinic("popitem", &["last"], 0, 0, 1, args)?;
            let last = all[0].as_ref().is_none_or(work::truth);
            let one = dict(this)?;
            let pair = if last {
                one.before(usize::MAX)
            } else {
                one.next(0)
            };
            let Some((_, key, value)) = pair else {
                return Err(key_error("dictionary is empty"));
            };
            one.take(&key)?;
            Ok(Value::tuple(vec![key, value]))
        }),
        (Kind::OrderedDict, "pop") => ("pop", |_, this, args| {
            let all = takes::clinic("pop", &["key", "default"], 0, 1, 2, args)?;
            let key = all[0].clone().unwrap_or(Value::None);
            match (dict(this)?.take(&key)?, &all[1]) {
                (Some(value), _) => Ok(value),
                (None, Some(other)) => Ok(other.clone()),
                _ => Err(no_key(&key)),
            }
        }),
        (_, "keys") => ("keys", |_, this, args| {
            view("dict.keys", Kind::Keys, this, &args)
        }),
        (_, "values") => ("values", |_, this, args| {
            view("dict.values", Kind::Values, this, &args)
        }),
        (_, "items") => ("items", |_, this, args| {
            view("dict.items", Kind::Items, this, &args)
        }),
        (_, "get") => ("get", |_, this, args| {
            let args = takes::some("dict.get", args, 1, 2)?;
            let found = dict(this)?.get(&args[0])?;
            Ok(found.or(args.get(1).cloned()).unwrap_or(Value::None))
        }),
        (_, "setdefault") => ("setdefault", |_, this, args| {
            let args = takes::some("dict.setdefault", args, 1, 2)?;
            let one = dict(this)?;
            if let Some(value) = one.get(&args[0])? {
                return Ok(value);
            }
            let value = args.get(1).cloned().unwrap_or(Value::None);
            one.put(args[0].clone(), value.clone())?;
            Ok(value)
        }),
        (_, "pop") => ("pop", |_, this, args| {
            let args = takes::some("dict.pop", args, 1, 2)?;
            match (dict(this)?.take(&args[0])?, args.get(1)) {
                (Some(value), _) => Ok(value),
                (None, Some(other)) => Ok(other.clone()),
                _ => Err(no_key(&args[0])),
            }
        }),
        (_, "popitem") => ("popitem", |_, this, args| {
            takes::nothing("dict.popitem", &args)?;
            let one = dict(this)?;
            let Some((_, key, value)) = one.before(usize::MAX) else {
                return Err(key_error("popitem(): dictionary is empty"));
            };
            one.take(&key)?;
            Ok(Value::tuple(vec![key, value]))
        }),
        (_, "update") => ("update", |run, this, args| {
            let one = dict(this)?;
            at_most_one(one.kind(), "update", &args)?;
            if let Some(from) = args.plain.first() {
                update(run, one, from)?;
            }
            name_all(one, args.named)?;
            Ok(Value::None)
        }),
        (_, "clear") => ("clear", |_, this, args| {
            takes::nothing("dict.clear", &args)?;
            dict(this)?.clear();
            Ok(Value::None)
        }),
        (_, "copy") => ("copy", |_, this, args| {
            takes::nothing("dict.copy", &args)?;
            Ok(Value::Dict(Rc::new(dict(this)?.copy())))
        }),
        (_, "fromkeys") => ("fromkeys", |run, this, args| {
            // It can be asked of the type as well as of one of its dicts
            let new = match this {
                Value::Dict(one) if one.kind() == Kind::DefaultDict => {
                    Dict::new(Extra::Default(Value::None))
                }
                Value::Dict(one) => one.like(),
                Value::Kind(Kind::OrderedDict) => Dict::new(Extra::Ordered),
                Value::Kind(Kind::DefaultDict) => Dict::new(Extra::Default(Value::None)),
                _ => Dict::default(),
            };
            let args = takes::some("dict.fromkeys", args, 1, 2)?;
            let value = args.get(1).cloned().unwrap_or(Value::None);
            for key in all_of(run, &args[0])? {
                new.put(key, value.clone())?;
            }
            Ok(Value::Dict(Rc::new(new)))
        }),
        _ => return None,
    })
}

/// The keys, values and items of a dict.
pub fn view_way(name: &str) -> Option<(&'static str, Way)> {
    Some(match name {
        "isdisjoint" => ("isdisjoint", |run, this, args| {
            let other = takes::one("dict_keys.isdisjoint", args)?;
            for one in all_of(run, &other)? {
                run.step()?;
                if work::has(run, this, &one)? {
                    return Ok(Value::Bool(false));
                }
            }
            Ok(Value::Bool(true))
        }),
        _ => return None,
    })
}
