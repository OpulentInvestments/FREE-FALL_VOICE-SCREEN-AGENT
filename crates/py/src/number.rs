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

/// `repr(x)`: the shortest digits that give the same number again, always with a point or an exponent.
pub fn repr(x: f64) -> String {
    if x.is_nan() {
        return "nan".into();
    }
    if x.is_infinite() {
        return if x > 0.0 { "inf".into() } else { "-inf".into() };
    }
    let mut shown = format!("{x:e}");
    if shown.len() > 16 {
        // Two texts of this length can stand for the number. Python takes the closer one, and the even one when both are as close
        let digits = shown
            .bytes()
            .take_while(|b| *b != b'e')
            .filter(u8::is_ascii_digit)
            .count();
        let close = format!("{x:.*e}", digits - 1);
        if close.parse() == Ok(x) {
            shown = close;
        }
    }
    let (digits, power) = shown.split_once('e').unwrap_or((&shown, "0"));
    let power: i32 = power.parse().unwrap_or(0);
    if (-4..16).contains(&power) {
        plain(digits, power)
    } else {
        let sign = if power < 0 { '-' } else { '+' };
        format!("{digits}e{sign}{:02}", power.abs())
    }
}

/// `1.2345` and 2 → `123.45`, always with a point.
fn plain(shown: &str, power: i32) -> String {
    let (sign, shown) = match shown.strip_prefix('-') {
        Some(rest) => ("-", rest),
        None => ("", shown),
    };
    let digits = shown.replace('.', "");
    let point = power + 1;
    if point <= 0 {
        return format!("{sign}0.{}{digits}", "0".repeat(-point as usize));
    }
    let point = point as usize;
    if digits.len() <= point {
        return format!("{sign}{digits}{}.0", "0".repeat(point - digits.len()));
    }
    format!("{sign}{}.{}", &digits[..point], &digits[point..])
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
        if at > 0 && (digits.len() - at).is_multiple_of(3) {
            out.push(',');
        }
        out.push(c);
    }
    if n < 0 { format!("-{out}") } else { out }
}
