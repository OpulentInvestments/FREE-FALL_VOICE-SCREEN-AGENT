//! What sets can do.

use crate::{
    dict::no_key,
    lists::all_of,
    machine::Run,
    set::Set,
    takes,
    value::{Do, Stop, Value, Way},
};
use std::rc::Rc;

fn set(this: &Value) -> Do<&Rc<Set>> {
    match this {
        Value::Set(one) => Ok(one),
        _ => Err(Stop::kind("this is no set")),
    }
}

/// Whatever gives one after the other, as a set.
pub fn of(run: &mut Run<'_>, value: &Value, fixed: bool) -> Do<Set> {
    let new = Set::new(fixed);
    take_in(run, &new, value)?;
    Ok(new)
}

fn take_in(run: &mut Run<'_>, to: &Set, value: &Value) -> Do<()> {
    match value {
        Value::Set(other) => to.merge(other),
        Value::Dict(other) => to.merge_keys(other.keys()),
        other => {
            let stream = crate::work::iter(other)?;
            while let Some(one) = stream.next(run)? {
                run.step()?;
                to.add(one)?;
            }
            Ok(())
        }
    }
}

/// A set that is looked for in another one counts as what it holds.
fn key_of(one: Value) -> Do<Value> {
    match &one {
        Value::Set(inner) if !inner.fixed => Ok(Value::Set(Rc::new(inner.copy(true)?))),
        _ => Ok(one),
    }
}

fn new(one: Set) -> Value {
    Value::Set(Rc::new(one))
}

pub fn set_way(fixed: bool, name: &str) -> Option<(&'static str, Way)> {
    if fixed
        && matches!(
            name,
            "add" | "discard" | "remove" | "pop" | "clear" | "update"
        )
    {
        return None;
    }
    Some(match name {
        "add" => ("add", |_, this, args| {
            set(this)?.add(takes::one("set.add", args)?)?;
            Ok(Value::None)
        }),
        "discard" => ("discard", |_, this, args| {
            set(this)?.discard(&key_of(takes::one("set.discard", args)?)?)?;
            Ok(Value::None)
        }),
        "remove" => ("remove", |_, this, args| {
            let one = takes::one("set.remove", args)?;
            match set(this)?.discard(&key_of(one.clone())?)? {
                true => Ok(Value::None),
                false => Err(no_key(&one)),
            }
        }),
        "pop" => ("pop", |_, this, args| {
            takes::nothing("set.pop", &args)?;
            set(this)?
                .pop()
                .ok_or_else(|| no_key(&"pop from an empty set".into()))
        }),
        "clear" => ("clear", |_, this, args| {
            takes::nothing("set.clear", &args)?;
            set(this)?.clear();
            Ok(Value::None)
        }),
        "copy" => ("copy", |_, this, args| {
            takes::nothing("set.copy", &args)?;
            let one = set(this)?;
            match one.fixed {
                true => Ok(this.clone()),
                false => Ok(new(one.copy(false)?)),
            }
        }),
        "update" => ("update", |run, this, args| {
            takes::no_names("set.update", &args)?;
            for one in &args.plain {
                take_in(run, set(this)?, one)?;
            }
            Ok(Value::None)
        }),
        "union" => ("union", |run, this, args| {
            takes::no_names("set.union", &args)?;
            let one = set(this)?;
            let out = one.copy(one.fixed)?;
            for other in &args.plain {
                take_in(run, &out, other)?;
            }
            Ok(new(out))
        }),
        "intersection" => ("intersection", |run, this, args| {
            takes::no_names("set.intersection", &args)?;
            let one = set(this)?;
            if args.plain.is_empty() {
                return Ok(new(one.copy(one.fixed)?));
            }
            let mut now = one.clone();
            for other in &args.plain {
                let next = match other {
                    Value::Set(other) => now.intersection(other)?,
                    other => {
                        let out = Set::new(one.fixed);
                        for key in all_of(run, other)? {
                            run.step()?;
                            if now.has(&key)? {
                                out.add(key)?;
                            }
                        }
                        out
                    }
                };
                now = Rc::new(next);
            }
            Ok(Value::Set(now))
        }),
        "difference" => ("difference", |run, this, args| {
            takes::no_names("set.difference", &args)?;
            let one = set(this)?;
            let Some((first, more)) = args.plain.split_first() else {
                return Ok(new(one.copy(one.fixed)?));
            };
            let out = match first {
                Value::Set(other) => one.difference(other)?,
                other => {
                    let out = one.copy(one.fixed)?;
                    take_out(run, &out, other)?;
                    out
                }
            };
            for other in more {
                take_out(run, &out, other)?;
            }
            Ok(new(out))
        }),
        "symmetric_difference" => ("symmetric_difference", |run, this, args| {
            let other = takes::one("set.symmetric_difference", args)?;
            let one = set(this)?;
            let other = of(run, &other, one.fixed)?;
            Ok(new(one.either(other)?))
        }),
        "issubset" => ("issubset", |run, this, args| {
            let other = takes::one("set.issubset", args)?;
            let other = of(run, &other, false)?;
            Ok(Value::Bool(set(this)?.within(&other)?))
        }),
        "issuperset" => ("issuperset", |run, this, args| {
            let other = takes::one("set.issuperset", args)?;
            for key in all_of(run, &other)? {
                run.step()?;
                if !set(this)?.has(&key)? {
                    return Ok(Value::Bool(false));
                }
            }
            Ok(Value::Bool(true))
        }),
        "isdisjoint" => ("isdisjoint", |run, this, args| {
            let other = takes::one("set.isdisjoint", args)?;
            for key in all_of(run, &other)? {
                run.step()?;
                if set(this)?.has(&key)? {
                    return Ok(Value::Bool(false));
                }
            }
            Ok(Value::Bool(true))
        }),
        _ => return None,
    })
}

fn take_out(run: &mut Run<'_>, from: &Set, other: &Value) -> Do<()> {
    if let Value::Set(other) = other {
        return from.without(other);
    }
    for key in all_of(run, other)? {
        run.step()?;
        from.discard(&key)?;
    }
    from.tidy();
    Ok(())
}
