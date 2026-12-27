//! Counting as Python does it: whole numbers without an end, numbers with a point, and the two parts of a complex one.

use crate::{
    kind::Kind,
    value::{Do, Stop, Value, whole},
};
use num_bigint::{BigInt, Sign};
use num_integer::Integer;
use num_traits::{One, Pow, Signed, ToPrimitive, Zero};
use std::{borrow::Cow, cmp::Ordering, rc::Rc};
use xenode_py::{Str, text::decimal};

/// What is done with two values.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Op {
    Add,
    Sub,
    Mul,
    MatMul,
    Div,
    Floor,
    Mod,
    Pow,
    Left,
    Right,
    And,
    Or,
    Xor,
}

impl Op {
    pub fn sign(self) -> &'static str {
        match self {
            Op::Add => "+",
            Op::Sub => "-",
            Op::Mul => "*",
            Op::MatMul => "@",
            Op::Div => "/",
            Op::Floor => "//",
            Op::Mod => "%",
            Op::Pow => "**",
            Op::Left => "<<",
            Op::Right => ">>",
            Op::And => "&",
            Op::Or => "|",
            Op::Xor => "^",
        }
    }
}

/// The most digits of a whole number that Python reads or writes.
const DIGITS: u64 = 4300;
pub const TOO_LONG: &str = "Exceeds the limit (4300 digits) for integer string conversion";
pub const MORE: &str = "; use sys.set_int_max_str_digits() to increase the limit";

fn zero(why: &str) -> Stop {
    Stop::new(Kind::ZeroDivisionError, why)
}

fn over(why: &str) -> Stop {
    Stop::new(Kind::OverflowError, why)
}

/// What the C library says about a result that is too large.
pub fn too_large() -> Stop {
    let args = vec![Value::Int(34), "Result too large".into()];
    Stop::Raise(crate::value::Raised::new(Kind::OverflowError, args))
}

/// A whole number, also a bool.
pub fn small(value: &Value) -> Option<i64> {
    match value {
        Value::Int(n) | Value::Flag(n) => Some(*n),
        Value::Bool(b) => Some(i64::from(*b)),
        _ => None,
    }
}

pub fn big(value: &Value) -> Option<Cow<'_, BigInt>> {
    match value {
        Value::Big(n) => Some(Cow::Borrowed(n)),
        _ => small(value).map(|n| Cow::Owned(BigInt::from(n))),
    }
}

/// `float(n)` of a whole number.
pub fn as_float(n: &BigInt) -> Do<f64> {
    match n.to_f64() {
        Some(x) if x.is_finite() => Ok(x),
        _ => Err(over("int too large to convert to float")),
    }
}

/// A whole number or one with a point, as one with a point. None: it is neither.
pub fn float(value: &Value) -> Option<Do<f64>> {
    match value {
        Value::Float(x) => Some(Ok(*x)),
        Value::Big(n) => Some(as_float(n)),
        _ => small(value).map(|n| Ok(n as f64)),
    }
}

fn complex(value: &Value) -> Option<Do<(f64, f64)>> {
    match value {
        Value::Complex(one) => Some(Ok(**one)),
        _ => float(value).map(|x| x.map(|x| (x, 0.0))),
    }
}

/// What comes of two numbers. None: one of them is none, or this cannot be done with them.
pub fn binary(op: Op, a: &Value, b: &Value) -> Option<Do<Value>> {
    if op == Op::MatMul {
        return None;
    }
    if let (Value::Bool(a), Value::Bool(b)) = (a, b) {
        match op {
            Op::And => return Some(Ok(Value::Bool(a & b))),
            Op::Or => return Some(Ok(Value::Bool(a | b))),
            Op::Xor => return Some(Ok(Value::Bool(a ^ b))),
            _ => {}
        }
    }
    if let (Value::Flag(a), Value::Flag(b)) = (a, b) {
        match op {
            Op::And => return Some(Ok(Value::Flag(a & b))),
            Op::Or => return Some(Ok(Value::Flag(a | b))),
            Op::Xor => return Some(Ok(Value::Flag(a ^ b))),
            _ => {}
        }
    }
    if let (Some(x), Some(y)) = (small(a), small(b)) {
        return Some(small_ones(op, x, y));
    }
    if a.is_whole() && b.is_whole() {
        let (x, y) = (big(a)?, big(b)?);
        return Some(big_ones(op, &x, &y));
    }
    if matches!(a, Value::Complex(_)) || matches!(b, Value::Complex(_)) {
        if !matches!(op, Op::Add | Op::Sub | Op::Mul | Op::Div | Op::Pow) {
            return None;
        }
        let (x, y) = (complex(a)?, complex(b)?);
        return Some(x.and_then(|x| two_parts(op, x, y?)));
    }
    if matches!(
        op,
        Op::Left | Op::Right | Op::And | Op::Or | Op::Xor | Op::MatMul
    ) {
        return None;
    }
    let (x, y) = (float(a)?, float(b)?);
    Some(x.and_then(|x| floats(op, x, y?)))
}

fn small_ones(op: Op, a: i64, b: i64) -> Do<Value> {
    let done = match op {
        Op::Add => a.checked_add(b),
        Op::Sub => a.checked_sub(b),
        Op::Mul => a.checked_mul(b),
        Op::And => Some(a & b),
        Op::Or => Some(a | b),
        Op::Xor => Some(a ^ b),
        Op::Div => {
            const EXACT: i64 = 1 << 53;
            if b != 0 && a.abs() <= EXACT && b.abs() <= EXACT {
                return Ok(Value::Float(a as f64 / b as f64));
            }
            None
        }
        Op::Floor if b != 0 => a.checked_div_euclid(b).map(|_| Integer::div_floor(&a, &b)),
        Op::Mod if b != 0 => a.checked_rem_euclid(b).map(|_| Integer::mod_floor(&a, &b)),
        Op::Right if b >= 0 => Some(if b > 63 {
            if a < 0 { -1 } else { 0 }
        } else {
            a >> b
        }),
        Op::Left if (0..63).contains(&b) => {
            let done = i128::from(a) << b;
            return Ok(whole(done));
        }
        _ => None,
    };
    match done {
        Some(n) => Ok(Value::Int(n)),
        None => big_ones(op, &BigInt::from(a), &BigInt::from(b)),
    }
}

fn big_ones(op: Op, a: &BigInt, b: &BigInt) -> Do<Value> {
    let shift = || match b.to_usize() {
        Some(n) => Ok(n),
        None if b.is_negative() => Err(Stop::value("negative shift count")),
        None => Err(over("too many digits in integer")),
    };
    Ok(Value::from(match op {
        Op::Add => a + b,
        Op::Sub => a - b,
        Op::Mul => a * b,
        Op::And => a & b,
        Op::Or => a | b,
        Op::Xor => a ^ b,
        Op::Div => return divide(a, b).map(Value::Float),
        Op::Floor if b.is_zero() => return Err(zero("integer division or modulo by zero")),
        Op::Mod if b.is_zero() => return Err(zero("integer modulo by zero")),
        Op::Floor => a.div_floor(b),
        Op::Mod => a.mod_floor(b),
        Op::Left => a << shift()?,
        Op::Right => match shift() {
            Ok(n) => a >> n,
            Err(_) if !b.is_negative() => BigInt::from(if a.is_negative() { -1 } else { 0 }),
            Err(stop) => return Err(stop),
        },
        Op::Pow if b.is_negative() => {
            return power(as_float(a)?, as_float(b)?);
        }
        Op::Pow => {
            // Whoever asks has looked before that it does not become too large. 0, 1 and -1 may have any exponent
            let least = a.magnitude().is_zero() || a.magnitude().is_one();
            match b.to_u32() {
                Some(n) => Pow::pow(a, n),
                None if least && b.is_even() && !a.is_zero() => BigInt::one(),
                None if least => a.clone(),
                None => return Err(Stop::new(Kind::MemoryError, "")),
            }
        }
        Op::MatMul => return Err(Stop::kind("")),
    }))
}

/// `a / b`, rounded once: to the nearest number that there is.
fn divide(a: &BigInt, b: &BigInt) -> Do<f64> {
    if b.is_zero() {
        return Err(zero("division by zero"));
    }
    if a.is_zero() {
        return Ok(if b.is_negative() { -0.0 } else { 0.0 });
    }
    let minus = a.is_negative() != b.is_negative();
    let (a, b) = (a.magnitude(), b.magnitude());
    let shift = 56 - (a.bits() as i64 - b.bits() as i64);
    let (q, rest) = if shift > 0 {
        (a << shift as u64).div_rem(b)
    } else {
        a.div_rem(&(b << shift.unsigned_abs()))
    };
    let mut bits = q.to_u64().unwrap_or(u64::MAX);
    if !rest.is_zero() {
        bits |= 1; // it is a little more than that. So a half does not count as one
    }
    let done = scaled(bits as f64, -shift);
    if done.is_infinite() {
        return Err(over("integer division result too large for a float"));
    }
    Ok(if minus { -done } else { done })
}

/// `x * 2 ** n`
pub fn scaled(mut x: f64, mut n: i64) -> f64 {
    while n > 1000 {
        x *= 2f64.powi(1000);
        n -= 1000;
    }
    while n < -1000 {
        x *= 2f64.powi(-1000);
        n += 1000;
    }
    x * 2f64.powi(n as i32)
}

/// What `//` and `%` give for numbers with a point.
pub fn split(a: f64, b: f64) -> (f64, f64) {
    let mut rest = a % b;
    let mut times = (a - rest) / b;
    if rest == 0.0 {
        rest = 0f64.copysign(b);
    } else if (b < 0.0) != (rest < 0.0) {
        rest += b;
        times -= 1.0;
    }
    if times == 0.0 {
        return (0f64.copysign(a / b), rest);
    }
    let floor = times.floor();
    (
        if times - floor > 0.5 {
            floor + 1.0
        } else {
            floor
        },
        rest,
    )
}

fn floats(op: Op, a: f64, b: f64) -> Do<Value> {
    Ok(Value::Float(match op {
        Op::Add => a + b,
        Op::Sub => a - b,
        Op::Mul => a * b,
        Op::Div if b == 0.0 => return Err(zero("float division by zero")),
        Op::Div => a / b,
        Op::Floor if b == 0.0 => return Err(zero("float floor division by zero")),
        Op::Floor => split(a, b).0,
        Op::Mod if b == 0.0 => return Err(zero("float modulo by zero")),
        Op::Mod => split(a, b).1,
        _ => return power(a, b),
    }))
}

/// `a ** b` for numbers with a point. A root of a negative number has two parts.
pub fn power(a: f64, b: f64) -> Do<Value> {
    if b == 0.0 || a == 1.0 {
        return Ok(Value::Float(1.0));
    }
    if a.is_nan() || b.is_nan() {
        return Ok(Value::Float(f64::NAN));
    }
    if b.is_infinite() {
        let size = a.abs();
        return Ok(Value::Float(if size == 1.0 {
            1.0
        } else if (b > 0.0) == (size > 1.0) {
            f64::INFINITY
        } else {
            0.0
        }));
    }
    if a.is_infinite() {
        let odd = (b.abs() % 2.0) == 1.0;
        return Ok(Value::Float(if b > 0.0 {
            if odd { a } else { a.abs() }
        } else if odd {
            0f64.copysign(a)
        } else {
            0.0
        }));
    }
    if a == 0.0 {
        if b < 0.0 {
            return Err(zero("0.0 cannot be raised to a negative power"));
        }
        let odd = (b.abs() % 2.0) == 1.0;
        return Ok(Value::Float(if odd { a } else { 0.0 }));
    }
    if a < 0.0 && b != b.floor() {
        return two_parts(Op::Pow, (a, 0.0), (b, 0.0));
    }
    let done = a.powf(b);
    if done.is_infinite() {
        return Err(too_large());
    }
    Ok(Value::Float(done))
}

fn two_parts(op: Op, a: (f64, f64), b: (f64, f64)) -> Do<Value> {
    let done = match op {
        Op::Add => (a.0 + b.0, a.1 + b.1),
        Op::Sub => (a.0 - b.0, a.1 - b.1),
        Op::Mul => (a.0 * b.0 - a.1 * b.1, a.0 * b.1 + a.1 * b.0),
        Op::Div => {
            if b.0.abs() >= b.1.abs() {
                if b.0 == 0.0 {
                    return Err(zero("complex division by zero"));
                }
                let ratio = b.1 / b.0;
                let down = b.0 + b.1 * ratio;
                ((a.0 + a.1 * ratio) / down, (a.1 - a.0 * ratio) / down)
            } else {
                let ratio = b.0 / b.1;
                let down = b.0 * ratio + b.1;
                ((a.0 * ratio + a.1) / down, (a.1 * ratio - a.0) / down)
            }
        }
        _ if b == (0.0, 0.0) => (1.0, 0.0),
        _ if a == (0.0, 0.0) => {
            if b.1 != 0.0 || b.0 < 0.0 {
                return Err(zero("0.0 to a negative or complex power"));
            }
            (0.0, 0.0)
        }
        _ if b.1 == 0.0 && b.0 == b.0.floor() && b.0.abs() <= 100.0 => {
            let (mut out, mut one, mut n) = ((1.0, 0.0), a, b.0.abs() as u32);
            let times =
                |a: (f64, f64), b: (f64, f64)| (a.0 * b.0 - a.1 * b.1, a.0 * b.1 + a.1 * b.0);
            while n > 0 {
                if n & 1 == 1 {
                    out = times(out, one);
                }
                one = times(one, one);
                n >>= 1;
            }
            if b.0 < 0.0 {
                return two_parts(Op::Div, (1.0, 0.0), out);
            }
            out
        }
        _ => {
            let size = a.0.hypot(a.1);
            let (mut long, angle) = (size.powf(b.0), a.1.atan2(a.0));
            let mut turn = angle * b.0;
            if b.1 != 0.0 {
                long *= (-angle * b.1).exp();
                turn += b.1 * size.ln();
            }
            (long * turn.cos(), long * turn.sin())
        }
    };
    if op == Op::Pow && (done.0.is_infinite() || done.1.is_infinite()) {
        return Err(over("complex exponentiation"));
    }
    Ok(Value::Complex(Rc::new(done)))
}

/// `divmod(a, b)`. None: these are no numbers for that.
pub fn both(a: &Value, b: &Value) -> Option<Do<Value>> {
    if a.is_whole() && b.is_whole() {
        let (x, y) = (big(a)?, big(b)?);
        if y.is_zero() {
            return Some(Err(zero("integer division or modulo by zero")));
        }
        let (times, rest) = x.div_mod_floor(&y);
        return Some(Ok(Value::tuple(vec![times.into(), rest.into()])));
    }
    let (x, y) = (float(a)?, float(b)?);
    Some(x.and_then(|x| {
        let y = y?;
        if y == 0.0 {
            return Err(zero("float divmod()"));
        }
        let (times, rest) = split(x, y);
        Ok(Value::tuple(vec![times.into(), rest.into()]))
    }))
}

/// Which of two numbers is larger. None: they cannot be compared so, or one of them is no number at all (`nan`).
pub fn order(a: &Value, b: &Value) -> Option<Ordering> {
    match (a, b) {
        (Value::Float(x), Value::Float(y)) => x.partial_cmp(y),
        (Value::Float(x), _) => with_float(b, *x).map(Ordering::reverse),
        (_, Value::Float(y)) => with_float(a, *y),
        (Value::Big(_), _) | (_, Value::Big(_)) => Some(big(a)?.cmp(&big(b)?)),
        _ => Some(small(a)?.cmp(&small(b)?)),
    }
}

fn with_float(n: &Value, x: f64) -> Option<Ordering> {
    if x.is_nan() {
        return None;
    }
    if x.is_infinite() {
        return Some(if x > 0.0 {
            Ordering::Less
        } else {
            Ordering::Greater
        });
    }
    if let Some(n) = small(n)
        && n.abs() < 1 << 53
    {
        return (n as f64).partial_cmp(&x);
    }
    let floor = x.floor();
    let below = big(n)?.as_ref().cmp(&from_float(floor));
    Some(if below == Ordering::Equal && x > floor {
        Ordering::Less
    } else {
        below
    })
}

/// A number with a point that has nothing behind it, as a whole one.
pub fn from_float(x: f64) -> BigInt {
    if x.abs() < 9e18 {
        return BigInt::from(x as i64);
    }
    let bits = x.to_bits();
    let power = (bits >> 52 & 0x7ff) as i64 - 1075;
    let digits = bits & ((1 << 52) - 1) | 1 << 52;
    let size = BigInt::from(digits) << power.max(0) as u64;
    if x < 0.0 { -size } else { size }
}

/// `int(x)`
pub fn cut(x: f64) -> Do<Value> {
    if x.is_nan() {
        return Err(Stop::value("cannot convert float NaN to integer"));
    }
    if x.is_infinite() {
        return Err(over("cannot convert float infinity to integer"));
    }
    Ok(from_float(x.trunc()).into())
}

/// `str(n)`
pub fn written(n: &BigInt) -> Do<String> {
    // So many bits have at most as many digits as are allowed
    if n.bits() > 14283 {
        let text = n.magnitude().to_string();
        if text.len() as u64 > DIGITS {
            return Err(Stop::value(format!("{TOO_LONG}{MORE}")));
        }
    }
    Ok(n.to_string())
}

/// What a text means as a whole number. None: nothing.
pub fn read_whole(text: &str, base: u32) -> Do<Option<BigInt>> {
    let plain: String = text
        .chars()
        .map(|c| match decimal(c) {
            Some(n) => char::from_digit(n, 10).unwrap_or(c),
            None if xenode_py::Kind::is_space(&c) => ' ',
            None => c,
        })
        .collect();
    let plain = plain.trim_matches(' ');
    let (minus, rest) = match plain.as_bytes().first() {
        Some(b'-') => (true, &plain[1..]),
        Some(b'+') => (false, &plain[1..]),
        _ => (false, plain),
    };
    let start = |letter: &str| {
        rest.get(..2)
            .is_some_and(|two| two.eq_ignore_ascii_case(letter))
    };
    let (mut base, mut digits) = (base, rest);
    let mut only_zero = false;
    for (letter, its) in [("0x", 16), ("0o", 8), ("0b", 2)] {
        if start(letter) && (base == 0 || base == its) {
            base = its;
            digits = &rest[2..];
            digits = digits.strip_prefix('_').unwrap_or(digits);
        }
    }
    if base == 0 {
        only_zero = rest.starts_with('0');
        base = 10;
    }
    let right = |part: &str| !part.is_empty() && part.chars().all(|c| c.is_digit(base));
    if !digits.split('_').all(right) {
        return Ok(None);
    }
    let digits = digits.replace('_', "");
    if !base.is_power_of_two() && digits.len() as u64 > DIGITS {
        return Err(Stop::value(format!(
            "{TOO_LONG}: value has {} digits{MORE}",
            digits.len()
        )));
    }
    let Some(n) = BigInt::parse_bytes(digits.as_bytes(), base) else {
        return Ok(None);
    };
    if only_zero && !n.is_zero() {
        return Ok(None);
    }
    Ok(Some(if minus { -n } else { n }))
}

/// What a text means as a number with a point.
pub fn read_float(text: &str) -> Option<f64> {
    let plain: String = text
        .bare()
        .chars()
        .map(|c| {
            decimal(c)
                .and_then(|n| char::from_digit(n, 10))
                .unwrap_or(c)
        })
        .collect();
    let bytes = plain.as_bytes();
    for (n, b) in bytes.iter().enumerate() {
        let digit = |n: Option<usize>| n.and_then(|n| bytes.get(n)).is_some_and(u8::is_ascii_digit);
        if *b == b'_' && !(digit(n.checked_sub(1)) && digit(Some(n + 1))) {
            return None;
        }
    }
    plain.replace('_', "").parse().ok()
}

/// `round(x, digits)`
pub fn round_to(x: f64, digits: i64) -> Do<f64> {
    if !x.is_finite() || digits > 323 {
        return Ok(x);
    }
    if digits < -308 {
        return Ok(0.0 * x);
    }
    let done = if digits >= 0 {
        format!("{x:.*}", digits as usize).parse().unwrap_or(x)
    } else {
        let ten = BigInt::from(10).pow(digits.unsigned_abs() as u32);
        let size = x.abs();
        let (times, rest) = from_float(size.floor()).div_rem(&ten);
        let twice: BigInt = rest * 2;
        let up = match twice.cmp(&ten) {
            Ordering::Greater => true,
            Ordering::Equal => size > size.floor() || times.is_odd(),
            Ordering::Less => false,
        };
        let times = if up { times + 1 } else { times };
        (times * ten).to_f64().unwrap_or(f64::INFINITY).copysign(x)
    };
    if f64::is_infinite(done) {
        return Err(over("rounded value too large to represent"));
    }
    Ok(done)
}

/// `round(n, digits)` of a whole number: only digits before the point are rounded.
pub fn round_whole(n: &BigInt, digits: &BigInt) -> BigInt {
    if !digits.is_negative() {
        return n.clone();
    }
    let Some(digits) = digits.magnitude().to_u32().filter(|d| *d < 100_000) else {
        return BigInt::zero();
    };
    let ten = BigInt::from(10).pow(digits);
    let (times, rest) = n.div_mod_floor(&ten);
    let twice: BigInt = &rest * 2;
    let up = match twice.cmp(&ten) {
        Ordering::Greater => true,
        Ordering::Equal => times.is_odd(),
        Ordering::Less => false,
    };
    (if up { times + 1 } else { times }) * ten
}

/// `hash(n)` of a whole number.
pub fn hash_whole(n: &BigInt) -> i64 {
    const PRIME: u64 = (1 << 61) - 1;
    let rest = (n.magnitude() % PRIME).to_i64().unwrap_or(0);
    let rest = if n.sign() == Sign::Minus { -rest } else { rest };
    if rest == -1 { -2 } else { rest }
}

pub fn hash_small(n: i64) -> i64 {
    const PRIME: i64 = (1 << 61) - 1;
    match n % PRIME {
        -1 => -2,
        rest => rest,
    }
}

/// `hash(x)`: a number has the same one, however it is written.
pub fn hash_float(x: f64) -> i64 {
    const BITS: i32 = 61;
    const PRIME: u64 = (1 << BITS) - 1;
    if x.is_infinite() {
        return if x > 0.0 { 314_159 } else { -314_159 };
    }
    if x.is_nan() {
        return 0;
    }
    let (mut part, mut power) = apart(x.abs());
    let mut sum = 0u64;
    while part != 0.0 {
        sum = (sum << 28) & PRIME | sum >> (BITS - 28);
        part *= 268_435_456.0;
        power -= 28;
        let digits = part as u64;
        part -= digits as f64;
        sum += digits;
        if sum >= PRIME {
            sum -= PRIME;
        }
    }
    let turn = if power >= 0 {
        power % BITS
    } else {
        BITS - 1 - (-1 - power) % BITS
    };
    sum = (sum << turn) & PRIME | sum >> (BITS - turn);
    let sum = if x < 0.0 { -(sum as i64) } else { sum as i64 };
    if sum == -1 { -2 } else { sum }
}

/// `math.frexp(x)`: a part from a half up to 1, and the power of 2.
pub fn apart(x: f64) -> (f64, i32) {
    if x == 0.0 || !x.is_finite() {
        return (x, 0);
    }
    let bits = x.to_bits();
    let power = (bits >> 52 & 0x7ff) as i32;
    if power == 0 {
        let (part, power) = apart(x * 2f64.powi(64));
        return (part, power - 64);
    }
    let part = f64::from_bits(bits & !(0x7ff << 52) | 1022 << 52);
    (part, power - 1022)
}
