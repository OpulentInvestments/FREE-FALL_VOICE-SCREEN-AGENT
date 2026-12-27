//! What is the same, what is less, and the numbers by which dicts and sets find things.

use crate::{
    dict::{Dict, Extra},
    kind::Kind as Sort,
    number,
    set::Set,
    value::{Do, Stop, Value, View},
};
use std::{
    cell::Cell,
    cmp::Ordering,
    hash::{DefaultHasher, Hash, Hasher},
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Cmp {
    Lt,
    Le,
    Gt,
    Ge,
}

impl Cmp {
    fn sign(self) -> &'static str {
        match self {
            Cmp::Lt => "<",
            Cmp::Le => "<=",
            Cmp::Gt => ">",
            Cmp::Ge => ">=",
        }
    }

    fn fits(self, order: Ordering) -> bool {
        match self {
            Cmp::Lt => order.is_lt(),
            Cmp::Le => order.is_le(),
            Cmp::Gt => order.is_gt(),
            Cmp::Ge => order.is_ge(),
        }
    }
}

/// So many lists may lie in each other.
const DEEPEST: u32 = 960;

thread_local!(static DEEP: Cell<u32> = const { Cell::new(0) });

/// One step deeper into something that lies in something else.
pub struct Deeper;

impl Deeper {
    pub fn new(doing: &str) -> Do<Deeper> {
        let deep = DEEP.get();
        if deep >= DEEPEST || !crate::room::room() {
            return Err(Stop::new(
                Sort::RecursionError,
                format!("maximum recursion depth exceeded{doing}"),
            ));
        }
        DEEP.set(deep + 1);
        Ok(Deeper)
    }
}

impl Drop for Deeper {
    fn drop(&mut self) {
        DEEP.set(DEEP.get() - 1);
    }
}

const COMPARING: &str = " in comparison";

/// The same thing, or one like it: that is how lists, dicts and sets look.
pub fn alike(a: &Value, b: &Value) -> Do<bool> {
    Ok(a.is(b) || same(a, b)?)
}

fn all_alike(a: &[Value], b: &[Value]) -> Do<bool> {
    let _deeper = Deeper::new(COMPARING)?;
    if a.len() != b.len() {
        return Ok(false);
    }
    for (a, b) in a.iter().zip(b) {
        if !alike(a, b)? {
            return Ok(false);
        }
    }
    Ok(true)
}

/// `a == b`
pub fn same(a: &Value, b: &Value) -> Do<bool> {
    use Value::*;
    Ok(match (a, b) {
        (Thing(one), other) | (other, Thing(one)) => {
            if let Some(same) = one.0.same(other)? {
                return Ok(same);
            }
            if let Thing(other) = other
                && let Some(same) = other.0.same(a)?
            {
                return Ok(same);
            }
            match (one.0.is_tuple(), tuple(other)) {
                (true, Some(other)) => all_alike(&one.0.parts().unwrap_or_default(), &other)?,
                _ => a.is(b),
            }
        }
        (Int(a), Int(b)) => a == b,
        (Float(a), Float(b)) => a == b,
        (Str(a), Str(b)) => a.as_str() == b.as_str(),
        (Bytes(a), Bytes(b)) => a == b,
        (Complex(one), other) | (other, Complex(one)) => match other {
            Complex(other) => one == other,
            _ => one.1 == 0.0 && number::order(other, &Float(one.0)) == Some(Ordering::Equal),
        },
        (Tuple(a), Tuple(b)) => all_alike(a, b)?,
        (List(x), List(y)) => {
            if x.0.borrow().len() != y.0.borrow().len() {
                return Ok(false);
            }
            let (x, y) = (x.0.borrow().clone(), y.0.borrow().clone());
            all_alike(&x, &y)?
        }
        (Dict(a), Dict(b)) => same_dicts(a, b)?,
        (Set(a), Set(b)) => a.size() == b.size() && a.within(b)?,
        (View(view), other) | (other, View(view)) => match (view_set(view)?, any_set(other)?) {
            (Some(a), Some(b)) => a.size() == b.size() && a.within(&b)?,
            _ => a.is(b),
        },
        (Deque(a), Deque(b)) => {
            let copy = |one: &crate::value::Deque| one.all.borrow().iter().cloned().collect();
            let (a, b): (Vec<Value>, Vec<Value>) = (copy(a), copy(b));
            all_alike(&a, &b)?
        }
        (Range(a), Range(b)) => {
            a.size == b.size
                && (a.size == 0 || a.start == b.start && (a.size == 1 || a.step == b.step))
        }
        (Slice(a), Slice(b)) => all_alike(&a[..], &b[..])?,
        (Union(a), Union(b)) => a.len() == b.len() && a.iter().all(|one| b.contains(one)),
        (Native(x), Native(y)) => {
            use crate::value::Native::*;
            match (&**x, &**y) {
                (
                    Bound { name, this, .. },
                    Bound {
                        name: its,
                        this: that,
                        ..
                    },
                ) => name == its && this.is(that),
                (
                    Loose { name, of, .. },
                    Loose {
                        name: its,
                        of: that,
                        ..
                    },
                ) => name == its && of == that,
                (Plain { name, .. }, Plain { name: its, .. }) => name == its,
                _ => a.is(b),
            }
        }
        _ if a.is_number() && b.is_number() => number::order(a, b) == Some(Ordering::Equal),
        _ => a.is(b),
    })
}

fn same_dicts(a: &Dict, b: &Dict) -> Do<bool> {
    let _deeper = Deeper::new(COMPARING)?;
    if let (Extra::Counter, Extra::Counter) = (&a.extra, &b.extra) {
        let zero = Value::Int(0);
        for (one, other) in [(a, b), (b, a)] {
            for (key, value) in one.pairs() {
                if !same(&value, &other.get(&key)?.unwrap_or(zero.clone()))? {
                    return Ok(false);
                }
            }
        }
        return Ok(true);
    }
    if a.size() != b.size() {
        return Ok(false);
    }
    for (key, value) in a.pairs() {
        match b.get(&key)? {
            Some(other) if alike(&value, &other)? => {}
            _ => return Ok(false),
        }
    }
    if let (Extra::Ordered, Extra::Ordered) = (&a.extra, &b.extra) {
        return all_alike(&a.keys(), &b.keys());
    }
    Ok(true)
}

/// The parts of a tuple, also of a thing that is one.
pub fn tuple(value: &Value) -> Option<Vec<Value>> {
    match value {
        Value::Tuple(all) => Some(all.to_vec()),
        Value::Thing(one) if one.0.is_tuple() => one.0.parts(),
        _ => None,
    }
}

/// Keys and items of a dict count as a set.
pub fn view_set(view: &View) -> Do<Option<Set>> {
    Ok(match view.what {
        Sort::Keys => Some(Set::of(view.dict.keys(), false)?),
        Sort::Items => {
            let pairs = view.dict.pairs().into_iter();
            Some(Set::of(
                pairs.map(|(key, value)| Value::tuple(vec![key, value])),
                false,
            )?)
        }
        _ => None,
    })
}

/// A set, a frozenset, or the keys or items of a dict, as a set of its own.
pub fn any_set(value: &Value) -> Do<Option<Set>> {
    match value {
        Value::Set(one) => one.copy(one.fixed).map(Some),
        Value::View(one) => view_set(one),
        _ => Ok(None),
    }
}

pub fn unordered(sign: &str, a: &Value, b: &Value) -> Stop {
    Stop::kind(format!(
        "'{sign}' not supported between instances of '{}' and '{}'",
        a.kind(),
        b.kind()
    ))
}

/// The first place at which two rows differ decides, else the shorter one is less.
fn rows(how: Cmp, a: &[Value], b: &[Value]) -> Do<bool> {
    let _deeper = Deeper::new(COMPARING)?;
    for (a, b) in a.iter().zip(b) {
        if !alike(a, b)? {
            return compare(how, a, b);
        }
    }
    Ok(how.fits(a.len().cmp(&b.len())))
}

/// `a < b` and its sisters.
pub fn compare(how: Cmp, a: &Value, b: &Value) -> Do<bool> {
    use Value::*;
    Ok(match (a, b) {
        (Int(a), Int(b)) => how.fits(a.cmp(b)),
        (Str(a), Str(b)) => how.fits(a.as_str().cmp(b.as_str())),
        (Bytes(a), Bytes(b)) => how.fits(a.cmp(b)),
        (List(x), List(y)) => {
            let (x, y) = (x.0.borrow().clone(), y.0.borrow().clone());
            rows(how, &x, &y)?
        }
        (Deque(x), Deque(y)) => {
            let copy = |one: &crate::value::Deque| one.all.borrow().iter().cloned().collect();
            let (x, y): (Vec<Value>, Vec<Value>) = (copy(x), copy(y));
            rows(how, &x, &y)?
        }
        (Dict(x), Dict(y)) if x.kind() == Sort::Counter && y.kind() == Sort::Counter => {
            let (small, large) = match how {
                Cmp::Lt | Cmp::Le => (x, y),
                _ => (y, x),
            };
            let zero = Value::Int(0);
            let mut within = true;
            for (one, other, less) in [(small, large, true), (large, small, false)] {
                for (key, value) in one.pairs() {
                    let there = other.get(&key)?.unwrap_or(zero.clone());
                    let (low, high) = if less {
                        (&value, &there)
                    } else {
                        (&there, &value)
                    };
                    within = within && compare(Cmp::Le, low, high)?;
                }
            }
            within && (matches!(how, Cmp::Le | Cmp::Ge) || !same(a, b)?)
        }
        _ if a.is_number() && b.is_number() => {
            number::order(a, b).is_some_and(|order| how.fits(order))
        }
        (Set(_) | View(_), Set(_) | View(_)) => match (any_set(a)?, any_set(b)?) {
            (Some(x), Some(y)) => match how {
                Cmp::Le => x.within(&y)?,
                Cmp::Lt => x.size() < y.size() && x.within(&y)?,
                Cmp::Ge => y.within(&x)?,
                Cmp::Gt => y.size() < x.size() && y.within(&x)?,
            },
            _ => return Err(unordered(how.sign(), a, b)),
        },
        _ => match (tuple(a), tuple(b)) {
            (Some(x), Some(y)) => rows(how, &x, &y)?,
            _ => return Err(unordered(how.sign(), a, b)),
        },
    })
}

/// `a < b`
pub fn less(a: &Value, b: &Value) -> Do<bool> {
    compare(Cmp::Lt, a, b)
}

const FIRST: u64 = 11_400_714_785_074_694_791;
const SECOND: u64 = 14_029_467_366_897_019_727;
const FIFTH: u64 = 2_870_177_450_012_600_261;

fn lanes(all: &[Value]) -> Do<u64> {
    let _deeper = Deeper::new("")?;
    let mut sum = FIFTH;
    for one in all {
        sum = sum.wrapping_add((hash(one)? as u64).wrapping_mul(SECOND));
        sum = sum.rotate_left(31).wrapping_mul(FIRST);
    }
    Ok(sum)
}

fn row_hash(all: &[Value]) -> Do<i64> {
    let sum = lanes(all)?.wrapping_add(all.len() as u64 ^ (FIFTH ^ 3_527_539));
    Ok(if sum == u64::MAX {
        1_546_275_796
    } else {
        sum as i64
    })
}

/// `hash(value)`: that of numbers and of what is made of them is the one of Python, so that sets have the same order.
pub fn hash(value: &Value) -> Do<i64> {
    use Value::*;
    Ok(match value {
        Int(n) | Flag(n) => number::hash_small(*n),
        Bool(b) => i64::from(*b),
        Big(n) => number::hash_whole(n),
        Float(x) => number::hash_float(*x),
        Complex(one) => {
            let sum = number::hash_float(one.0)
                .wrapping_add(number::hash_float(one.1).wrapping_mul(1_000_003));
            if sum == -1 { -2 } else { sum }
        }
        None | Unset => 0xfca8_6420,
        Str(text) => text.hash(),
        Bytes(bytes) => crate::value::Text::new(crate::show::bytes(bytes)).hash(),
        Tuple(all) => row_hash(all)?,
        Set(one) if one.fixed => one.hash(),
        Range(one) => {
            let (start, step) = (one.at(0), crate::value::whole(one.step));
            row_hash(&match one.size {
                0 => [0usize.into(), None, None],
                1 => [1usize.into(), start, None],
                size => [size.into(), start, step],
            })?
        }
        Slice(all) => match lanes(&all[..])? {
            u64::MAX => 1_546_275_796,
            sum => sum as i64,
        },
        List(_) | Dict(_) | Set(_) | Deque(_) | View(_) | Space(_) if !matches!(value, View(one) if one.what == Sort::Values) =>
        {
            return Err(Stop::kind(format!("unhashable type: '{}'", value.kind())));
        }
        Kind(one) => *one as i64 * 1024 + 77_777,
        Attribute(kind, name) => {
            let mut hasher = DefaultHasher::new();
            (kind, name).hash(&mut hasher);
            hasher.finish() as i64
        }
        Ellipsis => 88_888,
        Thing(one) => match one.0.hash() {
            Some(hash) => hash,
            _ => match tuple(value) {
                Some(all) => row_hash(&all)?,
                _ => value.address().rotate_right(4) as i64,
            },
        },
        _ => value.address().rotate_right(4) as i64,
    })
}
