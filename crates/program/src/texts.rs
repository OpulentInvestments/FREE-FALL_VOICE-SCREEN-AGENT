//! What a text can do.

use crate::{
    calls::Args,
    machine::Run,
    takes,
    value::{Do, Stop, Text, Value, Way},
    work::{roomy, roomy_for},
};
use std::rc::Rc;
use xenode_py::{Kind as _, Str as _};

fn text(this: &Value) -> Do<&Rc<Text>> {
    match this {
        Value::Str(text) => Ok(text),
        _ => Err(Stop::kind("this is no text")),
    }
}

/// An argument that has to be a text.
fn part<'a>(name: &str, n: usize, value: &'a Value) -> Do<&'a str> {
    value.as_str().ok_or_else(|| {
        let which = if n == 0 {
            "argument".into()
        } else {
            format!("argument {n}")
        };
        Stop::kind(format!(
            "{name}() {which} must be str, not {}",
            value.kind()
        ))
    })
}

/// The part from one character to another, in bytes. None: it begins behind the end.
fn cut<'a>(text: &'a Text, bounds: &[Value]) -> Do<Option<(&'a str, usize)>> {
    let bounds: Vec<Option<Value>> = bounds.iter().cloned().map(Some).collect();
    let (from, to) = takes::between(&bounds, text.size())?;
    if from > to {
        return Ok(None);
    }
    let (a, b) = (text.byte(from), text.byte(to));
    Ok(Some((&text.as_str()[a..b], a)))
}

/// `find`, `rfind`, `index`: the number of the character.
fn found(name: &str, this: &Value, args: Args, last: bool) -> Do<Option<usize>> {
    let args = takes::some(name, args, 1, 3)?;
    let what = part(name, 1, &args[0])?;
    let text = text(this)?;
    let Some((some, first)) = cut(text, &args[1..])? else {
        return Ok(None);
    };
    let at = if last {
        some.rfind(what)
    } else {
        some.find(what)
    };
    Ok(at.map(|at| text.number(first + at)))
}

fn number(at: Option<usize>) -> Value {
    at.map_or(Value::Int(-1), Value::from)
}

/// `startswith`, `endswith`
fn edge(name: &str, this: &Value, args: Args, fits: fn(&str, &str) -> bool) -> Do<Value> {
    let args = takes::some(name, args, 1, 3)?;
    let some = cut(text(this)?, &args[1..])?;
    let fits = |one: &Text| some.is_some_and(|(some, _)| fits(some, one.as_str()));
    match &args[0] {
        Value::Str(one) => return Ok(fits(one).into()),
        Value::Tuple(all) => {
            for one in all.iter() {
                match one {
                    Value::Str(one) if fits(one) => return Ok(true.into()),
                    Value::Str(_) => {}
                    other => {
                        return Err(Stop::kind(format!(
                            "tuple for {name} must only contain str, not {}",
                            other.kind()
                        )));
                    }
                }
            }
            Ok(false.into())
        }
        other => Err(Stop::kind(format!(
            "{name} first arg must be str or a tuple of str, not {}",
            other.kind()
        ))),
    }
}

/// `strip`, `lstrip`, `rstrip`
fn bare(name: &str, this: &Value, args: Args, left: bool, right: bool) -> Do<Value> {
    let args = takes::some(name, args, 0, 1)?;
    let chars = match args.first() {
        None | Some(Value::None) => None,
        Some(Value::Str(chars)) => Some(chars.as_str()),
        _ => return Err(Stop::kind(format!("{name} arg must be None or str"))),
    };
    let is = |c: char| chars.map_or_else(|| c.is_space(), |chars| chars.contains(c));
    let mut out = text(this)?.as_str();
    if left {
        out = out.trim_start_matches(is);
    }
    if right {
        out = out.trim_end_matches(is);
    }
    Ok(out.into())
}

fn list(all: Vec<&str>) -> Value {
    Value::list(all.into_iter().map(Value::from).collect())
}

/// `split`, `rsplit`
fn split(name: &str, this: &Value, args: Args, last: bool) -> Do<Value> {
    let args = takes::clinic(name, &["sep", "maxsplit"], 0, 0, 2, args)?;
    let most = args[1].as_ref().map_or(Ok(-1), takes::index)?;
    let most = usize::try_from(most).unwrap_or(usize::MAX);
    let text = text(this)?.as_str();
    let by = match &args[0] {
        None | Some(Value::None) => None,
        Some(Value::Str(by)) => Some(by.as_str()),
        Some(other) => {
            return Err(Stop::kind(format!(
                "must be str or None, not {}",
                other.kind()
            )));
        }
    };
    let Some(by) = by else {
        let mut out = vec![];
        let mut rest = if last { text.rbare() } else { text.lbare() };
        while !rest.is_empty() {
            if out.len() == most {
                out.push(rest);
                break;
            }
            let space = |c: char| c.is_space();
            let (one, more) = if last {
                let at = rest.rfind(space).map_or(0, |at| {
                    at + rest[at..].chars().next().map_or(1, char::len_utf8)
                });
                (&rest[at..], rest[..at].rbare())
            } else {
                let at = rest.find(space).unwrap_or(rest.len());
                (&rest[..at], rest[at..].lbare())
            };
            out.push(one);
            rest = more;
        }
        if last {
            out.reverse();
        }
        return Ok(list(out));
    };
    if by.is_empty() {
        return Err(Stop::value("empty separator"));
    }
    let most = most.saturating_add(1);
    Ok(list(if last {
        let mut all: Vec<&str> = text.rsplitn(most, by).collect();
        all.reverse();
        all
    } else {
        text.splitn(most, by).collect()
    }))
}

/// `ljust`, `rjust`, `center`: how much goes to the left is asked for with (what is missing, the width).
fn wide(name: &str, this: &Value, args: Args, left: fn(usize, usize) -> usize) -> Do<Value> {
    let args = takes::some(name, args, 1, 2)?;
    let width = usize::try_from(takes::index(&args[0])?).unwrap_or(0);
    let fill = match args.get(1) {
        None => ' ',
        Some(Value::Str(one)) => match (one.at(0), one.size()) {
            (Some(c), 1) => c,
            _ => {
                return Err(Stop::kind(
                    "The fill character must be exactly one character long",
                ));
            }
        },
        Some(other) => {
            return Err(Stop::kind(format!(
                "The fill character must be a unicode character, not {}",
                other.kind()
            )));
        }
    };
    let text = text(this)?;
    if width <= text.size() {
        return Ok(this.clone());
    }
    roomy(width.saturating_mul(fill.len_utf8()))?;
    let more = width - text.size();
    let before = left(more, width);
    let fill = |n: usize| std::iter::repeat_n(fill, n).collect::<String>();
    Ok(format!("{}{}{}", fill(before), text.as_str(), fill(more - before)).into())
}

fn apart(name: &str, this: &Value, args: Args, last: bool) -> Do<Value> {
    let by = takes::one(&format!("str.{name}"), args)?;
    let Some(by) = by.as_str() else {
        return Err(Stop::kind(format!("must be str, not {}", by.kind())));
    };
    if by.is_empty() {
        return Err(Stop::value("empty separator"));
    }
    let text = text(this)?.as_str();
    let (a, b, c) = if last {
        text.rpartition(by)
    } else {
        text.partition(by)
    };
    Ok(Value::tuple(vec![a.into(), b.into(), c.into()]))
}

fn joined(run: &mut Run<'_>, this: &Value, args: Args) -> Do<Value> {
    let all = takes::one("str.join", args)?;
    if !crate::work::goes(&all) {
        return Err(Stop::kind("can only join an iterable"));
    }
    let all = crate::lists::all_of(run, &all)?;
    let by = text(this)?.as_str();
    let mut size = by.len().saturating_mul(all.len().saturating_sub(1));
    for (n, one) in all.iter().enumerate() {
        let Some(one) = one.as_str() else {
            return Err(Stop::kind(format!(
                "sequence item {n}: expected str instance, {} found",
                one.kind()
            )));
        };
        size = size.saturating_add(one.len());
    }
    roomy(size)?;
    let mut out = String::with_capacity(size);
    for (n, one) in all.iter().enumerate() {
        if n > 0 {
            out += by;
        }
        out += one.as_str().unwrap_or("");
    }
    Ok(out.into())
}

fn replaced(this: &Value, args: Args) -> Do<Value> {
    let args = takes::clinic("replace", &["old", "new", "count"], 2, 2, 3, args)?;
    let none = Value::None;
    let (old, new) = (
        args[0].as_ref().unwrap_or(&none),
        args[1].as_ref().unwrap_or(&none),
    );
    let (old, new) = (part("replace", 1, old)?, part("replace", 2, new)?);
    let most = args[2].as_ref().map_or(Ok(-1), takes::index)?;
    let most = usize::try_from(most).unwrap_or(usize::MAX);
    let text = text(this)?.as_str();
    let many = if new.len() > old.len() {
        text.times(old).min(most)
    } else {
        0
    };
    roomy(many.saturating_mul(new.len()).saturating_add(text.len()))?;
    Ok(text.replace_some(old, new, most).into())
}

/// Some letters that are numbers, as a number of Unicode.
fn is_numeric(c: char) -> bool {
    c.is_numeric()
        || c.is_alnum() && !c.is_alpha()
        || "〇一二三四五六七八九十百千万亿兆零壹贰叁肆伍陆柒捌玖拾佰仟億萬參伍".contains(c)
}

macro_rules! plain {
    ($name:literal, $text:ident => $what:expr) => {
        ($name, |_, this, args| {
            takes::nothing(concat!("str.", $name), &args)?;
            let $text = text(this)?.as_str();
            Ok($what.into())
        })
    };
}

pub fn text_way(name: &str) -> Option<(&'static str, Way)> {
    Some(match name {
        "lower" => plain!("lower", text => text.low()),
        "upper" => plain!("upper", text => text.up()),
        "title" => plain!("title", text => text.title()),
        "capitalize" => plain!("capitalize", text => text.capitalize()),
        "casefold" => plain!("casefold", text => text.casefold()),
        "swapcase" => plain!("swapcase", text => text
            .chars()
            .map(|c| {
                let one = c.to_string();
                if c.is_upper() { one.low() } else if c.is_lower() { one.up() } else { one }
            })
            .collect::<String>()),
        "isdigit" => plain!("isdigit", text => text.is_digit()),
        "isdecimal" => plain!("isdecimal", text => text.is_decimal()),
        "isnumeric" => {
            plain!("isnumeric", text => !text.is_empty() && text.chars().all(is_numeric))
        }
        "isalpha" => plain!("isalpha", text => text.is_alpha()),
        "isalnum" => plain!("isalnum", text => text.is_alnum()),
        "isspace" => plain!("isspace", text => text.is_space()),
        "isupper" => plain!("isupper", text => text.is_upper()),
        "islower" => plain!("islower", text => text.is_lower()),
        "strip" => ("strip", |_, this, args| {
            bare("strip", this, args, true, true)
        }),
        "lstrip" => ("lstrip", |_, this, args| {
            bare("lstrip", this, args, true, false)
        }),
        "rstrip" => ("rstrip", |_, this, args| {
            bare("rstrip", this, args, false, true)
        }),
        "split" => ("split", |_, this, args| split("split", this, args, false)),
        "rsplit" => ("rsplit", |_, this, args| split("rsplit", this, args, true)),
        "splitlines" => ("splitlines", |_, this, args| {
            let args = takes::clinic("splitlines", &["keepends"], 0, 0, 1, args)?;
            let text = text(this)?.as_str();
            let lines = text.splitlines();
            if !args[0].as_ref().is_some_and(crate::work::truth) {
                return Ok(list(lines));
            }
            let starts = lines
                .iter()
                .map(|line| line.as_ptr() as usize - text.as_ptr() as usize);
            let mut starts: Vec<usize> = starts.collect();
            starts.push(text.len());
            Ok(list(
                starts.windows(2).map(|two| &text[two[0]..two[1]]).collect(),
            ))
        }),
        "join" => ("join", joined),
        "replace" => ("replace", |_, this, args| replaced(this, args)),
        "startswith" => ("startswith", |_, this, args| {
            edge("startswith", this, args, |text, one| text.starts_with(one))
        }),
        "endswith" => ("endswith", |_, this, args| {
            edge("endswith", this, args, |text, one| text.ends_with(one))
        }),
        "find" => ("find", |_, this, args| {
            Ok(number(found("find", this, args, false)?))
        }),
        "rfind" => ("rfind", |_, this, args| {
            Ok(number(found("rfind", this, args, true)?))
        }),
        "index" => ("index", |_, this, args| {
            let at = found("index", this, args, false)?;
            at.map(Value::from)
                .ok_or_else(|| Stop::value("substring not found"))
        }),
        "count" => ("count", |_, this, args| {
            let args = takes::some("count", args, 1, 3)?;
            let what = part("count", 1, &args[0])?;
            let some = cut(text(this)?, &args[1..])?;
            Ok(some.map_or(0, |(some, _)| some.times(what)).into())
        }),
        "zfill" => ("zfill", |_, this, args| {
            let wide = takes::index(&takes::one("str.zfill", args)?)?;
            let wide = usize::try_from(wide).unwrap_or(0);
            roomy(wide)?;
            Ok(text(this)?.as_str().zfill(wide).into())
        }),
        "ljust" => ("ljust", |_, this, args| wide("ljust", this, args, |_, _| 0)),
        "rjust" => ("rjust", |_, this, args| {
            wide("rjust", this, args, |more, _| more)
        }),
        "center" => ("center", |_, this, args| {
            wide("center", this, args, |more, width| {
                more / 2 + (more & width & 1)
            })
        }),
        "partition" => ("partition", |_, this, args| {
            apart("partition", this, args, false)
        }),
        "rpartition" => ("rpartition", |_, this, args| {
            apart("rpartition", this, args, true)
        }),
        "removeprefix" => ("removeprefix", |_, this, args| {
            let one = takes::one("str.removeprefix", args)?;
            Ok(text(this)?
                .as_str()
                .without_start(part("removeprefix", 0, &one)?)
                .into())
        }),
        "removesuffix" => ("removesuffix", |_, this, args| {
            let one = takes::one("str.removesuffix", args)?;
            Ok(text(this)?
                .as_str()
                .without_end(part("removesuffix", 0, &one)?)
                .into())
        }),
        _ => return None,
    })
}

/// `bytes`, as far as anybody needs them here.
pub fn bytes_way(name: &str) -> Option<(&'static str, Way)> {
    fn all(this: &Value) -> &[u8] {
        match this {
            Value::Bytes(all) => all,
            _ => &[],
        }
    }
    Some(match name {
        "count" => ("count", |_, this, args| {
            let one = takes::one("bytes.count", args)?;
            let Value::Bytes(one) = &one else {
                return Err(Stop::kind(format!(
                    "argument should be integer or bytes-like object, not '{}'",
                    one.kind()
                )));
            };
            roomy_for(all(this).len())?;
            let (all, mut at, mut n) = (all(this), 0, 0i64);
            while !one.is_empty() && at + one.len() <= all.len() {
                let fits = all[at..].starts_with(one);
                n += i64::from(fits);
                at += if fits { one.len() } else { 1 };
            }
            Ok(n.into())
        }),
        "lower" => ("lower", |_, this, args| {
            takes::nothing("bytes.lower", &args)?;
            Ok(Value::Bytes(Rc::new(all(this).to_ascii_lowercase())))
        }),
        "upper" => ("upper", |_, this, args| {
            takes::nothing("bytes.upper", &args)?;
            Ok(Value::Bytes(Rc::new(all(this).to_ascii_uppercase())))
        }),
        _ => return None,
    })
}
