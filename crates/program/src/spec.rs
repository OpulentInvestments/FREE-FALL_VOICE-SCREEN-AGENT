//! How a value is written when somebody has a wish: `f"{x:>8.2f}"`, `"%05d" % n`.

use crate::{
    kind::Kind,
    lists, number,
    number::{big, float},
    show,
    value::{Do, Stop, Value},
    work::roomy,
};
use num_bigint::BigInt;
use num_traits::{Signed, ToPrimitive};
use std::fmt::Write;

/// So many digits behind the point can be different from 0.
const DIGITS: usize = 1100;

#[derive(Clone, Debug)]
struct Wish {
    fill: char,
    /// `<`, `>`, `^`, `=`
    align: char,
    /// `+`, `-` or a space
    sign: Option<char>,
    no_minus_zero: bool,
    other: bool,
    width: usize,
    group: Option<char>,
    precision: Option<usize>,
    how: Option<char>,
}

fn unknown(how: char, kind: &str) -> Stop {
    Stop::value(if (' '..='~').contains(&how) {
        format!("Unknown format code '{how}' for object of type '{kind}'")
    } else {
        format!(
            "Unknown format code '\\x{:x}' for object of type '{kind}'",
            how as u32
        )
    })
}

impl Wish {
    fn read(said: &str, align: char, kind: &str) -> Do<Wish> {
        let all: Vec<char> = said.chars().collect();
        let mut wish = Wish {
            fill: ' ',
            align,
            sign: None,
            no_minus_zero: false,
            other: false,
            width: 0,
            group: None,
            precision: None,
            how: None,
        };
        let mut at = 0;
        let is_align = |c: Option<&char>| matches!(c, Some('<' | '>' | '^' | '='));
        let (mut filled, mut aligned) = (false, false);
        if is_align(all.get(1)) {
            (wish.fill, wish.align) = (all[0], all[1]);
            (filled, aligned) = (true, true);
            at = 2;
        } else if is_align(all.first()) {
            wish.align = all[0];
            aligned = true;
            at = 1;
        }
        let eat = |at: &mut usize, wanted: &[char]| {
            let found = all.get(*at).copied().filter(|c| wanted.contains(c));
            *at += usize::from(found.is_some());
            found
        };
        wish.sign = eat(&mut at, &['+', '-', ' ']);
        wish.no_minus_zero = eat(&mut at, &['z']).is_some();
        wish.other = eat(&mut at, &['#']).is_some();
        if !filled && eat(&mut at, &['0']).is_some() {
            wish.fill = '0';
            if !aligned && align == '>' {
                wish.align = '=';
            }
        }
        let digits = |at: &mut usize| -> Do<Option<usize>> {
            let from = *at;
            let mut n = 0usize;
            while let Some(d) = all.get(*at).and_then(|c| xenode_py::text::decimal(*c)) {
                n = n.saturating_mul(10).saturating_add(d as usize);
                *at += 1;
            }
            if n > i64::MAX as usize {
                return Err(Stop::value("Too many decimal digits in format string"));
            }
            Ok((*at > from).then_some(n))
        };
        wish.width = digits(&mut at)?.unwrap_or(0);
        wish.group = eat(&mut at, &[',']);
        if let Some(sign) = eat(&mut at, &['_']) {
            if wish.group.is_some() {
                return Err(Stop::value("Cannot specify both ',' and '_'."));
            }
            wish.group = Some(sign);
        }
        if all.get(at) == Some(&',') && wish.group.is_some() {
            return Err(Stop::value(match wish.group {
                Some('_') => "Cannot specify both ',' and '_'.",
                _ => "Cannot specify ',' with ','.",
            }));
        }
        if eat(&mut at, &['.']).is_some() {
            wish.precision = digits(&mut at)?;
            if wish.precision.is_none() {
                return Err(Stop::value("Format specifier missing precision"));
            }
        }
        if all.len() - at > 1 {
            return Err(Stop::value(format!(
                "Invalid format specifier '{said}' for object of type '{kind}'"
            )));
        }
        wish.how = all.get(at).copied();
        if let (Some(sign), Some(how)) = (wish.group, wish.how) {
            let fine = "defgEG%F".contains(how) || sign == '_' && "boxX".contains(how);
            if !fine {
                return Err(Stop::value(if (' '..='~').contains(&how) {
                    format!("Cannot specify '{sign}' with '{how}'.")
                } else {
                    format!("Cannot specify '{sign}' with '\\x{:x}'.", how as u32)
                }));
            }
        }
        roomy(wish.width.max(wish.precision.unwrap_or(0)))?;
        Ok(wish)
    }

    fn padded(&self, text: &str, before: &str) -> String {
        let size = text.chars().count() + before.len();
        let more = self.width.saturating_sub(size);
        let fill = |n: usize| std::iter::repeat_n(self.fill, n).collect::<String>();
        match self.align {
            '<' => format!("{before}{text}{}", fill(more)),
            '^' => format!("{}{before}{text}{}", fill(more / 2), fill(more - more / 2)),
            '=' => format!("{before}{}{text}", fill(more)),
            _ => format!("{}{before}{text}", fill(more)),
        }
    }

    /// A number: its sign and the like, its digits before the point, and the rest.
    fn number(&self, minus: bool, start: &str, digits: &str, rest: &str) -> String {
        let sign = match (minus, self.sign) {
            (true, _) => "-",
            (_, Some('+')) => "+",
            (_, Some(' ')) => " ",
            _ => "",
        };
        let before = format!("{sign}{start}");
        let zeros = self.fill == '0' && self.align == '=';
        let least = if zeros {
            self.width.saturating_sub(before.len() + rest.len())
        } else {
            0
        };
        let each = if self.how.is_some_and(|how| "boxX".contains(how)) {
            4
        } else {
            3
        };
        let digits = match self.group {
            Some(by) => grouped(digits, by, each, least),
            None => format!("{}{digits}", "0".repeat(least.saturating_sub(digits.len()))),
        };
        self.padded(&(digits + rest), &before)
    }
}

/// `1234567` → `1,234,567`, with zeros before it until it is so wide.
fn grouped(digits: &str, by: char, each: usize, least: usize) -> String {
    let mut out: Vec<char> = vec![];
    let mut all = digits.chars().rev();
    let mut n = 0;
    loop {
        let next = match all.next() {
            Some(c) => c,
            None if out.len() < least => '0',
            None => break,
        };
        if n > 0 && n % each == 0 {
            out.push(by);
        }
        out.push(next);
        n += 1;
    }
    out.iter().rev().collect()
}

/// `format(value, wish)`
pub fn format(value: &Value, said: &str) -> Do<String> {
    if said.is_empty() {
        return show::text(value);
    }
    let kind = value.kind();
    match value {
        Value::Str(text) => {
            let wish = Wish::read(said, '<', kind)?;
            text_out(text.as_str(), &wish)
        }
        Value::Float(x) => {
            let wish = Wish::read(said, '>', kind)?;
            float_out(*x, &wish, kind)
        }
        Value::Complex(one) => complex_out(**one, &Wish::read(said, '>', kind)?),
        _ if value.is_whole() => {
            let wish = Wish::read(said, '>', kind)?;
            match wish.how {
                None | Some('b' | 'c' | 'd' | 'o' | 'x' | 'X' | 'n') => whole_out(value, &wish),
                Some('e' | 'E' | 'f' | 'F' | 'g' | 'G' | '%') => {
                    float_out(float(value).unwrap_or(Ok(0.0))?, &wish, kind)
                }
                Some(how) => Err(unknown(how, kind)),
            }
        }
        _ => Err(Stop::kind(format!(
            "unsupported format string passed to {kind}.__format__"
        ))),
    }
}

fn text_out(text: &str, wish: &Wish) -> Do<String> {
    if let Some(how) = wish.how.filter(|how| *how != 's') {
        return Err(unknown(how, "str"));
    }
    let no = |what: &str| {
        Err(Stop::value(format!(
            "{what} not allowed in string format specifier"
        )))
    };
    match wish.sign {
        Some(' ') => return no("Space"),
        Some(_) => return no("Sign"),
        None => {}
    }
    if wish.no_minus_zero {
        return no("Negative zero coercion (z)");
    }
    if wish.other {
        return no("Alternate form (#)");
    }
    if let Some(sign) = wish.group {
        return Err(Stop::value(format!("Cannot specify '{sign}' with 's'.")));
    }
    if wish.align == '=' {
        return no("'=' alignment");
    }
    let text: String = match wish.precision {
        Some(most) => text.chars().take(most).collect(),
        None => text.to_owned(),
    };
    Ok(wish.padded(&text, ""))
}

fn whole_out(value: &Value, wish: &Wish) -> Do<String> {
    let no = |what: &str, more: &str| Err(Stop::value(format!("{what} not allowed {more}")));
    const INTEGER: &str = "in integer format specifier";
    if wish.precision.is_some() {
        return no("Precision", INTEGER);
    }
    if wish.no_minus_zero {
        return no("Negative zero coercion (z)", INTEGER);
    }
    let n = big(value).map(|n| n.into_owned()).unwrap_or_default();
    let digits = n.magnitude();
    let (start, digits) = match wish.how {
        Some('c') => {
            const LETTER: &str = "with integer format specifier 'c'";
            if wish.sign.is_some() {
                return no("Sign", LETTER);
            }
            if wish.other {
                return no("Alternate form (#)", LETTER);
            }
            if n.to_i32().is_none() {
                return Err(Stop::new(
                    Kind::OverflowError,
                    "Python int too large to convert to C long",
                ));
            }
            let c = n
                .to_u32()
                .filter(|n| *n < 0x11_0000)
                .ok_or_else(|| Stop::new(Kind::OverflowError, "%c arg not in range(0x110000)"))?;
            let c = char::from_u32(c).unwrap_or('\u{fffd}');
            return Ok(wish.padded(&c.to_string(), ""));
        }
        Some('b') => ("0b", digits.to_str_radix(2)),
        Some('o') => ("0o", digits.to_str_radix(8)),
        Some('x') => ("0x", digits.to_str_radix(16)),
        Some('X') => ("0X", digits.to_str_radix(16).to_uppercase()),
        _ => ("", number::written(&BigInt::from(digits.clone()))?),
    };
    Ok(wish.number(
        n.is_negative(),
        if wish.other { start } else { "" },
        &digits,
        "",
    ))
}

fn float_out(mut x: f64, wish: &Wish, kind: &str) -> Do<String> {
    let mut how = match wish.how {
        None => 'r',
        Some('n') => 'g',
        Some(how @ ('e' | 'E' | 'f' | 'F' | 'g' | 'G' | '%')) => how,
        Some(how) => return Err(unknown(how, kind)),
    };
    let dot = how == 'r';
    let percent = how == '%';
    if percent {
        x *= 100.0;
        how = 'f';
    }
    if how == 'r' && wish.precision.is_some() {
        how = 'g';
    }
    let mut text = written(x.abs(), how, wish.precision.unwrap_or(6), wish.other, dot);
    let mut minus = x.is_sign_negative() && !x.is_nan();
    if wish.no_minus_zero && !text.contains(|c: char| ('1'..='9').contains(&c)) && x.is_finite() {
        minus = false;
    }
    if percent {
        text.push('%');
    }
    let split = text
        .find(|c: char| !c.is_ascii_digit())
        .unwrap_or(text.len());
    let (digits, rest) = text.split_at(split);
    Ok(wish.number(minus, "", digits, rest))
}

fn complex_out((re, im): (f64, f64), wish: &Wish) -> Do<String> {
    let how = match wish.how {
        None => 'r',
        Some('n') => 'g',
        Some(how @ ('e' | 'E' | 'f' | 'F' | 'g' | 'G')) => how,
        Some(how) => return Err(unknown(how, "complex")),
    };
    if wish.fill == '0' {
        return Err(Stop::value(
            "Zero padding is not allowed in complex format specifier",
        ));
    }
    if wish.align == '=' {
        return Err(Stop::value(
            "'=' alignment flag is not allowed in complex format specifier",
        ));
    }
    let bare = how == 'r';
    let how = if bare && wish.precision.is_some() {
        'g'
    } else {
        how
    };
    let part = |x: f64, sign| {
        let text = written(x.abs(), how, wish.precision.unwrap_or(6), wish.other, false);
        let text = text
            .strip_suffix(".0")
            .filter(|_| how == 'r')
            .unwrap_or(&text)
            .to_owned();
        let split = text
            .find(|c: char| !c.is_ascii_digit())
            .unwrap_or(text.len());
        let (digits, rest) = text.split_at(split);
        let wish = Wish {
            width: 0,
            sign,
            ..wish.clone()
        };
        wish.number(x.is_sign_negative() && !x.is_nan(), "", digits, rest)
    };
    let alone = bare && re == 0.0 && re.is_sign_positive();
    let text = if alone {
        format!("{}j", part(im, wish.sign))
    } else if bare {
        format!("({}{}j)", part(re, wish.sign), part(im, Some('+')))
    } else {
        format!("{}{}j", part(re, wish.sign), part(im, Some('+')))
    };
    Ok(wish.padded(&text, ""))
}

/// The digits of a number that is not negative. `how`: `e`, `f`, `g` or `r`, in capitals when the result shall be so. `dot`: always with a point.
fn written(x: f64, how: char, precision: usize, other: bool, dot: bool) -> String {
    let out = if x.is_nan() {
        "nan".into()
    } else if x.is_infinite() {
        "inf".into()
    } else {
        match how.to_ascii_lowercase() {
            'f' => {
                let mut out = format!("{x:.*}", precision.min(DIGITS));
                out.extend(std::iter::repeat_n('0', precision.saturating_sub(DIGITS)));
                if other && precision == 0 {
                    out.push('.');
                }
                out
            }
            'e' => exponent(x, precision, other),
            'g' => {
                let precision = precision.max(1);
                let shown = format!("{x:.*e}", (precision - 1).min(DIGITS));
                let (digits, power) = shown.split_once('e').unwrap_or((&shown, "0"));
                let point = power.parse::<i64>().unwrap_or(0) + 1;
                let most = precision as i64 - i64::from(dot);
                if point <= -4 || point > most {
                    let out = exponent(x, precision - 1, other);
                    if other {
                        return cased(out, how);
                    }
                    let (digits, power) = out.split_once('e').unwrap_or((&out, ""));
                    format!("{}e{power}", bare(digits))
                } else {
                    let mut digits: String = digits.chars().filter(|c| *c != '.').collect();
                    digits.extend(std::iter::repeat_n(
                        '0',
                        precision.saturating_sub(digits.len()),
                    ));
                    let mut out = if point <= 0 {
                        format!("0.{}{digits}", "0".repeat(-point as usize))
                    } else {
                        let (a, b) = digits.split_at((point as usize).min(digits.len()));
                        format!("{a}.{b}")
                    };
                    if !other {
                        out = bare(&out).to_owned();
                        if dot && !out.contains('.') {
                            out += ".0";
                        }
                    }
                    out
                }
            }
            _ => xenode_py::number::repr(x),
        }
    };
    cased(out, how)
}

fn cased(text: String, how: char) -> String {
    if how.is_ascii_uppercase() {
        text.to_uppercase()
    } else {
        text
    }
}

/// Without zeros at the end, and without a point that has nothing behind it.
fn bare(digits: &str) -> &str {
    match digits.contains('.') {
        true => digits.trim_end_matches('0').trim_end_matches('.'),
        false => digits,
    }
}

fn exponent(x: f64, precision: usize, other: bool) -> String {
    let shown = format!("{x:.*e}", precision.min(DIGITS));
    let (digits, power) = shown.split_once('e').unwrap_or((&shown, "0"));
    let mut out = digits.to_owned();
    out.extend(std::iter::repeat_n('0', precision.saturating_sub(DIGITS)));
    if other && precision == 0 {
        out.push('.');
    }
    let power: i64 = power.parse().unwrap_or(0);
    _ = write!(
        out,
        "e{}{:02}",
        if power < 0 { '-' } else { '+' },
        power.abs()
    );
    out
}

// ---- "…" % …

struct Args<'a> {
    all: &'a Value,
    /// None: it is no tuple, so it is the only one.
    several: Option<Vec<Value>>,
    at: usize,
}

impl Args<'_> {
    fn next(&mut self) -> Do<Value> {
        let one = match &self.several {
            Some(all) => all.get(self.at).cloned(),
            None => (self.at == 0).then(|| self.all.clone()),
        };
        self.at += 1;
        one.ok_or_else(|| Stop::kind("not enough arguments for format string"))
    }

    fn whole(&mut self, what: &str) -> Do<i64> {
        match self.next()? {
            one if one.is_whole() => crate::takes::index(&one)
                .ok()
                .filter(|n| i32::try_from(*n).is_ok())
                .ok_or_else(|| {
                    Stop::new(
                        Kind::OverflowError,
                        "Python int too large to convert to C int",
                    )
                }),
            _ => Err(Stop::kind(what)),
        }
    }
}

/// `text % args`
pub fn percent(text: &str, args: &Value) -> Do<String> {
    let all: Vec<char> = text.chars().collect();
    let mapping = !matches!(args, Value::Tuple(_) | Value::Str(_))
        && matches!(
            args,
            Value::Dict(_) | Value::List(_) | Value::Range(_) | Value::Bytes(_)
        );
    let mut args = Args {
        all: args,
        several: crate::compare::tuple(args),
        at: 0,
    };
    let mut out = String::new();
    let mut at = 0;
    let mut named = false;
    while at < all.len() {
        if all[at] != '%' {
            out.push(all[at]);
            at += 1;
            continue;
        }
        at += 1;
        if all.get(at) == Some(&'%') {
            out.push('%');
            at += 1;
            continue;
        }
        let incomplete = || Stop::value("incomplete format");
        let mut one = None;
        if all.get(at) == Some(&'(') {
            if !mapping {
                return Err(Stop::kind("format requires a mapping"));
            }
            let (from, mut deep) = (at + 1, 1);
            at += 1;
            while deep > 0 {
                match all.get(at) {
                    Some('(') => deep += 1,
                    Some(')') => deep -= 1,
                    None => return Err(Stop::value("incomplete format key")),
                    _ => {}
                }
                at += 1;
            }
            let key: String = all[from..at - 1].iter().collect();
            let Value::Dict(dict) = args.all else {
                return Err(Stop::kind(
                    "list indices must be integers or slices, not str",
                ));
            };
            let key = Value::from(key);
            one = Some(match (dict.get(&key)?, dict.missing()) {
                (Some(value), _) => value,
                (None, Some(value)) => value.clone(),
                _ => return Err(crate::dict::no_key(&key)),
            });
            named = true;
        }
        let mut wish = Wish {
            fill: ' ',
            align: '>',
            sign: None,
            no_minus_zero: false,
            other: false,
            width: 0,
            group: None,
            precision: None,
            how: None,
        };
        let (mut left, mut zero) = (false, false);
        while let Some(c) = all.get(at) {
            match c {
                '-' => left = true,
                '+' => wish.sign = Some('+'),
                ' ' if wish.sign.is_none() => wish.sign = Some(' '),
                ' ' => {}
                '#' => wish.other = true,
                '0' => zero = true,
                _ => break,
            }
            at += 1;
        }
        let digits = |at: &mut usize, why: &str| -> Do<usize> {
            let mut n = 0usize;
            while let Some(d) = all.get(*at).and_then(|c| c.to_digit(10)) {
                n = n * 10 + d as usize;
                if n > i32::MAX as usize {
                    return Err(Stop::value(why));
                }
                *at += 1;
            }
            Ok(n)
        };
        if all.get(at) == Some(&'*') {
            at += 1;
            let n = args.whole("* wants int")?;
            left |= n < 0;
            wish.width = n.unsigned_abs() as usize;
        } else {
            wish.width = digits(&mut at, "width too big")?;
        }
        if all.get(at) == Some(&'.') {
            at += 1;
            wish.precision = Some(if all.get(at) == Some(&'*') {
                at += 1;
                args.whole("* wants int")?.max(0) as usize
            } else {
                digits(&mut at, "precision too big")?
            });
        }
        roomy(wish.width.max(wish.precision.unwrap_or(0)))?;
        if matches!(all.get(at), Some('h' | 'l' | 'L')) {
            at += 1;
        }
        let how = *all.get(at).ok_or_else(incomplete)?;
        at += 1;
        if left {
            wish.align = '<';
        } else if zero && !matches!(how, 's' | 'r' | 'a' | 'c') {
            (wish.fill, wish.align) = ('0', '=');
        }
        let value = match one {
            Some(value) => value,
            None => args.next()?,
        };
        out += &percent_one(how, &value, &mut wish, at - 1)?;
        roomy(out.len())?;
    }
    let left = match &args.several {
        Some(all) => args.at < all.len(),
        None => args.at == 0,
    };
    if left && !named && !mapping {
        return Err(Stop::kind(
            "not all arguments converted during string formatting",
        ));
    }
    Ok(out)
}

fn percent_one(how: char, value: &Value, wish: &mut Wish, at: usize) -> Do<String> {
    match how {
        's' | 'r' | 'a' | 'c' => {
            let text = match how {
                's' => show::text(value)?,
                'r' => show::repr(value)?,
                'a' => show::ascii(value)?,
                _ => {
                    wish.precision = None;
                    match value {
                        Value::Str(one) if one.size() == 1 => one.as_str().to_owned(),
                        one if one.is_whole() => {
                            let n = big(one).and_then(|n| n.to_u32()).filter(|n| *n < 0x11_0000);
                            let n = n.ok_or_else(|| {
                                Stop::new(Kind::OverflowError, "%c arg not in range(0x110000)")
                            })?;
                            char::from_u32(n).unwrap_or('\u{fffd}').to_string()
                        }
                        _ => return Err(Stop::kind("%c requires int or char")),
                    }
                }
            };
            let text: String = match wish.precision {
                Some(most) => text.chars().take(most).collect(),
                None => text,
            };
            Ok(wish.padded(&text, ""))
        }
        'd' | 'i' | 'u' | 'x' | 'X' | 'o' => {
            let n = match value {
                Value::Float(x) if matches!(how, 'd' | 'i' | 'u') => {
                    big(&number::cut(*x)?).map(|n| n.into_owned())
                }
                value => big(value).map(|n| n.into_owned()),
            };
            let Some(n) = n else {
                return Err(Stop::kind(if matches!(how, 'x' | 'X' | 'o') {
                    format!(
                        "%{how} format: an integer is required, not {}",
                        value.kind()
                    )
                } else {
                    format!(
                        "%{how} format: a real number is required, not {}",
                        value.kind()
                    )
                }));
            };
            let digits = n.magnitude();
            let (start, digits) = match how {
                'x' => ("0x", digits.to_str_radix(16)),
                'X' => ("0X", digits.to_str_radix(16).to_uppercase()),
                'o' => ("0o", digits.to_str_radix(8)),
                _ => ("", number::written(&BigInt::from(digits.clone()))?),
            };
            let least = wish.precision.unwrap_or(0).saturating_sub(digits.len());
            let digits = "0".repeat(least) + &digits;
            Ok(wish.number(
                n.is_negative(),
                if wish.other { start } else { "" },
                &digits,
                "",
            ))
        }
        'e' | 'E' | 'f' | 'F' | 'g' | 'G' => {
            let Some(x) = float(value) else {
                return Err(Stop::kind(format!(
                    "must be real number, not {}",
                    value.kind()
                )));
            };
            let x = x?;
            let text = written(x.abs(), how, wish.precision.unwrap_or(6), wish.other, false);
            Ok(wish.number(x.is_sign_negative() && !x.is_nan(), "", "", &text))
        }
        _ => {
            let shown = if (' '..='~').contains(&how) { how } else { '?' };
            Err(Stop::value(format!(
                "unsupported format character '{shown}' (0x{:x}) at index {at}",
                how as u32
            )))
        }
    }
}

/// `len(value)` with its complaint.
pub fn size(value: &Value) -> Do<usize> {
    lists::size(value)
        .ok_or_else(|| Stop::kind(format!("object of type '{}' has no len()", value.kind())))
}
