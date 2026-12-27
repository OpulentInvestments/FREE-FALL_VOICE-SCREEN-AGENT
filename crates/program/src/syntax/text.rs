//! Numbers and texts as they are written in a program.

use super::{
    ast::{Constant, E, Ex, Expr},
    make::{Got, e, many},
    parse::{Parser, Read},
    token::Wrong,
};
use crate::number::{MORE, TOO_LONG};
use num_bigint::BigInt;
use std::rc::Rc;

type Gives = Read<Option<Got>>;

/// What a number means.
pub fn number(p: &Parser, said: &str) -> Read<Constant> {
    let plain = said.replace('_', "").to_ascii_lowercase();
    for (start, base) in [("0x", 16), ("0o", 8), ("0b", 2)] {
        if let Some(digits) = plain.strip_prefix(start) {
            let n = BigInt::parse_bytes(digits.as_bytes(), base).unwrap_or_default();
            return Ok(Constant::Int(n));
        }
    }
    if let Some(digits) = plain.strip_suffix('j') {
        return Ok(Constant::Imaginary(digits.parse().unwrap_or(0.0)));
    }
    if plain.contains(['.', 'e']) {
        return Ok(Constant::Float(plain.parse().unwrap_or(0.0)));
    }
    if plain.len() > 4300 {
        let many = plain.len();
        return p.wrong_last(format!(
            "{TOO_LONG}: value has {many} digits{MORE} - Consider hexadecimal for huge integer literals to avoid decimal conversion limits."
        ));
    }
    Ok(Constant::Int(
        BigInt::parse_bytes(plain.as_bytes(), 10).unwrap_or_default(),
    ))
}

/// What the signs behind a `\` mean. The error is that of the reader for them, with its places.
fn unescaped(text: &str) -> Result<String, String> {
    let mut out = String::with_capacity(text.len());
    // Python writes everything that is not ASCII with ten signs before it looks, and tells places in that
    let mut at = 0;
    let mut chars = text.chars().peekable();
    while let Some(c) = chars.next() {
        let start = at;
        at += if c.is_ascii() { 1 } else { 10 };
        if c != '\\' {
            out.push(c);
            continue;
        }
        let wrong = |end: usize, why: &str| {
            Err(if end == start + 1 {
                format!("'unicodeescape' codec can't decode byte 0x5c in position {start}: {why}")
            } else {
                format!(
                    "'unicodeescape' codec can't decode bytes in position {start}-{}: {why}",
                    end - 1
                )
            })
        };
        let Some(c) = chars.next() else {
            return wrong(at, "\\ at end of string");
        };
        at += if c.is_ascii() { 1 } else { 10 };
        let hex = match c {
            '\n' => continue,
            '\\' | '\'' | '"' => {
                out.push(c);
                continue;
            }
            'a' => '\x07',
            'b' => '\x08',
            'f' => '\x0c',
            'n' => '\n',
            'r' => '\r',
            't' => '\t',
            'v' => '\x0b',
            '0'..='7' => {
                let mut n = c as u32 - 48;
                for _ in 0..2 {
                    let Some(d) = chars.peek().and_then(|c| c.to_digit(8)) else {
                        break;
                    };
                    chars.next();
                    at += 1;
                    n = n * 8 + d;
                }
                char::from_u32(n).unwrap_or('\u{fffd}')
            }
            'x' | 'u' | 'U' => {
                let (many, why) = match c {
                    'x' => (2, "truncated \\xXX escape"),
                    'u' => (4, "truncated \\uXXXX escape"),
                    _ => (8, "truncated \\UXXXXXXXX escape"),
                };
                let mut n = 0u32;
                for _ in 0..many {
                    let Some(d) = chars.peek().and_then(|c| c.to_digit(16)) else {
                        return wrong(at, why);
                    };
                    chars.next();
                    at += 1;
                    n = n << 4 | d;
                }
                if n > 0x10_ffff {
                    return wrong(at, "illegal Unicode character");
                }
                char::from_u32(n).unwrap_or('\u{fffd}')
            }
            'N' => {
                if chars.peek() != Some(&'{') {
                    return wrong(at, "malformed \\N character escape");
                }
                let mut name = String::new();
                chars.next();
                at += 1;
                loop {
                    let Some(c) = chars.next() else {
                        return wrong(at, "malformed \\N character escape");
                    };
                    at += 1;
                    if c == '}' {
                        break;
                    }
                    name.push(c);
                }
                match crate::signs::named(&name) {
                    Some(c) => c,
                    None => return wrong(at, "unknown Unicode character name"),
                }
            }
            other => {
                out.push('\\');
                other
            }
        };
        out.push(hex);
    }
    Ok(out)
}

fn unescaped_bytes(text: &str) -> Result<Vec<u8>, String> {
    let mut out = vec![];
    let all = text.as_bytes();
    let mut at = 0;
    while at < all.len() {
        let start = at;
        at += 1;
        if all[start] != b'\\' {
            out.push(all[start]);
            continue;
        }
        let Some(c) = all.get(at) else {
            return Err("Trailing \\ in string".into());
        };
        at += 1;
        match c {
            b'\n' => {}
            b'\\' | b'\'' | b'"' => out.push(*c),
            b'a' => out.push(7),
            b'b' => out.push(8),
            b'f' => out.push(12),
            b'n' => out.push(b'\n'),
            b'r' => out.push(b'\r'),
            b't' => out.push(b'\t'),
            b'v' => out.push(11),
            b'0'..=b'7' => {
                let mut n = u32::from(c - b'0');
                for _ in 0..2 {
                    let Some(d) = all.get(at).and_then(|c| (*c as char).to_digit(8)) else {
                        break;
                    };
                    at += 1;
                    n = n * 8 + d;
                }
                out.push(n as u8);
            }
            b'x' => {
                let digits = text.get(at..at + 2);
                match digits.and_then(|two| u8::from_str_radix(two, 16).ok()) {
                    Some(b) => out.push(b),
                    None => return Err(format!("invalid \\x escape at position {start}")),
                }
                at += 2;
            }
            other => out.extend([b'\\', *other]),
        }
    }
    Ok(out)
}

/// The text between the braces, when it is to be shown, and the text around it.
fn decoded(p: &Parser, raw: bool, text: &str) -> Read<Rc<str>> {
    if raw || !text.contains('\\') {
        return Ok(text.into());
    }
    match unescaped(text) {
        Ok(text) => Ok(text.into()),
        Err(why) => p.wrong_last(format!("(unicode error) {why}")),
    }
}

fn constant(line: u32, end: u32, what: Constant) -> E {
    Rc::new(Expr {
        line,
        end,
        what: Ex::Const(what),
    })
}

fn give(e: E) -> Gives {
    Ok(Some(Got::E(e)))
}

/// `'…'`, `r"…"`, `b'…'`
pub fn string(p: &mut Parser, start: usize, _: &[Got]) -> Gives {
    let token = p.tokens[start].clone();
    let said = &*token.text;
    let quote = said.find(['\'', '"']).unwrap_or(0);
    let kind = said[..quote].to_ascii_lowercase();
    let (raw, bytes) = (kind.contains('r'), kind.contains('b'));
    let inner = &said[quote..];
    let size = if inner.len() >= 6 && inner.as_bytes()[1] == inner.as_bytes()[0] {
        3
    } else {
        1
    };
    let inner = &inner[size..inner.len() - size];
    let what = if bytes {
        if !inner.is_ascii() {
            return p.wrong(
                token.line,
                "bytes can only contain ASCII literal characters",
            );
        }
        let all = if raw {
            Ok(inner.as_bytes().to_vec())
        } else {
            unescaped_bytes(inner)
        };
        match all {
            Ok(all) => Constant::Bytes(Rc::new(all)),
            Err(why) => return p.wrong_last(format!("(value error) {why}")),
        }
    } else {
        Constant::Str(decoded(p, raw, inner)?)
    };
    give(constant(token.line, token.end_line, what))
}

/// A piece of the text of an f-string. What its signs mean is found out when all of it is there: only its beginning says how it is read.
pub fn part(p: &mut Parser, start: usize, _: &[Got]) -> Gives {
    let token = &p.tokens[start];
    let what = Constant::Str(token.text.clone());
    give(constant(token.line, token.end_line, what))
}

pub fn format_part(p: &mut Parser, start: usize, _: &[Got]) -> Gives {
    let token = &p.tokens[start];
    let (line, end) = (token.line, token.end_line);
    let text = decoded(p, false, &token.text)?;
    give(constant(line, end, Constant::Str(text)))
}

/// `!r`
pub fn conversion(p: &mut Parser, _: usize, g: &[Got]) -> Gives {
    let (Got::Token(mark), Got::Token(name)) = (&g[0], &g[1]) else {
        return Ok(None);
    };
    let (mark, name) = (&p.tokens[*mark], &p.tokens[*name]);
    if mark.line != name.line || mark.end_col != name.col {
        return Err(Wrong {
            line: mark.line,
            why: "f-string: conversion type must come right after the exclamation mark".into(),
        });
    }
    Ok(Some(Got::Shown(Box::new(g[1].clone()), mark.shows.clone())))
}

/// `:.2f`
pub fn format_spec(p: &mut Parser, start: usize, g: &[Got]) -> Gives {
    let token = &p.tokens[start];
    let parts: Vec<E> = many(&g[1]).iter().map(e).collect();
    // One empty text is no text at all
    let parts = parts
        .into_iter()
        .filter(|one| !matches!(&one.what, Ex::Const(Constant::Str(text)) if text.is_empty()))
        .collect();
    let spec = Rc::new(Expr {
        line: token.line,
        end: token.line,
        what: Ex::Joined(merged(parts)),
    });
    Ok(Some(Got::Shown(
        Box::new(Got::E(spec)),
        token.shows.clone(),
    )))
}

/// `{x!r:>10}`, and `{x=}`, which shows its own text as well.
pub fn formatted(p: &mut Parser, start: usize, g: &[Got]) -> Gives {
    let line = p.tokens[start].line;
    let mut how = None;
    let mut shows = None;
    if let Got::Shown(name, text) = &g[2] {
        let said = p.said(name);
        if !matches!(&*said, "s" | "r" | "a") {
            let shown = crate::show::quoted(&said);
            return p.wrong(
                p.line(name),
                format!(
                    "f-string: invalid conversion character {shown}: expected 's', 'r', or 'a'"
                ),
            );
        }
        how = said.chars().next();
        shows.clone_from(text);
    }
    let debug = !matches!(g[1], Got::No);
    let mut spec = None;
    if let Got::Shown(one, text) = &g[3] {
        spec = Some(e(one));
        if how.is_none() {
            shows.clone_from(text);
        }
    } else if debug && how.is_none() {
        how = Some('r');
        if let Got::Token(n) = &g[4] {
            shows.clone_from(&p.tokens[*n].shows);
        }
    }
    let end = p.tokens[p.mark - 1].end_line;
    let value = Rc::new(Expr {
        line,
        end,
        what: Ex::Formatted(e(&g[0]), how, spec),
    });
    if !debug {
        return give(value);
    }
    let text = constant(line, end, Constant::Str(shows.unwrap_or_default()));
    give(Rc::new(Expr {
        line,
        end,
        what: Ex::Joined(vec![text, value]),
    }))
}

/// All of an f-string.
pub fn joined(p: &mut Parser, start: usize, g: &[Got]) -> Gives {
    let first = &p.tokens[start];
    let (line, raw) = (first.line, first.text.to_ascii_lowercase().contains('r'));
    let end = p.tokens[p.mark - 1].end_line;
    let mut parts = vec![];
    for one in many(&g[1]) {
        let one = e(one);
        match &one.what {
            Ex::Const(Constant::Str(text)) => {
                let text = match &**text {
                    "{{" => "{".into(),
                    "}}" => "}".into(),
                    _ => decoded(p, raw, text)?,
                };
                parts.push(constant(one.line, one.end, Constant::Str(text)));
            }
            // `{x=}`: its text and its value
            Ex::Joined(two) => parts.extend(two.iter().cloned()),
            _ => parts.push(one),
        }
    }
    give(Rc::new(Expr {
        line,
        end,
        what: Ex::Joined(parts),
    }))
}

/// Texts that stand behind each other are one.
fn merged(parts: Vec<E>) -> Vec<E> {
    let mut out: Vec<E> = vec![];
    for one in parts {
        if let Ex::Const(Constant::Str(text)) = &one.what {
            if text.is_empty() {
                continue;
            }
            if let Some(last) = out.last_mut()
                && let Ex::Const(Constant::Str(before)) = &last.what
            {
                let text = Constant::Str(format!("{before}{text}").into());
                *last = constant(last.line, one.end, text);
                continue;
            }
        }
        out.push(one);
    }
    out
}

/// Several texts one behind the other: `'a' "b" f'{c}'`.
pub fn strings(p: &mut Parser, _: usize, g: &[Got]) -> Gives {
    let all: Vec<E> = many(&g[0]).iter().map(e).collect();
    let bytes = |one: &E| matches!(one.what, Ex::Const(Constant::Bytes(_)));
    if all.iter().any(bytes) != all.iter().all(bytes) {
        return p.wrong_last("cannot mix bytes and nonbytes literals");
    }
    let (Some(first), Some(last)) = (all.first(), all.last()) else {
        return Ok(None);
    };
    let (line, end) = (first.line, last.end);
    if all.len() == 1 && !matches!(first.what, Ex::Joined(_)) {
        return give(first.clone());
    }
    if bytes(first) {
        let mut out = vec![];
        for one in &all {
            if let Ex::Const(Constant::Bytes(some)) = &one.what {
                out.extend_from_slice(some);
            }
        }
        return give(constant(line, end, Constant::Bytes(Rc::new(out))));
    }
    let mut parts = vec![];
    let mut plain = true;
    for one in &all {
        match &one.what {
            Ex::Joined(some) => {
                plain = false;
                parts.extend(some.iter().cloned());
            }
            _ => parts.push(one.clone()),
        }
    }
    let mut parts = merged(parts);
    if plain {
        let one = parts
            .pop()
            .unwrap_or_else(|| constant(line, end, Constant::Str("".into())));
        let Ex::Const(what) = &one.what else {
            return Ok(None);
        };
        return give(constant(line, end, what.clone()));
    }
    give(Rc::new(Expr {
        line,
        end,
        what: Ex::Joined(parts),
    }))
}
