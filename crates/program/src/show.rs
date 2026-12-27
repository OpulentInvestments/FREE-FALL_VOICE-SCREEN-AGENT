//! How a value is written: `repr` and `str`.

use crate::{
    compare::Deeper,
    dict::{Dict, Extra},
    kind::Kind,
    number,
    value::{Do, Native, Raised, Value, whole},
};
use std::fmt::Write;
use xenode_py::{Kind as _, Str};

/// `str(value)`
pub fn text(value: &Value) -> Do<String> {
    match value {
        Value::Str(text) => Ok(text.as_str().to_owned()),
        Value::Raised(one) => error(one),
        _ => repr(value),
    }
}

/// `str(error)`
pub fn error(one: &Raised) -> Do<String> {
    let _deeper = Deeper::new(" while getting the str of an object")?;
    match &one.args[..] {
        [] => Ok(String::new()),
        [only] if one.kind.is(Kind::KeyError) => repr(only),
        [only] => text(only),
        all => row(all, "(", ")", &mut vec![]),
    }
}

/// `repr(value)`
pub fn repr(value: &Value) -> Do<String> {
    let mut out = String::new();
    write(value, &mut out, &mut vec![])?;
    Ok(out)
}

fn row(all: &[Value], open: &str, close: &str, within: &mut Vec<usize>) -> Do<String> {
    let mut out = String::from(open);
    list(all, &mut out, within)?;
    if open == "(" && all.len() == 1 {
        out.push(',');
    }
    Ok(out + close)
}

fn list(all: &[Value], out: &mut String, within: &mut Vec<usize>) -> Do<()> {
    for (n, one) in all.iter().enumerate() {
        if n > 0 {
            out.push_str(", ");
        }
        write(one, out, within)?;
    }
    Ok(())
}

fn pairs(dict: &[(Value, Value)], out: &mut String, within: &mut Vec<usize>) -> Do<()> {
    out.push('{');
    for (n, (key, value)) in dict.iter().enumerate() {
        if n > 0 {
            out.push_str(", ");
        }
        write(key, out, within)?;
        out.push_str(": ");
        write(value, out, within)?;
    }
    out.push('}');
    Ok(())
}

/// A number of a complex one: without the `.0` that a number alone has.
fn part(x: f64) -> String {
    let shown = xenode_py::number::repr(x);
    match shown.strip_suffix(".0") {
        Some(short) => short.to_owned(),
        None => shown,
    }
}

pub fn complex((re, im): (f64, f64)) -> String {
    if re == 0.0 && re.is_sign_positive() {
        return format!("{}j", part(im));
    }
    let sign = if im.is_sign_negative() && !im.is_nan() {
        ""
    } else {
        "+"
    };
    format!("({}{sign}{}j)", part(re), part(im))
}

/// `repr(bytes)`
pub fn bytes(all: &[u8]) -> String {
    let quote = if all.contains(&b'\'') && !all.contains(&b'"') {
        '"'
    } else {
        '\''
    };
    let mut out = format!("b{quote}");
    for b in all {
        match b {
            b'\t' => out += "\\t",
            b'\n' => out += "\\n",
            b'\r' => out += "\\r",
            b'\\' => out += "\\\\",
            _ if *b as char == quote => {
                out.push('\\');
                out.push(quote);
            }
            b' '..=b'~' => out.push(*b as char),
            _ => out += &format!("\\x{b:02x}"),
        }
    }
    out.push(quote);
    out
}

/// `repr(text)`
pub fn quoted(text: &str) -> String {
    if text
        .bytes()
        .all(|b| (b' '..=b'~').contains(&b) && b != b'\'' && b != b'\\')
    {
        return format!("'{text}'");
    }
    text.repr()
}

fn place(value: &Value) -> String {
    format!("0x{:016X}", value.address())
}

/// `Counter` shows what there is most of first.
fn counted(dict: &Dict) -> Vec<(Value, Value)> {
    let mut all = dict.pairs();
    let mut wrong = false;
    all.sort_by(|a, b| {
        let less = |a: &Value, b: &Value| crate::compare::less(a, b);
        match (less(&b.1, &a.1), less(&a.1, &b.1)) {
            (Ok(true), _) => std::cmp::Ordering::Less,
            (_, Ok(true)) => std::cmp::Ordering::Greater,
            (Ok(_), Ok(_)) => std::cmp::Ordering::Equal,
            _ => {
                wrong = true;
                std::cmp::Ordering::Equal
            }
        }
    });
    if wrong { dict.pairs() } else { all }
}

fn write(value: &Value, out: &mut String, within: &mut Vec<usize>) -> Do<()> {
    let _deeper = Deeper::new(" while getting the repr of an object")?;
    let inside = matches!(
        value,
        Value::List(_) | Value::Dict(_) | Value::Deque(_) | Value::Set(_)
    );
    if inside {
        if within.contains(&value.address()) {
            out.push_str(match value {
                Value::List(_) => "[...]",
                Value::Deque(_) => "[...]",
                Value::Dict(one) => match one.kind() {
                    Kind::OrderedDict => "...",
                    Kind::Counter => "...",
                    _ => "{...}",
                },
                _ => "set(...)",
            });
            return Ok(());
        }
        within.push(value.address());
    }
    let done = write_new(value, out, within);
    if inside {
        within.pop();
    }
    done
}

fn write_new(value: &Value, out: &mut String, within: &mut Vec<usize>) -> Do<()> {
    match value {
        Value::Unset | Value::None => out.push_str("None"),
        Value::Ellipsis => out.push_str("Ellipsis"),
        Value::Bool(b) => out.push_str(if *b { "True" } else { "False" }),
        Value::Int(n) => _ = write!(out, "{n}"),
        Value::Big(n) => out.push_str(&number::written(n)?),
        Value::Float(x) => out.push_str(&xenode_py::number::repr(*x)),
        Value::Complex(one) => out.push_str(&complex(**one)),
        Value::Str(text) => out.push_str(&quoted(text.as_str())),
        Value::Bytes(all) => out.push_str(&bytes(all)),
        Value::Tuple(all) => out.push_str(&row(all, "(", ")", within)?),
        Value::List(all) => {
            let all = all.0.borrow().clone();
            out.push_str(&row(&all, "[", "]", within)?);
        }
        Value::Dict(one) => write_dict(one, out, within)?,
        Value::Set(one) => {
            let all = one.all();
            match (one.fixed, all.is_empty()) {
                (true, true) => out.push_str("frozenset()"),
                (false, true) => out.push_str("set()"),
                (true, _) => out.push_str(&row(&all, "frozenset({", "})", within)?),
                (false, _) => out.push_str(&row(&all, "{", "}", within)?),
            }
        }
        Value::Deque(one) => {
            let all: Vec<Value> = one.all.borrow().iter().cloned().collect();
            out.push_str(&row(&all, "deque([", "]", within)?);
            if let Some(most) = one.most {
                _ = write!(out, ", maxlen={most}");
            }
            out.push(')');
        }
        Value::Range(one) => {
            let (start, stop) = (whole(one.start), whole(one.stop));
            _ = write!(out, "range({start:?}, {stop:?}");
            if one.step != 1 {
                _ = write!(out, ", {:?}", whole(one.step));
            }
            out.push(')');
        }
        Value::Slice(all) => out.push_str(&row(&all[..], "slice(", ")", within)?),
        Value::View(one) => {
            let all = match one.what {
                Kind::Keys => one.dict.keys(),
                Kind::Values => one.dict.pairs().into_iter().map(|one| one.1).collect(),
                _ => {
                    let pairs = one.dict.pairs().into_iter();
                    pairs.map(|(k, v)| Value::tuple(vec![k, v])).collect()
                }
            };
            let open = format!("{}([", one.sort().name());
            out.push_str(&row(&all, &open, "])", within)?);
        }
        Value::Stream(one) if one.kind == Kind::Generator => {
            _ = write!(out, "<generator object {} at {}>", one.name(), place(value));
        }
        Value::Stream(one) => {
            _ = write!(out, "<{} object at {}>", one.kind.name(), place(value));
        }
        Value::Function(one) => {
            _ = write!(out, "<function {} at {}>", one.name(), place(value));
        }
        Value::Native(one) => write_native(one, value, out, within)?,
        Value::Attribute(kind, name) => {
            let what = if *kind == Kind::Complex {
                "member"
            } else {
                "attribute"
            };
            _ = write!(
                out,
                "<{what} '{}' of '{}' objects>",
                name.name(),
                kind.name()
            );
        }
        Value::Kind(one) => _ = write!(out, "<class '{}'>", one.path()),
        Value::Union(all) => {
            let names: Vec<&str> = all
                .iter()
                .map(|one| match one {
                    Kind::NoneType => "None",
                    one => one.path(),
                })
                .collect();
            out.push_str(&names.join(" | "));
        }
        Value::Raised(one) => {
            out.push_str(one.kind.short());
            out.push('(');
            list(&one.args, out, within)?;
            out.push(')');
        }
        Value::Space(one) => {
            out.push_str("namespace(");
            let all = one.0.borrow().clone();
            for (n, (name, value)) in all.iter().enumerate() {
                out.push_str(if n > 0 { ", " } else { "" });
                _ = write!(out, "{name}=");
                write(value, out, within)?;
            }
            out.push(')');
        }
        Value::Found(one) => out.push_str(&crate::patterns::shown(one)),
        Value::Flag(2) => out.push_str("re.IGNORECASE"),
        Value::Flag(0) => out.push_str("re.NOFLAG"),
        Value::Flag(n) => _ = write!(out, "re.RegexFlag({n})"),
        Value::Thing(one) => out.push_str(&one.0.shown()),
    }
    Ok(())
}

fn write_dict(one: &Dict, out: &mut String, within: &mut Vec<usize>) -> Do<()> {
    let all = match &one.extra {
        Extra::None => return pairs(&one.pairs(), out, within),
        Extra::Default(make) => {
            out.push_str("defaultdict(");
            write(make, out, within)?;
            out.push_str(", ");
            pairs(&one.pairs(), out, within)?;
            out.push(')');
            return Ok(());
        }
        Extra::Counter => counted(one),
        Extra::Ordered => one.pairs(),
    };
    out.push_str(one.kind().short());
    out.push('(');
    if !all.is_empty() {
        pairs(&all, out, within)?;
    }
    out.push(')');
    Ok(())
}

fn write_native(one: &Native, value: &Value, out: &mut String, within: &mut Vec<usize>) -> Do<()> {
    let at = place(value);
    match one {
        Native::Given {
            name,
            kind: Kind::Method,
            ..
        } => {
            let owner = name.split_once('.').map_or("", |one| one.0);
            let module = if owner == "Random" {
                "random"
            } else {
                "ffdrive.reflex"
            };
            _ = write!(
                out,
                "<bound method {name} of <{module}.{owner} object at {at}>>"
            );
        }
        Native::Given {
            name,
            kind: Kind::Builtin,
            ..
        } => match name.split_once('.') {
            Some((owner, name)) => {
                _ = write!(out, "<built-in method {name} of {owner} object at {at}>");
            }
            None => _ = write!(out, "<built-in function {name}>"),
        },
        Native::Given { name, .. } => _ = write!(out, "<function {name} at {at}>"),
        Native::Plain {
            name,
            kind: Kind::Builtin,
            ..
        } => _ = write!(out, "<built-in function {name}>"),
        Native::Plain { name, .. } => _ = write!(out, "<function {name} at {at}>"),
        Native::Bound { name, this, .. } => {
            if one.sort() == Kind::Method {
                _ = write!(out, "<bound method Counter.{name} of ");
                write(this, out, within)?;
                out.push('>');
            } else {
                let at = place(this);
                _ = write!(
                    out,
                    "<built-in method {name} of {} object at {at}>",
                    this.kind()
                );
            }
        }
        Native::Loose { name, of, .. } => {
            _ = write!(out, "<method '{name}' of '{}' objects>", of.name());
        }
    }
    Ok(())
}

/// `ascii(text)`: like `repr`, and only signs of ASCII.
pub fn ascii(value: &Value) -> Do<String> {
    let mut out = String::new();
    for c in repr(value)?.chars() {
        match c as u32 {
            _ if c.is_ascii() => out.push(c),
            n if n < 0x100 => _ = write!(out, "\\x{n:02x}"),
            n if n < 0x10000 => _ = write!(out, "\\u{n:04x}"),
            n => _ = write!(out, "\\U{n:08x}"),
        }
    }
    Ok(out)
}

/// Whether Python would write this character as it is.
pub fn is_plain(c: char) -> bool {
    c.is_printable()
}
