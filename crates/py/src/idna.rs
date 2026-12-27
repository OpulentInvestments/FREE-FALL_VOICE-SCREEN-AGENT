//! `text.encode("idna")`: the name of a host in the plain letters by which computers call it (RFC 3490 and 3492).

use crate::text::{Str, normal};

/// None where Python raises an error: a part is empty or too long, or holds what no name may hold.
pub fn encode(name: &str) -> Option<String> {
    let mut parts: Vec<&str> = if name.is_ascii() {
        name.split('.').collect()
    } else {
        name.split(['.', '\u{3002}', '\u{ff0e}', '\u{ff61}'])
            .collect()
    };
    // The end of a name may be a dot
    let dot = parts.last().is_some_and(|last| last.is_empty());
    if dot {
        parts.pop();
    }
    let all: Option<Vec<String>> = parts.into_iter().map(part).collect();
    Some(all?.join(".") + if dot && !name.is_empty() { "." } else { "" })
}

fn part(text: &str) -> Option<String> {
    let whole = |text: String| (!text.is_empty() && text.len() < 64).then_some(text);
    if text.is_ascii() {
        return whole(text.to_owned());
    }
    let text = prepared(text)?;
    if text.is_ascii() {
        return whole(text);
    }
    if text.starts_with("xn--") {
        return None;
    }
    whole(format!("xn--{}", puny(&text)?))
}

/// One spelling for all that look the same: `nameprep`
fn prepared(text: &str) -> Option<String> {
    let nothing = |c: char| matches!(c, '\u{ad}' | '\u{34f}' | '\u{1806}' | '\u{180b}'..='\u{180d}' | '\u{200b}'..='\u{200d}' | '\u{2060}' | '\u{fe00}'..='\u{fe0f}' | '\u{feff}');
    let kept: String = text.chars().filter(|c| !nothing(*c)).collect();
    let folded = normal::nfkc(&kept.casefold());
    let text = normal::nfkc(&folded.casefold());
    let bad = |c: char| {
        c.is_control()
            || !c.is_ascii() && c.is_whitespace()
            || matches!(c, '\u{6dd}' | '\u{70f}' | '\u{180e}' | '\u{200e}' | '\u{200f}' | '\u{202a}'..='\u{202e}' | '\u{2061}'..='\u{206f}' | '\u{2ff0}'..='\u{2ffb}'
                | '\u{340}' | '\u{341}' | '\u{e000}'..='\u{f8ff}' | '\u{fdd0}'..='\u{fdef}' | '\u{fff9}'..='\u{ffff}' | '\u{e0001}'..='\u{e007f}' | '\u{f0000}'..='\u{10ffff}')
    };
    if text.chars().any(bad) {
        return None;
    }
    // Hebrew and Arabic run from right to left: a name is all of one direction, and begins and ends with such a letter
    let right = |c: char| {
        matches!(c, '\u{5be}' | '\u{5c0}' | '\u{5c3}' | '\u{5d0}'..='\u{5ea}' | '\u{5f0}'..='\u{5f4}' | '\u{61b}' | '\u{61f}' | '\u{621}'..='\u{63a}' | '\u{640}'..='\u{64a}'
            | '\u{66d}'..='\u{66f}' | '\u{671}'..='\u{6d5}' | '\u{6e5}' | '\u{6e6}' | '\u{6fa}'..='\u{6fe}' | '\u{700}'..='\u{70d}' | '\u{710}' | '\u{712}'..='\u{72c}'
            | '\u{780}'..='\u{7a5}' | '\u{7b1}' | '\u{fb1d}'..='\u{fdfc}' | '\u{fe70}'..='\u{fefc}')
    };
    if text.chars().any(right) {
        let ends = [text.chars().next(), text.chars().next_back()];
        let left = |c: char| c.is_alphabetic() && !right(c);
        if text.chars().any(left) || !ends.into_iter().flatten().all(right) {
            return None;
        }
    }
    Some(text)
}

const BASE: u32 = 36;

fn thresh(k: u32, bias: u32) -> u32 {
    k.saturating_sub(bias).clamp(1, 26)
}

fn adapted(delta: u32, many: u32, first: bool) -> u32 {
    let mut delta = if first { delta / 700 } else { delta / 2 };
    delta += delta / many;
    let mut k = 0;
    while delta > 455 {
        delta /= 35;
        k += BASE;
    }
    k + 36 * delta / (delta + 38)
}

/// The letters that are not plain ones come behind the others as numbers.
fn puny(text: &str) -> Option<String> {
    let all: Vec<u32> = text.chars().map(u32::from).collect();
    let mut out: String = text.chars().filter(char::is_ascii).collect();
    let basic = out.len() as u32;
    if basic > 0 {
        out.push('-');
    }
    let (mut next, mut delta, mut bias, mut done) = (128u32, 0u32, 72u32, basic);
    while (done as usize) < all.len() {
        let least = all.iter().copied().filter(|c| *c >= next).min()?;
        delta = delta.checked_add((least - next).checked_mul(done + 1)?)?;
        next = least;
        for c in &all {
            if *c < next {
                delta = delta.checked_add(1)?;
            }
            if *c != next {
                continue;
            }
            let (mut rest, mut k) = (delta, BASE);
            loop {
                let t = thresh(k, bias);
                if rest < t {
                    break;
                }
                out.push(letter(t + (rest - t) % (BASE - t)));
                rest = (rest - t) / (BASE - t);
                k += BASE;
            }
            out.push(letter(rest));
            bias = adapted(delta, done + 1, done == basic);
            delta = 0;
            done += 1;
        }
        delta += 1;
        next += 1;
    }
    Some(out)
}

fn letter(n: u32) -> char {
    let n = n as u8;
    char::from(if n < 26 { b'a' + n } else { b'0' + n - 26 })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_become_plain_letters() {
        for (name, plain) in [
            ("example.com", Some("example.com")),
            ("Example.com.", Some("Example.com.")),
            ("bücher.example", Some("xn--bcher-kva.example")),
            ("BÜCHER.example", Some("xn--bcher-kva.example")),
            ("straße.example", Some("strasse.example")),
            ("உதாரணம்.example", Some("xn--zkc6cc5bi7f6e.example")),
            ("例え。テスト", Some("xn--r8jz45g.xn--zckzah")),
            ("مثال.example", Some("xn--mgbh0fb.example")),
            ("a..b", None),
            ("", Some("")),
            ("ü\u{202e}.example", None),
        ] {
            assert_eq!(encode(name).as_deref(), plain, "{name}");
        }
        assert_eq!(encode(&"a".repeat(64)), None);
    }
}
