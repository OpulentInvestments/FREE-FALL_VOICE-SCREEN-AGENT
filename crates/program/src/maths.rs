//! The module `math`.

use crate::{
    calls::Args,
    kind::Kind,
    lists::all_of,
    machine::Run,
    number::{self, Op, big, scaled},
    plain::native,
    takes,
    value::{Do, Stop, Value},
    work,
};
use num_bigint::BigInt;
use num_integer::Integer;
use num_traits::{One, Signed, ToPrimitive, Zero};
use std::f64::consts::{E, LN_2, PI, TAU};

/// All functions of it, for errors that name the module as well.
pub const NAMES: &str = "sqrt hypot sin cos tan asin acos atan atan2 floor ceil log log2 log10 exp degrees radians dist comb perm factorial gcd lcm prod isqrt trunc copysign fabs isclose isinf isnan";

fn real(value: &Value) -> Do<f64> {
    number::float(value).unwrap_or_else(|| {
        Err(Stop::kind(format!(
            "must be real number, not {}",
            value.kind()
        )))
    })
}

fn domain() -> Stop {
    Stop::value("math domain error")
}

/// A function of one number. What is no number afterwards was asked for something that does not exist.
fn one(name: &str, args: Args, what: fn(f64) -> f64, can_overflow: bool) -> Do<Value> {
    let x = real(&takes::one(name, args)?)?;
    let y = what(x);
    if y.is_nan() && !x.is_nan() {
        return Err(domain());
    }
    if y.is_infinite() && x.is_finite() {
        return Err(match can_overflow {
            true => Stop::new(Kind::OverflowError, "math range error"),
            false => domain(),
        });
    }
    Ok(y.into())
}

fn two(name: &str, args: Args) -> Do<(f64, f64)> {
    let args = takes::some(name, args, 2, 2)?;
    Ok((real(&args[0])?, real(&args[1])?))
}

/// How long a way is that goes so far in each direction, rounded as Python does it.
pub fn length(all: &[f64]) -> f64 {
    let mut all: Vec<f64> = all.iter().map(|x| x.abs()).collect();
    let most = all.iter().copied().fold(0.0, f64::max);
    if most.is_infinite() {
        return most;
    }
    if all.iter().any(|x| x.is_nan()) {
        return f64::NAN;
    }
    if most == 0.0 || all.len() <= 1 {
        return most;
    }
    let (_, power) = number::apart(most);
    if power < -1023 {
        const LEAST: f64 = f64::MIN_POSITIVE;
        all.iter_mut().for_each(|x| *x /= LEAST);
        return LEAST * length(&all);
    }
    let scale = scaled(1.0, -i64::from(power));
    let (mut sum, mut lost, mut more) = (1.0f64, 0.0f64, 0.0f64);
    let mut add = |sum: &mut f64, x: f64, y: f64| {
        let high = x * y;
        lost += x.mul_add(y, -high);
        let next = *sum + high;
        more += (*sum - next) + high;
        *sum = next;
        *sum - 1.0 + (lost + more)
    };
    let mut all_of_it = 0.0;
    for x in all {
        let x = x * scale;
        all_of_it = add(&mut sum, x, x);
    }
    let root = all_of_it.sqrt();
    let rest = add(&mut sum, -root, root);
    (root + rest / (2.0 * root)) / scale
}

/// The logarithm of something: also of a number that is too large to have a point.
fn log(value: &Value, what: fn(f64) -> f64, two: f64) -> Do<f64> {
    if value.is_whole() {
        let n = big(value).map(|n| n.into_owned()).unwrap_or_default();
        if !n.is_positive() {
            return Err(domain());
        }
        if let Ok(x) = number::as_float(&n) {
            return Ok(what(x));
        }
        let more = n.bits() - 64;
        let x = (&n >> more).to_f64().unwrap_or(1.0);
        let (part, power) = number::apart(x);
        return Ok(what(part) + two * (i64::from(power) + more as i64) as f64);
    }
    let x = real(value)?;
    if x.is_nan() {
        return Ok(x);
    }
    if x <= 0.0 {
        return Err(domain());
    }
    Ok(what(x))
}

fn whole(value: &Value) -> Do<BigInt> {
    big(value)
        .map(|n| n.into_owned())
        .ok_or_else(|| takes::no_whole(value))
}

/// `floor`, `ceil`, `trunc`
fn cut(name: &str, args: Args, what: fn(f64) -> f64) -> Do<Value> {
    let one = takes::one(name, args)?;
    match &one {
        Value::Float(x) => number::cut(what(*x)),
        one if one.is_whole() => Ok(whole(one)?.into()),
        _ if name == "math.trunc" => Err(Stop::kind(format!(
            "type {} doesn't define __trunc__ method",
            one.kind()
        ))),
        _ => Err(Stop::kind(format!(
            "must be real number, not {}",
            one.kind()
        ))),
    }
}

/// The product of all numbers from one to another.
fn product(run: &mut Run<'_>, low: &BigInt, high: &BigInt) -> Do<BigInt> {
    run.step()?;
    let many: BigInt = high - low;
    if many.is_negative() {
        return Ok(BigInt::one());
    }
    if many < 8.into() {
        let (mut out, mut n) = (low.clone(), low + 1);
        while n <= *high {
            out *= &n;
            n += 1;
        }
        return Ok(out);
    }
    let middle: BigInt = low + many / 2;
    let (a, b) = (
        product(run, low, &middle)?,
        product(run, &(middle + 1), high)?,
    );
    run.steps((a.bits() + b.bits()) as usize / 256)?;
    too_long(a.bits() + b.bits())?;
    Ok(a * b)
}

fn too_long(bits: u64) -> Do<()> {
    match bits > 32 << 20 {
        true => Err(Stop::new(Kind::MemoryError, "")),
        false => Ok(()),
    }
}

fn factorial(run: &mut Run<'_>, args: Args) -> Do<Value> {
    let n = whole(&takes::one("math.factorial", args)?)?;
    if n.is_negative() {
        return Err(Stop::value("factorial() not defined for negative values"));
    }
    if n.bits() > 31 {
        return Err(Stop::new(
            Kind::OverflowError,
            "factorial() argument should not exceed 2147483647",
        ));
    }
    Ok(product(run, &BigInt::one(), &n)?.into())
}

/// `comb` and `perm`
fn picked(run: &mut Run<'_>, name: &str, args: Args) -> Do<Value> {
    let comb = name == "math.comb";
    let args = takes::some(name, args, if comb { 2 } else { 1 }, 2)?;
    if args.get(1).is_none_or(Value::is_none) && !comb {
        return factorial(run, Args::of(vec![args[0].clone()]));
    }
    let (n, mut k) = (whole(&args[0])?, whole(&args[1])?);
    if n.is_negative() {
        return Err(Stop::value("n must be a non-negative integer"));
    }
    if k.is_negative() {
        return Err(Stop::value("k must be a non-negative integer"));
    }
    if k > n {
        return Ok(0.into());
    }
    if comb {
        k = k.clone().min(&n - &k);
    }
    if k.bits() > 63 {
        let what = if comb { "min(n - k, k)" } else { "k" };
        return Err(Stop::new(
            Kind::OverflowError,
            format!("{what} must not exceed 9223372036854775807"),
        ));
    }
    let above = product(run, &(&n - &k + 1), &n)?;
    Ok(if comb {
        above / product(run, &BigInt::one(), &k)?
    } else {
        above
    }
    .into())
}

fn close(args: Args) -> Do<Value> {
    let names = ["a", "b", "rel_tol", "abs_tol"];
    let args = takes::clinic("isclose", &names, 0, 2, 2, args)?;
    let get = |n: usize, other: f64| args[n].as_ref().map_or(Ok(other), real);
    let (a, b, share, much) = (get(0, 0.0)?, get(1, 0.0)?, get(2, 1e-9)?, get(3, 0.0)?);
    if share < 0.0 || much < 0.0 {
        return Err(Stop::value("tolerances must be non-negative"));
    }
    if a == b {
        return Ok(true.into());
    }
    if a.is_infinite() || b.is_infinite() {
        return Ok(false.into());
    }
    let far = (b - a).abs();
    Ok((far <= (share * b).abs() || far <= (share * a).abs() || far <= much).into())
}

/// `gcd` and `lcm`
fn common(name: &str, args: Args, start: i64, what: fn(&BigInt, &BigInt) -> BigInt) -> Do<Value> {
    takes::no_names(name, &args)?;
    let mut out = BigInt::from(start);
    for one in &args.plain {
        let one = whole(one)?;
        too_long(out.bits() + one.bits())?;
        out = what(&out, &one);
    }
    Ok(out.abs().into())
}

/// The functions of the module, and its numbers.
pub fn function(name: &str) -> Option<Value> {
    let (name, what): (&'static str, fn(&mut Run<'_>, Args) -> Do<Value>) = match name {
        "pi" => return Some(PI.into()),
        "tau" => return Some(TAU.into()),
        "e" => return Some(E.into()),
        "inf" => return Some(f64::INFINITY.into()),
        "nan" => return Some(f64::NAN.into()),
        "sqrt" => ("sqrt", |_, args| one("math.sqrt", args, f64::sqrt, false)),
        "sin" => ("sin", |_, args| one("math.sin", args, f64::sin, false)),
        "cos" => ("cos", |_, args| one("math.cos", args, f64::cos, false)),
        "tan" => ("tan", |_, args| one("math.tan", args, f64::tan, false)),
        "asin" => ("asin", |_, args| one("math.asin", args, f64::asin, false)),
        "acos" => ("acos", |_, args| one("math.acos", args, f64::acos, false)),
        "atan" => ("atan", |_, args| one("math.atan", args, f64::atan, false)),
        "exp" => ("exp", |_, args| one("math.exp", args, f64::exp, true)),
        "fabs" => ("fabs", |_, args| one("math.fabs", args, f64::abs, false)),
        "degrees" => ("degrees", |_, args| {
            Ok((real(&takes::one("math.degrees", args)?)? * (180.0 / PI)).into())
        }),
        "radians" => ("radians", |_, args| {
            Ok((real(&takes::one("math.radians", args)?)? * (PI / 180.0)).into())
        }),
        "atan2" => ("atan2", |_, args| {
            let (y, x) = two("math.atan2", args)?;
            Ok(y.atan2(x).into())
        }),
        "copysign" => ("copysign", |_, args| {
            let (x, y) = two("math.copysign", args)?;
            Ok(x.copysign(y).into())
        }),
        "floor" => ("floor", |_, args| cut("math.floor", args, f64::floor)),
        "ceil" => ("ceil", |_, args| cut("math.ceil", args, f64::ceil)),
        "trunc" => ("trunc", |_, args| cut("math.trunc", args, f64::trunc)),
        "log" => ("log", |run, args| {
            let args = takes::some("math.log", args, 1, 2)?;
            let x = log(&args[0], f64::ln, LN_2)?;
            match args.get(1) {
                Some(base) => {
                    let base = log(base, f64::ln, LN_2)?;
                    work::binary(run, Op::Div, &x.into(), &base.into(), false)
                }
                None => Ok(x.into()),
            }
        }),
        "log2" => ("log2", |_, args| {
            Ok(log(&takes::one("math.log2", args)?, f64::log2, 1.0)?.into())
        }),
        "log10" => ("log10", |_, args| {
            Ok(log(&takes::one("math.log10", args)?, f64::log10, 2f64.log10())?.into())
        }),
        "hypot" => ("hypot", |_, args| {
            takes::no_names("math.hypot", &args)?;
            let all = args.plain.iter().map(real).collect::<Do<Vec<f64>>>()?;
            Ok(length(&all).into())
        }),
        "dist" => ("dist", |run, args| {
            let args = takes::some("math.dist", args, 2, 2)?;
            let mut numbers =
                |one: &Value| -> Do<Vec<f64>> { all_of(run, one)?.iter().map(real).collect() };
            let (a, b) = (numbers(&args[0])?, numbers(&args[1])?);
            if a.len() != b.len() {
                return Err(Stop::value(
                    "both points must have the same number of dimensions",
                ));
            }
            let far: Vec<f64> = a.iter().zip(&b).map(|(a, b)| a - b).collect();
            Ok(length(&far).into())
        }),
        "comb" => ("comb", |run, args| picked(run, "math.comb", args)),
        "perm" => ("perm", |run, args| picked(run, "math.perm", args)),
        "factorial" => ("factorial", factorial),
        "gcd" => ("gcd", |_, args| {
            common("math.gcd", args, 0, |a, b| a.gcd(b))
        }),
        "lcm" => ("lcm", |_, args| {
            common("math.lcm", args, 1, |a, b| a.lcm(b))
        }),
        "prod" => ("prod", |run, args| {
            let args = takes::clinic("prod", &["", "start"], 1, 1, 1, args)?;
            let mut out = args[1].clone().unwrap_or(Value::Int(1));
            for one in all_of(run, args[0].as_ref().unwrap_or(&Value::None))? {
                run.step()?;
                out = work::binary(run, Op::Mul, &out, &one, false)?;
            }
            Ok(out)
        }),
        "isqrt" => ("isqrt", |_, args| {
            let n = whole(&takes::one("math.isqrt", args)?)?;
            if n.is_negative() {
                return Err(Stop::value("isqrt() argument must be nonnegative"));
            }
            Ok(if n.is_zero() { n } else { n.sqrt() }.into())
        }),
        "isclose" => ("isclose", |_, args| close(args)),
        "isinf" => ("isinf", |_, args| {
            Ok(real(&takes::one("math.isinf", args)?)?.is_infinite().into())
        }),
        "isnan" => ("isnan", |_, args| {
            Ok(real(&takes::one("math.isnan", args)?)?.is_nan().into())
        }),
        _ => return None,
    };
    Some(native(name, Kind::Builtin, what))
}
