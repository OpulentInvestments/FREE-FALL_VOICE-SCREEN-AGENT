//! What is wrong with a pattern, in the words of Python (`re/_parser.py`). What is right with it is read and used by `xenode_py::re`.

use crate::{
    kind::Kind,
    machine::too_deep,
    value::{Do, Stop},
};
use xenode_py::Str;

/// So deep may groups lie in each other.
const DEEPEST: u32 = 150;
const FLAGS: &str = "imsxauLt";

/// Reads a pattern, or what comes in its place, sign by sign. A `\` and what stands behind it are one.
struct Signs<'p> {
    all: Vec<char>,
    said: &'p str,
    /// Where the sign behind the next one stands.
    index: usize,
    next: Option<String>,
}

fn error(why: &str, said: &str, at: usize) -> Stop {
    let mut why = format!("{why} at position {at}");
    if said.contains('\n') {
        let before = said.head(at as isize);
        let line = before.matches('\n').count() + 1;
        let column = before.rfind('\n').map_or(at + 1, |n| before[n..].size());
        why += &format!(" (line {line}, column {column})");
    }
    Stop::new(Kind::PatternError, why)
}

fn is_digit(c: Option<char>) -> bool {
    c.is_some_and(|c| c.is_ascii_digit())
}

fn is_octal(c: Option<char>) -> bool {
    c.is_some_and(|c| ('0'..='7').contains(&c))
}

impl<'p> Signs<'p> {
    fn new(said: &'p str) -> Do<Signs<'p>> {
        let mut signs = Signs {
            all: said.chars().collect(),
            said,
            index: 0,
            next: None,
        };
        signs.step()?;
        Ok(signs)
    }

    fn step(&mut self) -> Do<()> {
        let Some(c) = self.all.get(self.index) else {
            self.next = None;
            return Ok(());
        };
        let mut sign = String::from(*c);
        if *c == '\\' {
            self.index += 1;
            match self.all.get(self.index) {
                Some(c) => sign.push(*c),
                None => {
                    return Err(error(
                        "bad escape (end of pattern)",
                        self.said,
                        self.all.len() - 1,
                    ));
                }
            }
        }
        self.index += 1;
        self.next = Some(sign);
        Ok(())
    }

    fn at(&self) -> usize {
        self.index - self.next.as_ref().map_or(0, |next| next.size())
    }

    fn wrong<T>(&self, why: impl AsRef<str>, back: usize) -> Do<T> {
        Err(error(
            why.as_ref(),
            self.said,
            self.at().saturating_sub(back),
        ))
    }

    fn get(&mut self) -> Do<Option<String>> {
        let this = self.next.take();
        self.step()?;
        Ok(this)
    }

    fn eat(&mut self, sign: &str) -> Do<bool> {
        if self.next.as_deref() != Some(sign) {
            return Ok(false);
        }
        self.step()?;
        Ok(true)
    }

    /// The next one, when it is a single character.
    fn char(&self) -> Option<char> {
        let mut chars = self.next.as_ref()?.chars();
        chars.next().filter(|_| chars.next().is_none())
    }

    fn some(&mut self, most: usize, base: u32) -> Do<String> {
        let mut out = String::new();
        while out.len() < most
            && let Some(c) = self.char().filter(|c| c.is_digit(base))
        {
            out.push(c);
            self.step()?;
        }
        Ok(out)
    }

    fn until(&mut self, end: &str, what: &str) -> Do<String> {
        let mut out = String::new();
        loop {
            let Some(sign) = self.get()? else {
                return match out.is_empty() {
                    true => self.wrong(format!("missing {what}"), 0),
                    false => self.wrong(format!("missing {end}, unterminated name"), out.size()),
                };
            };
            if sign == end {
                return match out.is_empty() {
                    true => self.wrong(format!("missing {what}"), 1),
                    false => Ok(out),
                };
            }
            out += &sign;
        }
    }

    fn check_name(&self, name: &str) -> Do<()> {
        let mut chars = name.chars();
        let start = |c: char| c == '_' || unicode_ident::is_xid_start(c);
        if chars.next().is_some_and(start) && chars.all(unicode_ident::is_xid_continue) {
            return Ok(());
        }
        self.wrong(
            format!("bad character in group name {}", name.repr()),
            name.size() + 1,
        )
    }

    /// `\x41`, `\u0041` and the like, which are the same everywhere. None: it is none of them.
    fn code(&mut self, sign: &str) -> Do<Option<u32>> {
        let c = sign.chars().nth(1).unwrap_or('\\');
        let size = match c {
            'x' => 2,
            'u' => 4,
            'U' => 8,
            _ => return Ok(None),
        };
        let digits = self.some(size, 16)?;
        if digits.len() < size {
            return self.wrong(
                format!("incomplete escape {sign}{digits}"),
                2 + digits.len(),
            );
        }
        let n = u32::from_str_radix(&digits, 16).unwrap_or(0);
        if n > 0x10_ffff {
            return self.wrong(format!("bad escape {sign}{digits}"), 10);
        }
        Ok(Some(n))
    }
}

/// What stood last, as far as it counts for what comes behind it.
#[derive(Clone, Copy, PartialEq)]
enum Last {
    Nothing,
    Place,
    Repeat,
    Other,
}

struct Reader<'p> {
    signs: Signs<'p>,
    verbose: bool,
    /// Whether each group is closed already. The first is all of it.
    groups: Vec<bool>,
    names: Vec<(String, usize)>,
    /// So many groups there were when the look back began.
    back: Option<usize>,
    asked: Vec<(usize, usize)>,
}

/// Whether a pattern can be read. The error is the one of Python.
pub fn check(said: &str, verbose: bool) -> Do<()> {
    let mut reader = Reader {
        signs: Signs::new(said)?,
        verbose,
        groups: vec![true],
        names: vec![],
        back: None,
        asked: vec![],
    };
    reader.ways(verbose, 0)?;
    if reader.signs.next.is_some() {
        return reader.signs.wrong("unbalanced parenthesis", 0);
    }
    for (group, at) in reader.asked {
        if group >= reader.groups.len() {
            return Err(error(&format!("invalid group reference {group}"), said, at));
        }
    }
    Ok(())
}

impl Reader<'_> {
    fn ways(&mut self, mut verbose: bool, deep: u32) -> Do<()> {
        if deep > DEEPEST {
            return Err(too_deep());
        }
        let mut first = deep == 0;
        loop {
            self.row(verbose, deep, first)?;
            if !self.signs.eat("|")? {
                return Ok(());
            }
            if deep == 0 {
                verbose = self.verbose;
            }
            first = false;
        }
    }

    fn row(&mut self, mut verbose: bool, deep: u32, first: bool) -> Do<()> {
        let mut last = Last::Nothing;
        loop {
            if matches!(self.signs.next.as_deref(), None | Some("|" | ")")) {
                return Ok(());
            }
            let this = self.signs.get()?.unwrap_or_default();
            if verbose {
                if matches!(&*this, " " | "\t" | "\n" | "\r" | "\x0b" | "\x0c") {
                    continue;
                }
                if this == "#" {
                    while self.signs.get()?.is_some_and(|c| c != "\n") {}
                    continue;
                }
            }
            last = match &*this {
                "[" => {
                    self.set()?;
                    Last::Other
                }
                "*" | "+" | "?" | "{" => self.repeat(&this, last)?,
                "^" | "$" => Last::Place,
                "(" => match self.group(&mut verbose, deep, first && last == Last::Nothing)? {
                    true => Last::Other,
                    false => last,
                },
                this if this.starts_with('\\') => self.escape(this)?,
                _ => Last::Other,
            };
        }
    }

    fn repeat(&mut self, this: &str, last: Last) -> Do<Last> {
        let here = self.signs.at();
        if this == "{" {
            if self.signs.next.as_deref() == Some("}") {
                return Ok(Last::Other);
            }
            let low = self.signs.some(usize::MAX, 10)?;
            let high = match self.signs.eat(",")? {
                true => self.signs.some(usize::MAX, 10)?,
                false => low.clone(),
            };
            if !self.signs.eat("}")? {
                self.signs.index = here;
                self.signs.step()?;
                return Ok(Last::Other);
            }
            let read = |digits: &str| match digits.parse::<u32>() {
                _ if digits.is_empty() => Ok(None),
                Ok(n) if n < u32::MAX => Ok(Some(n)),
                _ => Err(Stop::new(
                    Kind::OverflowError,
                    "the repetition number is too large",
                )),
            };
            let low = read(&low)?.unwrap_or(0);
            if let Some(high) = read(&high)?
                && high < low
            {
                let back = self.signs.at() - here;
                return self.signs.wrong("min repeat greater than max repeat", back);
            }
        }
        let back = self.signs.at() - here + this.len();
        match last {
            Last::Nothing | Last::Place => return self.signs.wrong("nothing to repeat", back),
            Last::Repeat => return self.signs.wrong("multiple repeat", back),
            Last::Other => {}
        }
        if !self.signs.eat("?")? {
            self.signs.eat("+")?;
        }
        Ok(Last::Repeat)
    }

    fn escape(&mut self, this: &str) -> Do<Last> {
        let c = this.chars().nth(1).unwrap_or('\\');
        match c {
            'A' | 'b' | 'B' | 'Z' => return Ok(Last::Place),
            'd' | 'D' | 's' | 'S' | 'w' | 'W' => return Ok(Last::Other),
            'a' | 'f' | 'n' | 'r' | 't' | 'v' => return Ok(Last::Other),
            _ => {}
        }
        if self.signs.code(this)?.is_some() {
            return Ok(Last::Other);
        }
        if c == '0' {
            self.signs.some(2, 8)?;
            return Ok(Last::Other);
        }
        if c.is_ascii_digit() {
            let mut digits = String::from(c);
            if is_digit(self.signs.char()) {
                digits += &self.signs.get()?.unwrap_or_default();
                if digits.chars().all(|c| is_octal(Some(c))) && is_octal(self.signs.char()) {
                    digits += &self.signs.get()?.unwrap_or_default();
                    if u32::from_str_radix(&digits, 8).is_ok_and(|n| n > 0o377) {
                        return self.signs.wrong(
                            format!("octal escape value \\{digits} outside of range 0-0o377"),
                            digits.len() + 1,
                        );
                    }
                    return Ok(Last::Other);
                }
            }
            let group: usize = digits.parse().unwrap_or(0);
            match self.groups.get(group) {
                Some(true) => self.look_back(group)?,
                Some(false) => {
                    return self
                        .signs
                        .wrong("cannot refer to an open group", digits.len() + 1);
                }
                None => {
                    return self
                        .signs
                        .wrong(format!("invalid group reference {group}"), digits.len());
                }
            }
            return Ok(Last::Other);
        }
        if c.is_ascii_alphabetic() {
            return self.signs.wrong(format!("bad escape {this}"), 2);
        }
        Ok(Last::Other)
    }

    fn look_back(&self, group: usize) -> Do<()> {
        let Some(back) = self.back else { return Ok(()) };
        if self.groups.get(group) != Some(&true) {
            return self.signs.wrong("cannot refer to an open group", 0);
        }
        if group >= back {
            return self.signs.wrong(
                "cannot refer to group defined in the same lookbehind subpattern",
                0,
            );
        }
        Ok(())
    }

    /// A sign in square brackets. None: it stands for several.
    fn member(&mut self, this: &str) -> Do<Option<u32>> {
        let mut chars = this.chars();
        let (Some(first), Some(c)) = (chars.next(), chars.next()) else {
            return Ok(this.chars().next().map(|c| c as u32));
        };
        if first != '\\' {
            return Ok(None);
        }
        Ok(Some(match c {
            'd' | 'D' | 's' | 'S' | 'w' | 'W' => return Ok(None),
            'a' => 7,
            'b' => 8,
            'f' => 12,
            'n' => 10,
            'r' => 13,
            't' => 9,
            'v' => 11,
            '0'..='7' => {
                let digits = format!("{c}{}", self.signs.some(2, 8)?);
                let n = u32::from_str_radix(&digits, 8).unwrap_or(0);
                if n > 0o377 {
                    return self.signs.wrong(
                        format!("octal escape value \\{digits} outside of range 0-0o377"),
                        digits.len() + 1,
                    );
                }
                n
            }
            _ => match self.signs.code(this)? {
                Some(n) => n,
                None if c.is_ascii_alphanumeric() => {
                    return self.signs.wrong(format!("bad escape {this}"), 2);
                }
                None => c as u32,
            },
        }))
    }

    fn set(&mut self) -> Do<()> {
        let here = self.signs.at() - 1;
        self.signs.eat("^")?;
        let mut empty = true;
        loop {
            let Some(this) = self.signs.get()? else {
                let back = self.signs.at() - here;
                return self.signs.wrong("unterminated character set", back);
            };
            if this == "]" && !empty {
                return Ok(());
            }
            empty = false;
            let low = self.member(&this)?;
            if !self.signs.eat("-")? {
                continue;
            }
            let Some(that) = self.signs.get()? else {
                let back = self.signs.at() - here;
                return self.signs.wrong("unterminated character set", back);
            };
            if that == "]" {
                return Ok(());
            }
            let high = self.member(&that)?;
            if !matches!((low, high), (Some(low), Some(high)) if low <= high) {
                return self.signs.wrong(
                    format!("bad character range {this}-{that}"),
                    this.size() + 1 + that.size(),
                );
            }
        }
    }

    /// The end of a group that began there.
    fn close(&mut self, start: usize) -> Do<()> {
        if self.signs.eat(")")? {
            return Ok(());
        }
        let back = self.signs.at() - start;
        self.signs.wrong("missing ), unterminated subpattern", back)
    }

    /// What stands behind a `(`. False: it is nothing that can be repeated.
    fn group(&mut self, verbose: &mut bool, deep: u32, first: bool) -> Do<bool> {
        const END: &str = "unexpected end of pattern";
        let start = self.signs.at() - 1;
        let mut inside = *verbose;
        let mut name = None;
        let mut kept = true;
        if self.signs.eat("?")? {
            let Some(sign) = self.signs.get()? else {
                return self.signs.wrong(END, 0);
            };
            match &*sign {
                "P" => {
                    if self.signs.eat("<")? {
                        let new = self.signs.until(">", "group name")?;
                        self.signs.check_name(&new)?;
                        name = Some(new);
                    } else if self.signs.eat("=")? {
                        let name = self.signs.until(")", "group name")?;
                        self.signs.check_name(&name)?;
                        let group = self.known(&name)?;
                        if !self.groups[group] {
                            return self
                                .signs
                                .wrong("cannot refer to an open group", name.size() + 1);
                        }
                        self.look_back(group)?;
                        return Ok(true);
                    } else {
                        let Some(sign) = self.signs.get()? else {
                            return self.signs.wrong(END, 0);
                        };
                        return self
                            .signs
                            .wrong(format!("unknown extension ?P{sign}"), sign.size() + 2);
                    }
                }
                ":" | ">" => kept = false,
                "#" => loop {
                    if self.signs.next.is_none() {
                        let back = self.signs.at() - start;
                        return self.signs.wrong("missing ), unterminated comment", back);
                    }
                    if self.signs.get()?.as_deref() == Some(")") {
                        return Ok(false);
                    }
                },
                "=" | "!" | "<" => {
                    let was = self.back;
                    if sign == "<" {
                        let Some(sign) = self.signs.get()? else {
                            return self.signs.wrong(END, 0);
                        };
                        if sign != "=" && sign != "!" {
                            return self
                                .signs
                                .wrong(format!("unknown extension ?<{sign}"), sign.size() + 2);
                        }
                        self.back = was.or(Some(self.groups.len()));
                    }
                    self.ways(*verbose, deep + 1)?;
                    self.back = was;
                    self.close(start)?;
                    return Ok(true);
                }
                "(" => return self.either(*verbose, deep, start),
                sign if sign == "-" || sign.size() == 1 && FLAGS.contains(sign) => {
                    let (on, off) = match self.flags(sign)? {
                        Some(two) => two,
                        None => {
                            if !first {
                                let back = self.signs.at() - start;
                                return self.signs.wrong(
                                    "global flags not at the start of the expression",
                                    back,
                                );
                            }
                            *verbose = self.verbose;
                            return Ok(false);
                        }
                    };
                    inside = (inside || on.contains('x')) && !off.contains('x');
                    kept = false;
                }
                sign => {
                    return self
                        .signs
                        .wrong(format!("unknown extension ?{sign}"), sign.size() + 1);
                }
            }
        }
        let group = self.groups.len();
        if kept {
            if let Some(name) = name {
                if let Some((_, was)) = self.names.iter().find(|one| one.0 == name) {
                    return self.signs.wrong(
                        format!(
                            "redefinition of group name {} as group {group}; was group {was}",
                            name.repr()
                        ),
                        name.size() + 1,
                    );
                }
                self.names.push((name, group));
            }
            self.groups.push(false);
        }
        self.ways(inside, deep + 1)?;
        self.close(start)?;
        if kept {
            self.groups[group] = true;
        }
        Ok(true)
    }

    fn known(&self, name: &str) -> Do<usize> {
        match self.names.iter().find(|one| one.0 == name) {
            Some(one) => Ok(one.1),
            None => self.signs.wrong(
                format!("unknown group name {}", name.repr()),
                name.size() + 1,
            ),
        }
    }

    /// `(?(1)yes|no)`
    fn either(&mut self, verbose: bool, deep: u32, start: usize) -> Do<bool> {
        let name = self.signs.until(")", "group name")?;
        let back = name.size() + 1;
        let group = if name.bytes().all(|b| b.is_ascii_digit()) {
            let group = name.parse().unwrap_or(usize::MAX);
            if group == 0 {
                return self.signs.wrong("bad group number", back);
            }
            if group >= i32::MAX as usize / 2 {
                return self
                    .signs
                    .wrong(format!("invalid group reference {name}"), back);
            }
            if !self.asked.iter().any(|one| one.0 == group) {
                self.asked.push((group, self.signs.at() - back));
            }
            group
        } else {
            self.signs.check_name(&name)?;
            self.known(&name)?
        };
        self.look_back(group)?;
        if deep > DEEPEST {
            return Err(too_deep());
        }
        self.row(verbose, deep + 1, false)?;
        if self.signs.eat("|")? {
            self.row(verbose, deep + 1, false)?;
            if self.signs.next.as_deref() == Some("|") {
                return self
                    .signs
                    .wrong("conditional backref with more than two branches", 0);
            }
        }
        self.close(start)?;
        Ok(true)
    }

    /// `(?i)`, `(?i-s:…)`: what is switched on and off. None: it counts for all of it.
    fn flags(&mut self, first: &str) -> Do<Option<(String, String)>> {
        let is_flag = |sign: &str| sign.size() == 1 && FLAGS.contains(sign);
        let is_letter = |sign: &str| xenode_py::Kind::is_alpha(sign);
        let (mut on, mut off) = (String::new(), String::new());
        let mut sign = first.to_owned();
        while sign != "-" {
            if sign == "L" {
                return self.signs.wrong(
                    "bad inline flags: cannot use 'L' flag with a str pattern",
                    0,
                );
            }
            on += &sign;
            if on.contains('a') && on.contains('u') {
                return self.signs.wrong(
                    "bad inline flags: flags 'a', 'u' and 'L' are incompatible",
                    0,
                );
            }
            let Some(next) = self.signs.get()? else {
                return self.signs.wrong("missing -, : or )", 0);
            };
            sign = next;
            if matches!(&*sign, ")" | ":") {
                break;
            }
            if sign != "-" && !is_flag(&sign) {
                let why = if is_letter(&sign) {
                    "unknown flag"
                } else {
                    "missing -, : or )"
                };
                return self.signs.wrong(why, sign.size());
            }
        }
        if sign == ")" {
            self.verbose |= on.contains('x');
            return Ok(None);
        }
        if sign == "-" {
            let Some(mut sign) = self.signs.get()? else {
                return self.signs.wrong("missing flag", 0);
            };
            if !is_flag(&sign) {
                let why = if is_letter(&sign) {
                    "unknown flag"
                } else {
                    "missing flag"
                };
                return self.signs.wrong(why, sign.size());
            }
            loop {
                if "auL".contains(&*sign) {
                    return self.signs.wrong(
                        "bad inline flags: cannot turn off flags 'a', 'u' and 'L'",
                        0,
                    );
                }
                off += &sign;
                let Some(next) = self.signs.get()? else {
                    return self.signs.wrong("missing :", 0);
                };
                sign = next;
                if sign == ":" {
                    break;
                }
                if !is_flag(&sign) {
                    let why = if is_letter(&sign) {
                        "unknown flag"
                    } else {
                        "missing :"
                    };
                    return self.signs.wrong(why, sign.size());
                }
            }
        }
        if on.chars().any(|c| off.contains(c)) {
            return self
                .signs
                .wrong("bad inline flags: flag turned on and off", 1);
        }
        Ok(Some((on, off)))
    }
}

/// A part of what comes in the place of a match.
#[derive(Clone, Debug)]
pub enum New {
    Text(String),
    Group(usize),
}

/// Reads `\1 and \g<name>`.
pub fn template(said: &str, groups: usize, names: &[(String, usize)]) -> Do<Vec<New>> {
    let mut signs = Signs::new(said)?;
    let mut out: Vec<New> = vec![];
    let mut text = String::new();
    while let Some(mut this) = signs.get()? {
        let c = match this.strip_prefix('\\').and_then(|rest| rest.chars().next()) {
            Some(c) => c,
            None => {
                text += &this;
                continue;
            }
        };
        let mut group = None;
        match c {
            'g' => {
                if !signs.eat("<")? {
                    return signs.wrong("missing <", 0);
                }
                let name = signs.until(">", "group name")?;
                let back = name.size() + 1;
                let n = if name.bytes().all(|b| b.is_ascii_digit()) {
                    name.parse().unwrap_or(usize::MAX)
                } else {
                    signs.check_name(&name)?;
                    match names.iter().find(|one| one.0 == name) {
                        Some(one) => one.1,
                        None => {
                            return Err(Stop::new(
                                Kind::IndexError,
                                format!("unknown group name {}", name.repr()),
                            ));
                        }
                    }
                };
                if n > groups {
                    return signs.wrong(format!("invalid group reference {name}"), back);
                }
                group = Some(n);
            }
            '0' => {
                this += &signs.some(2, 8)?;
                let n = u32::from_str_radix(&this[1..], 8).unwrap_or(0) & 0xff;
                text.extend(char::from_u32(n));
            }
            '1'..='9' => {
                let mut octal = false;
                if is_digit(signs.char()) {
                    this += &signs.get()?.unwrap_or_default();
                    if this[1..].chars().all(|c| is_octal(Some(c))) && is_octal(signs.char()) {
                        this += &signs.get()?.unwrap_or_default();
                        octal = true;
                        let n = u32::from_str_radix(&this[1..], 8).unwrap_or(0);
                        if n > 0o377 {
                            return signs.wrong(
                                format!("octal escape value {this} outside of range 0-0o377"),
                                this.len(),
                            );
                        }
                        text.extend(char::from_u32(n));
                    }
                }
                if !octal {
                    let n: usize = this[1..].parse().unwrap_or(0);
                    if n > groups {
                        return signs.wrong(format!("invalid group reference {n}"), this.len() - 1);
                    }
                    group = Some(n);
                }
            }
            'a' => text.push('\x07'),
            'b' => text.push('\x08'),
            'f' => text.push('\x0c'),
            'n' => text.push('\n'),
            'r' => text.push('\r'),
            't' => text.push('\t'),
            'v' => text.push('\x0b'),
            '\\' => text.push('\\'),
            c if c.is_ascii_alphabetic() => {
                return signs.wrong(format!("bad escape {this}"), 2);
            }
            _ => text += &this,
        }
        if let Some(n) = group {
            out.push(New::Text(std::mem::take(&mut text)));
            out.push(New::Group(n));
        }
    }
    out.push(New::Text(text));
    Ok(out)
}
