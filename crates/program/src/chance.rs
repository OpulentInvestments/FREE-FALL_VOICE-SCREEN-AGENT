//! The module `random`: after the same `seed` it gives the same numbers as Python, because it is the same Mersenne Twister.

use crate::{
    calls::{Args, Takes},
    kind::Kind,
    lists::{self, all_of},
    machine::Run,
    number::{Op, big, binary, small},
    streams::{State, Stream},
    takes,
    value::{Do, Stop, Value},
    work,
};
use num_bigint::{BigInt, BigUint, Sign};
use num_traits::{Signed, ToPrimitive, Zero};
use sha2::{Digest, Sha512};
use std::hash::{BuildHasher, RandomState};

const N: usize = 624;
const M: usize = 397;

pub struct Chance {
    all: [u32; N],
    at: usize,
    /// The second of two numbers that `gauss` makes at once.
    next: Option<f64>,
}

impl Chance {
    /// Numbers that nobody knows before.
    pub fn new() -> Chance {
        let mut chance = Chance {
            all: [0; N],
            at: N,
            next: None,
        };
        let key: Vec<u32> = (0..8)
            .map(|n| RandomState::new().hash_one(n) as u32)
            .collect();
        chance.begin(&key);
        chance
    }

    fn begin_with(&mut self, seed: u32) {
        self.all[0] = seed;
        for n in 1..N {
            let last = self.all[n - 1];
            self.all[n] = 1_812_433_253u32
                .wrapping_mul(last ^ last >> 30)
                .wrapping_add(n as u32);
        }
        self.at = N;
    }

    fn begin(&mut self, key: &[u32]) {
        self.begin_with(19_650_218);
        let (mut i, mut j) = (1, 0);
        let turn = |all: &mut [u32; N], i: &mut usize| {
            *i += 1;
            if *i >= N {
                all[0] = all[N - 1];
                *i = 1;
            }
        };
        for _ in 0..N.max(key.len()) {
            let last = self.all[i - 1];
            self.all[i] = (self.all[i] ^ (last ^ last >> 30).wrapping_mul(1_664_525))
                .wrapping_add(key[j])
                .wrapping_add(j as u32);
            turn(&mut self.all, &mut i);
            j = (j + 1) % key.len();
        }
        for _ in 0..N - 1 {
            let last = self.all[i - 1];
            self.all[i] = (self.all[i] ^ (last ^ last >> 30).wrapping_mul(1_566_083_941))
                .wrapping_sub(i as u32);
            turn(&mut self.all, &mut i);
        }
        self.all[0] = 0x8000_0000;
        self.next = None;
    }

    fn word(&mut self) -> u32 {
        if self.at >= N {
            for n in 0..N {
                let y = self.all[n] & 0x8000_0000 | self.all[(n + 1) % N] & 0x7fff_ffff;
                let odd = if y & 1 == 1 { 0x9908_b0df } else { 0 };
                self.all[n] = self.all[(n + M) % N] ^ y >> 1 ^ odd;
            }
            self.at = 0;
        }
        let mut y = self.all[self.at];
        self.at += 1;
        y ^= y >> 11;
        y ^= y << 7 & 0x9d2c_5680;
        y ^= y << 15 & 0xefc6_0000;
        y ^ y >> 18
    }

    /// From 0 up to 1.
    fn part(&mut self) -> f64 {
        let (a, b) = (self.word() >> 5, self.word() >> 6);
        (f64::from(a) * 67_108_864.0 + f64::from(b)) * (1.0 / 9_007_199_254_740_992.0)
    }

    fn bits(&mut self, mut many: u64) -> BigUint {
        let mut words = vec![];
        while many > 0 {
            let word = self.word();
            words.push(if many < 32 { word >> (32 - many) } else { word });
            many = many.saturating_sub(32);
        }
        BigUint::new(words)
    }

    /// One of the numbers below this one.
    fn below(&mut self, most: &BigInt) -> BigInt {
        let bits = most.bits();
        loop {
            let one = BigInt::from(self.bits(bits));
            if one < *most {
                return one;
            }
        }
    }

    fn place(&mut self, size: usize) -> usize {
        self.below(&size.into()).to_usize().unwrap_or(0)
    }
}

fn index(value: &Value) -> Do<BigInt> {
    big(value)
        .map(|n| n.into_owned())
        .ok_or_else(|| takes::no_whole(value))
}

fn seed(run: &mut Run<'_>, args: Args) -> Do<Value> {
    let args = Takes::new("Random.seed", "self, a=None, version=2").bind(args)?;
    let n = match &args[0] {
        Value::None => {
            run.chance = Chance::new();
            return Ok(Value::None);
        }
        Value::Float(_) => BigInt::from(crate::compare::hash(&args[0])? as u64),
        Value::Str(_) | Value::Bytes(_) => {
            let mut bytes = match &args[0] {
                Value::Str(text) => text.as_str().as_bytes().to_vec(),
                Value::Bytes(all) => all.to_vec(),
                _ => vec![],
            };
            let hash = Sha512::digest(&bytes);
            bytes.extend_from_slice(&hash);
            BigInt::from_bytes_be(Sign::Plus, &bytes)
        }
        one => match big(one) {
            Some(n) => n.abs(),
            None => {
                return Err(Stop::kind(
                    "The only supported seed types are:\nNone, int, float, str, bytes, and bytearray.",
                ));
            }
        },
    };
    let words = n.magnitude().to_u32_digits();
    run.chance
        .begin(if words.is_empty() { &[0] } else { &words });
    Ok(Value::None)
}

/// `randrange`. `None`: this was not said.
fn range(run: &mut Run<'_>, start: &Value, stop: &Value, step: Option<&Value>) -> Do<Value> {
    let first = index(start)?;
    if stop.is_none() {
        if step.is_some() {
            return Err(Stop::kind("Missing a non-None stop argument"));
        }
        if !first.is_positive() {
            return Err(Stop::value("empty range for randrange()"));
        }
        return Ok(run.chance.below(&first).into());
    }
    let width = index(stop)? - &first;
    let one = Value::Int(1);
    let step = step.unwrap_or(&one);
    let by = index(step)?;
    if by == 1.into() {
        if !width.is_positive() {
            return Err(Stop::value(format!(
                "empty range in randrange({start:?}, {stop:?})"
            )));
        }
        return Ok((first + run.chance.below(&width)).into());
    }
    if by.is_zero() {
        return Err(Stop::value("zero step for randrange()"));
    }
    let more = if by.is_positive() { &by - 1 } else { &by + 1 };
    let many = num_integer::Integer::div_floor(&(width + more), &by);
    if !many.is_positive() {
        return Err(Stop::value(format!(
            "empty range in randrange({start:?}, {stop:?}, {step:?})"
        )));
    }
    Ok((first + by * run.chance.below(&many)).into())
}

fn size(value: &Value) -> Do<usize> {
    crate::spec::size(value)
}

fn sample(run: &mut Run<'_>, args: Args) -> Do<Value> {
    let args = Takes::new("Random.sample", "self, population, k, *, counts=None").bind(args)?;
    let from = &args[0];
    let sequence = matches!(
        from,
        Value::List(_)
            | Value::Tuple(_)
            | Value::Str(_)
            | Value::Range(_)
            | Value::Deque(_)
            | Value::Bytes(_)
    ) || crate::compare::tuple(from).is_some();
    if !sequence {
        return Err(Stop::kind(
            "Population must be a sequence.  For dicts or sets, use sorted(d).",
        ));
    }
    let many = size(from)?;
    if !args[2].is_none() {
        let mut sums = sums(run, &args[2])?;
        if sums.len() != many {
            return Err(Stop::value(
                "The number of counts does not match the population",
            ));
        }
        let total = sums.pop().unwrap_or(Value::Int(0));
        if !total.is_whole() {
            return Err(Stop::kind("Counts must be integers"));
        }
        let total = usize::try_from(takes::index(&total)?)
            .map_err(|_| Stop::value("Counts must be non-negative"))?;
        let mut out = vec![];
        for n in picks(run, total, &args[1])? {
            let at = behind(&sums, &n.into(), sums.len())?;
            out.push(lists::at(run, from, &at.into())?);
        }
        return Ok(Value::list(out));
    }
    let mut out = vec![];
    for n in picks(run, many, &args[1])? {
        out.push(lists::at(run, from, &n.into())?);
    }
    Ok(Value::list(out))
}

/// So many different places out of these.
fn picks(run: &mut Run<'_>, many: usize, k: &Value) -> Do<Vec<usize>> {
    if !k.is_whole() && !matches!(k, Value::Float(_)) {
        return Err(crate::compare::unordered("<=", &Value::Int(0), k));
    }
    if !k.is_whole() {
        return Err(Stop::kind(
            "can't multiply sequence by non-int of type 'float'",
        ));
    }
    let Some(k) = small(k)
        .and_then(|k| usize::try_from(k).ok())
        .filter(|k| *k <= many)
    else {
        return Err(Stop::value("Sample larger than population or is negative"));
    };
    let mut few = 21usize;
    if k > 5 {
        let power = ((k * 3) as f64).ln() / 4f64.ln();
        few += 4usize.saturating_pow(power.ceil() as u32);
    }
    let mut out = Vec::with_capacity(k);
    if many <= few {
        let mut pool: Vec<usize> = (0..many).collect();
        for n in 0..k {
            run.step()?;
            let at = run.chance.place(many - n);
            out.push(pool[at]);
            pool[at] = pool[many - n - 1];
        }
    } else {
        let mut taken = std::collections::HashSet::new();
        for _ in 0..k {
            run.step()?;
            let mut at = run.chance.place(many);
            while !taken.insert(at) {
                at = run.chance.place(many);
            }
            out.push(at);
        }
    }
    Ok(out)
}

/// `list(itertools.accumulate(all))`
fn sums(run: &mut Run<'_>, all: &Value) -> Do<Vec<Value>> {
    let mut out: Vec<Value> = vec![];
    for one in all_of(run, all)? {
        let sum = match out.last() {
            Some(last) => work::binary(run, Op::Add, last, &one, false)?,
            None => one,
        };
        out.push(sum);
    }
    Ok(out)
}

/// `bisect(all, one, 0, high)`
fn behind(all: &[Value], one: &Value, mut high: usize) -> Do<usize> {
    let mut low = 0;
    while low < high {
        let middle = (low + high) / 2;
        if crate::compare::less(one, &all[middle])? {
            high = middle;
        } else {
            low = middle + 1;
        }
    }
    Ok(low)
}

fn choices(run: &mut Run<'_>, args: Args) -> Do<Value> {
    let takes = Takes::new(
        "Random.choices",
        "self, population, weights=None, *, cum_weights=None, k=1",
    );
    let args = takes.bind(args)?;
    let (from, weights) = (&args[0], &args[1]);
    let many = size(from)?;
    let k = |value: &Value| -> Do<usize> {
        let k = usize::try_from(takes::index(value)?).unwrap_or(0);
        work::roomy_for(k)?;
        Ok(k)
    };
    let mut out = vec![];
    if args[2].is_none() && weights.is_none() {
        for _ in 0..k(&args[3])? {
            run.step()?;
            let at = (run.chance.part() * many as f64).floor() as i64;
            out.push(lists::at(run, from, &at.into())?);
        }
        return Ok(Value::list(out));
    }
    let sums = if args[2].is_none() {
        if weights.is_whole() {
            return Err(Stop::kind(format!(
                "The number of choices must be a keyword argument: k={weights:?}"
            )));
        }
        sums(run, weights)?
    } else if weights.is_none() {
        all_of(run, &args[2])?
    } else {
        return Err(Stop::kind(
            "Cannot specify both weights and cumulative weights",
        ));
    };
    if sums.len() != many {
        return Err(Stop::value(
            "The number of weights does not match the population",
        ));
    }
    let Some(last) = sums.last() else {
        return Err(Stop::new(Kind::IndexError, "list index out of range"));
    };
    let total = match binary(Op::Add, last, &Value::Float(0.0)) {
        Some(total) => crate::plain::float(&total?)?,
        None => return Err(Stop::kind("weights have to be numbers")),
    };
    if total <= 0.0 {
        return Err(Stop::value("Total of weights must be greater than zero"));
    }
    if !total.is_finite() {
        return Err(Stop::value("Total of weights must be finite"));
    }
    for _ in 0..k(&args[3])? {
        run.step()?;
        let one = Value::Float(run.chance.part() * total);
        let at = behind(&sums, &one, many - 1)?;
        out.push(lists::at(run, from, &at.into())?);
    }
    Ok(Value::list(out))
}

fn shuffle(run: &mut Run<'_>, args: Args) -> Do<Value> {
    let all = Takes::new("Random.shuffle", "self, x")
        .bind(args)?
        .remove(0);
    for n in (1..size(&all)?).rev() {
        run.step()?;
        let other = run.chance.place(n + 1);
        let (a, b) = (
            lists::at(run, &all, &n.into())?,
            lists::at(run, &all, &other.into())?,
        );
        lists::set_at(run, &all, &n.into(), b)?;
        lists::set_at(run, &all, &other.into(), a)?;
    }
    Ok(Value::None)
}

fn gauss(run: &mut Run<'_>, args: Args) -> Do<Value> {
    let args = Takes::new("Random.gauss", "self, mu=0.0, sigma=1.0").bind(args)?;
    let one = match run.chance.next.take() {
        Some(one) => one,
        None => {
            let turn = run.chance.part() * std::f64::consts::TAU;
            let far = (-2.0 * (1.0 - run.chance.part()).ln()).sqrt();
            run.chance.next = Some(turn.sin() * far);
            turn.cos() * far
        }
    };
    let wide = work::binary(run, Op::Mul, &Value::Float(one), &args[1], false)?;
    work::binary(run, Op::Add, &args[0], &wide, false)
}

/// The functions of the module.
pub fn function(name: &str) -> Option<Value> {
    let way = |name: &str, what: fn(&mut Run<'_>, Args) -> Do<Value>| Value::method(name, what);
    Some(match name {
        "random" => Value::builtin("Random.random", |run, args| {
            takes::nothing("Random.random", &args)?;
            Ok(run.chance.part().into())
        }),
        "seed" => way("Random.seed", seed),
        "randrange" => way("Random.randrange", |run, args| {
            let takes = Takes::new("Random.randrange", "self, start, stop=None, step=...");
            let args = takes.bind(args)?;
            let step = Some(&args[2]).filter(|step| !matches!(step, Value::Unset | Value::None));
            range(run, &args[0], &args[1], step)
        }),
        "randint" => way("Random.randint", |run, args| {
            let args = Takes::new("Random.randint", "self, a, b").bind(args)?;
            let stop = work::binary(run, Op::Add, &args[1], &Value::Int(1), false)?;
            range(run, &args[0], &stop, None)
        }),
        "choice" => way("Random.choice", |run, args| {
            let all = Takes::new("Random.choice", "self, seq")
                .bind(args)?
                .remove(0);
            match size(&all)? {
                0 => Err(Stop::new(
                    Kind::IndexError,
                    "Cannot choose from an empty sequence",
                )),
                n => {
                    let at = run.chance.place(n);
                    lists::at(run, &all, &at.into())
                }
            }
        }),
        "shuffle" => way("Random.shuffle", shuffle),
        "uniform" => way("Random.uniform", |run, args| {
            let args = Takes::new("Random.uniform", "self, a, b").bind(args)?;
            let width = work::binary(run, Op::Sub, &args[1], &args[0], false)?;
            let part = Value::Float(run.chance.part());
            let far = work::binary(run, Op::Mul, &width, &part, false)?;
            work::binary(run, Op::Add, &args[0], &far, false)
        }),
        "sample" => way("Random.sample", sample),
        "choices" => way("Random.choices", choices),
        "gauss" => way("Random.gauss", gauss),
        _ => return None,
    })
}

/// `itertools.count(first, step)`, which ends after as many as a program may count.
pub fn count(_: &mut Run<'_>, args: Args) -> Do<Value> {
    let args = Takes::new("_count", "first=0, step=1").bind(args)?;
    for one in &args {
        if !one.is_number() && !matches!(one, Value::Complex(_)) {
            return Err(Stop::kind("a number is required"));
        }
    }
    Ok(Stream::value(
        Kind::Islice,
        State::Count(args[0].clone(), args[1].clone(), work::MOST),
    ))
}
