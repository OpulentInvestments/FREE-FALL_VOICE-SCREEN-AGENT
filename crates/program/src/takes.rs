//! What the functions of Python that are written in C take, and how they complain: each kind of them has words of its own.

use crate::{
    calls::Args,
    kind::Kind,
    number::{big, small},
    value::{Do, Stop, Value},
};
use num_traits::{Signed, ToPrimitive};

fn s(n: usize) -> &'static str {
    if n == 1 { "" } else { "s" }
}

/// It takes nothing by name.
pub fn no_names(name: &str, args: &Args) -> Do<()> {
    match args.named.is_empty() {
        true => Ok(()),
        false => Err(Stop::kind(format!("{name}() takes no keyword arguments"))),
    }
}

/// `list.clear()`
pub fn nothing(name: &str, args: &Args) -> Do<()> {
    no_names(name, args)?;
    match args.plain.len() {
        0 => Ok(()),
        n => Err(Stop::kind(format!(
            "{name}() takes no arguments ({n} given)"
        ))),
    }
}

/// `list.append(value)`
pub fn one(name: &str, mut args: Args) -> Do<Value> {
    no_names(name, &args)?;
    match (args.plain.len(), args.plain.pop()) {
        (1, Some(one)) => Ok(one),
        (n, _) => Err(Stop::kind(format!(
            "{name}() takes exactly one argument ({n} given)"
        ))),
    }
}

/// `list.pop(at)`: from so many to so many.
pub fn some(name: &str, args: Args, least: usize, most: usize) -> Do<Vec<Value>> {
    no_names(name, &args)?;
    let n = args.plain.len();
    let short = name.rsplit('.').next().unwrap_or(name);
    count(short, n, least, most)?;
    Ok(args.plain)
}

pub fn count(short: &str, n: usize, least: usize, most: usize) -> Do<()> {
    let (how, bound) = if n < least {
        (if least == most { "" } else { "at least " }, least)
    } else if n > most {
        (if least == most { "" } else { "at most " }, most)
    } else {
        return Ok(());
    };
    Err(Stop::kind(format!(
        "{short} expected {how}{bound} argument{}, got {n}",
        s(bound)
    )))
}

/// One whose arguments have names. `nameless`: so many cannot be given by name. `least`: so many are needed. `plain`: so many can come without a name.
pub fn clinic(
    name: &str,
    names: &[&str],
    nameless: usize,
    least: usize,
    plain: usize,
    args: Args,
) -> Do<Vec<Option<Value>>> {
    let (n, by_name, most) = (args.plain.len(), args.named.len(), names.len());
    let fail = |why: String| Err(Stop::kind(format!("{name}() {why}")));
    if n + by_name > most {
        return fail(format!(
            "takes {} {most} {}argument{} ({} given)",
            if least < most { "at most" } else { "exactly" },
            if n == 0 { "keyword " } else { "" },
            s(most),
            n + by_name
        ));
    }
    if n > plain {
        return fail(if plain == 0 {
            "takes no positional arguments".into()
        } else {
            format!(
                "takes {} {plain} positional argument{} ({n} given)",
                if least < plain { "at most" } else { "exactly" },
                s(plain)
            )
        });
    }
    if n < nameless.min(least) {
        let least = nameless.min(least);
        return fail(format!(
            "takes {} {least} positional argument{} ({n} given)",
            if least < plain { "at least" } else { "exactly" },
            s(least)
        ));
    }
    let mut out: Vec<Option<Value>> = args.plain.into_iter().map(Some).collect();
    out.resize_with(most, || None);
    let mut wrong = None;
    for (key, value) in args.named {
        match names[nameless..].iter().position(|one| **one == *key) {
            Some(at) if at + nameless < n => {
                wrong.get_or_insert(Stop::kind(format!(
                    "argument for {name}() given by name ('{key}') and position ({})",
                    at + nameless + 1
                )));
            }
            Some(at) => out[at + nameless] = Some(value),
            None => {
                wrong.get_or_insert(crate::calls::unexpected(name, &key, &names[nameless..]));
            }
        }
    }
    if let Some(at) = (0..least).find(|at| out[*at].is_none()) {
        return fail(format!(
            "missing required argument '{}' (pos {})",
            names[at],
            at + 1
        ));
    }
    match wrong {
        Some(stop) => Err(stop),
        None => Ok(out),
    }
}

/// A whole number that is a place or a size.
pub fn index(value: &Value) -> Do<i64> {
    match (small(value), big(value)) {
        (Some(n), _) => Ok(n),
        (_, Some(_)) => Err(Stop::new(
            Kind::OverflowError,
            "cannot fit 'int' into an index-sized integer",
        )),
        _ => Err(no_whole(value)),
    }
}

pub fn no_whole(value: &Value) -> Stop {
    Stop::kind(format!(
        "'{}' object cannot be interpreted as an integer",
        value.kind()
    ))
}

/// A bound of a slice. What is too large is as large as it can be. None: it was not said.
pub fn bound(value: &Value) -> Do<Option<i64>> {
    if value.is_none() {
        return Ok(None);
    }
    match big(value) {
        Some(n) => Ok(Some(n.to_i64().unwrap_or(if n.is_negative() {
            i64::MIN
        } else {
            i64::MAX
        }))),
        None => Err(Stop::kind(
            "slice indices must be integers or None or have an __index__ method",
        )),
    }
}

/// From where to where, among so many: `text.find(part, start, end)`.
pub fn between(all: &[Option<Value>], size: usize) -> Do<(usize, usize)> {
    let mut out = [0, size];
    for (to, one) in out.iter_mut().zip(all) {
        if let Some(value) = one
            && let Some(n) = bound(value)?
        {
            *to = if n < 0 {
                (size as i64).saturating_add(n).max(0) as usize
            } else {
                usize::try_from(n).unwrap_or(usize::MAX)
            };
        }
    }
    Ok((out[0], out[1].min(size)))
}
