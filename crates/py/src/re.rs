//! Python's `re`, with Python's rules.
//!
//! The rules of the app are about 1,300 patterns that were measured with Python. `\w` leaves out the vowel signs
//! of Tamil there, `$` also stands before a last line feed, `ı` is an `i` when case does not count, and the first
//! way that fits wins. This is a small matcher that goes back when a way does not fit, as Python's own (`sre`)
//! does, so a pattern can be taken over letter by letter. `tests/same_as_python.rs` holds it against Python.
//!
//! A pattern that Python would refuse ends the program at its first use. All patterns are fixed, so a test sees that.

use std::{
    collections::HashMap,
    fmt,
    ops::Index,
    sync::{Arc, LazyLock, RwLock},
};

use crate::{
    tables,
    text::{decimal, in_ranges, simple_lower, simple_upper},
};

const MANY: u32 = u32::MAX;
const NONE: usize = usize::MAX;

/// A pattern that is made once and kept: `re!(r"\d+")`, or with flags `re!(r"stop", "i")`.
#[macro_export]
macro_rules! re {
    ($pattern:expr) => {
        $crate::re!($pattern, "")
    };
    ($pattern:expr, $flags:expr) => {{
        static KEPT: std::sync::LazyLock<$crate::re::Re> =
            std::sync::LazyLock::new(|| $crate::re::Re::new($pattern.as_ref(), $flags));
        &*KEPT
    }};
}

#[derive(Clone, Copy, Default, PartialEq, Eq, Debug)]
struct Flags {
    ignore_case: bool,
    many_lines: bool,
    dot_all: bool,
    verbose: bool,
    /// Only the letters, digits and spaces of ASCII are such.
    ascii: bool,
}

impl Flags {
    fn set(&mut self, flag: char, on: bool) -> Result<(), String> {
        match flag {
            'i' => self.ignore_case = on,
            'm' => self.many_lines = on,
            's' => self.dot_all = on,
            'x' => self.verbose = on,
            'a' => self.ascii = on,
            'u' => {}
            _ => return Err(format!("unknown flag {flag:?}")),
        }
        Ok(())
    }
}

// ---- one character

#[derive(Clone, Copy, PartialEq, Debug)]
enum Class {
    Word,
    Space,
    Digit,
    AsciiWord,
    AsciiSpace,
    AsciiDigit,
}

impl Class {
    fn has(self, c: char) -> bool {
        match self {
            Class::Word => is_word(c),
            Class::Space => in_ranges(tables::SPACE, c),
            Class::Digit => in_ranges(tables::DECIMAL, c),
            Class::AsciiWord => c.is_ascii() && is_word(c),
            Class::AsciiSpace => matches!(c, ' ' | '\t'..='\r'),
            Class::AsciiDigit => c.is_ascii_digit(),
        }
    }

    /// What `\w` and its like mean with these flags.
    fn of(letter: char, flags: Flags) -> Class {
        match (letter.to_ascii_lowercase(), flags.ascii) {
            ('w', false) => Class::Word,
            ('s', false) => Class::Space,
            ('d', false) => Class::Digit,
            ('w', true) => Class::AsciiWord,
            ('s', true) => Class::AsciiSpace,
            _ => Class::AsciiDigit,
        }
    }
}

fn is_word(c: char) -> bool {
    if c.is_ascii() {
        c.is_ascii_alphanumeric() || c == '_'
    } else {
        in_ranges(tables::WORD, c)
    }
}

/// The letters that count as this small one when case does not matter, besides itself.
fn fixes(c: u32) -> &'static str {
    tables::CASE_FIXES
        .binary_search_by_key(&c, |&(k, _)| k)
        .map_or("", |n| tables::CASE_FIXES[n].1)
}

fn is_cased(c: char) -> bool {
    simple_lower(c) != c || simple_upper(c) != c
}

#[derive(Debug, Clone)]
struct Set {
    /// The answer for each of the first 128 characters.
    ascii: u128,
    ranges: Vec<(u32, u32)>,
    classes: Vec<(Class, bool)>,
    fold: bool,
    not: bool,
}

impl Set {
    fn new(items: &[Item], not: bool, ignore_case: bool) -> Set {
        let mut cased = false;
        let mut ranges: Vec<(u32, u32)> = vec![];
        let mut classes = vec![];
        for item in items {
            match *item {
                Item::Range(a, b) if !ignore_case => ranges.push((a, b)),
                Item::Range(a, b) => {
                    for n in a..=b {
                        let Some(c) = char::from_u32(n) else { continue };
                        cased |= is_cased(c);
                        let low = simple_lower(c) as u32;
                        ranges.push((low, low));
                        ranges.extend(fixes(low).chars().map(|f| (f as u32, f as u32)));
                    }
                }
                Item::Class(class, negated) => classes.push((class, negated)),
            }
        }
        ranges.sort_unstable();
        let mut merged: Vec<(u32, u32)> = vec![];
        for (a, b) in ranges {
            match merged.last_mut() {
                Some(last) if a <= last.1.saturating_add(1) => last.1 = last.1.max(b),
                _ => merged.push((a, b)),
            }
        }
        let mut set = Set {
            ascii: 0,
            ranges: merged,
            classes,
            fold: ignore_case && cased,
            not,
        };
        for n in 0..128u8 {
            if set.look(n as char) {
                set.ascii |= 1 << n;
            }
        }
        set
    }

    fn look(&self, c: char) -> bool {
        let c = if self.fold { simple_lower(c) } else { c };
        let hit = in_ranges(&self.ranges, c)
            || self.classes.iter().any(|&(class, not)| class.has(c) != not);
        hit != self.not
    }
}

#[derive(Debug, Clone)]
enum One {
    Is(char),
    /// Any character but a line feed.
    Dot,
    Any,
    Of(Arc<Set>),
}

impl One {
    fn is(&self, c: char) -> bool {
        match self {
            One::Is(x) => *x == c,
            One::Dot => c != '\n',
            One::Any => true,
            One::Of(set) if c.is_ascii() => set.ascii >> (c as u32) & 1 == 1,
            One::Of(set) => set.look(c),
        }
    }

    fn first(&self) -> First {
        let ascii = match self {
            One::Is(x) if x.is_ascii() => 1 << (*x as u32),
            One::Is(_) => 0,
            One::Dot => !(1 << 10),
            One::Any => !0,
            One::Of(set) => set.ascii,
        };
        First {
            ascii,
            other: !matches!(self, One::Is(x) if x.is_ascii()),
        }
    }
}

/// What a way can begin with. Only to leave out ways that cannot fit.
#[derive(Debug, Clone, Copy, PartialEq)]
struct First {
    ascii: u128,
    other: bool,
}

const ANYTHING: First = First {
    ascii: !0,
    other: true,
};

impl First {
    fn or(self, more: First) -> First {
        First {
            ascii: self.ascii | more.ascii,
            other: self.other || more.other,
        }
    }

    fn may(&self, byte: Option<&u8>) -> bool {
        match byte {
            Some(&b) if b < 128 => self.ascii >> b & 1 == 1,
            Some(_) => self.other,
            None => false,
        }
    }
}

// ---- reading a pattern

enum Item {
    Range(u32, u32),
    Class(Class, bool),
}

#[derive(Debug, Clone, Copy, PartialEq)]
enum How {
    Greedy,
    Lazy,
    Possessive,
}

#[derive(Debug, Clone, Copy, PartialEq)]
enum Place {
    Start,
    LineStart,
    End,
    /// `$`: the end, or before the last line feed.
    Dollar,
    LineEnd,
    Word,
    NotWord,
    AsciiWord,
    NotAsciiWord,
}

#[derive(Debug)]
enum Node {
    One(One),
    Row(Vec<Node>),
    Ways(Vec<Node>),
    Group(usize, Box<Node>),
    Repeat(Box<Node>, u32, u32, How),
    At(Place),
    Look {
        ahead: bool,
        not: bool,
        node: Box<Node>,
    },
    Atomic(Box<Node>),
    Again(usize, bool),
    If(usize, Box<Node>, Box<Node>),
}

struct Reader<'p> {
    chars: Vec<char>,
    at: usize,
    groups: usize,
    names: Vec<(String, usize)>,
    pattern: &'p str,
}

type Read<T> = Result<T, String>;

impl Reader<'_> {
    fn peek(&self) -> Option<char> {
        self.chars.get(self.at).copied()
    }

    fn next(&mut self) -> Option<char> {
        let c = self.peek();
        self.at += c.is_some() as usize;
        c
    }

    fn eat(&mut self, c: char) -> bool {
        let there = self.peek() == Some(c);
        self.at += there as usize;
        there
    }

    fn wrong<T>(&self, why: &str) -> Read<T> {
        Err(format!("{why} at {} in {:?}", self.at, self.pattern))
    }

    /// `a|b|c`
    fn ways(&mut self, flags: &mut Flags, outside: bool) -> Read<Node> {
        let mut ways = vec![];
        loop {
            ways.push(self.row(flags, outside && ways.is_empty())?);
            if !self.eat('|') {
                break;
            }
        }
        Ok(if ways.len() == 1 {
            ways.remove(0)
        } else {
            Node::Ways(ways)
        })
    }

    fn row(&mut self, flags: &mut Flags, first: bool) -> Read<Node> {
        let mut row: Vec<Node> = vec![];
        while let Some(c) = self.peek() {
            if c == '|' || c == ')' {
                break;
            }
            self.at += 1;
            if flags.verbose {
                if matches!(c, ' ' | '\t' | '\n' | '\r' | '\x0b' | '\x0c') {
                    continue;
                }
                if c == '#' {
                    while self.next().is_some_and(|c| c != '\n') {}
                    continue;
                }
            }
            match c {
                '\\' => row.push(self.escape(*flags)?),
                '[' => row.push(self.class(*flags)?),
                '.' => row.push(Node::One(if flags.dot_all { One::Any } else { One::Dot })),
                '^' => row.push(Node::At(if flags.many_lines {
                    Place::LineStart
                } else {
                    Place::Start
                })),
                '$' => row.push(Node::At(if flags.many_lines {
                    Place::LineEnd
                } else {
                    Place::Dollar
                })),
                '(' => {
                    if let Some(node) = self.group(flags, first && row.is_empty())? {
                        row.push(node);
                    }
                }
                '*' | '+' | '?' | '{' => {
                    let Some((min, max)) = self.counts(c)? else {
                        row.push(literal('{', *flags));
                        continue;
                    };
                    let how = if self.eat('?') {
                        How::Lazy
                    } else if self.eat('+') {
                        How::Possessive
                    } else {
                        How::Greedy
                    };
                    match row.pop() {
                        None | Some(Node::At(_)) => return self.wrong("nothing to repeat"),
                        Some(Node::Repeat(..)) => return self.wrong("multiple repeat"),
                        Some(node) => row.push(Node::Repeat(Box::new(node), min, max, how)),
                    }
                }
                _ => row.push(literal(c, *flags)),
            }
        }
        Ok(if row.len() == 1 {
            row.remove(0)
        } else {
            Node::Row(row)
        })
    }

    fn counts(&mut self, c: char) -> Read<Option<(u32, u32)>> {
        match c {
            '*' => return Ok(Some((0, MANY))),
            '+' => return Ok(Some((1, MANY))),
            '?' => return Ok(Some((0, 1))),
            _ => {}
        }
        let here = self.at;
        if self.peek() == Some('}') {
            return Ok(None);
        }
        let number = |me: &mut Self| {
            let mut digits = String::new();
            while let Some(d) = me.peek().filter(char::is_ascii_digit) {
                digits.push(d);
                me.at += 1;
            }
            digits
        };
        let low = number(self);
        let high = if self.eat(',') {
            number(self)
        } else {
            low.clone()
        };
        if !self.eat('}') {
            self.at = here;
            return Ok(None);
        }
        let read = |text: &str, otherwise| {
            if text.is_empty() {
                Ok(otherwise)
            } else {
                text.parse::<u32>().map_err(|e| e.to_string())
            }
        };
        let (min, max) = (read(&low, 0)?, read(&high, MANY)?);
        if max < min {
            return self.wrong("min repeat greater than max repeat");
        }
        Ok(Some((min, max)))
    }

    fn name(&mut self, end: char) -> Read<String> {
        let mut name = String::new();
        while let Some(c) = self.next() {
            if c == end {
                return Ok(name);
            }
            name.push(c);
        }
        self.wrong("missing end of name")
    }

    fn number_of(&self, name: &str) -> Read<usize> {
        if let Ok(n) = name.parse::<usize>() {
            return if n > 0 && n <= self.groups {
                Ok(n)
            } else {
                self.wrong("invalid group reference")
            };
        }
        self.names
            .iter()
            .find(|(k, _)| k == name)
            .map_or_else(|| self.wrong("unknown group name"), |&(_, n)| Ok(n))
    }

    fn close(&mut self) -> Read<()> {
        if self.eat(')') {
            Ok(())
        } else {
            self.wrong("missing )")
        }
    }

    /// What stands behind a `(`.
    fn group(&mut self, flags: &mut Flags, first: bool) -> Read<Option<Node>> {
        let mut inside = *flags;
        if !self.eat('?') {
            return self.kept(None, inside).map(Some);
        }
        let boxed = |me: &mut Self, mut inside: Flags| -> Read<Box<Node>> {
            let node = me.ways(&mut inside, false)?;
            me.close()?;
            Ok(Box::new(node))
        };
        let look = |ahead, not, node| Ok(Some(Node::Look { ahead, not, node }));
        match self.next() {
            Some(':') => Ok(Some(alone(*boxed(self, inside)?))),
            Some('=') => look(true, false, boxed(self, inside)?),
            Some('!') => look(true, true, boxed(self, inside)?),
            Some('>') => Ok(Some(Node::Atomic(boxed(self, inside)?))),
            Some('#') => {
                while self.next().is_some_and(|c| c != ')') {}
                Ok(None)
            }
            Some('<') => match self.next() {
                Some('=') => look(false, false, boxed(self, inside)?),
                Some('!') => look(false, true, boxed(self, inside)?),
                _ => self.wrong("unknown extension"),
            },
            Some('P') => match self.next() {
                Some('<') => {
                    let name = self.name('>')?;
                    self.kept(Some(name), inside).map(Some)
                }
                Some('=') => {
                    let name = self.name(')')?;
                    Ok(Some(Node::Again(self.number_of(&name)?, flags.ignore_case)))
                }
                _ => self.wrong("unknown extension"),
            },
            Some('(') => {
                let name = self.name(')')?;
                let group = self.number_of(&name)?;
                let yes = self.row(&mut inside, false)?;
                let no = if self.eat('|') {
                    self.row(&mut inside, false)?
                } else {
                    Node::Row(vec![])
                };
                self.close()?;
                Ok(Some(Node::If(group, Box::new(yes), Box::new(no))))
            }
            Some(c) if c.is_ascii_alphabetic() || c == '-' => {
                self.at -= 1;
                let mut on = true;
                loop {
                    match self.next() {
                        Some('-') => on = false,
                        Some(')') if first => {
                            *flags = inside;
                            return Ok(None);
                        }
                        Some(')') => {
                            return self.wrong("global flags not at the start of the expression");
                        }
                        Some(':') => return Ok(Some(alone(*boxed(self, inside)?))),
                        Some(c) => inside.set(c, on)?,
                        None => return self.wrong("missing -, : or )"),
                    }
                }
            }
            _ => self.wrong("unknown extension"),
        }
    }

    fn kept(&mut self, name: Option<String>, mut inside: Flags) -> Read<Node> {
        self.groups += 1;
        let n = self.groups;
        if let Some(name) = name {
            if self.names.iter().any(|(k, _)| *k == name) {
                return self.wrong("redefinition of group name");
            }
            self.names.push((name, n));
        }
        let node = self.ways(&mut inside, false)?;
        self.close()?;
        Ok(Node::Group(n, Box::new(node)))
    }

    fn hex(&mut self, digits: usize) -> Read<char> {
        let end = self.at + digits;
        let text: String = self.chars.get(self.at..end).unwrap_or(&[]).iter().collect();
        self.at = end;
        u32::from_str_radix(&text, 16)
            .ok()
            .and_then(char::from_u32)
            .map_or_else(|| self.wrong("incomplete escape"), Ok)
    }

    /// The character that an escape stands for, the same inside and outside of a class.
    fn escaped(&mut self, c: char) -> Read<char> {
        Ok(match c {
            'a' => '\x07',
            'f' => '\x0c',
            'n' => '\n',
            'r' => '\r',
            't' => '\t',
            'v' => '\x0b',
            'x' => self.hex(2)?,
            'u' => self.hex(4)?,
            'U' => self.hex(8)?,
            c if c.is_ascii_alphanumeric() => return self.wrong("bad escape"),
            c => c,
        })
    }

    fn octal(&mut self, first: char, most: usize) -> char {
        let mut n = first.to_digit(8).unwrap_or(0);
        for _ in 1..most {
            let Some(d) = self.peek().and_then(|c| c.to_digit(8)) else {
                break;
            };
            n = n * 8 + d;
            self.at += 1;
        }
        char::from_u32(n).unwrap_or('\0')
    }

    fn escape(&mut self, flags: Flags) -> Read<Node> {
        let Some(c) = self.next() else {
            return self.wrong("bad escape (end of pattern)");
        };
        match c {
            'w' | 'W' | 's' | 'S' | 'd' | 'D' => {
                let class = Item::Class(Class::of(c, flags), c.is_ascii_uppercase());
                Ok(Node::One(One::Of(Arc::new(Set::new(
                    &[class],
                    false,
                    false,
                )))))
            }
            'b' if flags.ascii => Ok(Node::At(Place::AsciiWord)),
            'B' if flags.ascii => Ok(Node::At(Place::NotAsciiWord)),
            'b' => Ok(Node::At(Place::Word)),
            'B' => Ok(Node::At(Place::NotWord)),
            'A' => Ok(Node::At(Place::Start)),
            'Z' | 'z' => Ok(Node::At(Place::End)),
            '0' => {
                let c = self.octal('0', 3);
                Ok(literal(c, flags))
            }
            '1'..='9' => {
                let mut n = c.to_digit(10).unwrap_or(0) as usize;
                if let Some(d) = self.peek().and_then(|c| c.to_digit(10)) {
                    let next = self.chars.get(self.at + 1).and_then(|c| c.to_digit(8));
                    if c <= '7' && d < 8 && next.is_some() {
                        let c = self.octal(c, 3);
                        return Ok(literal(c, flags));
                    }
                    n = n * 10 + d as usize;
                    self.at += 1;
                }
                if n > self.groups {
                    return self.wrong("invalid group reference");
                }
                Ok(Node::Again(n, flags.ignore_case))
            }
            c => {
                let c = self.escaped(c)?;
                Ok(literal(c, flags))
            }
        }
    }

    fn class(&mut self, flags: Flags) -> Read<Node> {
        let not = self.eat('^');
        let mut items = vec![];
        let mut first = true;
        loop {
            let Some(c) = self.next() else {
                return self.wrong("unterminated character set");
            };
            if c == ']' && !first {
                break;
            }
            first = false;
            let low = match self.member(c, flags)? {
                Ok(c) => c,
                Err(class) => {
                    items.push(class);
                    continue;
                }
            };
            if self.peek() == Some('-') && self.chars.get(self.at + 1).is_some_and(|&c| c != ']') {
                self.at += 1;
                let c = self.next().unwrap_or('-');
                match self.member(c, flags)? {
                    Ok(high) if high >= low => items.push(Item::Range(low as u32, high as u32)),
                    _ => return self.wrong("bad character range"),
                }
            } else {
                items.push(Item::Range(low as u32, low as u32));
            }
        }
        if let ([Item::Range(a, b)], false) = (&items[..], not)
            && a == b
            && let Some(c) = char::from_u32(*a)
        {
            return Ok(literal(c, flags));
        }
        Ok(Node::One(One::Of(Arc::new(Set::new(
            &items,
            not,
            flags.ignore_case,
        )))))
    }

    fn member(&mut self, c: char, flags: Flags) -> Read<Result<char, Item>> {
        if c != '\\' {
            return Ok(Ok(c));
        }
        let Some(c) = self.next() else {
            return self.wrong("unterminated character set");
        };
        Ok(match c {
            'w' | 'W' | 's' | 'S' | 'd' | 'D' => {
                Err(Item::Class(Class::of(c, flags), c.is_ascii_uppercase()))
            }
            'b' => Ok('\x08'),
            '0'..='7' => Ok(self.octal(c, 3)),
            c => Ok(self.escaped(c)?),
        })
    }
}

/// A group without a number, so that `(?:a+)*` is not read as `a+*`.
fn alone(node: Node) -> Node {
    match node {
        Node::Repeat(..) | Node::At(_) => Node::Row(vec![node]),
        node => node,
    }
}

fn literal(c: char, flags: Flags) -> Node {
    Node::One(if flags.ignore_case && is_cased(c) {
        One::Of(Arc::new(Set::new(
            &[Item::Range(c as u32, c as u32)],
            false,
            true,
        )))
    } else {
        One::Is(c)
    })
}

impl Node {
    /// How many characters it takes, when that is always the same.
    fn width(&self) -> Option<usize> {
        match self {
            Node::One(_) => Some(1),
            Node::Row(row) => row
                .iter()
                .try_fold(0usize, |sum, node| sum.checked_add(node.width()?)),
            Node::Ways(ways) => {
                let first = ways.first()?.width()?;
                ways.iter()
                    .all(|w| w.width() == Some(first))
                    .then_some(first)
            }
            Node::Group(_, node) | Node::Atomic(node) => node.width(),
            Node::Repeat(node, min, max, _) => (min == max)
                .then(|| node.width()?.checked_mul(*min as usize))
                .flatten(),
            Node::At(_) | Node::Look { .. } => Some(0),
            Node::Again(..) => None,
            Node::If(_, yes, no) => yes.width().filter(|w| no.width() == Some(*w)),
        }
    }

    /// What it can begin with, and whether it can be nothing at all.
    fn first(&self) -> (First, bool) {
        const NOTHING: First = First {
            ascii: 0,
            other: false,
        };
        match self {
            Node::One(one) => (one.first(), false),
            Node::Row(row) => {
                let mut all = NOTHING;
                for node in row {
                    let (first, empty) = node.first();
                    all = all.or(first);
                    if !empty {
                        return (all, false);
                    }
                }
                (all, true)
            }
            Node::Ways(ways) => ways
                .iter()
                .map(Node::first)
                .fold((NOTHING, false), |a, b| (a.0.or(b.0), a.1 || b.1)),
            Node::Group(_, node) | Node::Atomic(node) => node.first(),
            Node::Repeat(node, min, ..) => {
                let (first, empty) = node.first();
                (first, empty || *min == 0)
            }
            Node::At(_) | Node::Look { .. } => (NOTHING, true),
            Node::Again(..) => (ANYTHING, true),
            Node::If(_, yes, no) => {
                let (a, b) = (yes.first(), no.first());
                (a.0.or(b.0), a.1 || b.1)
            }
        }
    }

    /// Whether it can only stand at the very beginning.
    fn at_start(&self) -> bool {
        match self {
            Node::At(Place::Start) => true,
            Node::Row(row) => row.first().is_some_and(Node::at_start),
            Node::Ways(ways) => ways.iter().all(Node::at_start),
            Node::Group(_, node) | Node::Atomic(node) => node.at_start(),
            _ => false,
        }
    }
}

// ---- the program that a pattern becomes

/// What can follow. None: anything, also the end of the text.
type Then = Option<First>;

#[derive(Debug)]
enum Op {
    One(One),
    /// Several characters that have to be exactly these.
    Text(Box<str>),
    Jump(usize),
    Ways(Box<[(Then, usize)]>),
    Save(usize),
    /// One kind of character, many times. `then`: what has to come behind it.
    Run {
        one: One,
        min: u32,
        max: u32,
        lazy: bool,
        then: Then,
    },
    Enter(usize),
    Loop {
        rep: usize,
        min: u32,
        max: u32,
        lazy: bool,
        out: usize,
    },
    At(Place),
    Look {
        not: bool,
        back: usize,
        out: usize,
    },
    Atomic(usize),
    /// The end of what stands in a look or an atomic group.
    Close,
    Again(usize, bool),
    If(usize, usize),
    Done,
}

#[derive(Default)]
struct Builder {
    ops: Vec<Op>,
    reps: usize,
}

fn follows(node: &Node, then: Then) -> Then {
    let (first, empty) = node.first();
    if empty {
        then.map(|t| first.or(t))
    } else {
        Some(first)
    }
}

impl Builder {
    /// Keeps a place for an operation that is known only later.
    fn hold(&mut self) -> usize {
        self.ops.push(Op::Done);
        self.ops.len() - 1
    }

    fn add(&mut self, node: &Node, then: Then) -> Read<()> {
        match node {
            Node::One(One::Is(c)) => self.ops.push(Op::Text(c.to_string().into())),
            Node::One(one) => self.ops.push(Op::One(one.clone())),
            Node::Row(row) => {
                let mut thens = vec![then; row.len()];
                for n in (0..row.len().saturating_sub(1)).rev() {
                    thens[n] = follows(&row[n + 1], thens[n + 1]);
                }
                let mut n = 0;
                while n < row.len() {
                    let text: String = row[n..]
                        .iter()
                        .map_while(|node| {
                            if let Node::One(One::Is(c)) = node {
                                Some(*c)
                            } else {
                                None
                            }
                        })
                        .collect();
                    if text.is_empty() {
                        self.add(&row[n], thens[n])?;
                        n += 1;
                    } else {
                        n += text.chars().count();
                        self.ops.push(Op::Text(text.into()));
                    }
                }
            }
            Node::Ways(ways) => {
                let start = self.hold();
                let (mut table, mut jumps) = (vec![], vec![]);
                for way in ways {
                    table.push((follows(way, then), self.ops.len()));
                    self.add(way, then)?;
                    jumps.push(self.hold());
                }
                let end = self.ops.len();
                for at in jumps {
                    self.ops[at] = Op::Jump(end);
                }
                self.ops[start] = Op::Ways(table.into());
            }
            Node::Group(n, node) => {
                self.ops.push(Op::Save(n * 2));
                self.add(node, then)?;
                self.ops.push(Op::Save(n * 2 + 1));
            }
            Node::Repeat(node, min, max, How::Possessive) => {
                let at = self.hold();
                self.repeat(node, *min, *max, false, None)?;
                self.ops.push(Op::Close);
                self.ops[at] = Op::Atomic(self.ops.len());
            }
            Node::Repeat(node, min, max, how) => {
                self.repeat(node, *min, *max, *how == How::Lazy, then)?
            }
            Node::At(place) => self.ops.push(Op::At(*place)),
            Node::Look { ahead, not, node } => {
                let back = if *ahead { Some(0) } else { node.width() };
                let back = back.ok_or("look-behind requires fixed-width pattern")?;
                let at = self.hold();
                self.add(node, None)?;
                self.ops.push(Op::Close);
                let out = self.ops.len();
                self.ops[at] = Op::Look {
                    not: *not,
                    back,
                    out,
                };
            }
            Node::Atomic(node) => {
                let at = self.hold();
                self.add(node, None)?;
                self.ops.push(Op::Close);
                self.ops[at] = Op::Atomic(self.ops.len());
            }
            Node::Again(n, ignore_case) => self.ops.push(Op::Again(*n, *ignore_case)),
            Node::If(n, yes, no) => {
                let at = self.hold();
                self.add(yes, then)?;
                let jump = self.hold();
                self.ops[at] = Op::If(*n, self.ops.len());
                self.add(no, then)?;
                self.ops[jump] = Op::Jump(self.ops.len());
            }
        }
        Ok(())
    }

    fn repeat(&mut self, node: &Node, min: u32, max: u32, lazy: bool, then: Then) -> Read<()> {
        let mut one = node;
        while let Node::Row(row) = one
            && row.len() == 1
        {
            one = &row[0];
        }
        if let Node::One(one) = one {
            let one = one.clone();
            self.ops.push(Op::Run {
                one,
                min,
                max,
                lazy,
                then,
            });
            return Ok(());
        }
        let rep = self.reps;
        self.reps += 1;
        self.ops.push(Op::Enter(rep));
        let head = self.hold();
        self.add(
            node,
            follows(node, then).and_then(|first| then.map(|t| first.or(t))),
        )?;
        self.ops.push(Op::Jump(head));
        let out = self.ops.len();
        self.ops[head] = Op::Loop {
            rep,
            min,
            max,
            lazy,
            out,
        };
        Ok(())
    }
}

// ---- matching

#[derive(Clone, Copy)]
enum Frame {
    /// Another way: go on there.
    Way(usize, usize),
    /// The next of several ways.
    Ways {
        op: usize,
        next: usize,
        at: usize,
    },
    /// A run that can give back characters down to `low`.
    Run {
        op: usize,
        low: usize,
        at: usize,
    },
    /// A run that can take more.
    Lazy {
        op: usize,
        at: usize,
        left: u32,
    },
    Save(usize, usize),
    Rep(usize, (u32, usize)),
}

struct Machine<'r, 't> {
    ops: &'r [Op],
    text: &'t str,
    saves: Vec<usize>,
    reps: Vec<(u32, usize)>,
    stack: Vec<Frame>,
    /// The match has to reach the end.
    whole: bool,
    /// The match may not be empty here.
    moved: usize,
    /// Whoever may end a search that takes long, how much was done since that was asked, and whether it is ended.
    ask: Option<Ask<'r>>,
    busy: usize,
    ended: bool,
}

/// So much is done between two questions whether to go on.
const BUSY: usize = 1 << 14;

/// Whether a search shall go on.
pub type Ask<'a> = &'a mut dyn FnMut() -> bool;

/// A search was ended before it was through.
#[derive(Debug)]
pub struct Ended;

/// Where a pattern has to fit.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Where {
    /// Anywhere from here on. `true`: it may not be nothing right here.
    From(bool),
    Here,
    /// From here to the end of the text.
    Whole,
}

impl Machine<'_, '_> {
    /// Whether somebody wants it to end.
    fn ended(&mut self) -> bool {
        if self.busy >= BUSY {
            self.busy = 0;
            self.ended |= self.ask.as_mut().is_some_and(|ask| !ask());
        }
        self.ended
    }

    fn char_at(&self, at: usize) -> Option<char> {
        match self.text.as_bytes().get(at) {
            Some(&b) if b < 128 => Some(b as char),
            Some(_) => self.text[at..].chars().next(),
            None => None,
        }
    }

    fn char_before(&self, at: usize) -> Option<char> {
        match at.checked_sub(1).map(|n| self.text.as_bytes()[n]) {
            Some(b) if b < 128 => Some(b as char),
            Some(_) => self.text[..at].chars().next_back(),
            None => None,
        }
    }

    fn stands(&self, place: Place, at: usize) -> bool {
        let end = self.text.len();
        match place {
            Place::Start => at == 0,
            Place::LineStart => at == 0 || self.text.as_bytes()[at - 1] == b'\n',
            Place::End => at == end,
            Place::Dollar => at == end || at + 1 == end && self.text.as_bytes()[at] == b'\n',
            Place::LineEnd => at == end || self.text.as_bytes()[at] == b'\n',
            Place::Word | Place::NotWord => {
                let edge = self.char_before(at).is_some_and(is_word)
                    != self.char_at(at).is_some_and(is_word);
                edge == (place == Place::Word)
            }
            Place::AsciiWord | Place::NotAsciiWord => {
                let word = |c: Option<char>| c.is_some_and(|c| Class::AsciiWord.has(c));
                (word(self.char_before(at)) != word(self.char_at(at)))
                    == (place == Place::AsciiWord)
            }
        }
    }

    fn save(&mut self, slot: usize, at: usize) {
        self.stack.push(Frame::Save(slot, self.saves[slot]));
        self.saves[slot] = at;
    }

    fn set_rep(&mut self, rep: usize, new: (u32, usize)) {
        self.stack.push(Frame::Rep(rep, self.reps[rep]));
        self.reps[rep] = new;
    }

    /// Takes the ways back that stand above `base`, but keeps what they have saved.
    fn seal(&mut self, base: usize) {
        let mut kept = base;
        for n in base..self.stack.len() {
            if matches!(self.stack[n], Frame::Save(..) | Frame::Rep(..)) {
                self.stack[kept] = self.stack[n];
                kept += 1;
            }
        }
        self.stack.truncate(kept);
    }

    /// Where the match ends that begins with this operation, or None.
    fn run(&mut self, mut op: usize, mut at: usize) -> Option<usize> {
        let base = self.stack.len();
        let ops = self.ops;
        loop {
            self.busy += 1;
            if self.busy >= BUSY && self.ended() {
                return None;
            }
            let fits = match &ops[op] {
                Op::Text(text) => {
                    let there = self.text.as_bytes()[at..].starts_with(text.as_bytes());
                    at += if there { text.len() } else { 0 };
                    op += 1;
                    there
                }
                Op::One(one) => {
                    let c = self.char_at(at).filter(|&c| one.is(c));
                    at += c.map_or(0, char::len_utf8);
                    op += 1;
                    c.is_some()
                }
                Op::Jump(to) => {
                    op = *to;
                    true
                }
                Op::Ways(_) => match self.way(op, 0, at) {
                    Some(to) => {
                        op = to;
                        true
                    }
                    None => false,
                },
                Op::Save(slot) => {
                    self.save(*slot, at);
                    op += 1;
                    true
                }
                Op::Run {
                    one,
                    min,
                    max,
                    lazy,
                    then,
                } => {
                    let mut n = 0;
                    let most = if *lazy { *min } else { *max };
                    let mut low = at;
                    while n < most {
                        let Some(c) = self.char_at(at).filter(|&c| one.is(c)) else {
                            break;
                        };
                        at += c.len_utf8();
                        n += 1;
                        if n == *min {
                            low = at;
                        }
                    }
                    self.busy += n as usize / 8;
                    if n < *min {
                        false
                    } else if *lazy {
                        if *max > n {
                            let left = if *max == MANY { MANY } else { *max - n };
                            self.stack.push(Frame::Lazy { op, at, left });
                        }
                        op += 1;
                        true
                    } else {
                        match self.give_back(low, at, then) {
                            Some(end) => {
                                if end > low {
                                    self.stack.push(Frame::Run { op, low, at: end });
                                }
                                at = end;
                                op += 1;
                                true
                            }
                            None => false,
                        }
                    }
                }
                Op::Enter(rep) => {
                    self.set_rep(*rep, (0, NONE));
                    op += 1;
                    true
                }
                Op::Loop {
                    rep,
                    min,
                    max,
                    lazy,
                    out,
                } => {
                    let (count, last) = self.reps[*rep];
                    if count < *min {
                        self.set_rep(*rep, (count + 1, last));
                        op += 1;
                    } else if count < *max && last != at {
                        if *lazy {
                            self.stack.push(Frame::Way(op, at));
                            // The way back into the loop is marked by a count that cannot be.
                            op = *out;
                        } else {
                            self.stack.push(Frame::Way(*out, at));
                            self.set_rep(*rep, (count + 1, at));
                            op += 1;
                        }
                    } else {
                        op = *out;
                    }
                    true
                }
                Op::At(place) => {
                    op += 1;
                    self.stands(*place, at)
                }
                Op::Look { not, back, out } => {
                    let from = if *back == 0 {
                        Some(at)
                    } else {
                        self.text[..at]
                            .char_indices()
                            .rev()
                            .nth(*back - 1)
                            .map(|(n, _)| n)
                    };
                    let mark = self.stack.len();
                    let found = from.and_then(|from| self.run(op + 1, from)).is_some();
                    if found && *not {
                        self.unwind(mark);
                    } else {
                        self.seal(mark);
                    }
                    op = *out;
                    found != *not
                }
                Op::Atomic(out) => {
                    let mark = self.stack.len();
                    match self.run(op + 1, at) {
                        Some(end) => {
                            self.seal(mark);
                            at = end;
                            op = *out;
                            true
                        }
                        None => false,
                    }
                }
                Op::Close => return Some(at),
                Op::Again(group, ignore_case) => {
                    let (a, b) = (self.saves[group * 2], self.saves[group * 2 + 1]);
                    op += 1;
                    if a == NONE || b == NONE || b < a {
                        false
                    } else {
                        match self.same(&self.text[a..b], at, *ignore_case) {
                            Some(end) => {
                                at = end;
                                true
                            }
                            None => false,
                        }
                    }
                }
                Op::If(group, no) => {
                    let there = self.saves[group * 2] != NONE && self.saves[group * 2 + 1] != NONE;
                    op = if there { op + 1 } else { *no };
                    true
                }
                Op::Done => {
                    if self.whole && at != self.text.len() || at == self.moved {
                        false
                    } else {
                        return Some(at);
                    }
                }
            };
            if fits {
                continue;
            }
            // The last way that is still open.
            loop {
                if self.stack.len() == base {
                    return None;
                }
                match self.stack.pop() {
                    Some(Frame::Save(slot, old)) => self.saves[slot] = old,
                    Some(Frame::Rep(rep, old)) => self.reps[rep] = old,
                    Some(Frame::Way(to, from)) => {
                        at = from;
                        op = to;
                        if let Op::Loop {
                            rep, lazy: true, ..
                        } = &ops[to]
                        {
                            let (count, _) = self.reps[*rep];
                            self.set_rep(*rep, (count + 1, at));
                            op += 1;
                        }
                        break;
                    }
                    Some(Frame::Ways {
                        op: from,
                        next,
                        at: there,
                    }) => {
                        at = there;
                        if let Some(to) = self.way(from, next, at) {
                            op = to;
                            break;
                        }
                    }
                    Some(Frame::Run {
                        op: from,
                        low,
                        at: end,
                    }) => {
                        let Op::Run { then, .. } = &ops[from] else {
                            continue;
                        };
                        let end = end - self.char_before(end).map_or(1, char::len_utf8);
                        if let Some(end) = self.give_back(low, end, then) {
                            if end > low {
                                self.stack.push(Frame::Run {
                                    op: from,
                                    low,
                                    at: end,
                                });
                            }
                            at = end;
                            op = from + 1;
                            break;
                        }
                    }
                    Some(Frame::Lazy {
                        op: from,
                        at: there,
                        left,
                    }) => {
                        let Op::Run { one, .. } = &ops[from] else {
                            continue;
                        };
                        if let Some(c) = self.char_at(there).filter(|&c| one.is(c)) {
                            at = there + c.len_utf8();
                            let left = if left == MANY { MANY } else { left - 1 };
                            if left > 0 {
                                self.stack.push(Frame::Lazy { op: from, at, left });
                            }
                            op = from + 1;
                            break;
                        }
                    }
                    None => return None,
                }
            }
        }
    }

    /// The first way from `next` on that can fit here. The ones behind it are kept for later.
    fn way(&mut self, op: usize, next: usize, at: usize) -> Option<usize> {
        let Op::Ways(ways) = &self.ops[op] else {
            return None;
        };
        let byte = self.text.as_bytes().get(at);
        let may = |then: &Then| then.is_none_or(|first| first.may(byte));
        let n = next + ways[next..].iter().position(|(then, _)| may(then))?;
        if let Some(more) = ways[n + 1..].iter().position(|(then, _)| may(then)) {
            let next = n + 1 + more;
            self.stack.push(Frame::Ways { op, next, at });
        }
        Some(ways[n].1)
    }

    /// The last place from `at` back to `low` where the rest can begin.
    fn give_back(&self, low: usize, mut at: usize, then: &Then) -> Option<usize> {
        let Some(first) = then else { return Some(at) };
        while !first.may(self.text.as_bytes().get(at)) {
            if at <= low {
                return None;
            }
            at -= self.char_before(at).map_or(1, char::len_utf8);
        }
        Some(at)
    }

    fn unwind(&mut self, base: usize) {
        while self.stack.len() > base {
            match self.stack.pop() {
                Some(Frame::Save(slot, old)) => self.saves[slot] = old,
                Some(Frame::Rep(rep, old)) => self.reps[rep] = old,
                _ => {}
            }
        }
    }

    fn same(&self, said: &str, mut at: usize, ignore_case: bool) -> Option<usize> {
        for c in said.chars() {
            let there = self.char_at(at)?;
            if there != c && !(ignore_case && simple_lower(there) == simple_lower(c)) {
                return None;
            }
            at += there.len_utf8();
        }
        Some(at)
    }
}

// ---- what the app uses

/// A compiled pattern.
pub struct Re {
    pattern: String,
    ops: Vec<Op>,
    reps: usize,
    groups: usize,
    names: Vec<(String, usize)>,
    first: Then,
    at_start: bool,
}

impl fmt::Debug for Re {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "re({:?})", self.pattern)
    }
}

/// What a pattern has found: `m[0]` is all of it, `m[1]` its first group. A group that took no part is "".
#[derive(Clone, Debug)]
pub struct Caps<'t> {
    text: &'t str,
    spans: Vec<(usize, usize)>,
    names: Arc<[(String, usize)]>,
}

impl<'t> Caps<'t> {
    /// None when the group took no part.
    pub fn get(&self, group: usize) -> Option<&'t str> {
        let &(a, b) = self.spans.get(group)?;
        (a != NONE && b != NONE).then(|| &self.text[a..b])
    }

    pub fn g(&self, group: usize) -> &'t str {
        self.get(group).unwrap_or("")
    }

    pub fn has(&self, group: usize) -> bool {
        self.get(group).is_some()
    }

    /// The number of a group with this name.
    pub fn number(&self, name: &str) -> usize {
        self.names
            .iter()
            .find(|(k, _)| k == name)
            .unwrap_or_else(|| panic!("no such group: {name}"))
            .1
    }

    pub fn name(&self, name: &str) -> Option<&'t str> {
        self.get(self.number(name))
    }

    pub fn n(&self, name: &str) -> &'t str {
        self.name(name).unwrap_or("")
    }

    /// In bytes, for cutting the text.
    pub fn start(&self) -> usize {
        self.spans[0].0
    }

    pub fn end(&self) -> usize {
        self.spans[0].1
    }

    pub fn span(&self, group: usize) -> Option<(usize, usize)> {
        self.get(group).map(|_| self.spans[group])
    }

    /// `m.groups()`
    pub fn groups(&self) -> Vec<Option<&'t str>> {
        (1..self.spans.len()).map(|n| self.get(n)).collect()
    }

    /// The names of the groups that took part, with what they hold.
    pub fn named(&self) -> Vec<(&str, &'t str)> {
        self.names
            .iter()
            .filter_map(|(k, n)| self.get(*n).map(|text| (k.as_str(), text)))
            .collect()
    }

    pub fn len(&self) -> usize {
        self.spans.len()
    }

    pub fn is_empty(&self) -> bool {
        self.g(0).is_empty()
    }

    /// What stands before and behind it.
    pub fn before(&self) -> &'t str {
        &self.text[..self.start()]
    }

    pub fn after(&self) -> &'t str {
        &self.text[self.end()..]
    }

    /// `m.expand(template)`: `\1` and `\g<name>` are the groups.
    pub fn expand(&self, template: &str) -> String {
        let mut out = String::new();
        let mut rest = template.chars().peekable();
        while let Some(c) = rest.next() {
            if c != '\\' {
                out.push(c);
                continue;
            }
            match rest.next() {
                Some('g') => {
                    let name: String = rest.by_ref().skip(1).take_while(|&c| c != '>').collect();
                    out += match name.parse::<usize>() {
                        Ok(n) => self.g(n),
                        Err(_) => self.n(&name),
                    };
                }
                Some(d) if d.is_ascii_digit() => {
                    let mut n = d as usize - 48;
                    if let Some(more) = rest.next_if(char::is_ascii_digit) {
                        n = n * 10 + more as usize - 48;
                    }
                    out += self.g(n);
                }
                Some('n') => out.push('\n'),
                Some('t') => out.push('\t'),
                Some('r') => out.push('\r'),
                Some('\\') | None => out.push('\\'),
                Some(c) => {
                    out.push('\\');
                    out.push(c);
                }
            }
        }
        out
    }
}

impl Index<usize> for Caps<'_> {
    type Output = str;
    fn index(&self, group: usize) -> &str {
        assert!(group < self.spans.len(), "no such group: {group}");
        self.g(group)
    }
}

impl Index<&str> for Caps<'_> {
    type Output = str;
    fn index(&self, name: &str) -> &str {
        self.n(name)
    }
}

/// (pattern, flags) and what they became.
type Kept = HashMap<(String, String), Arc<Re>>;
static KEPT: LazyLock<RwLock<Kept>> = LazyLock::new(Default::default);

impl Re {
    pub fn new(pattern: &str, flags: &str) -> Re {
        Re::read(pattern, flags).unwrap_or_else(|why| panic!("{why}"))
    }

    pub fn read(pattern: &str, flags: &str) -> Result<Re, String> {
        let mut on = Flags::default();
        for flag in flags.chars() {
            on.set(flag, true)?;
        }
        // Flags that a pattern begins with can switch on VERBOSE, so they count from its first letter on.
        let mut reader = Reader {
            chars: pattern.chars().collect(),
            at: 0,
            groups: 0,
            names: vec![],
            pattern,
        };
        let node = reader.ways(&mut on, true)?;
        if reader.at < reader.chars.len() {
            return reader.wrong("unbalanced parenthesis");
        }
        let mut builder = Builder::default();
        builder.add(&node, None)?;
        builder.ops.push(Op::Done);
        Ok(Re {
            pattern: pattern.into(),
            first: follows(&node, None),
            at_start: node.at_start(),
            ops: builder.ops,
            reps: builder.reps,
            groups: reader.groups,
            names: reader.names,
        })
    }

    /// For a pattern that is put together while the app runs. It is made once.
    pub fn of(pattern: &str, flags: &str) -> Arc<Re> {
        let key = (pattern.to_owned(), flags.to_owned());
        if let Some(kept) = KEPT.read().ok().and_then(|all| all.get(&key).cloned()) {
            return kept;
        }
        let made = Arc::new(Re::new(pattern, flags));
        if let Ok(mut all) = KEPT.write() {
            if all.len() >= 512 {
                all.clear();
            }
            all.insert(key, made.clone());
        }
        made
    }

    /// How many groups it has, besides all of it.
    pub fn groups(&self) -> usize {
        self.groups
    }

    /// The groups with a name, and their numbers.
    pub fn names(&self) -> &[(String, usize)] {
        &self.names
    }

    pub fn pattern(&self) -> &str {
        &self.pattern
    }

    fn machine<'r, 't>(&'r self, text: &'t str, whole: bool) -> Machine<'r, 't> {
        Machine {
            ops: &self.ops,
            text,
            saves: vec![NONE; self.groups * 2 + 2],
            reps: vec![(0, NONE); self.reps],
            stack: vec![],
            whole,
            moved: NONE,
            ask: None,
            busy: 0,
            ended: false,
        }
    }

    fn caps<'t>(&self, machine: Machine<'_, 't>, start: usize, end: usize) -> Caps<'t> {
        let mut spans: Vec<_> = machine
            .saves
            .as_chunks::<2>()
            .0
            .iter()
            .map(|s| (s[0], s[1]))
            .collect();
        spans[0] = (start, end);
        Caps {
            text: machine.text,
            spans,
            names: if self.names.is_empty() {
                NO_NAMES.clone()
            } else {
                self.names.clone().into()
            },
        }
    }

    /// The first place from `from` on where it fits. `moved`: it may not be empty right there.
    fn seek<'t>(&self, text: &'t str, from: usize, moved: bool) -> Option<Caps<'t>> {
        self.seek_with(self.machine(text, false), from, moved)
            .ok()?
    }

    fn seek_with<'t>(
        &self,
        mut machine: Machine<'_, 't>,
        from: usize,
        moved: bool,
    ) -> Result<Option<Caps<'t>>, Ended> {
        let text = machine.text;
        machine.moved = if moved { from } else { NONE };
        let bytes = text.as_bytes();
        let mut at = from;
        loop {
            if self.first.is_none_or(|first| first.may(bytes.get(at)))
                && (!self.at_start || at == 0)
            {
                machine.saves.fill(NONE);
                if let Some(end) = machine.run(0, at) {
                    return Ok(Some(self.caps(machine, at, end)));
                }
                machine.stack.clear();
            }
            machine.busy += 1;
            if machine.ended() {
                return Err(Ended);
            }
            if at >= bytes.len() || self.at_start {
                return Ok(None);
            }
            machine.moved = NONE;
            at += 1;
            while at < bytes.len() && !text.is_char_boundary(at) {
                at += 1;
            }
        }
    }

    /// What it finds, and `ask` may end it in the middle: a pattern can take longer than anybody lives.
    pub fn find<'t>(
        &self,
        text: &'t str,
        from: usize,
        at: Where,
        ask: Ask<'_>,
    ) -> Result<Option<Caps<'t>>, Ended> {
        let mut machine = self.machine(text, at == Where::Whole);
        machine.ask = Some(ask);
        if let Where::From(moved) = at {
            return self.seek_with(machine, from, moved);
        }
        match machine.run(0, from) {
            Some(end) => Ok(Some(self.caps(machine, from, end))),
            None if machine.ended => Err(Ended),
            None => Ok(None),
        }
    }

    fn at<'t>(&self, text: &'t str, from: usize, whole: bool) -> Option<Caps<'t>> {
        if !self
            .first
            .is_none_or(|first| first.may(text.as_bytes().get(from)))
        {
            return None;
        }
        let mut machine = self.machine(text, whole);
        let end = machine.run(0, from)?;
        Some(self.caps(machine, from, end))
    }

    /// `re.search`
    pub fn search<'t>(&self, text: &'t str) -> Option<Caps<'t>> {
        self.seek(text, 0, false)
    }

    /// `pattern.search(text, from)`, in bytes.
    pub fn search_from<'t>(&self, text: &'t str, from: usize) -> Option<Caps<'t>> {
        self.seek(text, from, false)
    }

    /// `re.match`: from the beginning, but not up to the end.
    pub fn matches<'t>(&self, text: &'t str) -> Option<Caps<'t>> {
        self.at(text, 0, false)
    }

    /// `pattern.match(text, from)`, in bytes.
    pub fn matches_from<'t>(&self, text: &'t str, from: usize) -> Option<Caps<'t>> {
        self.at(text, from, false)
    }

    /// `re.fullmatch`
    pub fn full<'t>(&self, text: &'t str) -> Option<Caps<'t>> {
        self.at(text, 0, true)
    }

    /// Whether `search` finds something.
    pub fn has(&self, text: &str) -> bool {
        self.search(text).is_some()
    }

    /// Whether `match` finds something.
    pub fn starts(&self, text: &str) -> bool {
        self.matches(text).is_some()
    }

    /// Whether `fullmatch` finds something.
    pub fn is(&self, text: &str) -> bool {
        self.full(text).is_some()
    }

    /// `re.finditer`
    pub fn iter<'r, 't>(&'r self, text: &'t str) -> Found<'r, 't> {
        Found {
            re: self,
            text,
            from: 0,
            moved: false,
            over: false,
        }
    }

    /// `re.findall` for a pattern with at most one group: the group, or all of it when there is none.
    pub fn all<'t>(&self, text: &'t str) -> Vec<&'t str> {
        assert!(
            self.groups < 2,
            "findall gives several groups here, use iter: {:?}",
            self.pattern
        );
        self.iter(text).map(|m| m.g(self.groups)).collect()
    }

    /// `re.sub(pattern, new, text)`
    pub fn sub(&self, new: &str, text: &str) -> String {
        if new.contains('\\') {
            self.sub_with(text, 0, |m| m.expand(new))
        } else {
            self.sub_with(text, 0, |_| new.to_owned())
        }
    }

    /// Only the first `count` of them. 0: all.
    pub fn sub_some(&self, new: &str, text: &str, count: usize) -> String {
        self.sub_with(text, count, |m| m.expand(new))
    }

    /// `re.sub` with a function.
    pub fn sub_with<'t>(
        &self,
        text: &'t str,
        count: usize,
        mut new: impl FnMut(&Caps<'t>) -> String,
    ) -> String {
        let mut out = String::new();
        let mut last = 0;
        for (n, m) in self.iter(text).enumerate() {
            if count > 0 && n >= count {
                break;
            }
            out += &text[last..m.start()];
            out += &new(&m);
            last = m.end();
        }
        out + &text[last..]
    }

    /// `re.split`. Groups in the pattern stand between the parts, "" when they took no part.
    pub fn split<'t>(&self, text: &'t str) -> Vec<&'t str> {
        self.split_some(text, 0)
    }

    /// `re.split(pattern, text, maxsplit=most)`. 0: all.
    pub fn split_some<'t>(&self, text: &'t str, most: usize) -> Vec<&'t str> {
        let mut out = vec![];
        let mut last = 0;
        for (n, m) in self.iter(text).enumerate() {
            if most > 0 && n >= most {
                break;
            }
            out.push(&text[last..m.start()]);
            out.extend((1..=self.groups).map(|g| m.g(g)));
            last = m.end();
        }
        out.push(&text[last..]);
        out
    }
}

static NO_NAMES: LazyLock<Arc<[(String, usize)]>> = LazyLock::new(|| Arc::new([]));

/// All places where a pattern fits, one after the other.
pub struct Found<'r, 't> {
    re: &'r Re,
    text: &'t str,
    from: usize,
    moved: bool,
    over: bool,
}

impl<'t> Iterator for Found<'_, 't> {
    type Item = Caps<'t>;

    fn next(&mut self) -> Option<Caps<'t>> {
        if self.over {
            return None;
        }
        let Some(m) = self.re.seek(self.text, self.from, self.moved) else {
            self.over = true;
            return None;
        };
        self.moved = m.start() == m.end();
        self.from = m.end();
        Some(m)
    }
}

/// `re.escape`
pub fn escape(text: &str) -> String {
    let mut out = String::with_capacity(text.len() + 8);
    for c in text.chars() {
        if "()[]{}?*+-|^$\\.&~# \t\n\r\x0b\x0c".contains(c) {
            out.push('\\');
        }
        out.push(c);
    }
    out
}

/// The value of a digit of any script, for numbers that a pattern has found.
pub fn number(text: &str) -> Option<i64> {
    let (minus, digits) = match text.strip_prefix('-') {
        Some(rest) => (true, rest),
        None => (false, text),
    };
    let mut n: i64 = 0;
    for c in digits.chars() {
        n = n.checked_mul(10)?.checked_add(decimal(c)? as i64)?;
    }
    (!digits.is_empty()).then_some(if minus { -n } else { n })
}
