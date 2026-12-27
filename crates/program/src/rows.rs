//! The modules `itertools` and `heapq`.

use crate::{
    calls::{Args, Takes, unexpected},
    kind::Kind,
    lists::{self, all_of},
    machine::Run,
    number::small,
    plain::native,
    streams::{State, Stream},
    takes,
    value::{Do, List, Stop, Value},
    work::{iter, roomy_for, truth},
};
use std::rc::Rc;

const KINDS: &[Kind] = &[
    Kind::Product,
    Kind::Permutations,
    Kind::Combinations,
    Kind::CombinationsAgain,
    Kind::Chain,
    Kind::Islice,
    Kind::Accumulate,
    Kind::GroupBy,
    Kind::Pairwise,
    Kind::ZipLongest,
    Kind::StarMap,
    Kind::TakeWhile,
    Kind::DropWhile,
    Kind::Batched,
];

/// What the module `itertools` has under this name.
pub fn itertools(name: &str) -> Option<Value> {
    if name == "count" {
        return Some(native("_count", Kind::Function, crate::chance::count));
    }
    KINDS
        .iter()
        .find(|kind| kind.short() == name)
        .map(|kind| Value::Kind(*kind))
}

/// What the module `collections` has.
pub fn collections(name: &str) -> Option<Value> {
    let all = [
        Kind::Deque,
        Kind::Counter,
        Kind::DefaultDict,
        Kind::OrderedDict,
    ];
    all.iter()
        .find(|kind| kind.short() == name)
        .map(|kind| Value::Kind(*kind))
}

/// `product(…)` and the like.
pub fn make(run: &mut Run<'_>, kind: Kind, mut args: Args) -> Do<Value> {
    let none = Value::None;
    let get = |args: &[Option<Value>], n: usize| args[n].clone().unwrap_or(Value::None);
    let state = match kind {
        Kind::Product => {
            let mut times = 1;
            for (name, value) in &args.named {
                match &**name {
                    "repeat" => times = takes::index(value)?,
                    name => return Err(unexpected("product", name, &["repeat"])),
                }
            }
            let times = usize::try_from(times)
                .map_err(|_| Stop::value("repeat argument cannot be negative"))?;
            let mut pools = vec![];
            for one in &args.plain {
                pools.push(all_of(run, one)?);
            }
            roomy_for(
                pools
                    .iter()
                    .map(Vec::len)
                    .sum::<usize>()
                    .saturating_mul(times),
            )?;
            roomy_for(pools.len().saturating_mul(times))?;
            let all = std::iter::repeat_n(&pools, times).flatten().cloned();
            State::Product(all.collect(), None)
        }
        Kind::Permutations => {
            let args = takes::clinic("permutations", &["iterable", "r"], 0, 1, 2, args)?;
            let pool = all_of(run, &get(&args, 0))?;
            let r = match get(&args, 1) {
                Value::None => pool.len(),
                r if !r.is_whole() => return Err(Stop::kind("Expected int as r")),
                r => size_of_r(&r)?,
            };
            roomy_for(r)?;
            let n = pool.len();
            State::Permutations {
                at: (0..n).collect(),
                cycles: (0..r).map(|i| n.saturating_sub(i)).collect(),
                pool,
                first: true,
            }
        }
        Kind::Combinations | Kind::CombinationsAgain => {
            let args = takes::clinic(kind.short(), &["iterable", "r"], 0, 2, 2, args)?;
            let pool = all_of(run, &get(&args, 0))?;
            let r = get(&args, 1);
            if !r.is_whole() {
                return Err(takes::no_whole(&r));
            }
            let r = size_of_r(&r)?;
            roomy_for(r)?;
            let again = kind == Kind::CombinationsAgain;
            State::Combinations {
                at: if again { vec![0; r] } else { (0..r).collect() },
                pool,
                again,
                first: true,
            }
        }
        Kind::Chain => {
            takes::no_names("chain", &args)?;
            State::Chain(iter(&Value::tuple(args.plain))?, None)
        }
        Kind::Islice => {
            let args = takes::some("islice", args, 2, 4)?;
            islice(&args)?
        }
        Kind::Accumulate => {
            let names = ["iterable", "func", "initial"];
            let args = takes::clinic("accumulate", &names, 0, 1, 2, args)?;
            State::Accumulate {
                it: iter(&get(&args, 0))?,
                how: get(&args, 1),
                total: None,
                first: Some(get(&args, 2)).filter(|first| !first.is_none()),
            }
        }
        Kind::GroupBy => {
            let args = takes::clinic("groupby", &["iterable", "key"], 0, 1, 2, args)?;
            let how = Some(get(&args, 1)).filter(|how| !how.is_none());
            return Ok(Stream::groups(iter(&get(&args, 0))?, how));
        }
        Kind::Pairwise => State::Pairwise(iter(&takes::some("pairwise", args, 1, 1)?[0])?, None),
        Kind::ZipLongest => {
            let mut fill = none;
            for (name, value) in args.named {
                match &*name {
                    "fillvalue" => fill = value,
                    _ => {
                        return Err(Stop::kind(
                            "zip_longest() got an unexpected keyword argument",
                        ));
                    }
                }
            }
            let its = args.plain.iter().map(|one| iter(one).map(Some));
            State::ZipLongest(its.collect::<Do<_>>()?, fill)
        }
        Kind::StarMap => {
            let args = takes::some("starmap", args, 2, 2)?;
            State::StarMap(args[0].clone(), iter(&args[1])?)
        }
        Kind::TakeWhile => {
            let args = takes::some("takewhile", args, 2, 2)?;
            State::TakeWhile(args[0].clone(), iter(&args[1])?)
        }
        Kind::DropWhile => {
            let args = takes::some("dropwhile", args, 2, 2)?;
            State::DropWhile(args[0].clone(), iter(&args[1])?, false)
        }
        Kind::Batched => {
            let args = takes::clinic("batched", &["iterable", "n", "strict"], 0, 2, 2, args)?;
            let n = takes::index(&get(&args, 1)).map_err(|stop| match get(&args, 1) {
                Value::Big(_) => Stop::new(
                    Kind::OverflowError,
                    "Python int too large to convert to C ssize_t",
                ),
                _ => stop,
            })?;
            if n < 1 {
                return Err(Stop::value("n must be at least one"));
            }
            State::Batched(iter(&get(&args, 0))?, n as usize, truth(&get(&args, 2)))
        }
        _ => {
            args.plain.clear();
            return Err(Stop::kind(format!(
                "cannot create '{}' instances",
                kind.name()
            )));
        }
    };
    Ok(Stream::value(kind, state))
}

fn size_of_r(r: &Value) -> Do<usize> {
    usize::try_from(takes::index(r)?).map_err(|_| Stop::value("r must be non-negative"))
}

fn islice(args: &[Value]) -> Do<State> {
    let number = |value: &Value| match value {
        Value::None => Some(None),
        value => small(value).and_then(|n| usize::try_from(n).ok()).map(Some),
    };
    let (start, stop, step) = match args {
        [_, stop] => (Some(None), number(stop), Some(None)),
        [_, start, stop, more @ ..] => (
            number(start),
            number(stop),
            more.first().map_or(Some(None), number),
        ),
        _ => (None, None, None),
    };
    let Some(stop) = stop else {
        return Err(Stop::value(
            if args.len() == 2 && small(&args[1]).is_none_or(|n| n == -1) {
                "Stop argument for islice() must be None or an integer: 0 <= x <= sys.maxsize."
            } else {
                "Indices for islice() must be None or an integer: 0 <= x <= sys.maxsize."
            },
        ));
    };
    let Some(start) = start else {
        return Err(Stop::value(
            "Indices for islice() must be None or an integer: 0 <= x <= sys.maxsize.",
        ));
    };
    let step = step.map(|step| step.unwrap_or(1)).filter(|step| *step > 0);
    let Some(step) = step else {
        return Err(Stop::value(
            "Step for islice() must be a positive integer or None.",
        ));
    };
    Ok(State::Islice {
        it: iter(&args[0])?,
        at: 0,
        next: start.unwrap_or(0),
        stop,
        step,
    })
}

// ---- heaps

/// Whether the least or the largest one stands on top.
#[derive(Clone, Copy, PartialEq)]
enum Top {
    Least,
    Largest,
}

fn heap(name: &str, value: &Value) -> Do<Rc<List>> {
    match value {
        Value::List(all) => Ok(all.clone()),
        _ => Err(Stop::kind(format!(
            "{name} must be list, not {}",
            value.kind()
        ))),
    }
}

/// Whether the one at this place belongs above the other.
fn above(run: &mut Run<'_>, all: &List, top: Top, a: usize, b: usize) -> Do<bool> {
    run.step()?;
    let two = {
        let all = all.0.borrow();
        all.get(a).cloned().zip(all.get(b).cloned())
    };
    match (two, top) {
        (Some((a, b)), Top::Least) => crate::compare::less(&a, &b),
        (Some((a, b)), Top::Largest) => crate::compare::less(&b, &a),
        _ => Err(Stop::new(
            Kind::RuntimeError,
            "list changed size during iteration",
        )),
    }
}

/// Goes up from this place as long as it belongs above what stands there.
fn up(run: &mut Run<'_>, all: &List, top: Top, first: usize, mut at: usize) -> Do<()> {
    while at > first {
        let next = (at - 1) / 2;
        if !above(run, all, top, at, next)? {
            break;
        }
        all.0.borrow_mut().swap(at, next);
        at = next;
    }
    Ok(())
}

/// Goes down to the end, always to the one of the two below that belongs above, and then up again.
fn down(run: &mut Run<'_>, all: &List, top: Top, first: usize) -> Do<()> {
    let end = all.0.borrow().len();
    let mut at = first;
    while at < end / 2 {
        let mut below = 2 * at + 1;
        if below + 1 < end && !above(run, all, top, below, below + 1)? {
            below += 1;
        }
        all.0.borrow_mut().swap(at, below);
        at = below;
    }
    up(run, all, top, first, at)
}

fn heapify(run: &mut Run<'_>, all: &List, top: Top) -> Do<()> {
    let size = all.0.borrow().len();
    (0..size / 2).rev().try_for_each(|n| down(run, all, top, n))
}

fn replace(run: &mut Run<'_>, all: &List, top: Top, one: Value) -> Do<Value> {
    let first = std::mem::replace(&mut all.0.borrow_mut()[0], one);
    down(run, all, top, 0)?;
    Ok(first)
}

fn pop(run: &mut Run<'_>, args: Args) -> Do<Value> {
    let all = heap("heappop() argument", &takes::one("_heapq.heappop", args)?)?;
    let last = all.0.borrow_mut().pop();
    let Some(last) = last else {
        return Err(Stop::new(Kind::IndexError, "index out of range"));
    };
    if all.0.borrow().is_empty() {
        return Ok(last);
    }
    replace(run, &all, Top::Least, last)
}

/// `nlargest` and `nsmallest`
fn best(run: &mut Run<'_>, name: &str, args: Args, largest: bool) -> Do<Value> {
    let args = Takes::new(name, "n, iterable, key=None").bind(args)?;
    let key = Some(&args[2]).filter(|key| !key.is_none());
    let by = |run: &mut Run<'_>, one: &Value| match key {
        Some(key) => run.ask(key, vec![one.clone()]),
        None => Ok(one.clone()),
    };
    let stream = iter(&args[1])?;
    let mut n = small(&args[0]);
    if n == Some(1) {
        let mut found: Option<(Value, Value)> = None;
        while let Some(one) = stream.next(run)? {
            let new = by(run, &one)?;
            let better = match &found {
                Some((best, _)) => lists::beats(run, &new, best, largest)?,
                None => true,
            };
            if better {
                found = Some((new, one));
            }
        }
        return Ok(Value::list(found.into_iter().map(|one| one.1).collect()));
    }
    if let Some(size) = lists::size(&args[1]) {
        if !args[0].is_number() {
            return Err(crate::compare::unordered(">=", &args[0], &size.into()));
        }
        if crate::compare::compare(crate::compare::Cmp::Ge, &args[0], &size.into())? {
            let mut all = all_of(run, &args[1])?;
            lists::sort(run, &mut all, key, largest)?;
            return Ok(Value::list(all));
        }
    }
    n = n.filter(|_| args[0].is_whole());
    let Some(n) = n else {
        return Err(takes::no_whole(&args[0]));
    };
    // Those that count so far, each with its key and its turn. On top stands the first that has to go
    let top = if largest { Top::Least } else { Top::Largest };
    let turn = |n: i64| Value::Int(if largest { -n } else { n });
    let kept = List(Default::default());
    let mut count = 0;
    let entry = |new: Value, count: i64, one: Value| Value::tuple(vec![new, turn(count), one]);
    while count < n
        && let Some(one) = stream.next(run)?
    {
        let new = by(run, &one)?;
        kept.0.borrow_mut().push(entry(new, count, one));
        count += 1;
    }
    if count == 0 {
        return Ok(Value::list(vec![]));
    }
    heapify(run, &kept, top)?;
    while let Some(one) = stream.next(run)? {
        let new = by(run, &one)?;
        let first = kept.0.borrow()[0]
            .items()
            .unwrap_or_default()
            .swap_remove(0);
        run.step()?;
        let better = match top {
            Top::Least => crate::compare::less(&first, &new)?,
            Top::Largest => crate::compare::less(&new, &first)?,
        };
        if better {
            replace(run, &kept, top, entry(new, count, one))?;
            count += 1;
        }
    }
    let mut all = kept.0.take();
    lists::sort(run, &mut all, None, largest)?;
    let last = |one: Value| {
        one.items()
            .and_then(|mut all| all.pop())
            .unwrap_or(Value::None)
    };
    Ok(Value::list(all.into_iter().map(last).collect()))
}

pub fn heapq(name: &str) -> Option<Value> {
    let (name, kind, what): (&'static str, Kind, fn(&mut Run<'_>, Args) -> Do<Value>) = match name {
        "heappush" => ("heappush", Kind::Builtin, |run, args| {
            let args = takes::some("heappush", args, 2, 2)?;
            let all = heap("heappush() argument 1", &args[0])?;
            all.0.borrow_mut().push(args[1].clone());
            let at = all.0.borrow().len() - 1;
            up(run, &all, Top::Least, 0, at)?;
            Ok(Value::None)
        }),
        "heappop" => ("heappop", Kind::Builtin, pop),
        "heapify" => ("heapify", Kind::Builtin, |run, args| {
            let all = heap("heapify() argument", &takes::one("_heapq.heapify", args)?)?;
            heapify(run, &all, Top::Least)?;
            Ok(Value::None)
        }),
        "heappushpop" => ("heappushpop", Kind::Builtin, |run, args| {
            let args = takes::some("heappushpop", args, 2, 2)?;
            let all = heap("heappushpop() argument 1", &args[0])?;
            let first = all.0.borrow().first().cloned();
            let Some(first) = first else {
                return Ok(args[1].clone());
            };
            if !crate::compare::less(&first, &args[1])? {
                return Ok(args[1].clone());
            }
            replace(run, &all, Top::Least, args[1].clone())
        }),
        "heapreplace" => ("heapreplace", Kind::Builtin, |run, args| {
            let args = takes::some("heapreplace", args, 2, 2)?;
            let all = heap("heapreplace() argument 1", &args[0])?;
            if all.0.borrow().is_empty() {
                return Err(Stop::new(Kind::IndexError, "index out of range"));
            }
            replace(run, &all, Top::Least, args[1].clone())
        }),
        "nlargest" => ("nlargest", Kind::Function, |run, args| {
            best(run, "nlargest", args, true)
        }),
        "nsmallest" => ("nsmallest", Kind::Function, |run, args| {
            best(run, "nsmallest", args, false)
        }),
        _ => return None,
    };
    Some(native(name, kind, what))
}
