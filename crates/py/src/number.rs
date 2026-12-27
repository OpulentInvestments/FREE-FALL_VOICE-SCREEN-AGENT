//! Numbers as Python writes and rounds them.

/// `round(x)`: a half goes to the even neighbour.
pub fn round(x: f64) -> i64 {
    x.round_ties_even() as i64
}

/// `round(x, digits)`
pub fn round_to(x: f64, digits: usize) -> f64 {
    if x.is_finite() {
        format!("{x:.digits$}").parse().unwrap_or(x)
    } else {
        x
    }
}

/// `sum(…)` of numbers with a point. Since 3.12 Python keeps what gets lost with each step, and adds it at the end.
pub fn sum(all: impl IntoIterator<Item = f64>) -> f64 {
    let (mut sum, mut lost) = (0.0f64, 0.0f64);
    for one in all {
        let next = sum + one;
        lost += if sum.abs() >= one.abs() {
            (sum - next) + one
        } else {
            (one - next) + sum
        };
        sum = next;
    }
    if lost.is_finite() { sum + lost } else { sum }
}

/// Of two shortest numbers that are equally near Python takes the one with the even last digit, and Rust the larger one. Writing with a number of
/// places does take the even one: `written` is that way of writing.
fn even(x: f64, shown: String, written: impl Fn(usize) -> String) -> String {
    let digits = shown.split('e').next().unwrap_or("");
    let Some((_, places)) = digits.split_once('.') else {
        return shown;
    };
    let other = written(places.len());
    if other.parse() == Ok(x) { other } else { shown }
}

/// `repr(x)`: the shortest digits that give the same number again, always with a point or an exponent.
pub fn repr(x: f64) -> String {
    if x.is_nan() {
        return "nan".into();
    }
    if x.is_infinite() {
        return if x > 0.0 { "inf".into() } else { "-inf".into() };
    }
    let shown = even(x, format!("{x:e}"), |many| format!("{x:.many$e}"));
    let (digits, power) = shown.split_once('e').unwrap_or((&shown, "0"));
    let power: i32 = power.parse().unwrap_or(0);
    if (-4..16).contains(&power) {
        let plain = even(x, format!("{x}"), |many| format!("{x:.many$}"));
        if plain.contains('.') {
            plain
        } else {
            plain + ".0"
        }
    } else {
        let sign = if power < 0 { '-' } else { '+' };
        format!("{digits}e{sign}{:02}", power.abs())
    }
}

/// `f"{x:g}"`
pub fn general(x: f64) -> String {
    general_to(x, 6)
}

/// `f"{x:.{digits}g}"`
pub fn general_to(x: f64, digits: usize) -> String {
    if !x.is_finite() {
        return repr(x);
    }
    let digits = digits.max(1);
    let shown = format!("{x:.*e}", digits - 1);
    let (digits_, power) = shown.split_once('e').unwrap_or((&shown, "0"));
    let power: i32 = power.parse().unwrap_or(0);
    let short = |text: &str| {
        if text.contains('.') {
            text.trim_end_matches('0').trim_end_matches('.').to_owned()
        } else {
            text.to_owned()
        }
    };
    if (-4..digits as i32).contains(&power) {
        short(&format!(
            "{x:.*}",
            (digits as i32 - 1 - power).max(0) as usize
        ))
    } else {
        let sign = if power < 0 { '-' } else { '+' };
        format!("{}e{sign}{:02}", short(digits_), power.abs())
    }
}

/// `f"{n:,}"`
pub fn grouped(n: i64) -> String {
    let digits = n.unsigned_abs().to_string();
    let mut out = String::new();
    for (at, c) in digits.chars().enumerate() {
        if at > 0 && (digits.len() - at) % 3 == 0 {
            out.push(',');
        }
        out.push(c);
    }
    if n < 0 { format!("-{out}") } else { out }
}
