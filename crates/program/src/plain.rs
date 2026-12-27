//! The functions and types that are there without a module: `len`, `int`, `sorted`.

use crate::{
    calls::Args,
    dicts,
    kind::Kind,
    lists::{self, all_of},
    machine::Run,
    number::{self, Op, big, small},
    sets, show,
    streams::{State, Stream},
    takes,
    value::{Deque, Do, Native, Raised, Row, Stop, Value},
    work::{binary, iter, truth},
};
use num_traits::ToPrimitive;
use std::rc::Rc;

/// The types that a program can name.
const KINDS: &[Kind] = &[
    Kind::Bool,
    Kind::Dict,
    Kind::Enumerate,
    Kind::Filter,
    Kind::Float,
    Kind::FrozenSet,
    Kind::Int,
    Kind::List,
    Kind::Map,
    Kind::Reversed,
    Kind::Set,
    Kind::Slice,
    Kind::Str,
    Kind::Tuple,
    Kind::Zip,
    Kind::Exception,
    Kind::ValueError,
    Kind::IndexError,
    Kind::KeyError,
    Kind::TypeError,
    Kind::ZeroDivisionError,
    Kind::StopIteration,
    Kind::AttributeError,
    Kind::RuntimeError,
    Kind::ArithmeticError,
    Kind::LookupError,
];

pub(crate) type What = fn(&mut Run<'_>, Args) -> Do<Value>;

pub fn native(name: &'static str, kind: Kind, what: What) -> Value {
    Value::Native(Rc::new(Native::Plain { name, kind, what }))
}

/// What a name stands for that nobody has given or made.
pub fn plain(name: &str) -> Option<Value> {
    if let Some(kind) = KINDS.iter().find(|kind| kind.name() == name) {
        return Some(Value::Kind(*kind));
    }
    let (name, what): (&'static str, What) = match name {
        "abs" => ("abs", |_, args| abs(&takes::one("abs", args)?)),
        "all" => ("all", |run, args| any(run, "all", args, false)),
        "any" => ("any", |run, args| any(run, "any", args, true)),
        "divmod" => ("divmod", |_, args| {
            let args = takes::some("divmod", args, 2, 2)?;
            number::both(&args[0], &args[1]).unwrap_or_else(|| {
                Err(Stop::kind(format!(
                    "unsupported operand type(s) for divmod(): '{}' and '{}'",
                    args[0].kind(),
                    args[1].kind()
                )))
            })
        }),
        "isinstance" => ("isinstance", |_, args| {
            let args = takes::some("isinstance", args, 2, 2)?;
            Ok(is_a(&args[0], &args[1])?.into())
        }),
        "iter" => ("iter", |run, args| {
            let args = takes::some("iter", args, 1, 2)?;
            match &args[..] {
                [what, last] => {
                    if !run.callable(what) {
                        return Err(Stop::kind("iter(v, w): v must be callable"));
                    }
                    let state = State::Until(what.clone(), last.clone());
                    Ok(Stream::value(Kind::CallIter, state))
                }
                all => iter(&all[0]).map(Value::Stream),
            }
        }),
        "len" => ("len", |_, args| {
            Ok(crate::spec::size(&takes::one("len", args)?)?.into())
        }),
        "max" => ("max", |run, args| most(run, "max", args, true)),
        "min" => ("min", |run, args| most(run, "min", args, false)),
        "next" => ("next", |run, args| {
            let args = takes::some("next", args, 1, 2)?;
            let Value::Stream(stream) = &args[0] else {
                return Err(Stop::kind(format!(
                    "'{}' object is not an iterator",
                    args[0].kind()
                )));
            };
            match (run.next(stream)?, args.get(1)) {
                (Some(one), _) => Ok(one),
                (None, Some(other)) => Ok(other.clone()),
                _ => Err(Stop::Raise(Raised::new(Kind::StopIteration, vec![]))),
            }
        }),
        "round" => ("round", |_, args| {
            let args = takes::clinic("round", &["number", "ndigits"], 0, 1, 2, args)?;
            let digits = args[1].clone().filter(|one| !one.is_none());
            round(args[0].as_ref().unwrap_or(&Value::None), digits.as_ref())
        }),
        "sorted" => ("sorted", |run, mut args| {
            takes::count("sorted", args.plain.len(), 1, 1)?;
            let mut all = all_of(run, &args.plain.remove(0))?;
            let (key, back) = lists::sort_wishes(args)?;
            lists::sort(run, &mut all, key.as_ref(), back)?;
            Ok(Value::list(all))
        }),
        "sum" => ("sum", |run, args| {
            let args = takes::clinic("sum", &["", "start"], 1, 1, 2, args)?;
            let none = Value::None;
            let start = args[1].clone().unwrap_or(Value::Int(0));
            sum(run, args[0].as_ref().unwrap_or(&none), start)
        }),
        "chr" => ("chr", |_, args| {
            let n = takes::one("chr", args)?;
            let n = big(&n).ok_or_else(|| takes::no_whole(&n))?.to_u32();
            match n.filter(|n| *n < 0x11_0000) {
                Some(n) => Ok(char::from_u32(n).unwrap_or('\u{fffd}').into()),
                None => Err(Stop::value("chr() arg not in range(0x110000)")),
            }
        }),
        "ord" => ("ord", |_, args| {
            let one = takes::one("ord", args)?;
            let many = match &one {
                Value::Str(text) => match (text.size(), text.at(0)) {
                    (1, Some(c)) => return Ok(i64::from(c as u32).into()),
                    (n, _) => n,
                },
                Value::Bytes(all) => match all[..] {
                    [b] => return Ok(i64::from(b).into()),
                    _ => all.len(),
                },
                _ => {
                    return Err(Stop::kind(format!(
                        "ord() expected string of length 1, but {} found",
                        one.kind()
                    )));
                }
            };
            Err(Stop::kind(format!(
                "ord() expected a character, but string of length {many} found"
            )))
        }),
        "hash" => ("hash", |_, args| {
            Ok(crate::compare::hash(&takes::one("hash", args)?)?.into())
        }),
        "repr" => ("repr", |_, args| {
            Ok(show::repr(&takes::one("repr", args)?)?.into())
        }),
        "bin" => ("bin", |_, args| based(&takes::one("bin", args)?, "0b", 2)),
        "hex" => ("hex", |_, args| based(&takes::one("hex", args)?, "0x", 16)),
        "range" => {
            return Some(native("_range", Kind::Function, |_, args| {
                if let Some((name, _)) = args.named.first() {
                    return Err(crate::calls::unexpected::<&str>("_range", name, &[]));
                }
                lists::range(&args.plain)
            }));
        }
        _ => return None,
    };
    Some(native(name, Kind::Builtin, what))
}

fn abs(one: &Value) -> Do<Value> {
    Ok(match one {
        Value::Float(x) => x.abs().into(),
        Value::Complex(two) => crate::maths::length(&[two.0, two.1]).into(),
        _ => match big(one) {
            Some(n) => num_bigint::BigInt::from(n.magnitude().clone()).into(),
            None => {
                return Err(Stop::kind(format!(
                    "bad operand type for abs(): '{}'",
                    one.kind()
                )));
            }
        },
    })
}

/// `any`, and `all`, which looks for one that is not so.
fn any(run: &mut Run<'_>, name: &str, args: Args, wanted: bool) -> Do<Value> {
    let stream = iter(&takes::one(name, args)?)?;
    while let Some(one) = stream.next(run)? {
        run.step()?;
        if truth(&one) == wanted {
            return Ok(Value::Bool(wanted));
        }
    }
    Ok(Value::Bool(!wanted))
}

fn based(one: &Value, start: &str, base: u32) -> Do<Value> {
    let n = big(one).ok_or_else(|| takes::no_whole(one))?;
    let sign = if n.sign() == num_bigint::Sign::Minus {
        "-"
    } else {
        ""
    };
    Ok(format!("{sign}{start}{}", n.magnitude().to_str_radix(base)).into())
}

/// `isinstance(value, kind)`
fn is_a(value: &Value, kind: &Value) -> Do<bool> {
    Ok(match kind {
        Value::Kind(kind) => value.sort().is(*kind),
        Value::Union(all) => all.iter().any(|kind| value.sort().is(*kind)),
        Value::Tuple(all) => {
            let _deeper = crate::compare::Deeper::new(" in __instancecheck__")?;
            for kind in all.iter() {
                if is_a(value, kind)? {
                    return Ok(true);
                }
            }
            false
        }
        _ => {
            return Err(Stop::kind(
                "isinstance() arg 2 must be a type, a tuple of types, or a union",
            ));
        }
    })
}

/// `max` and `min`
fn most(run: &mut Run<'_>, name: &str, args: Args, largest: bool) -> Do<Value> {
    let (mut key, mut other) = (None, None);
    if args.plain.is_empty() {
        return Err(Stop::kind(format!(
            "{name} expected at least 1 argument, got 0"
        )));
    }
    for (what, value) in args.named {
        match &*what {
            "key" => key = Some(value).filter(|key| !key.is_none()),
            "default" => other = Some(value),
            _ => return Err(crate::calls::unexpected(name, &what, &["key", "default"])),
        }
    }
    let stream = match &args.plain[..] {
        [all] => iter(all)?,
        _ if other.is_some() => {
            return Err(Stop::kind(format!(
                "Cannot specify a default for {name}() with multiple positional arguments"
            )));
        }
        _ => iter(&Value::tuple(args.plain))?,
    };
    let mut best: Option<(Value, Value)> = None;
    while let Some(one) = stream.next(run)? {
        let by = match &key {
            Some(key) => run.ask(key, vec![one.clone()])?,
            None => one.clone(),
        };
        let better = match &best {
            Some(best) => lists::beats(run, &by, &best.0, largest)?,
            None => true,
        };
        if better {
            best = Some((by, one));
        }
    }
    match best.map(|best| best.1).or(other) {
        Some(best) => Ok(best),
        None => Err(Stop::value(format!("{name}() iterable argument is empty"))),
    }
}

fn round(one: &Value, digits: Option<&Value>) -> Do<Value> {
    if let Value::Float(x) = one {
        let Some(digits) = digits else {
            return number::cut(x.round_ties_even());
        };
        let n = match small(digits) {
            Some(n) => n,
            None => match big(digits) {
                Some(n) if n.sign() == num_bigint::Sign::Minus => i64::MIN + 1,
                Some(_) => i64::MAX,
                None => return Err(takes::no_whole(digits)),
            },
        };
        return Ok(number::round_to(*x, n)?.into());
    }
    let Some(n) = big(one) else {
        return Err(Stop::kind(format!(
            "type {} doesn't define __round__ method",
            one.kind()
        )));
    };
    match digits {
        None => Ok(n.into_owned().into()),
        Some(digits) => {
            let digits = big(digits).ok_or_else(|| takes::no_whole(digits))?;
            Ok(number::round_whole(&n, &digits).into())
        }
    }
}

/// `sum(all, start)`. What gets lost with numbers with a point is kept, and added at the end.
pub fn sum(run: &mut Run<'_>, all: &Value, start: Value) -> Do<Value> {
    let no = match start {
        Value::Str(_) => "strings [use ''.join(seq) instead]",
        Value::Bytes(_) => "bytes [use b''.join(seq) instead]",
        _ => "",
    };
    let stream = iter(all)?;
    if !no.is_empty() {
        return Err(Stop::kind(format!("sum() can't sum {no}")));
    }
    let mut sum = start;
    let mut lost = 0.0f64;
    let done = |sum: Value, lost: f64| match sum {
        Value::Float(x) if lost != 0.0 && lost.is_finite() => Value::Float(x + lost),
        sum => sum,
    };
    while let Some(one) = stream.next(run)? {
        run.step()?;
        sum = match (&sum, &one) {
            (Value::Float(x), Value::Float(y)) => {
                let next = x + y;
                lost += if x.abs() >= y.abs() {
                    (x - next) + y
                } else {
                    (y - next) + x
                };
                Value::Float(next)
            }
            (Value::Float(x), Value::Int(n)) => Value::Float(x + *n as f64),
            _ => {
                let before = done(sum, std::mem::take(&mut lost));
                binary(run, Op::Add, &before, &one, false)?
            }
        };
    }
    Ok(done(sum, lost))
}

/// `float(value)`
pub fn float(value: &Value) -> Do<f64> {
    if let Some(x) = number::float(value) {
        return x;
    }
    let text = match value {
        Value::Str(text) => number::read_float(text.as_str()),
        Value::Bytes(all) => std::str::from_utf8(all).ok().and_then(number::read_float),
        _ => {
            return Err(Stop::kind(format!(
                "float() argument must be a string or a real number, not '{}'",
                value.kind()
            )));
        }
    };
    match text {
        Some(x) => Ok(x),
        None => Err(Stop::value(format!(
            "could not convert string to float: {}",
            show::repr(value)?
        ))),
    }
}

/// `int(value)`
pub fn int(value: &Value) -> Do<Value> {
    match value {
        Value::Float(x) => number::cut(*x),
        Value::Str(_) | Value::Bytes(_) => read(value, 10),
        _ => match big(value) {
            Some(n) => Ok(n.into_owned().into()),
            None => Err(Stop::kind(format!(
                "int() argument must be a string, a bytes-like object or a real number, not '{}'",
                value.kind()
            ))),
        },
    }
}

fn read(value: &Value, base: u32) -> Do<Value> {
    let n = match value {
        Value::Str(text) => number::read_whole(text.as_str(), base)?,
        Value::Bytes(all) => match std::str::from_utf8(all) {
            Ok(text) => number::read_whole(text, base)?,
            Err(_) => None,
        },
        _ => {
            return Err(Stop::kind(
                "int() can't convert non-string with explicit base",
            ));
        }
    };
    match n {
        Some(n) => Ok(n.into()),
        None => {
            let shown: String = show::repr(value)?.chars().take(200).collect();
            Err(Stop::value(format!(
                "invalid literal for int() with base {base}: {shown}"
            )))
        }
    }
}

/// At most one plain value: `list(all)`.
fn only(name: &str, args: Args) -> Do<Option<Value>> {
    takes::no_names(name, &args)?;
    takes::count(name, args.plain.len(), 0, 1)?;
    Ok(args.plain.into_iter().next())
}

fn streams(all: &[Value]) -> Do<Vec<Rc<Stream>>> {
    all.iter().map(iter).collect()
}

/// `kind(…)`: something new of this type.
pub fn make(run: &mut Run<'_>, kind: Kind, mut args: Args) -> Do<Value> {
    if kind.is(Kind::BaseException) {
        takes::no_names(kind.short(), &args)?;
        return Ok(Value::Raised(Raised::new(kind, args.plain)));
    }
    Ok(match kind {
        Kind::Bool => Value::Bool(only("bool", args)?.as_ref().is_some_and(truth)),
        Kind::Int => {
            takes::count("int", args.plain.len(), 0, 2)?;
            let args = takes::clinic("int", &["", "base"], 1, 0, 2, args)?;
            match (&args[0], &args[1]) {
                (None, None) => Value::Int(0),
                (Some(value), None) => int(value)?,
                (None, Some(_)) => return Err(Stop::kind("int() missing string argument")),
                (Some(value), Some(base)) => {
                    let base = takes::index(base)?;
                    match u32::try_from(base) {
                        Ok(base @ (0 | 2..=36)) => read(value, base)?,
                        _ => {
                            return Err(Stop::value("int() base must be >= 2 and <= 36, or 0"));
                        }
                    }
                }
            }
        }
        Kind::Float => match only("float", args)? {
            Some(value) => float(&value)?.into(),
            None => 0.0.into(),
        },
        Kind::Str => {
            takes::count("str", args.plain.len(), 0, 3)?;
            let args = takes::clinic("str", &["object", "encoding", "errors"], 0, 0, 3, args)?;
            for (name, one) in ["encoding", "errors"].iter().zip(&args[1..]) {
                if let Some(one) = one.as_ref().filter(|one| one.as_str().is_none()) {
                    return Err(Stop::kind(format!(
                        "str() argument '{name}' must be str, not {}",
                        one.kind()
                    )));
                }
            }
            match (&args[0], args[1].is_some() || args[2].is_some()) {
                (None, _) => "".into(),
                (Some(value), false) => show::text(value)?.into(),
                (Some(Value::Bytes(all)), _) => match std::str::from_utf8(all) {
                    Ok(text) => text.into(),
                    Err(_) => return Err(Stop::value("'utf-8' codec can't decode these bytes")),
                },
                (Some(Value::Str(_)), _) => {
                    return Err(Stop::kind("decoding str is not supported"));
                }
                (Some(value), _) => {
                    return Err(Stop::kind(format!(
                        "decoding to str: need a bytes-like object, {} found",
                        value.kind()
                    )));
                }
            }
        }
        Kind::List => match only("list", args)? {
            Some(all) => Value::list(all_of(run, &all)?),
            None => Value::list(vec![]),
        },
        Kind::Tuple => match only("tuple", args)? {
            Some(all @ Value::Tuple(_)) => all,
            Some(all) => Value::tuple(all_of(run, &all)?),
            None => Value::tuple(vec![]),
        },
        Kind::Set | Kind::FrozenSet => {
            let fixed = kind == Kind::FrozenSet;
            match only(kind.short(), args)? {
                Some(Value::Set(one)) if fixed && one.fixed => Value::Set(one),
                Some(all) => Value::Set(Rc::new(sets::of(run, &all, fixed)?)),
                None => Value::Set(Rc::new(crate::set::Set::new(fixed))),
            }
        }
        Kind::Dict | Kind::Counter | Kind::DefaultDict | Kind::OrderedDict => {
            dicts::make(run, kind, args)?
        }
        Kind::Deque => {
            if args.plain.len() + args.named.len() > 2 {
                return Err(Stop::kind(format!(
                    "deque() takes at most 2 arguments ({} given)",
                    args.plain.len() + args.named.len()
                )));
            }
            let args = takes::clinic("deque", &["iterable", "maxlen"], 0, 0, 2, args)?;
            let most = match &args[1] {
                None | Some(Value::None) => None,
                Some(n) if !n.is_whole() => return Err(Stop::kind("an integer is required")),
                Some(n) => Some(
                    usize::try_from(takes::index(n)?)
                        .map_err(|_| Stop::value("maxlen must be non-negative"))?,
                ),
            };
            let new = Deque::new(vec![], most);
            if let Some(all) = &args[0] {
                let stream = iter(all)?;
                while let Some(one) = stream.next(run)? {
                    run.step()?;
                    new.push(one);
                }
            }
            new.state.set(0);
            Value::Deque(new)
        }
        Kind::Slice => {
            let args = takes::some("slice", args, 1, 3)?;
            let none = Value::None;
            Value::Slice(Rc::new(Row(match args.len() {
                1 => vec![none.clone(), args[0].clone(), none],
                _ => vec![
                    args[0].clone(),
                    args[1].clone(),
                    args.get(2).cloned().unwrap_or(none),
                ],
            })))
        }
        Kind::Enumerate => {
            if let Some((name, _)) = args
                .named
                .iter()
                .find(|one| !matches!(&*one.0, "iterable" | "start"))
            {
                return Err(Stop::kind(format!(
                    "'{name}' is an invalid keyword argument for enumerate()"
                )));
            }
            if args.plain.is_empty() && args.named.is_empty() {
                return Err(Stop::kind(
                    "enumerate() missing required argument 'iterable'",
                ));
            }
            let args = takes::clinic("enumerate", &["iterable", "start"], 0, 1, 2, args)?;
            let start = args[1].clone().unwrap_or(Value::Int(0));
            if !start.is_whole() {
                return Err(takes::no_whole(&start));
            }
            let it = iter(args[0].as_ref().unwrap_or(&Value::None))?;
            Stream::value(kind, State::Enumerate(it, start))
        }
        Kind::Map => {
            takes::no_names("map", &args)?;
            if args.plain.len() < 2 {
                return Err(Stop::kind("map() must have at least two arguments."));
            }
            let what = args.plain.remove(0);
            Stream::value(kind, State::Map(what, streams(&args.plain)?))
        }
        Kind::Filter => {
            let args = takes::some("filter", args, 2, 2)?;
            Stream::value(kind, State::Filter(args[0].clone(), iter(&args[1])?))
        }
        Kind::Zip => {
            let mut strict = false;
            for (name, value) in &args.named {
                match &**name {
                    "strict" => strict = truth(value),
                    name => return Err(crate::calls::unexpected("zip", name, &["strict"])),
                }
            }
            Stream::value(kind, State::Zip(streams(&args.plain)?, strict))
        }
        Kind::Reversed => {
            let one = takes::some("reversed", args, 1, 1)?.remove(0);
            reversed(&one)?
        }
        kind => crate::rows::make(run, kind, args)?,
    })
}

fn reversed(one: &Value) -> Do<Value> {
    let back = |dict: &Rc<crate::dict::Dict>, what| {
        let kind = match (dict.kind(), what) {
            (Kind::OrderedDict, _) => Kind::OrderedIter,
            (_, Kind::Keys) => Kind::KeyBack,
            (_, Kind::Values) => Kind::ValueBack,
            _ => Kind::ItemBack,
        };
        Stream::value(
            kind,
            State::DictBack(dict.clone(), what, usize::MAX, dict.size()),
        )
    };
    Ok(match one {
        Value::List(all) => {
            let at = all.0.borrow().len();
            Stream::value(Kind::ListBack, State::ListBack(all.clone(), at))
        }
        Value::Range(range) => {
            let size = range.size as i128;
            let back = crate::value::Range {
                start: range.start + (size - 1) * range.step,
                stop: range.start - range.step,
                step: -range.step,
                size: range.size,
            };
            Stream::value(Kind::RangeIter, State::Range(back, 0))
        }
        Value::Dict(dict) => back(dict, Kind::Keys),
        Value::View(view) => back(&view.dict, view.what),
        Value::Deque(all) => {
            let at = all.all.borrow().len();
            let state = State::DequeBack(all.clone(), at, all.state.get());
            Stream::value(Kind::DequeBack, state)
        }
        Value::Str(_) | Value::Tuple(_) | Value::Bytes(_) | Value::Thing(_)
            if lists::size(one).is_some() =>
        {
            Stream::value(
                Kind::Reversed,
                State::Back(one.clone(), lists::size(one).unwrap_or(0)),
            )
        }
        _ => {
            return Err(Stop::kind(format!(
                "'{}' object is not reversible",
                one.kind()
            )));
        }
    })
}
