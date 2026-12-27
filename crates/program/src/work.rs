//! What can be done with two values, and with one.

use crate::{
    compare::{alike, any_set, same, tuple},
    dict::Dict,
    dicts,
    kind::Kind,
    lists,
    machine::Run,
    number::{self, Op, big, small},
    set::Set,
    spec,
    streams::{State, Stream},
    syntax::ast::Un,
    value::{Do, Range, Row, Stop, Value},
};
use num_traits::Signed;
use std::rc::Rc;

/// Steps of one range, and entries of a list that is made at once.
pub const MOST: usize = 5_000_000;
/// So many bytes may be asked for at once, and so many bits may a number have.
const BYTES: usize = 1 << 30;
const BITS: u64 = 32 << 20;

/// Whether there is room for something so large. Python asks Windows, and that says yes until the PC stands still.
pub fn roomy(bytes: usize) -> Do<()> {
    if bytes > BYTES {
        return Err(Stop::new(Kind::MemoryError, ""));
    }
    Ok(())
}

/// The same for so many values.
pub fn roomy_for(many: usize) -> Do<()> {
    roomy(many.saturating_mul(size_of::<Value>()))
}

/// `bool(value)`
pub fn truth(value: &Value) -> bool {
    match value {
        Value::Unset | Value::None => false,
        Value::Bool(b) => *b,
        Value::Int(n) | Value::Flag(n) => *n != 0,
        Value::Float(x) => *x != 0.0,
        Value::Complex(one) => **one != (0.0, 0.0),
        Value::Str(text) => text.size() > 0,
        Value::Bytes(all) => !all.is_empty(),
        Value::Tuple(all) => !all.is_empty(),
        Value::List(all) => !all.0.borrow().is_empty(),
        Value::Dict(one) => one.size() > 0,
        Value::Set(one) => one.size() > 0,
        Value::Deque(one) => !one.all.borrow().is_empty(),
        Value::Range(one) => one.size > 0,
        Value::View(one) => one.dict.size() > 0,
        Value::Thing(one) => one.0.parts().is_none_or(|all| !all.is_empty()),
        _ => true,
    }
}

/// `-a`, `+a`, `~a`
pub fn unary(how: Un, a: &Value) -> Do<Value> {
    let none = || {
        let sign = match how {
            Un::Minus => "-",
            Un::Plus => "+",
            _ => "~",
        };
        Err(Stop::kind(format!(
            "bad operand type for unary {sign}: '{}'",
            a.kind()
        )))
    };
    if let Value::Dict(one) = a
        && one.kind() == Kind::Counter
        && how != Un::Invert
    {
        return dicts::positive(one, how == Un::Minus);
    }
    Ok(match (how, a) {
        (Un::Plus, Value::Float(_) | Value::Complex(_)) => a.clone(),
        (Un::Minus, Value::Float(x)) => Value::Float(-x),
        (Un::Minus, Value::Complex(one)) => Value::Complex(Rc::new((-one.0, -one.1))),
        _ => match big(a) {
            None => return none(),
            Some(n) => match how {
                Un::Plus => n.into_owned().into(),
                Un::Minus => (-n.into_owned()).into(),
                _ => (!n.into_owned()).into(),
            },
        },
    })
}

fn cannot(how: Op, a: &Value, b: &Value, into: bool) -> Stop {
    let sign = match (how, into) {
        (Op::Pow, false) => "** or pow()".to_owned(),
        (how, false) => how.sign().to_owned(),
        (how, true) => format!("{}=", how.sign()),
    };
    Stop::kind(format!(
        "unsupported operand type(s) for {sign}: '{}' and '{}'",
        a.kind(),
        b.kind()
    ))
}

/// Numbers that would take minutes are refused before anybody begins.
fn too_big(how: Op, a: &Value, b: &Value) -> bool {
    if !matches!((a, b), (Value::Big(_), _) | (_, Value::Big(_))) {
        return false;
    }
    let (Some(a), Some(b)) = (big(a), big(b)) else {
        return false;
    };
    match how {
        Op::Mul => a.bits() + b.bits() > BITS,
        Op::Floor | Op::Mod | Op::Div => {
            b.bits().saturating_mul(a.bits().saturating_sub(b.bits())) > 1 << 43
        }
        _ => false,
    }
}

/// `a + b` and its sisters. `into`: it was written as `a += b`, and nothing special came of that.
pub fn binary(run: &mut Run<'_>, how: Op, a: &Value, b: &Value, into: bool) -> Do<Value> {
    if how == Op::Left
        && let (Some(x), Some(n)) = (big(a), small(b))
        && n > 0
        && x.bits() + n as u64 > BITS
    {
        return Err(Stop::new(Kind::MemoryError, ""));
    }
    if too_big(how, a, b) {
        return Err(Stop::new(Kind::MemoryError, ""));
    }
    if let Some(done) = number::binary(how, a, b) {
        return done;
    }
    if let (Value::Dict(x), Value::Dict(y)) = (a, b)
        && (x.kind(), y.kind()) == (Kind::Counter, Kind::Counter)
        && matches!(how, Op::Add | Op::Sub | Op::And | Op::Or)
    {
        return dicts::count_both(run, how, x, y);
    }
    match how {
        Op::Add => {
            if let Some(done) = lists::joined(a, b)? {
                return Ok(done);
            }
        }
        Op::Mul => {
            // What has places itself does not look at the other side when it changes: `d *= [1]`
            let only = into && (lists::size(a).is_some() || matches!(a, Value::Thing(_)));
            for (some, many) in [(a, b), (b, a)].into_iter().take(if only { 1 } else { 2 }) {
                if lists::repeats(some) {
                    if !many.is_whole() {
                        return Err(Stop::kind(format!(
                            "can't multiply sequence by non-int of type '{}'",
                            many.kind()
                        )));
                    }
                    return lists::repeated(some, many);
                }
            }
        }
        Op::Mod => match a {
            Value::Str(text) => return spec::percent(text.as_str(), b).map(Value::from),
            Value::Bytes(_) => {
                return Err(Stop::kind(
                    "not all arguments converted during bytes formatting",
                ));
            }
            _ => {}
        },
        Op::Or | Op::And | Op::Xor | Op::Sub => {
            if let Some(done) = sets(run, how, a, b)? {
                return Ok(done);
            }
            if how == Op::Or {
                if let (Value::Dict(x), Value::Dict(y)) = (a, b) {
                    let from = if x.kind() == Kind::Dict { y } else { x };
                    let new = match from.kind() {
                        Kind::Counter => Dict::default(),
                        _ => from.like(),
                    };
                    for (key, value) in x.pairs().into_iter().chain(y.pairs()) {
                        new.put(key, value)?;
                    }
                    return Ok(Value::Dict(Rc::new(new)));
                }
                if let (Some(mut x), Some(y)) = (kinds(a), kinds(b))
                    && !(a.is_none() && b.is_none())
                {
                    for one in y {
                        if !x.contains(&one) {
                            x.push(one);
                        }
                    }
                    return Ok(match x[..] {
                        [one] => Value::Kind(one),
                        _ => Value::Union(Rc::new(x)),
                    });
                }
            }
        }
        _ => {}
    }
    Err(cannot(how, a, b, into))
}

fn kinds(value: &Value) -> Option<Vec<Kind>> {
    match value {
        Value::Kind(one) => Some(vec![*one]),
        Value::Union(all) => Some(all.to_vec()),
        Value::None => Some(vec![Kind::NoneType]),
        _ => None,
    }
}

fn sets(run: &mut Run<'_>, how: Op, a: &Value, b: &Value) -> Do<Option<Value>> {
    let is_view = |one: &Value| matches!(one, Value::View(view) if view.what != Kind::Values);
    let is_set = |one: &Value| matches!(one, Value::Set(_)) || is_view(one);
    if !is_view(a) && !is_view(b) && !(is_set(a) && is_set(b)) {
        return Ok(None);
    }
    let mut make = |one: &Value| -> Do<Set> {
        match any_set(one)? {
            Some(set) => Ok(set),
            // The keys of a dict take anything that gives one after the other
            None => Set::of(lists::all_of(run, one)?, false),
        }
    };
    let (x, y) = (make(a)?, make(b)?);
    let new = match how {
        Op::Or => {
            x.merge(&y)?;
            x
        }
        Op::And => x.intersection(&y)?,
        Op::Sub => x.difference(&y)?,
        _ => {
            let other = y.copy(x.fixed)?;
            x.either(other)?
        }
    };
    Ok(Some(Value::Set(Rc::new(new))))
}

/// `a += b`: lists and the like change, instead of a new one.
pub fn into(run: &mut Run<'_>, how: Op, a: Value, b: &Value) -> Do<Value> {
    match (&a, how) {
        (Value::List(all), Op::Add) => {
            let more = lists::all_of(run, b)?;
            all.0.borrow_mut().extend(more);
        }
        (Value::List(all), Op::Mul) if b.is_whole() => {
            let Value::List(new) = lists::repeated(&a, b)? else {
                return Ok(a);
            };
            let old = all.0.replace(new.0.take());
            drop(old);
        }
        (Value::Deque(all), Op::Add) => {
            let more = lists::all_of(run, b)?;
            more.into_iter().for_each(|one| all.push(one));
        }
        (Value::Deque(all), Op::Mul) if b.is_whole() => {
            let Value::Deque(new) = lists::repeated(&a, b)? else {
                return Ok(a);
            };
            let old = all.all.replace(new.all.take());
            all.state.set(all.state.get() + 1);
            drop(old);
        }
        (Value::Set(x), _) if !x.fixed && any_set(b)?.is_some() => {
            let Some(y) = any_set(b)? else { return Ok(a) };
            match how {
                Op::Or => x.merge(&y)?,
                Op::Sub => x.without(&y)?,
                Op::And | Op::Xor => {
                    let new = match how {
                        Op::And => x.intersection(&y)?,
                        _ => {
                            for key in y.all() {
                                if !x.discard(&key)? {
                                    x.add(key)?;
                                }
                            }
                            return Ok(a);
                        }
                    };
                    x.clear();
                    x.merge(&new)?;
                }
                _ => return binary(run, how, &a, b, true),
            }
        }
        (Value::Dict(x), _) if x.kind() == Kind::Counter => {
            if !dicts::count_into(run, how, x, b)? {
                return binary(run, how, &a, b, true);
            }
        }
        (Value::Dict(x), Op::Or) => dicts::update(run, x, b)?,
        _ => return binary(run, how, &a, b, true),
    }
    Ok(a)
}

/// `a * b` where one of them is written down as a list or a text.
pub fn times(run: &mut Run<'_>, a: &Value, b: &Value) -> Do<Value> {
    let (many, some) = if b.is_whole() { (b, a) } else { (a, b) };
    if let (Some(n), Some(size)) = (big(many), lists::size(some))
        && n.into_owned() * size > MOST.into()
    {
        return Err(Stop::value("so many are not possible"));
    }
    binary(run, Op::Mul, a, b, false)
}

/// `a ** b`
pub fn power(run: &mut Run<'_>, a: &Value, b: &Value) -> Do<Value> {
    if let (Some(x), Some(y)) = (big(a), big(b)) {
        let up = y.abs();
        if up > 4000.into() || up * x.bits() > 200_000.into() {
            return Err(Stop::value("this number is too large"));
        }
    }
    binary(run, Op::Pow, a, b, false)
}

/// `a << b`
pub fn shift(run: &mut Run<'_>, a: &Value, b: &Value) -> Do<Value> {
    if big(b).is_some_and(|n| *n > 4000.into()) {
        return Err(Stop::value("this number is too large"));
    }
    binary(run, Op::Left, a, b, false)
}

/// Whether it can be gone through.
pub fn goes(value: &Value) -> bool {
    match value {
        Value::Str(_)
        | Value::Bytes(_)
        | Value::Tuple(_)
        | Value::List(_)
        | Value::Dict(_)
        | Value::Set(_)
        | Value::Deque(_)
        | Value::Range(_)
        | Value::View(_)
        | Value::Stream(_) => true,
        Value::Thing(one) => one.0.parts().is_some(),
        _ => false,
    }
}

/// `iter(value)`
pub fn iter(value: &Value) -> Do<Rc<Stream>> {
    let of_dict = |dict: &Rc<Dict>, what: Kind| {
        let kind = match (dict.kind(), what) {
            (Kind::OrderedDict, _) => Kind::OrderedIter,
            (_, Kind::Keys) => Kind::KeyIter,
            (_, Kind::Values) => Kind::ValueIter,
            _ => Kind::ItemIter,
        };
        Stream::new(kind, State::Dict(dict.clone(), what, 0, dict.size()))
    };
    Ok(match value {
        Value::Stream(one) => one.clone(),
        Value::List(all) => Stream::new(Kind::ListIter, State::List(all.clone(), 0)),
        Value::Tuple(all) => Stream::new(Kind::TupleIter, State::Tuple(all.clone(), 0)),
        Value::Range(one) => {
            let kind = if is_long(one) {
                Kind::LongRangeIter
            } else {
                Kind::RangeIter
            };
            Stream::new(kind, State::Range(**one, 0))
        }
        Value::Str(text) => {
            let kind = if text.is_ascii() {
                Kind::AsciiIter
            } else {
                Kind::StrIter
            };
            Stream::new(kind, State::Text(text.clone(), 0))
        }
        Value::Bytes(all) => Stream::new(Kind::BytesIter, State::Bytes(all.clone(), 0)),
        Value::Dict(one) => of_dict(one, Kind::Keys),
        Value::View(one) => of_dict(&one.dict, one.what),
        Value::Set(one) => Stream::new(Kind::SetIter, State::Set(one.clone(), 0, one.size())),
        Value::Deque(one) => Stream::new(
            Kind::DequeIter,
            State::Deque(one.clone(), 0, one.state.get()),
        ),
        Value::Thing(one) => match one.0.parts() {
            Some(all) => Stream::new(Kind::TupleIter, State::Tuple(Rc::new(Row(all)), 0)),
            None => return Err(not_through(value)),
        },
        _ => return Err(not_through(value)),
    })
}

fn not_through(value: &Value) -> Stop {
    Stop::kind(format!("'{}' object is not iterable", value.kind()))
}

fn is_long(one: &Range) -> bool {
    [one.start, one.stop, one.step]
        .iter()
        .any(|n| i32::try_from(*n).is_err())
}

/// `one in all`
pub fn has(run: &mut Run<'_>, all: &Value, one: &Value) -> Do<bool> {
    match all {
        Value::Str(text) => match one {
            Value::Str(part) => Ok(text.as_str().contains(part.as_str())),
            _ => Err(Stop::kind(format!(
                "'in <string>' requires string as left operand, not {}",
                one.kind()
            ))),
        },
        Value::Dict(dict) => dict.has(one),
        Value::View(view) if view.what == Kind::Keys => view.dict.has(one),
        Value::View(view) if view.what == Kind::Items => match tuple(one).as_deref() {
            Some([key, value]) => match view.dict.get(key)? {
                Some(there) => alike(&there, value),
                None => Ok(false),
            },
            _ => Ok(false),
        },
        Value::Set(set) => match one {
            Value::Set(inner) if !inner.fixed => set.has(&Value::Set(Rc::new(inner.copy(true)?))),
            _ => set.has(one),
        },
        Value::Range(range) if one.is_whole() => Ok(lists::in_range(range, one)),
        Value::Bytes(bytes) => match one {
            Value::Bytes(part) => {
                Ok(part.is_empty() || bytes.windows(part.len()).any(|some| some == &part[..]))
            }
            _ => match small(one) {
                Some(n) if (0..256).contains(&n) => Ok(bytes.contains(&(n as u8))),
                Some(_) => Err(Stop::value("byte must be in range(0, 256)")),
                None => Err(Stop::kind(format!(
                    "a bytes-like object is required, not '{}'",
                    one.kind()
                ))),
            },
        },
        _ if goes(all) => {
            let stream = iter(all)?;
            while let Some(there) = stream.next(run)? {
                run.step()?;
                if there.is(one) || same(&there, one)? {
                    return Ok(true);
                }
            }
            Ok(false)
        }
        _ => Err(Stop::kind(format!(
            "argument of type '{}' is not iterable",
            all.kind()
        ))),
    }
}
