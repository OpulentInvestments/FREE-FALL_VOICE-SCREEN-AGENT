//! Everything that gives one after the other.

use crate::{
    compare::same,
    dict::Dict,
    kind::Kind,
    lists,
    machine::{Frame, Gave, Run, too_deep},
    number::Op,
    room::{Gone, bury_all, room},
    set::Set,
    value::{Deque, Do, List, Range, Row, Stop, Text, Value},
    work,
};
use std::{cell::RefCell, rc::Rc};

pub struct Stream {
    pub kind: Kind,
    /// Of a generator.
    name: String,
    state: RefCell<State>,
}

/// `itertools.groupby`: the groups and whoever gives them look at the same place.
pub struct Groups {
    it: Rc<Stream>,
    how: Option<Value>,
    /// The key of the group that was given last, and the one that was read last with its value.
    given: Option<Value>,
    key: Option<Value>,
    value: Option<Value>,
    turn: u64,
}

pub enum State {
    Done,
    /// It is at work right now.
    Busy,
    List(Rc<List>, usize),
    /// From this place down.
    ListBack(Rc<List>, usize),
    Tuple(Rc<Row>, usize),
    /// Something with a place for each of its parts, from here down.
    Back(Value, usize),
    Text(Rc<Text>, usize),
    Bytes(Rc<Vec<u8>>, usize),
    Range(Range, usize),
    Dict(Rc<Dict>, Kind, usize, usize),
    DictBack(Rc<Dict>, Kind, usize, usize),
    Set(Rc<Set>, usize, usize),
    Deque(Rc<Deque>, usize, u64),
    DequeBack(Rc<Deque>, usize, u64),
    /// These are known already.
    Ready(std::vec::IntoIter<Value>),
    Frame(Box<Frame>),
    /// `iter(f, last)`
    Until(Value, Value),
    Enumerate(Rc<Stream>, Value),
    Zip(Vec<Rc<Stream>>, bool),
    Map(Value, Vec<Rc<Stream>>),
    Filter(Value, Rc<Stream>),
    /// What there is of each, and where it stands.
    Product(Vec<Vec<Value>>, Option<Vec<usize>>),
    Permutations {
        pool: Vec<Value>,
        at: Vec<usize>,
        cycles: Vec<usize>,
        first: bool,
    },
    Combinations {
        pool: Vec<Value>,
        at: Vec<usize>,
        again: bool,
        first: bool,
    },
    /// Those that are still to come, and the one that is gone through.
    Chain(Rc<Stream>, Option<Rc<Stream>>),
    Islice {
        it: Rc<Stream>,
        at: usize,
        next: usize,
        stop: Option<usize>,
        step: usize,
    },
    Accumulate {
        it: Rc<Stream>,
        how: Value,
        total: Option<Value>,
        first: Option<Value>,
    },
    Groups(Rc<RefCell<Groups>>),
    Group(Rc<RefCell<Groups>>, Value, u64),
    Pairwise(Rc<Stream>, Option<Value>),
    ZipLongest(Vec<Option<Rc<Stream>>>, Value),
    StarMap(Value, Rc<Stream>),
    TakeWhile(Value, Rc<Stream>),
    DropWhile(Value, Rc<Stream>, bool),
    Batched(Rc<Stream>, usize, bool),
    /// The next number, the step, and how many are still to come.
    Count(Value, Value, usize),
}

impl Drop for Stream {
    fn drop(&mut self) {
        let state = self.state.replace(State::Done);
        if !matches!(state, State::Done | State::Range(..) | State::Text(..)) {
            bury_all(Gone::State(Box::new(state)));
        }
    }
}

impl Stream {
    pub fn new(kind: Kind, state: State) -> Rc<Stream> {
        Rc::new(Stream {
            kind,
            name: String::new(),
            state: RefCell::new(state),
        })
    }

    pub fn value(kind: Kind, state: State) -> Value {
        Value::Stream(Stream::new(kind, state))
    }

    pub fn generator(name: String, state: State) -> Value {
        Value::Stream(Rc::new(Stream {
            kind: Kind::Generator,
            name,
            state: RefCell::new(state),
        }))
    }

    pub fn groups(it: Rc<Stream>, how: Option<Value>) -> Value {
        let groups = Groups {
            it,
            how,
            given: None,
            key: None,
            value: None,
            turn: 0,
        };
        Stream::value(Kind::GroupBy, State::Groups(Rc::new(RefCell::new(groups))))
    }

    pub fn name(&self) -> &str {
        &self.name
    }

    /// The next one of a list, a range or a text, where nothing can go wrong. None: this is something else.
    pub fn quick(&self) -> Option<Option<Value>> {
        let mut state = self.state.borrow_mut();
        let next = match &mut *state {
            State::Range(range, at) if *at < range.size => {
                *at += 1;
                Some(range.at(*at - 1))
            }
            State::List(list, at) => {
                let next = list.0.borrow().get(*at).cloned();
                *at += 1;
                next
            }
            State::Tuple(all, at) => {
                *at += 1;
                all.get(*at - 1).cloned()
            }
            State::Text(text, at) => {
                let next = text.as_str()[*at..].chars().next();
                *at += next.map_or(0, char::len_utf8);
                next.map(Value::from)
            }
            State::Ready(all) => all.next(),
            State::Range(..) | State::Done => None,
            _ => return None,
        };
        if next.is_none() {
            let old = std::mem::replace(&mut *state, State::Done);
            drop(state);
            drop(old);
        }
        Some(next)
    }

    /// How many are still to come, when that is known.
    pub fn rest(&self) -> Option<usize> {
        match &*self.state.borrow() {
            State::Range(range, at) => Some(range.size - at),
            _ => None,
        }
    }

    pub fn next(&self, run: &mut Run<'_>) -> Do<Option<Value>> {
        if let Some(next) = self.quick() {
            return Ok(next);
        }
        if !room() {
            return Err(too_deep());
        }
        // While it is at work nothing is borrowed: whatever it calls may ask it again
        let mut state = self.state.replace(State::Busy);
        if matches!(state, State::Busy) {
            return Err(Stop::value("generator already executing"));
        }
        let next = state.next(run);
        if matches!((&state, &next), (State::Frame(_), Err(_) | Ok(None))) {
            state = State::Done;
        }
        self.state.replace(state);
        next
    }
}

fn changed(what: &str) -> Stop {
    Stop::new(Kind::RuntimeError, what)
}

/// What a dict gives when somebody goes through its keys, its values or its items.
fn part_of(what: Kind, key: Value, value: Value) -> Value {
    match what {
        Kind::Keys => key,
        Kind::Values => value,
        _ => Value::tuple(vec![key, value]),
    }
}

/// The next one of each. None: one of them has none.
fn each(run: &mut Run<'_>, its: &[Rc<Stream>]) -> Do<Option<Vec<Value>>> {
    let mut all = Vec::with_capacity(its.len());
    for it in its {
        match it.next(run)? {
            Some(one) => all.push(one),
            None => return Ok(None),
        }
    }
    Ok(Some(all))
}

impl State {
    fn next(&mut self, run: &mut Run<'_>) -> Do<Option<Value>> {
        let next = match self {
            State::ListBack(list, at) => {
                *at = at.wrapping_sub(1);
                list.0.borrow().get(*at).cloned()
            }
            State::Back(value, at) => match at.checked_sub(1) {
                Some(n) => {
                    *at = n;
                    Some(lists::at(run, value, &n.into())?)
                }
                None => None,
            },
            State::Bytes(all, at) => {
                *at += 1;
                all.get(*at - 1).map(|b| i64::from(*b).into())
            }
            State::Dict(dict, what, at, size) => {
                if dict.size() != *size {
                    *size = usize::MAX;
                    return Err(changed(match dict.kind() {
                        Kind::OrderedDict => "OrderedDict mutated during iteration",
                        _ => "dictionary changed size during iteration",
                    }));
                }
                let next = dict.next(*at);
                if let Some((next, key, value)) = next {
                    let one = part_of(*what, key, value);
                    if dict.kind() == Kind::OrderedDict && dict.next(next).is_none() {
                        // It knows already that this was the last one
                        *self = State::Done;
                    } else {
                        *at = next;
                    }
                    return Ok(Some(one));
                }
                None
            }
            State::DictBack(dict, what, at, size) => {
                if dict.size() != *size {
                    *size = usize::MAX;
                    return Err(changed(match dict.kind() {
                        Kind::OrderedDict => "OrderedDict mutated during iteration",
                        _ => "dictionary changed size during iteration",
                    }));
                }
                dict.before(*at).map(|(next, key, value)| {
                    *at = next;
                    part_of(*what, key, value)
                })
            }
            State::Set(set, at, size) => {
                if set.size() != *size {
                    *size = usize::MAX;
                    return Err(changed("Set changed size during iteration"));
                }
                set.next(*at).map(|(next, key)| {
                    *at = next;
                    key
                })
            }
            State::Deque(deque, at, state) => {
                if deque.state.get() != *state {
                    *self = State::Done;
                    return Err(changed("deque mutated during iteration"));
                }
                *at += 1;
                deque.all.borrow().get(*at - 1).cloned()
            }
            State::DequeBack(deque, at, state) => {
                if deque.state.get() != *state {
                    *self = State::Done;
                    return Err(changed("deque mutated during iteration"));
                }
                *at = at.wrapping_sub(1);
                deque.all.borrow().get(*at).cloned()
            }
            State::Frame(_) => {
                let State::Frame(frame) = std::mem::replace(self, State::Busy) else {
                    return Ok(None);
                };
                match run.go(frame) {
                    Ok(Gave::Yield(value, frame)) => {
                        *self = State::Frame(frame);
                        Some(value)
                    }
                    Ok(Gave::Return(_)) => None,
                    Err(Stop::Raise(one)) if one.kind.is(Kind::StopIteration) => {
                        *self = State::Done;
                        let stop = changed("generator raised StopIteration");
                        if let Stop::Raise(new) = &stop {
                            new.line.set(one.line.get());
                        }
                        return Err(stop);
                    }
                    Err(stop) => {
                        *self = State::Done;
                        return Err(stop);
                    }
                }
            }
            State::Until(what, last) => {
                let one = run.ask(what, vec![])?;
                (!same(last, &one)?).then_some(one)
            }
            State::Enumerate(it, n) => match it.next(run)? {
                Some(one) => {
                    let next = work::binary(run, Op::Add, n, &Value::Int(1), false)?;
                    Some(Value::tuple(vec![std::mem::replace(n, next), one]))
                }
                None => return Ok(None),
            },
            State::Zip(its, strict) => {
                if its.is_empty() {
                    return Ok(None);
                }
                if !*strict {
                    return Ok(each(run, its)?.map(Value::tuple));
                }
                let mut all = vec![];
                for (n, it) in its.iter().enumerate() {
                    match it.next(run)? {
                        Some(one) => all.push(one),
                        None if n > 0 => return Err(not_as_long(n, "shorter")),
                        None => {
                            for (n, it) in its.iter().enumerate().skip(1) {
                                if it.next(run)?.is_some() {
                                    return Err(not_as_long(n, "longer"));
                                }
                            }
                            return Ok(None);
                        }
                    }
                }
                Some(Value::tuple(all))
            }
            State::Map(what, its) => match each(run, its)? {
                Some(all) => Some(run.ask(what, all)?),
                None => return Ok(None),
            },
            State::Filter(what, it) => loop {
                let Some(one) = it.next(run)? else {
                    return Ok(None);
                };
                run.step()?;
                let good = match &*what {
                    Value::None | Value::Kind(Kind::Bool) => work::truth(&one),
                    what => work::truth(&run.ask(what, vec![one.clone()])?),
                };
                if good {
                    break Some(one);
                }
            },
            State::Product(pools, at) => product(pools, at),
            State::Permutations {
                pool,
                at,
                cycles,
                first,
            } => permutation(pool, at, cycles, first),
            State::Combinations {
                pool,
                at,
                again,
                first,
            } => combination(pool, at, *again, first),
            State::Chain(more, now) => loop {
                run.step()?;
                if now.is_none() {
                    match more.next(run)? {
                        Some(one) => *now = Some(work::iter(&one)?),
                        None => break None,
                    }
                }
                if let Some(it) = now
                    && let Some(one) = it.next(run)?
                {
                    break Some(one);
                }
                *now = None;
            },
            State::Islice {
                it,
                at,
                next,
                stop,
                step,
            } => {
                while *at < *next {
                    run.step()?;
                    if it.next(run)?.is_none() {
                        *self = State::Done;
                        return Ok(None);
                    }
                    *at += 1;
                }
                if stop.is_some_and(|stop| *at >= stop) {
                    None
                } else {
                    let one = it.next(run)?;
                    *at += 1;
                    *next = next.saturating_add(*step).min(stop.unwrap_or(usize::MAX));
                    one
                }
            }
            State::Accumulate {
                it,
                how,
                total,
                first,
            } => {
                if let Some(one) = first.take() {
                    *total = Some(one.clone());
                    return Ok(Some(one));
                }
                let Some(one) = it.next(run)? else {
                    return Ok(None);
                };
                let new = match (&*total, &*how) {
                    (None, _) => one,
                    (Some(sum), Value::None) => work::binary(run, Op::Add, sum, &one, false)?,
                    (Some(sum), how) => run.ask(how, vec![sum.clone(), one])?,
                };
                *total = Some(new.clone());
                Some(new)
            }
            State::Groups(groups) => return next_group(run, groups),
            State::Group(groups, key, turn) => {
                if groups.borrow().turn != *turn {
                    None
                } else {
                    if groups.borrow().value.is_none() && !read_on(run, groups)? {
                        return Ok(None);
                    }
                    let now = groups.borrow().key.clone();
                    if !same(key, &now.unwrap_or(Value::None))? {
                        return Ok(None);
                    }
                    groups.borrow_mut().value.take()
                }
            }
            State::Count(n, step, left) => match left.checked_sub(1) {
                Some(less) => {
                    *left = less;
                    let next = work::binary(run, Op::Add, n, step, false)?;
                    Some(std::mem::replace(n, next))
                }
                None => None,
            },
            State::Pairwise(it, last) => {
                if last.is_none() {
                    *last = it.next(run)?;
                }
                match (last.take(), it.next(run)?) {
                    (Some(a), Some(b)) => {
                        *last = Some(b.clone());
                        Some(Value::tuple(vec![a, b]))
                    }
                    _ => None,
                }
            }
            State::ZipLongest(its, fill) => {
                let mut all = vec![];
                for it in its.iter_mut() {
                    let one = match it {
                        Some(it) => it.next(run)?,
                        None => None,
                    };
                    if one.is_none() {
                        *it = None;
                    }
                    all.push(one.unwrap_or_else(|| fill.clone()));
                }
                its.iter().any(Option::is_some).then(|| Value::tuple(all))
            }
            State::StarMap(what, it) => match it.next(run)? {
                Some(all) => {
                    let all = lists::all_of(run, &all)?;
                    Some(run.ask(what, all)?)
                }
                None => return Ok(None),
            },
            State::TakeWhile(what, it) => {
                let Some(one) = it.next(run)? else {
                    return Ok(None);
                };
                work::truth(&run.ask(what, vec![one.clone()])?).then_some(one)
            }
            State::DropWhile(what, it, began) => loop {
                let Some(one) = it.next(run)? else {
                    return Ok(None);
                };
                run.step()?;
                if *began || !work::truth(&run.ask(what, vec![one.clone()])?) {
                    *began = true;
                    break Some(one);
                }
            },
            State::Batched(it, n, strict) => {
                let mut all = vec![];
                while all.len() < *n {
                    run.step()?;
                    match it.next(run)? {
                        Some(one) => all.push(one),
                        None => break,
                    }
                }
                if all.len() < *n && !all.is_empty() && *strict {
                    *self = State::Done;
                    return Err(Stop::value("batched(): incomplete batch"));
                }
                (!all.is_empty()).then(|| Value::tuple(all))
            }
            _ => None,
        };
        if next.is_none() {
            *self = State::Done;
        }
        Ok(next)
    }
}

fn not_as_long(n: usize, how: &str) -> Stop {
    let others = if n == 1 {
        "argument 1".into()
    } else {
        format!("arguments 1-{n}")
    };
    Stop::value(format!("zip() argument {} is {how} than {others}", n + 1))
}

fn picked(pool: &[Value], at: &[usize]) -> Value {
    Value::tuple(at.iter().map(|n| pool[*n].clone()).collect())
}

fn product(pools: &[Vec<Value>], at: &mut Option<Vec<usize>>) -> Option<Value> {
    match at {
        None => {
            if pools.iter().any(Vec::is_empty) {
                return None;
            }
            *at = Some(vec![0; pools.len()]);
        }
        Some(at) => {
            let mut n = at.len();
            loop {
                n = n.checked_sub(1)?;
                at[n] += 1;
                if at[n] < pools[n].len() {
                    break;
                }
                at[n] = 0;
            }
        }
    }
    let at = at.as_ref()?;
    Some(Value::tuple(
        at.iter()
            .zip(pools)
            .map(|(n, pool)| pool[*n].clone())
            .collect(),
    ))
}

fn permutation(
    pool: &[Value],
    at: &mut [usize],
    cycles: &mut [usize],
    first: &mut bool,
) -> Option<Value> {
    let (n, r) = (pool.len(), cycles.len());
    if r > n {
        return None;
    }
    if std::mem::take(first) {
        return Some(picked(pool, &at[..r]));
    }
    for i in (0..r).rev() {
        cycles[i] -= 1;
        if cycles[i] == 0 {
            at[i..].rotate_left(1);
            cycles[i] = n - i;
        } else {
            at.swap(i, n - cycles[i]);
            return Some(picked(pool, &at[..r]));
        }
    }
    None
}

fn combination(pool: &[Value], at: &mut [usize], again: bool, first: &mut bool) -> Option<Value> {
    let (n, r) = (pool.len(), at.len());
    if if again { n == 0 && r > 0 } else { r > n } {
        return None;
    }
    if std::mem::take(first) {
        return Some(picked(pool, at));
    }
    let most = |i: usize| if again { n - 1 } else { i + n - r };
    let i = (0..r).rev().find(|i| at[*i] != most(*i))?;
    at[i] += 1;
    for j in i + 1..r {
        at[j] = at[j - 1] + usize::from(!again);
    }
    Some(picked(pool, at))
}

/// Reads one more, and its key. False: there is none.
fn read_on(run: &mut Run<'_>, groups: &Rc<RefCell<Groups>>) -> Do<bool> {
    let (it, how) = {
        let groups = groups.borrow();
        (groups.it.clone(), groups.how.clone())
    };
    let Some(value) = it.next(run)? else {
        return Ok(false);
    };
    let key = match how {
        Some(how) => run.ask(&how, vec![value.clone()])?,
        None => value.clone(),
    };
    let mut groups = groups.borrow_mut();
    (groups.key, groups.value) = (Some(key), Some(value));
    Ok(true)
}

fn next_group(run: &mut Run<'_>, groups: &Rc<RefCell<Groups>>) -> Do<Option<Value>> {
    groups.borrow_mut().turn += 1;
    loop {
        run.step()?;
        let (given, key) = {
            let groups = groups.borrow();
            (groups.given.clone(), groups.key.clone())
        };
        let fresh = match (given, key) {
            (_, None) => false,
            (None, _) => true,
            (Some(given), Some(key)) => !same(&given, &key)?,
        };
        if fresh {
            break;
        }
        if !read_on(run, groups)? {
            return Ok(None);
        }
    }
    let (key, turn) = {
        let mut groups = groups.borrow_mut();
        groups.given = groups.key.clone();
        (groups.key.clone().unwrap_or(Value::None), groups.turn)
    };
    let group = Stream::value(
        Kind::Grouper,
        State::Group(groups.clone(), key.clone(), turn),
    );
    Ok(Some(Value::tuple(vec![key, group])))
}
