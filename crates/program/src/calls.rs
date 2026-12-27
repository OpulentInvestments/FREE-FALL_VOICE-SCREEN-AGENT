//! What a function is given and what it takes, and how Python says that the two do not fit.

use crate::{
    dict::Dict,
    value::{Do, Stop, Value},
};
use std::rc::Rc;

/// What a function is given: `click(x, y, button="right")`.
#[derive(Clone, Default, Debug)]
pub struct Args {
    pub plain: Vec<Value>,
    pub named: Vec<(Rc<str>, Value)>,
}

impl Args {
    pub fn of(plain: Vec<Value>) -> Args {
        Args {
            plain,
            named: vec![],
        }
    }
}

/// What a function takes, in the order in which its variables lie: the plain ones, those that need their name, `*all`, `**named`.
#[derive(Clone, Default, Debug)]
pub struct Params {
    pub names: Vec<Rc<str>>,
    /// So many of the plain ones have no name for whoever calls.
    pub nameless: usize,
    /// So many are plain. What comes behind them needs its name.
    pub plain: usize,
    pub all: Option<Rc<str>>,
    pub more: Option<Rc<str>>,
}

/// What is taken when something was not given: for the last plain ones, and for those that need their name.
#[derive(Clone, Default, Debug)]
pub struct Defaults {
    pub plain: Vec<Value>,
    pub named: Vec<Option<Value>>,
}

fn s(n: usize) -> &'static str {
    if n == 1 { "" } else { "s" }
}

impl Params {
    /// How many variables it needs.
    pub fn size(&self) -> usize {
        self.names.len() + usize::from(self.all.is_some()) + usize::from(self.more.is_some())
    }

    /// The value of each variable. `name`: as errors tell it.
    pub fn bind(&self, name: &str, defaults: &Defaults, args: Args) -> Do<Vec<Value>> {
        let given = args.plain.len();
        let mut slots = vec![Value::Unset; self.names.len()];
        let mut plain = args.plain.into_iter();
        for (slot, value) in slots[..self.plain].iter_mut().zip(plain.by_ref()) {
            *slot = value;
        }
        let rest: Vec<Value> = plain.collect();
        let more = Dict::default();
        let names: Vec<Rc<str>> = args.named.iter().map(|one| one.0.clone()).collect();
        for (key, value) in args.named {
            let known = self.names[self.nameless..].iter().position(|n| *n == key);
            match known.map(|n| n + self.nameless) {
                Some(n) if matches!(slots[n], Value::Unset) => slots[n] = value,
                Some(_) => {
                    return Err(Stop::kind(format!(
                        "{name}() got multiple values for argument '{key}'"
                    )));
                }
                None if self.more.is_some() => more.put((&*key).into(), value)?,
                None => return Err(self.unknown(name, &key, &names)),
            }
        }
        if !rest.is_empty() && self.all.is_none() {
            return Err(self.too_many(name, defaults, given, &slots));
        }
        let least = self.plain - defaults.plain.len();
        self.missing(name, "positional", &slots[..least], 0)?;
        for (slot, value) in slots[least..self.plain].iter_mut().zip(&defaults.plain) {
            if matches!(slot, Value::Unset) {
                *slot = value.clone();
            }
        }
        for (slot, value) in slots[self.plain..].iter_mut().zip(&defaults.named) {
            if let (Value::Unset, Some(value)) = (&slot, value) {
                *slot = value.clone();
            }
        }
        self.missing(name, "keyword-only", &slots[self.plain..], self.plain)?;
        if self.all.is_some() {
            slots.push(Value::tuple(rest));
        }
        if self.more.is_some() {
            slots.push(Value::Dict(Rc::new(more)));
        }
        Ok(slots)
    }

    fn unknown(&self, name: &str, key: &str, named: &[Rc<str>]) -> Stop {
        let nameless: Vec<&str> = self.names[..self.nameless]
            .iter()
            .filter(|n| named.contains(n))
            .map(|n| &**n)
            .collect();
        if !nameless.is_empty() {
            return Stop::kind(format!(
                "{name}() got some positional-only arguments passed as keyword arguments: '{}'",
                nameless.join(", ")
            ));
        }
        unexpected(name, key, &self.names[self.nameless..])
    }

    fn too_many(&self, name: &str, defaults: &Defaults, given: usize, slots: &[Value]) -> Stop {
        let named = slots[self.plain..]
            .iter()
            .filter(|one| !matches!(one, Value::Unset))
            .count();
        let takes = match defaults.plain.len() {
            0 => format!("{} positional argument{}", self.plain, s(self.plain)),
            n => format!(
                "from {} to {} positional arguments",
                self.plain - n,
                self.plain
            ),
        };
        let more = if named > 0 {
            format!(
                " positional argument{} (and {named} keyword-only argument{})",
                s(given),
                s(named)
            )
        } else {
            String::new()
        };
        let were = if given == 1 && named == 0 {
            "was"
        } else {
            "were"
        };
        Stop::kind(format!(
            "{name}() takes {takes} but {given}{more} {were} given"
        ))
    }

    fn missing(&self, name: &str, kind: &str, slots: &[Value], from: usize) -> Do<()> {
        let missing: Vec<String> = slots
            .iter()
            .zip(&self.names[from..])
            .filter(|one| matches!(one.0, Value::Unset))
            .map(|one| crate::show::quoted(one.1))
            .collect();
        let all = match &missing[..] {
            [] => return Ok(()),
            [one] => one.clone(),
            [a, b] => format!("{a} and {b}"),
            [first @ .., last] => format!("{}, and {last}", first.join(", ")),
        };
        Err(Stop::kind(format!(
            "{name}() missing {} required {kind} argument{}: {all}",
            missing.len(),
            s(missing.len())
        )))
    }
}

/// A name that this function does not know. Something close to it may have been meant.
pub fn unexpected<T: AsRef<str>>(name: &str, key: &str, known: &[T]) -> Stop {
    let meant = match close_to(key, known) {
        Some(one) => format!(". Did you mean '{one}'?"),
        None => String::new(),
    };
    Stop::kind(format!(
        "{name}() got an unexpected keyword argument '{key}'{meant}"
    ))
}

const MOVE: usize = 2;

/// The one of these names that somebody may have meant. None: nothing is close enough.
pub fn close_to<'a, T: AsRef<str>>(name: &str, all: &'a [T]) -> Option<&'a str> {
    let (mut found, mut best) = (None, usize::MAX);
    for one in all.iter().map(AsRef::as_ref) {
        if one == name {
            continue;
        }
        let most = ((name.len() + one.len() + 3) * MOVE / 6).min(best - 1);
        let far = distance(name.as_bytes(), one.as_bytes(), most);
        if far <= most && far < best {
            (found, best) = (Some(one), far);
        }
    }
    found
}

/// How many steps lead from one name to the other. Another case costs half a step. More than `most` is not counted exactly.
fn distance<'a>(mut a: &'a [u8], mut b: &'a [u8], most: usize) -> usize {
    while let ([x, one @ ..], [y, other @ ..]) = (a, b)
        && x == y
    {
        (a, b) = (one, other);
    }
    while let ([one @ .., x], [other @ .., y]) = (a, b)
        && x == y
    {
        (a, b) = (one, other);
    }
    if a.is_empty() || b.is_empty() {
        return (a.len() + b.len()) * MOVE;
    }
    if a.len() > 40 || b.len() > 40 {
        return most + 1;
    }
    if b.len() < a.len() {
        (a, b) = (b, a);
    }
    if (b.len() - a.len()) * MOVE > most {
        return most + 1;
    }
    let mut row: Vec<usize> = (1..=a.len()).map(|n| n * MOVE).collect();
    let mut result = 0;
    for (n, y) in b.iter().enumerate() {
        let mut far = n * MOVE;
        result = far;
        let mut least = usize::MAX;
        for (x, cell) in a.iter().zip(&mut row) {
            let cost = if x == y {
                0
            } else if x.eq_ignore_ascii_case(y) {
                1
            } else {
                MOVE
            };
            let other = far + cost;
            far = *cell;
            result = other.min(result.min(far) + MOVE);
            *cell = result;
            least = least.min(result);
        }
        if least > most {
            return most + 1;
        }
    }
    result
}

/// What a sense or a hand takes, written as in Python:
///
/// ```
/// use xenode_program::{Args, Takes, Value};
/// let takes = Takes::new("Reflex.wait", "self, seconds=0.05");
/// let all = takes.bind(Args::default()).unwrap();
/// assert_eq!(all[0].as_float(), Some(0.05));
/// ```
///
/// `self` is what the function belongs to. It is not given by the program and does not come out, but Python counts it when it complains:
/// `Reflex.wait() takes from 1 to 2 positional arguments but 3 were given`.
pub struct Takes {
    name: Box<str>,
    params: Params,
    defaults: Defaults,
    own: bool,
}

impl Takes {
    /// `says`: `self, *where, hold=0.0, button='left', times=1`. A value is a number, a text, None, True or False.
    pub fn new(name: &str, says: &str) -> Takes {
        let mut takes = Takes {
            name: name.into(),
            params: Params::default(),
            defaults: Defaults::default(),
            own: false,
        };
        let (params, defaults) = (&mut takes.params, &mut takes.defaults);
        let mut named = false;
        for part in parts(says) {
            let (name, value) = match part.split_once('=') {
                Some((name, value)) => (name.trim(), Some(literal(value.trim()))),
                None => (part, None),
            };
            if let Some(name) = name.strip_prefix("**") {
                params.more = Some(name.into());
            } else if let Some(name) = name.strip_prefix('*') {
                named = true;
                params.all = (!name.is_empty()).then(|| name.into());
            } else if name == "/" {
                params.nameless = params.names.len();
            } else {
                takes.own |= name == "self";
                params.names.push(name.into());
                if named {
                    defaults.named.push(value);
                } else {
                    params.plain += 1;
                    defaults.plain.extend(value);
                }
            }
        }
        takes
    }

    /// The values in the order in which they are written, then all of `*where` as a tuple, then all of `**more` as a dict.
    pub fn bind(&self, mut args: Args) -> Do<Vec<Value>> {
        if self.own {
            args.plain.insert(0, Value::None);
        }
        let mut all = self.params.bind(&self.name, &self.defaults, args)?;
        if self.own {
            all.remove(0);
        }
        Ok(all)
    }
}

/// The parts between commas that do not stand in a text.
fn parts(says: &str) -> Vec<&str> {
    let (mut out, mut from, mut quote) = (vec![], 0, None);
    for (at, c) in says.char_indices() {
        match (quote, c) {
            (None, '\'' | '"') => quote = Some(c),
            (Some(open), _) if open == c => quote = None,
            (None, ',') => {
                out.push(says[from..at].trim());
                from = at + 1;
            }
            _ => {}
        }
    }
    out.push(says[from..].trim());
    out.retain(|one| !one.is_empty());
    out
}

fn literal(text: &str) -> Value {
    match text {
        "None" => return Value::None,
        "True" => return Value::Bool(true),
        "False" => return Value::Bool(false),
        "\"\\n\"" | "'\\n'" => return "\n".into(),
        _ => {}
    }
    if let Some(text) = text.strip_prefix(['\'', '"']) {
        return text[..text.len() - 1].into();
    }
    match (text.parse::<i64>(), text.parse::<f64>()) {
        (Ok(n), _) => n.into(),
        (_, Ok(x)) => x.into(),
        _ => Value::None,
    }
}
