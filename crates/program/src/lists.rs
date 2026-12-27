//! Lists, tuples, texts and all else in which each part has a place.

use crate::{
    calls::Args,
    compare::{alike, same},
    dict::{Dict, Extra, no_key},
    kind::Kind,
    machine::Run,
    number::{big, order, small},
    show, takes,
    value::{Deque, Do, Range, Row, Stop, Text, Value, whole},
    work::{MOST, goes, iter, roomy, roomy_for},
};
use num_integer::Integer;
use num_traits::ToPrimitive;
use std::{
    cell::{Cell, RefCell},
    cmp::Ordering,
    collections::VecDeque,
    rc::Rc,
};

impl Deque {
    pub fn new(all: Vec<Value>, most: Option<usize>) -> Rc<Deque> {
        let mut all = VecDeque::from(all);
        if let Some(most) = most {
            let gone: Vec<Value> = all.drain(..all.len().saturating_sub(most)).collect();
            drop(gone);
        }
        Rc::new(Deque {
            all: RefCell::new(all),
            most,
            state: Cell::new(0),
        })
    }

    pub fn push(&self, one: Value) {
        self.all.borrow_mut().push_back(one);
        if self.most.is_some_and(|most| self.all.borrow().len() > most) {
            let gone = self.all.borrow_mut().pop_front();
            drop(gone);
        }
        self.state.set(self.state.get() + 1);
    }

    fn push_first(&self, one: Value) {
        self.all.borrow_mut().push_front(one);
        if self.most.is_some_and(|most| self.all.borrow().len() > most) {
            let gone = self.all.borrow_mut().pop_back();
            drop(gone);
        }
        self.state.set(self.state.get() + 1);
    }

    fn changed(&self) {
        self.state.set(self.state.get() + 1);
    }
}

/// `list(value)`
pub fn all_of(run: &mut Run<'_>, value: &Value) -> Do<Vec<Value>> {
    match value {
        Value::List(all) => return Ok(all.0.borrow().clone()),
        Value::Tuple(all) => return Ok(all.to_vec()),
        Value::Range(range) => roomy_for(range.size)?,
        _ => {}
    }
    let stream = iter(value)?;
    let mut out = Vec::with_capacity(stream.rest().unwrap_or(0).min(MOST));
    while let Some(one) = stream.next(run)? {
        run.step()?;
        out.push(one);
    }
    Ok(out)
}

/// `len(value)`. None: it has none.
pub fn size(value: &Value) -> Option<usize> {
    Some(match value {
        Value::Str(text) => text.size(),
        Value::Bytes(all) => all.len(),
        Value::Tuple(all) => all.len(),
        Value::List(all) => all.0.borrow().len(),
        Value::Dict(one) => one.size(),
        Value::Set(one) => one.size(),
        Value::Deque(one) => one.all.borrow().len(),
        Value::Range(one) => one.size,
        Value::View(one) => one.dict.size(),
        Value::Thing(one) => return one.0.parts().map(|all| all.len()),
        _ => return None,
    })
}

// ---- places

/// The place that is meant among so many. None: there is none.
fn place(at: i64, size: usize) -> Option<usize> {
    let at = if at < 0 { at + size as i64 } else { at };
    usize::try_from(at).ok().filter(|at| *at < size)
}

/// A whole number that says which one.
fn which(at: &Value) -> Do<Option<i64>> {
    match (small(at), at) {
        (Some(n), _) => Ok(Some(n)),
        (_, Value::Big(_)) => Err(Stop::new(
            Kind::IndexError,
            "cannot fit 'int' into an index-sized integer",
        )),
        _ => Ok(None),
    }
}

/// What a slice takes: where it begins, its step, and how many.
#[derive(Clone, Copy)]
struct Cut {
    from: i64,
    step: i64,
    many: usize,
}

impl Cut {
    fn new(slice: &Row, size: usize) -> Do<Cut> {
        let step = takes::bound(&slice[2])?.unwrap_or(1).max(-i64::MAX);
        if step == 0 {
            return Err(Stop::value("slice step cannot be zero"));
        }
        let size = size as i64;
        let (low, high) = if step < 0 { (-1, size - 1) } else { (0, size) };
        let bound = |value: &Value, other: i64| -> Do<i64> {
            Ok(match takes::bound(value)? {
                None => other,
                Some(n) if n < 0 => n.saturating_add(size).max(low),
                Some(n) => n.min(high),
            })
        };
        let from = bound(&slice[0], if step < 0 { high } else { low })?;
        let to = bound(&slice[1], if step < 0 { low } else { high })?;
        let many = if step < 0 {
            if to < from {
                (from - to - 1) / -step + 1
            } else {
                0
            }
        } else if from < to {
            (to - from - 1) / step + 1
        } else {
            0
        };
        Ok(Cut {
            from,
            step,
            many: many as usize,
        })
    }

    fn places(self) -> impl DoubleEndedIterator<Item = usize> {
        (0..self.many as i64).map(move |n| (self.from + n * self.step) as usize)
    }
}

fn out_of(what: &str) -> Stop {
    Stop::new(Kind::IndexError, format!("{what} index out of range"))
}

fn not_a_place(what: &str, at: &Value) -> Stop {
    Stop::kind(format!(
        "{what} indices must be integers or slices, not {}",
        at.kind()
    ))
}

/// One of them, or a part of them.
fn cut(all: &[Value], at: &Value, what: &str, make: fn(Vec<Value>) -> Value) -> Do<Value> {
    if let Some(n) = which(at)? {
        return place(n, all.len())
            .map(|n| all[n].clone())
            .ok_or_else(|| out_of(what));
    }
    let Value::Slice(slice) = at else {
        return Err(not_a_place(what, at));
    };
    let cut = Cut::new(slice, all.len())?;
    Ok(make(if cut.step == 1 {
        let from = cut.from as usize;
        all[from..from + cut.many].to_vec()
    } else {
        cut.places().map(|n| all[n].clone()).collect()
    }))
}

fn cut_text(text: &Rc<Text>, at: &Value) -> Do<Value> {
    if let Some(n) = which(at)? {
        let c = place(n, text.size()).and_then(|n| text.at(n));
        return c.map(Value::from).ok_or_else(|| out_of("string"));
    }
    let Value::Slice(slice) = at else {
        return Err(Stop::kind(format!(
            "string indices must be integers, not '{}'",
            at.kind()
        )));
    };
    let cut = Cut::new(slice, text.size())?;
    if cut.step == 1 {
        let from = cut.from as usize;
        let (a, b) = (text.byte(from), text.byte(from + cut.many));
        return Ok(text.as_str()[a..b].into());
    }
    let all: Vec<char> = text.as_str().chars().collect();
    Ok(cut.places().map(|n| all[n]).collect::<String>().into())
}

/// `one[at]`
pub fn at(run: &mut Run<'_>, one: &Value, at: &Value) -> Do<Value> {
    match one {
        Value::List(all) => cut(&all.0.borrow(), at, "list", Value::list),
        Value::Tuple(all) => cut(all, at, "tuple", Value::tuple),
        Value::Str(text) => cut_text(text, at),
        Value::Dict(dict) => match dict.get(at)? {
            Some(value) => Ok(value),
            None => missing(run, dict, at),
        },
        Value::Range(range) => {
            if let Some(n) = which(at)? {
                return place(n, range.size)
                    .map(|n| range.at(n))
                    .ok_or_else(|| out_of("range object"));
            }
            let Value::Slice(slice) = at else {
                return Err(not_a_place("range", at));
            };
            let cut = Cut::new(slice, range.size)?;
            let (from, step) = (i128::from(cut.from), i128::from(cut.step));
            // Behind the last one counts as a place here
            let start = range.start + range.step * from;
            let to = match slice[1].is_none() {
                true if step < 0 => -1,
                true => range.size as i128,
                false => end_of(slice, range.size, step)?,
            };
            Ok(Value::Range(Rc::new(Range {
                start,
                stop: range.start + range.step * to,
                step: range.step * step,
                size: cut.many,
            })))
        }
        Value::Bytes(all) => {
            if let Some(n) = which(at)? {
                let b = place(n, all.len()).map(|n| i64::from(all[n]).into());
                return b.ok_or_else(|| out_of(""));
            }
            let Value::Slice(slice) = at else {
                return Err(not_a_place("byte", at));
            };
            let cut = Cut::new(slice, all.len())?;
            Ok(Value::Bytes(Rc::new(
                cut.places().map(|n| all[n]).collect(),
            )))
        }
        Value::Deque(all) => {
            let Some(n) = which(at)? else {
                return Err(not_whole_place(at));
            };
            let all = all.all.borrow();
            place(n, all.len())
                .map(|n| all[n].clone())
                .ok_or_else(|| out_of("deque"))
        }
        Value::Found(found) => crate::patterns::group(found, at),
        Value::Thing(thing) if thing.0.parts().is_some() => cut(
            &thing.0.parts().unwrap_or_default(),
            at,
            "tuple",
            Value::tuple,
        ),
        Value::Kind(kind) => Err(Stop::kind(format!(
            "type '{}' is not subscriptable",
            kind.name()
        ))),
        _ => Err(Stop::kind(format!(
            "'{}' object is not subscriptable",
            one.kind()
        ))),
    }
}

/// Where a slice of a range ends, as Python tells it.
fn end_of(slice: &Row, size: usize, step: i128) -> Do<i128> {
    let size = size as i128;
    let n = i128::from(takes::bound(&slice[1])?.unwrap_or(0));
    let n = if n < 0 { n + size } else { n };
    Ok(if step < 0 {
        n.clamp(-1, size - 1)
    } else {
        n.clamp(0, size)
    })
}

fn not_whole_place(at: &Value) -> Stop {
    Stop::kind(format!(
        "sequence index must be integer, not '{}'",
        at.kind()
    ))
}

/// `dict[key]` for a key that is not there.
fn missing(run: &mut Run<'_>, dict: &Rc<Dict>, key: &Value) -> Do<Value> {
    if let Some(value) = dict.missing() {
        return Ok(value.clone());
    }
    match &dict.extra {
        Extra::Default(make) if !make.is_none() => {
            let value = run.ask(make, vec![])?;
            dict.put(key.clone(), value.clone())?;
            Ok(value)
        }
        _ => Err(no_key(key)),
    }
}

/// `one[at] = value`
pub fn set_at(run: &mut Run<'_>, one: &Value, at: &Value, value: Value) -> Do<()> {
    match one {
        Value::List(all) => {
            if let Some(n) = which(at)? {
                let n = place(n, all.0.borrow().len()).ok_or_else(|| out_of("list assignment"))?;
                let old = std::mem::replace(&mut all.0.borrow_mut()[n], value);
                drop(old);
                return Ok(());
            }
            let Value::Slice(slice) = at else {
                return Err(not_a_place("list", at));
            };
            let cut = Cut::new(slice, all.0.borrow().len())?;
            if !goes(&value) {
                return Err(Stop::kind(if cut.step == 1 {
                    "can only assign an iterable"
                } else {
                    "must assign iterable to extended slice"
                }));
            }
            let new = all_of(run, &value)?;
            if cut.step == 1 {
                let from = cut.from as usize;
                let many = all.0.borrow().len();
                let to = (from + cut.many).min(many);
                let old: Vec<Value> = all.0.borrow_mut().splice(from.min(to)..to, new).collect();
                drop(old);
                return Ok(());
            }
            if new.len() != cut.many {
                return Err(Stop::value(format!(
                    "attempt to assign sequence of size {} to extended slice of size {}",
                    new.len(),
                    cut.many
                )));
            }
            for (n, one) in cut.places().zip(new) {
                let old = std::mem::replace(&mut all.0.borrow_mut()[n], one);
                drop(old);
            }
            Ok(())
        }
        Value::Dict(dict) => dict.put(at.clone(), value),
        Value::Deque(all) => {
            let Some(n) = which(at)? else {
                return Err(not_whole_place(at));
            };
            let n = place(n, all.all.borrow().len()).ok_or_else(|| out_of("deque"))?;
            let old = std::mem::replace(&mut all.all.borrow_mut()[n], value);
            drop(old);
            Ok(())
        }
        _ => Err(Stop::kind(format!(
            "'{}' object does not support item assignment",
            one.kind()
        ))),
    }
}

/// `del one[at]`
pub fn del_at(one: &Value, at: &Value) -> Do<()> {
    match one {
        Value::List(all) => {
            if let Some(n) = which(at)? {
                let n = place(n, all.0.borrow().len()).ok_or_else(|| out_of("list assignment"))?;
                let old = all.0.borrow_mut().remove(n);
                drop(old);
                return Ok(());
            }
            let Value::Slice(slice) = at else {
                return Err(not_a_place("list", at));
            };
            let cut = Cut::new(slice, all.0.borrow().len())?;
            let mut places: Vec<usize> = cut.places().collect();
            places.sort_unstable();
            let mut places = places.into_iter().peekable();
            let (mut kept, mut gone) = (vec![], vec![]);
            for (n, value) in all.0.take().into_iter().enumerate() {
                match places.next_if_eq(&n) {
                    Some(_) => gone.push(value),
                    None => kept.push(value),
                }
            }
            all.0.replace(kept);
            Ok(())
        }
        Value::Dict(dict) => match dict.take(at)? {
            Some(_) => Ok(()),
            None => Err(no_key(at)),
        },
        Value::Deque(all) => {
            let Some(n) = which(at)? else {
                return Err(not_whole_place(at));
            };
            let n = place(n, all.all.borrow().len()).ok_or_else(|| out_of("deque"))?;
            let old = all.all.borrow_mut().remove(n);
            all.changed();
            drop(old);
            Ok(())
        }
        _ => Err(Stop::kind(format!(
            "'{}' object {} support item deletion",
            one.kind(),
            if at.is_whole() && (size(one).is_some() || matches!(one, Value::Thing(_))) {
                "doesn't"
            } else {
                "does not"
            }
        ))),
    }
}

/// `n in range`
pub fn in_range(range: &Range, n: &Value) -> bool {
    let Some(n) = big(n).and_then(|n| n.to_i128()) else {
        return false;
    };
    let (low, high) = if range.step > 0 {
        (range.start, range.stop - 1)
    } else {
        (range.stop + 1, range.start)
    };
    low <= n && n <= high && (n - range.start).is_multiple_of(&range.step)
}

// ---- joined and repeated

/// `a + b` when the first is something with places. None: it is not.
pub fn joined(a: &Value, b: &Value) -> Do<Option<Value>> {
    let no = |what: &str| {
        Err(Stop::kind(format!(
            "can only concatenate {what} (not \"{}\") to {what}",
            b.kind()
        )))
    };
    Ok(Some(match (a, b) {
        (Value::Str(a), Value::Str(b)) => {
            roomy(a.as_str().len() + b.as_str().len())?;
            [a.as_str(), b.as_str()].concat().into()
        }
        (Value::Str(_), _) => return no("str"),
        (Value::List(a), Value::List(b)) => {
            let (a, b) = (a.0.borrow(), b.0.borrow());
            roomy_for(a.len() + b.len())?;
            Value::list([&a[..], &b[..]].concat())
        }
        (Value::List(_), _) => return no("list"),
        (Value::Bytes(a), Value::Bytes(b)) => Value::Bytes(Rc::new([&a[..], &b[..]].concat())),
        (Value::Bytes(_), _) => {
            return Err(Stop::kind(format!("can't concat {} to bytes", b.kind())));
        }
        (Value::Deque(one), Value::Deque(b)) => {
            let mut all: Vec<Value> = one.all.borrow().iter().cloned().collect();
            all.extend(b.all.borrow().iter().cloned());
            Value::Deque(Deque::new(all, one.most))
        }
        (Value::Deque(_), _) => return no("deque"),
        _ => match (crate::compare::tuple(a), crate::compare::tuple(b)) {
            (Some(mut a), Some(b)) => {
                roomy_for(a.len() + b.len())?;
                a.extend(b);
                Value::tuple(a)
            }
            (Some(_), None) => return no("tuple"),
            _ => return Ok(None),
        },
    }))
}

/// Whether `a * 3` makes three of it.
pub fn repeats(value: &Value) -> bool {
    match value {
        Value::Thing(one) => one.0.is_tuple(),
        _ => matches!(
            value,
            Value::Str(_) | Value::Bytes(_) | Value::Tuple(_) | Value::List(_) | Value::Deque(_)
        ),
    }
}

pub fn repeated(some: &Value, many: &Value) -> Do<Value> {
    let many = usize::try_from(takes::index(many)?).unwrap_or(0);
    let several = |all: &[Value]| -> Do<Vec<Value>> {
        roomy_for(all.len().saturating_mul(many))?;
        Ok(std::iter::repeat_n(all, many).flatten().cloned().collect())
    };
    Ok(match some {
        Value::Str(text) => {
            roomy(text.as_str().len().saturating_mul(many))?;
            text.as_str().repeat(many).into()
        }
        Value::Bytes(all) => {
            roomy(all.len().saturating_mul(many))?;
            Value::Bytes(Rc::new(all.repeat(many)))
        }
        Value::List(all) => Value::list(several(&all.0.borrow())?),
        Value::Deque(one) => {
            let all: Vec<Value> = one.all.borrow().iter().cloned().collect();
            Value::Deque(Deque::new(several(&all)?, one.most))
        }
        other => Value::tuple(several(&other.items().unwrap_or_default())?),
    })
}

// ---- sorting

/// Whether the first one is less, for a sort: nan and wrong types go the way that they go in Python.
fn less(run: &mut Run<'_>, a: &Value, b: &Value) -> Do<bool> {
    run.step()?;
    match (a, b) {
        (Value::Int(a), Value::Int(b)) => Ok(a < b),
        (Value::Float(a), Value::Float(b)) => Ok(a < b),
        _ => crate::compare::less(a, b),
    }
}

/// (what is compared, what is sorted)
type Pair = (Value, Value);

/// How many at the beginning are in order already, or backwards, which is put right. The steps are those of Python: with values that cannot be compared,
/// it is told which two that were.
fn ordered(run: &mut Run<'_>, all: &mut [Pair]) -> Do<usize> {
    let size = all.len();
    let mut n = 1;
    while n < size && !less(run, &all[n].0, &all[n - 1].0)? {
        n += 1;
    }
    if n == size {
        return Ok(n);
    }
    if n > 1 {
        if less(run, &all[0].0, &all[n - 1].0)? {
            return Ok(n);
        }
        all[..n].reverse();
    }
    n += 1;
    let mut same = 0;
    while n < size {
        if less(run, &all[n].0, &all[n - 1].0)? {
            if same > 0 {
                all[n - same - 1..n].reverse();
                same = 0;
            }
        } else if less(run, &all[n - 1].0, &all[n].0)? {
            break;
        } else {
            same += 1;
        }
        n += 1;
    }
    if same > 0 {
        all[n - same - 1..n].reverse();
    }
    all[..n].reverse();
    while n < size && !less(run, &all[n].0, &all[n - 1].0)? {
        n += 1;
    }
    Ok(n)
}

/// Puts each from this one on into its place among those before it.
fn put_in(run: &mut Run<'_>, all: &mut [Pair], from: usize) -> Do<()> {
    for n in from.max(1)..all.len() {
        let (mut low, mut high) = (0, n);
        while low < high {
            let middle = (low + high) / 2;
            if less(run, &all[n].0, &all[middle].0)? {
                high = middle;
            } else {
                low = middle + 1;
            }
        }
        all[low..=n].rotate_right(1);
    }
    Ok(())
}

fn sort_pairs(run: &mut Run<'_>, all: &mut Vec<Pair>) -> Do<()> {
    let size = all.len();
    if size < 2 {
        return Ok(());
    }
    let (mut least, mut odd) = (size, 0);
    while least >= 64 {
        odd |= least & 1;
        least >>= 1;
    }
    least += odd;
    let mut runs: Vec<(usize, usize)> = vec![];
    let mut at = 0;
    while at < size {
        let mut n = ordered(run, &mut all[at..])?;
        let want = least.min(size - at);
        if n < want {
            put_in(run, &mut all[at..at + want], n)?;
            n = want;
        }
        runs.push((at, n));
        at += n;
    }
    while runs.len() > 1 {
        let mut next = vec![];
        for two in runs.chunks(2) {
            match two {
                [(a, n), (b, m)] => {
                    merge(run, &mut all[*a..b + m], *n)?;
                    next.push((*a, n + m));
                }
                one => next.extend_from_slice(one),
            }
        }
        runs = next;
    }
    Ok(())
}

fn merge(run: &mut Run<'_>, all: &mut [Pair], middle: usize) -> Do<()> {
    if !less(run, &all[middle].0, &all[middle - 1].0)? {
        return Ok(());
    }
    let first: Vec<Pair> = all[..middle].to_vec();
    let (mut a, mut b, mut to) = (0, middle, 0);
    let mut stop = Ok(());
    while a < first.len() && b < all.len() {
        let take = match less(run, &all[b].0, &first[a].0) {
            Ok(take) => take,
            Err(why) => {
                stop = Err(why);
                break;
            }
        };
        if take {
            all.swap(to, b);
            b += 1;
        } else {
            all[to] = first[a].clone();
            a += 1;
        }
        to += 1;
    }
    for one in &first[a..] {
        all[to] = one.clone();
        to += 1;
    }
    stop
}

/// Sorts them. The values come back in any case, also when something went wrong in the middle.
pub fn sort(run: &mut Run<'_>, all: &mut Vec<Value>, key: Option<&Value>, back: bool) -> Do<()> {
    let mut pairs: Vec<Pair> = Vec::with_capacity(all.len());
    for one in all.iter() {
        let by = match key {
            Some(key) => run.ask(key, vec![one.clone()])?,
            None => one.clone(),
        };
        pairs.push((by, one.clone()));
    }
    if back {
        pairs.reverse();
    }
    let done = sort_pairs(run, &mut pairs);
    if back {
        pairs.reverse();
    }
    *all = pairs.into_iter().map(|one| one.1).collect();
    done
}

/// `key` and `reverse` of a sort.
pub fn sort_wishes(args: Args) -> Do<(Option<Value>, bool)> {
    let mut all = takes::clinic("sort", &["key", "reverse"], 0, 0, 0, args)?.into_iter();
    let key = all.next().flatten().filter(|key| !key.is_none());
    let back = all
        .next()
        .flatten()
        .is_some_and(|one| crate::work::truth(&one));
    Ok((key, back))
}

// ---- what a list can do

fn list(this: &Value) -> Do<&RefCell<Vec<Value>>> {
    match this {
        Value::List(all) => Ok(&all.0),
        _ => Err(Stop::kind("this is no list")),
    }
}

fn find(run: &mut Run<'_>, all: &[Value], one: &Value) -> Do<Option<usize>> {
    for (n, there) in all.iter().enumerate() {
        run.step()?;
        if there.is(one) || same(there, one)? {
            return Ok(Some(n));
        }
    }
    Ok(None)
}

fn count(run: &mut Run<'_>, all: &[Value], one: &Value) -> Do<Value> {
    let mut n = 0i64;
    for there in all {
        run.step()?;
        n += i64::from(alike(there, one)?);
    }
    Ok(n.into())
}

/// `all.index(one, from, to)`
fn find_between(run: &mut Run<'_>, all: &[Value], args: &[Value]) -> Do<Option<usize>> {
    let places: Vec<Option<Value>> = args[1..].iter().cloned().map(Some).collect();
    for one in args[1..].iter().filter(|one| one.is_none()) {
        return Err(takes::bound(one).err().unwrap_or_else(|| {
            Stop::kind("slice indices must be integers or have an __index__ method")
        }));
    }
    let (from, to) = takes::between(&places, all.len())?;
    let some = all.get(from..to).unwrap_or(&[]);
    Ok(find(run, some, &args[0])?.map(|n| n + from))
}

pub fn list_way(name: &str) -> Option<(&'static str, crate::value::Way)> {
    Some(match name {
        "append" => ("append", |_, this, args| {
            let one = takes::one("list.append", args)?;
            list(this)?.borrow_mut().push(one);
            Ok(Value::None)
        }),
        "extend" => ("extend", |run, this, args| {
            let more = takes::one("list.extend", args)?;
            let more = all_of(run, &more)?;
            list(this)?.borrow_mut().extend(more);
            Ok(Value::None)
        }),
        "insert" => ("insert", |_, this, args| {
            let args = takes::some("list.insert", args, 2, 2)?;
            let at = takes::index(&args[0])?;
            let mut all = list(this)?.borrow_mut();
            let size = all.len() as i64;
            let at = if at < 0 {
                (at + size).max(0)
            } else {
                at.min(size)
            };
            all.insert(at as usize, args[1].clone());
            Ok(Value::None)
        }),
        "remove" => ("remove", |run, this, args| {
            let one = takes::one("list.remove", args)?;
            let all = list(this)?.borrow().clone();
            match find(run, &all, &one)? {
                Some(n) => drop(list(this)?.borrow_mut().remove(n)),
                None => return Err(Stop::value("list.remove(x): x not in list")),
            }
            Ok(Value::None)
        }),
        "pop" => ("pop", |_, this, args| {
            let args = takes::some("list.pop", args, 0, 1)?;
            let at = args.first().map_or(Ok(-1), takes::index)?;
            let mut all = list(this)?.borrow_mut();
            if all.is_empty() {
                return Err(Stop::new(Kind::IndexError, "pop from empty list"));
            }
            match place(at, all.len()) {
                Some(n) => Ok(all.remove(n)),
                None => Err(Stop::new(Kind::IndexError, "pop index out of range")),
            }
        }),
        "index" => ("index", |run, this, args| {
            let args = takes::some("list.index", args, 1, 3)?;
            let all = list(this)?.borrow().clone();
            match find_between(run, &all, &args)? {
                Some(n) => Ok(n.into()),
                None => Err(Stop::value(format!(
                    "{} is not in list",
                    show::repr(&args[0])?
                ))),
            }
        }),
        "count" => ("count", |run, this, args| {
            let one = takes::one("list.count", args)?;
            let all = list(this)?.borrow().clone();
            count(run, &all, &one)
        }),
        "sort" => ("sort", |run, this, args| {
            let (key, back) = sort_wishes(args)?;
            let mut all = list(this)?.take();
            let done = sort(run, &mut all, key.as_ref(), back);
            let other = list(this)?.replace(all);
            done?;
            match other.is_empty() {
                true => Ok(Value::None),
                false => Err(Stop::value("list modified during sort")),
            }
        }),
        "reverse" => ("reverse", |_, this, args| {
            takes::nothing("list.reverse", &args)?;
            list(this)?.borrow_mut().reverse();
            Ok(Value::None)
        }),
        "clear" => ("clear", |_, this, args| {
            takes::nothing("list.clear", &args)?;
            let old = list(this)?.take();
            drop(old);
            Ok(Value::None)
        }),
        "copy" => ("copy", |_, this, args| {
            takes::nothing("list.copy", &args)?;
            Ok(Value::list(list(this)?.borrow().clone()))
        }),
        _ => return None,
    })
}

pub fn tuple_way(name: &str) -> Option<(&'static str, crate::value::Way)> {
    Some(match name {
        "index" => ("index", |run, this, args| {
            let args = takes::some("tuple.index", args, 1, 3)?;
            match find_between(run, &this.items().unwrap_or_default(), &args)? {
                Some(n) => Ok(n.into()),
                None => Err(Stop::value("tuple.index(x): x not in tuple")),
            }
        }),
        "count" => ("count", |run, this, args| {
            let one = takes::one("tuple.count", args)?;
            count(run, &this.items().unwrap_or_default(), &one)
        }),
        _ => return None,
    })
}

pub fn range_way(name: &str) -> Option<(&'static str, crate::value::Way)> {
    fn at(this: &Value, one: &Value) -> Option<Value> {
        let Value::Range(range) = this else {
            return None;
        };
        // A number with a point can be the same as a whole one
        let one = match one {
            Value::Float(x) if x.fract() == 0.0 && x.abs() < 9e15 => Value::Int(*x as i64),
            one => one.clone(),
        };
        let there = one.is_whole() && in_range(range, &one);
        let n = there.then(|| big(&one)?.to_i128()).flatten()?;
        Some(whole((n - range.start) / range.step))
    }
    Some(match name {
        "index" => ("index", |_, this, args| {
            let one = takes::one("range.index", args)?;
            match at(this, &one) {
                Some(n) => Ok(n),
                None if one.is_whole() => Err(Stop::value(format!(
                    "{} is not in range",
                    show::repr(&one)?
                ))),
                None => Err(Stop::value("sequence.index(x): x not in sequence")),
            }
        }),
        "count" => ("count", |_, this, args| {
            let one = takes::one("range.count", args)?;
            Ok(i64::from(at(this, &one).is_some()).into())
        }),
        _ => return None,
    })
}

fn deque(this: &Value) -> Do<&Rc<Deque>> {
    match this {
        Value::Deque(all) => Ok(all),
        _ => Err(Stop::kind("this is no deque")),
    }
}

fn copied(one: &Deque) -> Vec<Value> {
    one.all.borrow().iter().cloned().collect()
}

pub fn deque_way(name: &str) -> Option<(&'static str, crate::value::Way)> {
    Some(match name {
        "append" => ("append", |_, this, args| {
            deque(this)?.push(takes::one("collections.deque.append", args)?);
            Ok(Value::None)
        }),
        "appendleft" => ("appendleft", |_, this, args| {
            deque(this)?.push_first(takes::one("collections.deque.appendleft", args)?);
            Ok(Value::None)
        }),
        "extend" => ("extend", |run, this, args| {
            let more = takes::one("collections.deque.extend", args)?;
            let all = deque(this)?;
            all_of(run, &more)?
                .into_iter()
                .for_each(|one| all.push(one));
            Ok(Value::None)
        }),
        "extendleft" => ("extendleft", |run, this, args| {
            let more = takes::one("collections.deque.extendleft", args)?;
            let all = deque(this)?;
            all_of(run, &more)?
                .into_iter()
                .for_each(|one| all.push_first(one));
            Ok(Value::None)
        }),
        "pop" | "popleft" => {
            fn take(this: &Value, args: &Args, first: bool) -> Do<Value> {
                let name = if first {
                    "collections.deque.popleft"
                } else {
                    "collections.deque.pop"
                };
                takes::nothing(name, args)?;
                let all = deque(this)?;
                let one = if first {
                    all.all.borrow_mut().pop_front()
                } else {
                    all.all.borrow_mut().pop_back()
                };
                all.changed();
                one.ok_or_else(|| Stop::new(Kind::IndexError, "pop from an empty deque"))
            }
            if name == "pop" {
                ("pop", |_, this, args| take(this, &args, false))
            } else {
                ("popleft", |_, this, args| take(this, &args, true))
            }
        }
        "remove" => ("remove", |run, this, args| {
            let one = takes::one("collections.deque.remove", args)?;
            let all = deque(this)?;
            match find(run, &copied(all), &one)? {
                Some(n) => drop(all.all.borrow_mut().remove(n)),
                None => return Err(Stop::value("deque.remove(x): x not in deque")),
            }
            all.changed();
            Ok(Value::None)
        }),
        "index" => ("index", |run, this, args| {
            let args = takes::some("collections.deque.index", args, 1, 3)?;
            match find_between(run, &copied(deque(this)?), &args)? {
                Some(n) => Ok(n.into()),
                None => Err(Stop::value(format!(
                    "{} is not in deque",
                    show::repr(&args[0])?
                ))),
            }
        }),
        "count" => ("count", |run, this, args| {
            let one = takes::one("collections.deque.count", args)?;
            count(run, &copied(deque(this)?), &one)
        }),
        "insert" => ("insert", |_, this, args| {
            let args = takes::some("collections.deque.insert", args, 2, 2)?;
            let at = takes::index(&args[0])?;
            let all = deque(this)?;
            let size = all.all.borrow().len() as i64;
            if all.most == Some(size as usize) {
                return Err(Stop::new(
                    Kind::IndexError,
                    "deque already at its maximum size",
                ));
            }
            let at = if at < 0 {
                (at + size).max(0)
            } else {
                at.min(size)
            };
            all.all.borrow_mut().insert(at as usize, args[1].clone());
            all.changed();
            Ok(Value::None)
        }),
        "rotate" => ("rotate", |_, this, args| {
            let args = takes::some("collections.deque.rotate", args, 0, 1)?;
            let n = args.first().map_or(Ok(1), takes::index)?;
            let all = deque(this)?;
            let mut all = all.all.borrow_mut();
            if !all.is_empty() {
                let n = n.rem_euclid(all.len() as i64) as usize;
                all.rotate_right(n);
            }
            Ok(Value::None)
        }),
        "reverse" => ("reverse", |_, this, args| {
            takes::nothing("collections.deque.reverse", &args)?;
            deque(this)?.all.borrow_mut().make_contiguous().reverse();
            Ok(Value::None)
        }),
        "clear" => ("clear", |_, this, args| {
            takes::nothing("collections.deque.clear", &args)?;
            let old = deque(this)?.all.take();
            deque(this)?.changed();
            drop(old);
            Ok(Value::None)
        }),
        "copy" => ("copy", |_, this, args| {
            takes::nothing("collections.deque.copy", &args)?;
            let all = deque(this)?;
            Ok(Value::Deque(Deque::new(copied(all), all.most)))
        }),
        _ => return None,
    })
}

/// `_range(start, stop, step)`: not longer than a program may count.
pub fn range(args: &[Value]) -> Do<Value> {
    if args.is_empty() || args.len() > 3 {
        takes::count("range", args.len(), 1, 3)?;
    }
    let mut all = [0i128; 3];
    for (to, one) in all.iter_mut().zip(args) {
        let n = big(one).ok_or_else(|| takes::no_whole(one))?;
        *to = n.to_i128().filter(|n| n.abs() < 1 << 100).ok_or_else(|| {
            Stop::new(
                Kind::OverflowError,
                "Python int too large to convert to C ssize_t",
            )
        })?;
    }
    let (start, stop, step) = match args.len() {
        1 => (0, all[0], 1),
        2 => (all[0], all[1], 1),
        _ => (all[0], all[1], all[2]),
    };
    if step == 0 {
        return Err(Stop::value("range() arg 3 must not be zero"));
    }
    let size = if step > 0 && start < stop {
        (stop - start - 1) / step + 1
    } else if step < 0 && start > stop {
        (start - stop - 1) / -step + 1
    } else {
        0
    };
    if size > i128::from(i64::MAX) {
        return Err(Stop::new(
            Kind::OverflowError,
            "Python int too large to convert to C ssize_t",
        ));
    }
    if size > MOST as i128 {
        return Err(Stop::value("so many steps are not possible"));
    }
    Ok(Value::Range(Rc::new(Range {
        start,
        stop,
        step,
        size: size as usize,
    })))
}

/// The larger or the smaller one of two, for `max` and `min`: the first one stays when they are the same.
pub fn beats(run: &mut Run<'_>, one: &Value, best: &Value, largest: bool) -> Do<bool> {
    run.step()?;
    if one.is_number() && best.is_number() {
        let order = order(one, best);
        return Ok(order
            == Some(if largest {
                Ordering::Greater
            } else {
                Ordering::Less
            }));
    }
    let how = if largest {
        crate::compare::Cmp::Gt
    } else {
        crate::compare::Cmp::Lt
    };
    crate::compare::compare(how, one, best)
}
