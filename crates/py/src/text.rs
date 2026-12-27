//! Python's `str`: what counts as a letter, a space or a digit, comparisons without case, and cutting by characters.
//!
//! All tables come from the Python that the app shipped with, so a sentence is read the same way.

use crate::tables;

pub(crate) fn in_ranges(ranges: &[(u32, u32)], c: char) -> bool {
    let n = c as u32;
    let at = ranges.partition_point(|&(_, b)| b < n);
    ranges.get(at).is_some_and(|&(a, _)| a <= n)
}

fn mapped<T: Copy>(table: &[(u32, T)], c: char) -> Option<T> {
    table
        .binary_search_by_key(&(c as u32), |&(k, _)| k)
        .ok()
        .map(|n| table[n].1)
}

/// The one small letter that `c` is in a comparison without case.
pub fn simple_lower(c: char) -> char {
    if c.is_ascii() {
        return c.to_ascii_lowercase();
    }
    mapped(tables::SIMPLE_LOWER, c)
        .and_then(char::from_u32)
        .unwrap_or(c)
}

pub fn simple_upper(c: char) -> char {
    if c.is_ascii() {
        return c.to_ascii_uppercase();
    }
    mapped(tables::SIMPLE_UPPER, c)
        .and_then(char::from_u32)
        .unwrap_or(c)
}

// ---- one character, or all of a text

/// Everything that Python asks of a character: `"ā".isalpha()`. A text has it when every character has it and there is one.
pub trait Kind {
    fn all_of(&self, check: impl Fn(char) -> bool) -> bool;

    fn is_space(&self) -> bool {
        self.all_of(|c| in_ranges(tables::SPACE, c))
    }
    fn is_alpha(&self) -> bool {
        self.all_of(|c| {
            if c.is_ascii() {
                c.is_ascii_alphabetic()
            } else {
                in_ranges(tables::ALPHA, c)
            }
        })
    }
    fn is_alnum(&self) -> bool {
        self.all_of(|c| {
            if c.is_ascii() {
                c.is_ascii_alphanumeric()
            } else {
                in_ranges(tables::WORD, c)
            }
        })
    }
    fn is_decimal(&self) -> bool {
        self.all_of(|c| in_ranges(tables::DECIMAL, c))
    }
    fn is_digit(&self) -> bool {
        self.all_of(|c| in_ranges(tables::DIGIT, c))
    }
    fn is_printable(&self) -> bool;
    fn is_upper(&self) -> bool;
    fn is_lower(&self) -> bool;
}

impl Kind for char {
    fn all_of(&self, check: impl Fn(char) -> bool) -> bool {
        check(*self)
    }
    fn is_printable(&self) -> bool {
        in_ranges(tables::PRINTABLE, *self)
    }
    fn is_upper(&self) -> bool {
        in_ranges(tables::UPPER, *self)
    }
    fn is_lower(&self) -> bool {
        in_ranges(tables::LOWER, *self)
    }
}

impl Kind for str {
    fn all_of(&self, check: impl Fn(char) -> bool) -> bool {
        !self.is_empty() && self.chars().all(check)
    }
    fn is_printable(&self) -> bool {
        self.chars().all(|c| c.is_printable())
    }
    fn is_upper(&self) -> bool {
        self.chars().any(|c| c.is_upper())
            && !self
                .chars()
                .any(|c| c.is_lower() || in_ranges(tables::TITLED, c))
    }
    fn is_lower(&self) -> bool {
        self.chars().any(|c| c.is_lower())
            && !self
                .chars()
                .any(|c| c.is_upper() || in_ranges(tables::TITLED, c))
    }
}

/// `unicodedata.combining(c)`: a sign that lies on the letter before it.
pub fn combining(c: char) -> bool {
    in_ranges(tables::COMBINING, c)
}

/// A category that begins with M: also the vowel signs of Indian scripts.
pub fn is_mark(c: char) -> bool {
    in_ranges(tables::MARKS, c)
}

/// The category Cf: signs that nobody sees.
pub fn is_format(c: char) -> bool {
    in_ranges(tables::FORMAT, c)
}

/// A category that begins with P.
pub fn is_punctuation(c: char) -> bool {
    in_ranges(tables::PUNCTUATION, c)
}

/// A category that begins with S.
pub fn is_symbol(c: char) -> bool {
    in_ranges(tables::SYMBOLS, c)
}

/// The value of a digit of any script.
pub fn decimal(c: char) -> Option<u32> {
    if c.is_ascii() {
        return c.to_digit(10);
    }
    let n = c as u32;
    let at = tables::DECIMAL_ZERO.partition_point(|&(_, last)| last < n);
    tables::DECIMAL_ZERO
        .get(at)
        .filter(|&&(zero, _)| zero <= n)
        .map(|&(zero, _)| n - zero)
}

/// `unicodedata.normalize("NFKC", text)` and its sisters.
pub mod normal {
    use unicode_normalization::UnicodeNormalization;

    pub fn nfc(text: &str) -> String {
        text.nfc().collect()
    }
    pub fn nfd(text: &str) -> String {
        text.nfd().collect()
    }
    pub fn nfkc(text: &str) -> String {
        text.nfkc().collect()
    }
    pub fn nfkd(text: &str) -> String {
        text.nfkd().collect()
    }
}

// ---- a whole text

/// The methods of Python's `str` that Rust has not, or has with other rules. All counting is in characters.
pub trait Str {
    fn casefold(&self) -> String;
    /// `lower()`. Rust knows newer letters than the Python of the app, so it has its own table.
    fn low(&self) -> String;
    fn up(&self) -> String;
    fn title(&self) -> String;
    fn capitalize(&self) -> String;
    /// `strip()`
    fn bare(&self) -> &str;
    fn lbare(&self) -> &str;
    fn rbare(&self) -> &str;
    /// `strip(chars)`
    fn strip(&self, chars: &str) -> &str;
    fn lstrip(&self, chars: &str) -> &str;
    fn rstrip(&self, chars: &str) -> &str;
    /// `split()`: the words.
    fn words(&self) -> Vec<&str>;
    /// `" ".join(text.split())`
    fn squash(&self) -> String;
    /// `split(None, most)`: the first words, and the rest as it is.
    fn words_some(&self, most: usize) -> Vec<&str>;
    fn splitlines(&self) -> Vec<&str>;
    fn partition(&self, by: &str) -> (&str, &str, &str);
    fn rpartition(&self, by: &str) -> (&str, &str, &str);
    /// `len(text)`
    fn size(&self) -> usize;
    /// `text[:n]`. A negative number counts from the end.
    fn head(&self, n: isize) -> &str;
    /// `text[n:]`
    fn tail(&self, n: isize) -> &str;
    /// `text[a:b]`
    fn cut(&self, from: isize, to: isize) -> &str;
    fn first(&self) -> Option<char>;
    fn last(&self) -> Option<char>;
    /// `text[n]`
    fn at(&self, n: isize) -> Option<char>;
    /// `text.find(part)` in characters. None instead of -1.
    fn place(&self, part: &str) -> Option<usize>;
    fn rplace(&self, part: &str) -> Option<usize>;
    /// `text.count(part)`
    fn times(&self, part: &str) -> usize;
    /// `text.replace(old, new, count)`
    fn replace_some(&self, old: &str, new: &str, count: usize) -> String;
    fn zfill(&self, wide: usize) -> String;
    /// `repr(text)`
    fn repr(&self) -> String;
    /// `removeprefix`, `removesuffix`
    fn without_start(&self, start: &str) -> &str;
    fn without_end(&self, end: &str) -> &str;
    fn has_any(&self, parts: &[&str]) -> bool;
    fn starts_any(&self, parts: &[&str]) -> bool;
    fn ends_any(&self, parts: &[&str]) -> bool;
}

fn byte(text: &str, n: isize) -> usize {
    if n >= 0 {
        text.char_indices()
            .nth(n as usize)
            .map_or(text.len(), |(at, _)| at)
    } else {
        text.char_indices()
            .rev()
            .nth(n.unsigned_abs() - 1)
            .map_or(0, |(at, _)| at)
    }
}

/// `Σ` at the end of a word is `ς`.
fn last_sigma(text: &str, at: usize) -> bool {
    let cased = |c: char| c.is_upper() || c.is_lower() || in_ranges(tables::TITLED, c);
    // Signs that do not end a word: marks, unseen signs, and what stands inside of words.
    let through = |c: &char| is_mark(*c) || is_format(*c) || "'.:^`¨¯·´¸’ʼ".contains(*c);
    let before = text[..at]
        .chars()
        .rev()
        .find(|c| !through(c))
        .is_some_and(cased);
    let after = text[at..]
        .chars()
        .skip(1)
        .find(|c| !through(c))
        .is_some_and(cased);
    before && !after
}

fn lowered(text: &str, at: usize, c: char, out: &mut String) {
    if c == '\u{3a3}' {
        out.push(if last_sigma(text, at) {
            '\u{3c2}'
        } else {
            '\u{3c3}'
        });
    } else if let Some(more) = mapped(tables::FULL_LOWER, c) {
        out.push_str(more);
    } else {
        out.push(simple_lower(c));
    }
}

fn upped(c: char, out: &mut String) {
    match mapped(tables::FULL_UPPER, c) {
        Some(more) => out.push_str(more),
        None => out.push(simple_upper(c)),
    }
}

fn titled(c: char, out: &mut String) {
    match mapped(tables::TITLE, c) {
        Some(more) => out.push_str(more),
        None => upped(c, out),
    }
}

impl Str for str {
    fn casefold(&self) -> String {
        if self.is_ascii() {
            return self.to_ascii_lowercase();
        }
        let mut out = String::with_capacity(self.len());
        for c in self.chars() {
            match mapped(tables::FOLD, c) {
                Some(more) => out.push_str(more),
                None => out.push(simple_lower(c)),
            }
        }
        out
    }

    fn low(&self) -> String {
        if self.is_ascii() {
            return self.to_ascii_lowercase();
        }
        let mut out = String::with_capacity(self.len());
        for (at, c) in self.char_indices() {
            lowered(self, at, c, &mut out);
        }
        out
    }

    fn up(&self) -> String {
        let mut out = String::with_capacity(self.len());
        self.chars().for_each(|c| upped(c, &mut out));
        out
    }

    fn title(&self) -> String {
        let mut out = String::with_capacity(self.len());
        let mut inside = false;
        for (at, c) in self.char_indices() {
            if inside {
                lowered(self, at, c, &mut out);
            } else {
                titled(c, &mut out);
            }
            inside = c.is_upper() || c.is_lower() || in_ranges(tables::TITLED, c);
        }
        out
    }

    fn capitalize(&self) -> String {
        let mut out = String::with_capacity(self.len());
        for (at, c) in self.char_indices() {
            if at == 0 {
                titled(c, &mut out);
            } else {
                lowered(self, at, c, &mut out);
            }
        }
        out
    }

    fn bare(&self) -> &str {
        self.trim_matches(|c: char| c.is_space())
    }
    fn lbare(&self) -> &str {
        self.trim_start_matches(|c: char| c.is_space())
    }
    fn rbare(&self) -> &str {
        self.trim_end_matches(|c: char| c.is_space())
    }
    fn strip(&self, chars: &str) -> &str {
        self.trim_matches(|c| chars.contains(c))
    }
    fn lstrip(&self, chars: &str) -> &str {
        self.trim_start_matches(|c| chars.contains(c))
    }
    fn rstrip(&self, chars: &str) -> &str {
        self.trim_end_matches(|c| chars.contains(c))
    }

    fn words(&self) -> Vec<&str> {
        self.split(|c: char| c.is_space())
            .filter(|w| !w.is_empty())
            .collect()
    }

    fn squash(&self) -> String {
        self.words().join(" ")
    }

    fn words_some(&self, most: usize) -> Vec<&str> {
        let mut out = vec![];
        let mut rest = self.lbare();
        while !rest.is_empty() && out.len() < most {
            let end = rest.find(|c: char| c.is_space()).unwrap_or(rest.len());
            out.push(&rest[..end]);
            rest = rest[end..].lbare();
        }
        if !rest.is_empty() {
            out.push(rest);
        }
        out
    }

    fn splitlines(&self) -> Vec<&str> {
        let mut out = vec![];
        let mut from = 0;
        let mut chars = self.char_indices().peekable();
        while let Some((at, c)) = chars.next() {
            if !matches!(
                c,
                '\n' | '\r' | '\x0b' | '\x0c' | '\x1c'
                    ..='\x1e' | '\u{85}' | '\u{2028}' | '\u{2029}'
            ) {
                continue;
            }
            out.push(&self[from..at]);
            from = at + c.len_utf8();
            if c == '\r' && chars.next_if(|&(_, c)| c == '\n').is_some() {
                from += 1;
            }
        }
        if from < self.len() {
            out.push(&self[from..]);
        }
        out
    }

    fn partition(&self, by: &str) -> (&str, &str, &str) {
        match self.find(by) {
            Some(at) => (
                &self[..at],
                &self[at..at + by.len()],
                &self[at + by.len()..],
            ),
            None => (self, "", ""),
        }
    }

    fn rpartition(&self, by: &str) -> (&str, &str, &str) {
        match self.rfind(by) {
            Some(at) => (
                &self[..at],
                &self[at..at + by.len()],
                &self[at + by.len()..],
            ),
            None => ("", "", self),
        }
    }

    fn size(&self) -> usize {
        self.chars().count()
    }

    fn head(&self, n: isize) -> &str {
        &self[..byte(self, n)]
    }

    fn tail(&self, n: isize) -> &str {
        &self[byte(self, n)..]
    }

    fn cut(&self, from: isize, to: isize) -> &str {
        let (a, b) = (byte(self, from), byte(self, to));
        if a < b { &self[a..b] } else { "" }
    }

    fn first(&self) -> Option<char> {
        self.chars().next()
    }

    fn last(&self) -> Option<char> {
        self.chars().next_back()
    }

    fn at(&self, n: isize) -> Option<char> {
        if n >= 0 {
            self.chars().nth(n as usize)
        } else {
            self.chars().rev().nth(n.unsigned_abs() - 1)
        }
    }

    fn place(&self, part: &str) -> Option<usize> {
        self.find(part).map(|at| self[..at].size())
    }

    fn rplace(&self, part: &str) -> Option<usize> {
        self.rfind(part).map(|at| self[..at].size())
    }

    fn times(&self, part: &str) -> usize {
        if part.is_empty() {
            self.size() + 1
        } else {
            self.matches(part).count()
        }
    }

    fn replace_some(&self, old: &str, new: &str, count: usize) -> String {
        self.replacen(old, new, count)
    }

    fn zfill(&self, wide: usize) -> String {
        let (sign, digits) = match self.first() {
            Some('+' | '-') => self.split_at(1),
            _ => ("", self),
        };
        let more = wide.saturating_sub(self.size());
        format!("{sign}{}{digits}", "0".repeat(more))
    }

    fn repr(&self) -> String {
        let quote = if self.contains('\'') && !self.contains('"') {
            '"'
        } else {
            '\''
        };
        let mut out = String::from(quote);
        for c in self.chars() {
            let n = c as u32;
            match c {
                '\t' => out += "\\t",
                '\n' => out += "\\n",
                '\r' => out += "\\r",
                _ if c == quote || c == '\\' => {
                    out.push('\\');
                    out.push(c);
                }
                _ if c.is_printable() => out.push(c),
                _ if n < 0x100 => out += &format!("\\x{n:02x}"),
                _ if n < 0x10000 => out += &format!("\\u{n:04x}"),
                _ => out += &format!("\\U{n:08x}"),
            }
        }
        out.push(quote);
        out
    }

    fn without_start(&self, start: &str) -> &str {
        self.strip_prefix(start).unwrap_or(self)
    }

    fn without_end(&self, end: &str) -> &str {
        self.strip_suffix(end).unwrap_or(self)
    }

    fn has_any(&self, parts: &[&str]) -> bool {
        parts.iter().any(|part| self.contains(part))
    }

    fn starts_any(&self, parts: &[&str]) -> bool {
        parts.iter().any(|part| self.starts_with(part))
    }

    fn ends_any(&self, parts: &[&str]) -> bool {
        parts.iter().any(|part| self.ends_with(part))
    }
}
