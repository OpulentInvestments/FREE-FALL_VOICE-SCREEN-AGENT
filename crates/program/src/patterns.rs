//! The module `re`, on top of `xenode_py::re`.

use crate::{
    calls::{Args, Takes},
    kind::Kind,
    machine::Run,
    number::small,
    pattern::{self, New},
    show,
    streams::{State, Stream},
    takes,
    value::{Do, Found, Stop, Text, Value, Way},
    work::roomy,
};
use std::{collections::HashMap, rc::Rc};
use xenode_py::re::{Re, Where};

/// Patterns that were read already.
#[derive(Default)]
pub struct Patterns(HashMap<(String, String), Rc<Kept>>);

struct Kept {
    re: Re,
    names: Rc<Vec<(String, usize)>>,
}

const MOST: usize = 512;

fn read(run: &mut Run<'_>, pattern: &Value, flags: &Value) -> Do<Rc<Kept>> {
    let said = match pattern {
        Value::Str(text) => text.as_str().to_owned(),
        Value::Bytes(_) => {
            return Err(Stop::kind(
                "cannot use a bytes pattern on a string-like object",
            ));
        }
        other => {
            crate::compare::hash(other)?;
            return Err(Stop::kind(
                "first argument must be string or compiled pattern",
            ));
        }
    };
    let Some(bits) = small(flags) else {
        return Err(Stop::kind(format!(
            "unsupported operand type(s) for &: '{}' and 'int'",
            flags.kind()
        )));
    };
    let mut on = String::new();
    for (bit, letter) in [(2, 'i'), (8, 'm'), (16, 's'), (64, 'x'), (256, 'a')] {
        if bits & bit != 0 {
            on.push(letter);
        }
    }
    let key = (said, on);
    if let Some(kept) = run.patterns.0.get(&key) {
        return Ok(kept.clone());
    }
    pattern::check(&key.0, bits & 64 != 0)?;
    let re = Re::read(&key.0, &key.1).map_err(|why| Stop::new(Kind::PatternError, why))?;
    let kept = Rc::new(Kept {
        names: Rc::new(re.names().to_vec()),
        re,
    });
    if run.patterns.0.len() >= MOST {
        run.patterns.0.clear();
    }
    run.patterns.0.insert(key, kept.clone());
    Ok(kept)
}

fn text_of(value: &Value) -> Do<&Rc<Text>> {
    match value {
        Value::Str(text) => Ok(text),
        Value::Bytes(_) => Err(Stop::kind(
            "cannot use a string pattern on a bytes-like object",
        )),
        _ => Err(Stop::kind(format!(
            "expected string or bytes-like object, got '{}'",
            value.kind()
        ))),
    }
}

type Spans = Vec<Option<(usize, usize)>>;

fn find(run: &mut Run<'_>, kept: &Kept, text: &str, from: usize, at: Where) -> Do<Option<Spans>> {
    let mut stop = None;
    let mut ask = || match run.alive() {
        Ok(()) => true,
        Err(why) => {
            stop = Some(why);
            false
        }
    };
    let found = kept.re.find(text, from, at, &mut ask);
    let Ok(found) = found else {
        return Err(stop.unwrap_or_else(|| Stop::halt("")));
    };
    let found = found.map(|caps| (0..caps.len()).map(|n| caps.span(n)).collect());
    run.step()?;
    Ok(found)
}

/// All places where it fits, or the first so many.
fn all(run: &mut Run<'_>, kept: &Kept, text: &str, most: usize) -> Do<Vec<Spans>> {
    let (mut out, mut from, mut moved) = (vec![], 0, false);
    while out.len() < most {
        let Some(spans) = find(run, kept, text, from, Where::From(moved))? else {
            break;
        };
        let (a, b) = spans[0].unwrap_or_default();
        (from, moved) = (b, a == b);
        out.push(spans);
    }
    Ok(out)
}

fn found(kept: &Kept, text: &Rc<Text>, spans: Spans) -> Value {
    Value::Found(Rc::new(Found {
        text: text.clone(),
        spans,
        names: kept.names.clone(),
    }))
}

fn first(run: &mut Run<'_>, name: &str, args: Args, at: Where) -> Do<Value> {
    let args = Takes::new(name, "pattern, string, flags=0").bind(args)?;
    let kept = read(run, &args[0], &args[2])?;
    let text = text_of(&args[1])?;
    let spans = find(run, &kept, text.as_str(), 0, at)?;
    Ok(spans.map_or(Value::None, |spans| found(&kept, text, spans)))
}

fn cut(text: &str, span: Option<(usize, usize)>) -> &str {
    span.map_or("", |(a, b)| &text[a..b])
}

fn find_all(run: &mut Run<'_>, args: Args) -> Do<Value> {
    let args = Takes::new("findall", "pattern, string, flags=0").bind(args)?;
    let kept = read(run, &args[0], &args[2])?;
    let text = text_of(&args[1])?.as_str();
    let all = all(run, &kept, text, usize::MAX)?.into_iter();
    Ok(Value::list(match kept.re.groups() {
        0 => all.map(|one| cut(text, one[0]).into()).collect(),
        1 => all.map(|one| cut(text, one[1]).into()).collect(),
        _ => all
            .map(|one| Value::tuple(one[1..].iter().map(|one| cut(text, *one).into()).collect()))
            .collect(),
    }))
}

/// `maxsplit` and `flags`, or `count` and `flags`: they may come with their names or without.
fn wishes(name: &str, names: [&str; 2], plain: usize, args: &mut Args) -> Do<(Value, Value)> {
    let mut all = [Value::Int(0), Value::Int(0)];
    let given = args.plain.len();
    if given > plain + 2 {
        return Err(Stop::kind(format!(
            "{name}() takes from {plain} to {} positional arguments but {given} were given",
            plain + 2
        )));
    }
    let more = args.plain.split_off(plain.min(given));
    let many = more.len();
    for (to, value) in all.iter_mut().zip(more) {
        *to = value;
    }
    for (n, name_of) in names.iter().enumerate() {
        if let Some(at) = args.named.iter().position(|one| *one.0 == **name_of) {
            if n < many {
                return Err(Stop::kind(format!(
                    "{name}() got multiple values for argument '{name_of}'"
                )));
            }
            all[n] = args.named.remove(at).1;
        }
    }
    let [a, b] = all;
    Ok((a, b))
}

fn split(run: &mut Run<'_>, mut args: Args) -> Do<Value> {
    let (most, flags) = wishes("split", ["maxsplit", "flags"], 2, &mut args)?;
    let args = Takes::new("split", "pattern, string, *args, maxsplit=0, flags=0").bind(args)?;
    let kept = read(run, &args[0], &flags)?;
    let text = text_of(&args[1])?.as_str();
    let most = match takes::index(&most)? {
        0 => usize::MAX,
        n => usize::try_from(n).unwrap_or(0),
    };
    let (mut out, mut last) = (vec![], 0);
    for one in all(run, &kept, text, most)? {
        let (a, b) = one[0].unwrap_or_default();
        out.push(text[last..a].into());
        out.extend(
            one[1..]
                .iter()
                .map(|one| Value::from(one.map(|(a, b)| &text[a..b]))),
        );
        last = b;
    }
    out.push(text[last..].into());
    Ok(Value::list(out))
}

fn replace(run: &mut Run<'_>, mut args: Args) -> Do<Value> {
    let (count, flags) = wishes("sub", ["count", "flags"], 3, &mut args)?;
    let args = Takes::new("sub", "pattern, repl, string, *args, count=0, flags=0").bind(args)?;
    let kept = read(run, &args[0], &flags)?;
    let new = match &args[1] {
        Value::Str(new) => Some(pattern::template(
            new.as_str(),
            kept.re.groups(),
            &kept.names,
        )?),
        what if run.callable(what) => None,
        other => {
            crate::compare::hash(other)?;
            return Err(Stop::kind(format!(
                "decoding to str: need a bytes-like object, {} found",
                other.kind()
            )));
        }
    };
    let whole = text_of(&args[2])?;
    let text = whole.as_str();
    let most = match takes::index(&count)? {
        0 => usize::MAX,
        n => usize::try_from(n).unwrap_or(0),
    };
    let (mut out, mut last) = (String::new(), 0);
    for (n, one) in all(run, &kept, text, most)?.into_iter().enumerate() {
        let (a, b) = one[0].unwrap_or_default();
        out += &text[last..a];
        last = b;
        match &new {
            Some(new) => {
                for part in new {
                    match part {
                        New::Text(text) => out += text,
                        New::Group(n) => out += cut(text, one[*n]),
                    }
                }
            }
            None => match run.ask(&args[1], vec![found(&kept, whole, one)])? {
                Value::Str(new) => out += new.as_str(),
                Value::None => {}
                other => {
                    return Err(Stop::kind(format!(
                        "sequence item {}: expected str instance, {} found",
                        n * 2 + usize::from(a > 0),
                        other.kind()
                    )));
                }
            },
        }
        run.step()?;
        roomy(out.len())?;
    }
    Ok((out + &text[last..]).into())
}

/// The functions of the module.
pub fn function(name: &str) -> Option<Value> {
    let what: (&'static str, fn(&mut Run<'_>, Args) -> Do<Value>) = match name {
        "I" | "IGNORECASE" => return Some(Value::Flag(2)),
        "search" => ("search", |run, args| {
            first(run, "search", args, Where::From(false))
        }),
        "match" => ("match", |run, args| first(run, "match", args, Where::Here)),
        "fullmatch" => ("fullmatch", |run, args| {
            first(run, "fullmatch", args, Where::Whole)
        }),
        "findall" => ("findall", find_all),
        "finditer" => ("finditer", |run, args| {
            let args = Takes::new("finditer", "pattern, string, flags=0").bind(args)?;
            let kept = read(run, &args[0], &args[2])?;
            let text = text_of(&args[1])?;
            let all = all(run, &kept, text.as_str(), usize::MAX)?.into_iter();
            let all: Vec<Value> = all.map(|one| found(&kept, text, one)).collect();
            Ok(Stream::value(Kind::CallIter, State::Ready(all.into_iter())))
        }),
        "split" => ("split", split),
        "sub" => ("sub", replace),
        "escape" => ("escape", |_, args| {
            let args = Takes::new("escape", "pattern").bind(args)?;
            match &args[0] {
                Value::Str(text) => Ok(xenode_py::re::escape(text.as_str()).into()),
                other => Err(Stop::kind(format!(
                    "decoding to str: need a bytes-like object, {} found",
                    other.kind()
                ))),
            }
        }),
        _ => return None,
    };
    Some(crate::plain::native(what.0, Kind::Function, what.1))
}

// ---- what was found

fn this(value: &Value) -> Do<&Rc<Found>> {
    match value {
        Value::Found(one) => Ok(one),
        _ => Err(Stop::kind("this is no match")),
    }
}

fn number(found: &Found, group: &Value) -> Do<usize> {
    let n = match group {
        Value::Str(name) => found
            .names
            .iter()
            .find(|one| one.0 == name.as_str())
            .map(|one| one.1),
        group => small(group).and_then(|n| usize::try_from(n).ok()),
    };
    n.filter(|n| *n < found.spans.len())
        .ok_or_else(|| Stop::new(Kind::IndexError, "no such group"))
}

/// `match[group]`
pub fn group(found: &Rc<Found>, group: &Value) -> Do<Value> {
    let span = found.spans[number(found, group)?];
    Ok(span.map(|(a, b)| &found.text.as_str()[a..b]).into())
}

/// Where a group begins and ends, in characters.
fn span(name: &str, value: &Value, args: Args) -> Do<(i64, i64)> {
    let args = takes::some(name, args, 0, 1)?;
    let found = this(value)?;
    let n = args.first().map_or(Ok(0), |group| number(found, group))?;
    Ok(found.spans[n].map_or((-1, -1), |(a, b)| {
        (found.text.number(a) as i64, found.text.number(b) as i64)
    }))
}

pub fn match_way(name: &str) -> Option<(&'static str, Way)> {
    Some(match name {
        "group" => ("group", |_, value, args| {
            takes::no_names("re.Match.group", &args)?;
            let found = this(value)?;
            match &args.plain[..] {
                [] => group(found, &Value::Int(0)),
                [one] => group(found, one),
                all => Ok(Value::tuple(
                    all.iter().map(|one| group(found, one)).collect::<Do<_>>()?,
                )),
            }
        }),
        "groups" => ("groups", |_, value, args| {
            let args = takes::clinic("groups", &["default"], 0, 0, 1, args)?;
            let other = args[0].clone().unwrap_or(Value::None);
            let found = this(value)?;
            let text = found.text.as_str();
            let one = |span: &Option<(usize, usize)>| match span {
                Some((a, b)) => text[*a..*b].into(),
                None => other.clone(),
            };
            Ok(Value::tuple(found.spans[1..].iter().map(one).collect()))
        }),
        "start" => ("start", |_, value, args| {
            Ok(span("start", value, args)?.0.into())
        }),
        "end" => ("end", |_, value, args| {
            Ok(span("end", value, args)?.1.into())
        }),
        "span" => ("span", |_, value, args| {
            let (a, b) = span("span", value, args)?;
            Ok(Value::tuple(vec![a.into(), b.into()]))
        }),
        _ => return None,
    })
}

/// How a match is shown: only the first letters of it.
pub fn shown(found: &Found) -> String {
    let (a, b) = found.spans[0].unwrap_or_default();
    let what: String = show::quoted(&found.text.as_str()[a..b])
        .chars()
        .take(50)
        .collect();
    let (from, to) = (found.text.number(a), found.text.number(b));
    format!("<re.Match object; span=({from}, {to}), match={what}>")
}
