//! `value.name`: what each thing has, and what it can do.

use crate::{
    calls::Args,
    dicts,
    kind::Kind,
    lists,
    machine::Run,
    number::big,
    patterns, sets,
    streams::{State, Stream},
    takes, texts,
    value::{Do, Native, NumericAttribute, Raised, Stop, Value, Way, named, set_named},
    work,
};
use num_bigint::BigInt;
use std::rc::Rc;

pub fn no_part(value: &Value, name: &str) -> Stop {
    let why = match value {
        Value::Kind(kind) => {
            format!("type object '{}' has no attribute '{name}'", kind.name())
        }
        // A function that belongs to something hands the question on
        Value::Native(one) if one.sort() == Kind::Method => {
            format!("'function' object has no attribute '{name}'")
        }
        _ => format!("'{}' object has no attribute '{name}'", value.kind()),
    };
    Raised::about(Kind::AttributeError, why, name)
}

/// What everything of this type can do.
fn way(kind: Kind, name: &str) -> Option<(&'static str, Way)> {
    match kind {
        Kind::Str => texts::text_way(name),
        Kind::Bytes => texts::bytes_way(name),
        Kind::List => lists::list_way(name),
        Kind::Tuple => lists::tuple_way(name),
        Kind::Range => lists::range_way(name),
        Kind::Deque => lists::deque_way(name),
        Kind::Dict | Kind::Counter | Kind::DefaultDict | Kind::OrderedDict => {
            dicts::dict_way(kind, name)
        }
        Kind::Set => sets::set_way(false, name),
        Kind::FrozenSet => sets::set_way(true, name),
        Kind::Keys | Kind::Items | Kind::OrderedKeys | Kind::OrderedItems => dicts::view_way(name),
        Kind::Int | Kind::Bool | Kind::Flag => whole_way(name),
        Kind::Float => float_way(name),
        Kind::Match => patterns::match_way(name),
        _ => None,
    }
}

fn whole_way(name: &str) -> Option<(&'static str, Way)> {
    Some(match name {
        "bit_length" => ("bit_length", |_, this, args| {
            takes::nothing("int.bit_length", &args)?;
            Ok(big(this).map_or(0, |n| n.bits() as i64).into())
        }),
        "is_integer" => ("is_integer", |_, _, args| {
            takes::nothing("int.is_integer", &args)?;
            Ok(Value::Bool(true))
        }),
        _ => return None,
    })
}

fn float_way(name: &str) -> Option<(&'static str, Way)> {
    Some(match name {
        "is_integer" => ("is_integer", |_, this, args| {
            takes::nothing("float.is_integer", &args)?;
            Ok(this
                .as_float()
                .is_some_and(|x| x.is_finite() && x.fract() == 0.0)
                .into())
        }),
        _ => return None,
    })
}

/// `value.name`
pub fn part(value: &Value, name: &str) -> Do<Value> {
    if let Some((name, what)) = way(value.sort(), name)
        && !matches!(value, Value::Thing(_))
    {
        return Ok(Value::Native(Rc::new(Native::Bound {
            name,
            this: value.clone(),
            what,
        })));
    }
    let found = match value {
        Value::Space(one) => one.get(name),
        Value::Thing(one) => match one.0.part(name)? {
            Some(value) => Some(value),
            None => match way(value.sort(), name) {
                Some((name, what)) if one.0.is_tuple() => {
                    Some(Value::Native(Rc::new(Native::Bound {
                        name,
                        this: value.clone(),
                        what,
                    })))
                }
                _ => None,
            },
        },
        Value::Function(one) => named(&one.parts, name),
        Value::Raised(one) => named(&one.parts, name).or_else(|| {
            let about = [Kind::NameError, Kind::AttributeError]
                .iter()
                .any(|kind| one.kind.is(*kind));
            (about && name == "name").then_some(Value::None)
        }),
        Value::Range(one) if name == "start" => Some(crate::value::whole(one.start)),
        Value::Slice(all) if name == "start" => Some(all[0].clone()),
        Value::Int(_) | Value::Big(_) | Value::Bool(_) | Value::Flag(_) => match name {
            "real" | "numerator" => big(value).map(|n| n.into_owned().into()),
            "imag" => Some(BigInt::ZERO.into()),
            "denominator" => Some(1_i64.into()),
            "name" if matches!(value, Value::Flag(2)) => Some("IGNORECASE".into()),
            _ => None,
        },
        Value::Float(x) => match name {
            "real" => Some((*x).into()),
            "imag" => Some(0.0.into()),
            _ => None,
        },
        Value::Complex(one) => match name {
            "real" => Some(one.0.into()),
            "imag" => Some(one.1.into()),
            _ => None,
        },
        Value::Kind(kind) => of_kind(*kind, value, name),
        _ => None,
    };
    found.ok_or_else(|| no_part(value, name))
}

/// `str.lower`, `dict.fromkeys`
fn of_kind(kind: Kind, value: &Value, name: &str) -> Option<Value> {
    let owner = if kind.is(Kind::Int) { Kind::Int } else { kind };
    let attribute = match (owner, name) {
        (Kind::Int | Kind::Float | Kind::Complex, "real") => Some(NumericAttribute::Real),
        (Kind::Int | Kind::Float | Kind::Complex, "imag") => Some(NumericAttribute::Imag),
        (Kind::Int, "numerator") => Some(NumericAttribute::Numerator),
        (Kind::Int, "denominator") => Some(NumericAttribute::Denominator),
        _ => None,
    };
    if let Some(attribute) = attribute {
        return Some(Value::Attribute(owner, attribute));
    }
    if kind == Kind::Chain && name == "from_iterable" {
        return Some(Value::Native(Rc::new(Native::Bound {
            name: "from_iterable",
            this: value.clone(),
            what: chain_of,
        })));
    }
    let (name, what) = way(kind, name)?;
    Some(Value::Native(Rc::new(if name == "fromkeys" {
        Native::Bound {
            name,
            this: value.clone(),
            what,
        }
    } else {
        Native::Loose {
            name,
            of: kind,
            what,
        }
    })))
}

fn chain_of(_: &mut Run<'_>, _: &Value, args: Args) -> Do<Value> {
    let all = takes::one("type.from_iterable", args)?;
    Ok(Stream::value(
        Kind::Chain,
        State::Chain(work::iter(&all)?, None),
    ))
}

/// `value.name = new`, or `del value.name` without a new one.
pub fn set_part(value: &Value, name: &str, new: Option<Value>) -> Do<()> {
    let all = match value {
        Value::Space(one) => &one.0,
        Value::Function(one) => &one.parts,
        Value::Raised(one) => &one.parts,
        Value::Kind(kind) => {
            return Err(Stop::kind(format!(
                "cannot set '{name}' attribute of immutable type '{}'",
                kind.path()
            )));
        }
        _ => {
            if part(value, name).is_ok() {
                let why = match (value, name) {
                    (
                        Value::Complex(_) | Value::Range(_) | Value::Slice(_),
                        "real" | "imag" | "start",
                    ) => "readonly attribute".into(),
                    (_, "real" | "imag") => {
                        format!(
                            "attribute '{name}' of '{}' objects is not writable",
                            value.kind()
                        )
                    }
                    _ => format!("'{}' object attribute '{name}' is read-only", value.kind()),
                };
                return Err(Raised::about(Kind::AttributeError, why, name));
            }
            let why = format!(
                "'{}' object has no attribute '{name}' and no __dict__ for setting new attributes",
                value.kind()
            );
            return Err(Raised::about(Kind::AttributeError, why, name));
        }
    };
    let gone = new.is_none();
    if !set_named(all, name, new) && gone {
        return Err(no_part(value, name));
    }
    Ok(())
}

/// How errors about its arguments call it: `f()`, `list.append()`.
pub fn called(value: &Value) -> String {
    match value {
        Value::Function(one) => format!("{}()", one.name()),
        Value::Kind(kind) if kind.name().contains('.') => format!("{}()", kind.path()),
        Value::Kind(kind) => format!("{}()", kind.short()),
        Value::Native(one) => match &**one {
            Native::Given { name, .. } => format!("ffdrive.reflex.{name}()"),
            Native::Plain { name, .. } => format!("{}()", long_name(name)),
            Native::Bound { name, this, .. } => format!("{}.{name}()", this.sort().short()),
            Native::Loose { name, of, .. } => format!("{}.{name}()", of.short()),
        },
        other => format!("{other:?}"),
    }
}

/// With its module, when it is not one that is always there.
fn long_name(name: &str) -> String {
    let math = crate::maths::NAMES.split(' ').any(|one| one == name);
    if math {
        format!("math.{name}")
    } else {
        name.to_owned()
    }
}
