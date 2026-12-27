//! Cuts a program into words and signs, as Python's own reader does it (`Parser/lexer`), with the same complaints at the same lines.

use std::rc::Rc;
use xenode_py::Kind;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tok {
    Name,
    Keyword,
    Number,
    String,
    /// `f"`, the text in it, and its end.
    FStart,
    FMiddle,
    FEnd,
    Op,
    Newline,
    Indent,
    Dedent,
    End,
    /// Something that is none. The reader has complained about it.
    Wrong,
}

#[derive(Clone, Debug)]
pub struct Token {
    pub kind: Tok,
    pub text: Rc<str>,
    pub line: u32,
    /// In bytes. -1: it has no place of its own.
    pub col: i32,
    pub end_line: u32,
    pub end_col: i32,
    /// So many brackets are open behind it.
    pub level: usize,
    /// The text of what `f"{x=}"` shows.
    pub shows: Option<Rc<str>>,
}

/// Why a program cannot be read.
#[derive(Clone, Debug, PartialEq)]
pub struct Wrong {
    pub line: u32,
    pub why: String,
}

/// How the reader stands.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Done {
    Ok,
    /// Everything is read.
    End,
    /// The reader knows what is wrong.
    Wrong,
    /// It cannot go on. Python tells that only when nothing else is wrong.
    Stuck,
}

pub const KEYWORDS: &[&str] = &[
    "False", "None", "True", "and", "as", "assert", "async", "await", "break", "class", "continue",
    "def", "del", "elif", "else", "except", "finally", "for", "from", "global", "if", "import",
    "in", "is", "lambda", "nonlocal", "not", "or", "pass", "raise", "return", "try", "while",
    "with", "yield",
];

const THREE: &[&str] = &["**=", "...", "//=", "<<=", ">>="];
const TWO: &[&str] = &[
    "!=", "%=", "&=", "**", "*=", "+=", "-=", "->", "//", "/=", ":=", "<<", "<=", "<>", "==", ">=",
    ">>", "@=", "^=", "|=",
];

/// So many brackets, texts and indents may lie in each other.
const BRACKETS: usize = 200;
const TEXTS: usize = 150;
const INDENTS: usize = 100;
const EXPRESSIONS: i32 = 3;

/// A text with expressions in it that is being read.
struct Mode {
    /// Its text is read now, else one of its expressions.
    text: bool,
    quote: u8,
    quotes: usize,
    raw: bool,
    /// How many `{` are open in it, and at which of them its expressions have begun.
    depth: i32,
    began: i32,
    in_format: bool,
    in_debug: bool,
    first_line: u32,
    start: usize,
    /// Where the expression begins that is read now.
    expression: Option<usize>,
}

pub struct Reader {
    text: Vec<u8>,
    cur: usize,
    /// The end of the line that is read now, and its beginning.
    fetched: usize,
    line_start: usize,
    pub line: u32,
    at_line_start: bool,
    indents: Vec<(usize, usize)>,
    pending: i32,
    /// `(sign, line)` of every bracket that is open.
    pub open: Vec<(u8, u32)>,
    modes: Vec<Mode>,
    pub done: Done,
    /// Where a text began that may go over several lines.
    first_line: u32,
    first_start: usize,
}

type Read<T> = Result<T, Wrong>;

fn begins_name(c: Option<u8>) -> bool {
    c.is_some_and(|c| c.is_ascii_alphabetic() || c == b'_' || c >= 128)
}

fn in_name(c: Option<u8>) -> bool {
    c.is_some_and(|c| c.is_ascii_alphanumeric() || c == b'_' || c >= 128)
}

fn digit(c: Option<u8>) -> bool {
    c.is_some_and(|c| c.is_ascii_digit())
}

impl Reader {
    pub fn new(code: &str) -> Reader {
        let mut text = code.replace("\r\n", "\n").replace('\r', "\n").into_bytes();
        if text.last() != Some(&b'\n') {
            text.push(b'\n');
        }
        Reader {
            text,
            cur: 0,
            fetched: 0,
            line_start: 0,
            line: 0,
            at_line_start: true,
            indents: vec![(0, 0)],
            pending: 0,
            open: vec![],
            modes: vec![],
            done: Done::Ok,
            first_line: 0,
            first_start: 0,
        }
    }

    fn next(&mut self) -> Option<u8> {
        if self.cur == self.fetched {
            if self.cur >= self.text.len() {
                self.done = Done::End;
                return None;
            }
            self.line += 1;
            self.line_start = self.cur;
            let rest = &self.text[self.cur..];
            self.fetched = self.cur
                + rest
                    .iter()
                    .position(|b| *b == b'\n')
                    .map_or(rest.len(), |n| n + 1);
        }
        self.cur += 1;
        Some(self.text[self.cur - 1])
    }

    fn back(&mut self, c: Option<u8>) {
        if c.is_some() {
            self.cur -= 1;
        }
    }

    fn wrong<T>(&mut self, why: impl Into<String>) -> Read<T> {
        self.done = Done::Wrong;
        Err(Wrong {
            line: self.line,
            why: why.into(),
        })
    }

    fn stuck<T>(&mut self, why: &str) -> Read<T> {
        let wrong = self.wrong(why);
        self.done = Done::Stuck;
        wrong
    }

    fn slice(&self, from: usize, to: usize) -> Rc<str> {
        String::from_utf8_lossy(&self.text[from..to]).into()
    }

    /// `place`: from where to where. None: it has no place of its own.
    fn token(&self, kind: Tok, place: Option<(usize, usize)>) -> Token {
        let text = kind == Tok::String;
        let (line, start) = if text {
            (self.first_line, self.first_start)
        } else {
            (self.line, self.line_start)
        };
        let (from, to) = place.unwrap_or_default();
        Token {
            kind,
            text: self.slice(from, to),
            line,
            col: match place {
                Some((from, _)) if from >= start => (from - start) as i32,
                _ => -1,
            },
            end_line: self.line,
            end_col: match place {
                Some((_, to)) if to >= self.line_start => (to - self.line_start) as i32,
                _ => -1,
            },
            level: self.open.len(),
            shows: None,
        }
    }

    /// The next one.
    pub fn read(&mut self) -> Read<Token> {
        match self.modes.last() {
            Some(mode) if mode.text => self.read_text(),
            _ => self.read_plain(),
        }
    }

    fn is_in_expression(&self) -> bool {
        self.modes.last().is_some_and(|mode| mode.began >= 0)
    }

    /// The next line after a `\`.
    fn go_on(&mut self) -> Read<Option<u8>> {
        if self.next() != Some(b'\n') {
            return self.stuck("unexpected character after line continuation character");
        }
        let c = self.next();
        if c.is_none() {
            return self.end_too_early();
        }
        self.back(c);
        Ok(c)
    }

    fn end_too_early<T>(&mut self) -> Read<T> {
        if let Some((sign, line)) = self.open.last() {
            return Err(Wrong {
                line: *line,
                why: format!("'{}' was never closed", *sign as char),
            });
        }
        Err(Wrong {
            line: self.line,
            why: "unexpected EOF while parsing".into(),
        })
    }

    /// The spaces before the first word of a line. Gives whether there is anything else in this line.
    fn indent(&mut self) -> Read<bool> {
        let (mut col, mut other, mut kept) = (0, 0, 0);
        self.at_line_start = false;
        let c = loop {
            let c = self.next();
            match c {
                Some(b' ') => {
                    col += 1;
                    other += 1;
                }
                Some(b'\t') => {
                    col = (col / 8 + 1) * 8;
                    other += 1;
                }
                Some(b'\x0c') => (col, other) = (0, 0),
                Some(b'\\') => {
                    kept = if kept > 0 { kept } else { col };
                    self.go_on()?;
                }
                _ => break c,
            }
        };
        self.back(c);
        if matches!(c, Some(b'#' | b'\n')) {
            return Ok(false);
        }
        if !self.open.is_empty() {
            return Ok(true);
        }
        if kept > 0 {
            (col, other) = (kept, kept);
        }
        let (now, now_other) = self.indents.last().copied().unwrap_or_default();
        let mixed = "inconsistent use of tabs and spaces in indentation";
        if col == now {
            if other != now_other {
                return self.stuck(mixed);
            }
        } else if col > now {
            if self.indents.len() >= INDENTS {
                return self.stuck("too many levels of indentation");
            }
            if other <= now_other {
                return self.stuck(mixed);
            }
            self.pending += 1;
            self.indents.push((col, other));
        } else {
            while self.indents.len() > 1 && self.indents.last().is_some_and(|one| col < one.0) {
                self.pending -= 1;
                self.indents.pop();
            }
            let (now, now_other) = self.indents.last().copied().unwrap_or_default();
            if col != now {
                return self.stuck("unindent does not match any outer indentation level");
            }
            if other != now_other {
                return self.stuck(mixed);
            }
        }
        Ok(true)
    }

    fn read_plain(&mut self) -> Read<Token> {
        loop {
            let mut blank = false;
            if self.at_line_start {
                blank = !self.indent()?;
            }
            if self.pending != 0 {
                let kind = if self.pending < 0 {
                    self.pending += 1;
                    Tok::Dedent
                } else {
                    self.pending -= 1;
                    Tok::Indent
                };
                return Ok(self.token(kind, None));
            }
            loop {
                let mut c = self.next();
                while matches!(c, Some(b' ' | b'\t' | b'\x0c')) {
                    c = self.next();
                }
                if c == Some(b'#') {
                    while !matches!(c, None | Some(b'\n')) {
                        c = self.next();
                    }
                }
                let start = self.cur - usize::from(c.is_some());
                let Some(c) = c else {
                    if !self.open.is_empty() {
                        return self.end_too_early();
                    }
                    return Ok(self.token(Tok::End, Some((start, start))));
                };
                if begins_name(Some(c)) {
                    return self.name(start, c);
                }
                if c == b'\n' {
                    self.at_line_start = true;
                    if blank || !self.open.is_empty() {
                        break; // on with the next line
                    }
                    return Ok(self.token(Tok::Newline, Some((start, start))));
                }
                if c == b'.' {
                    let more = self.next();
                    if digit(more) {
                        return self.fraction(start, more);
                    }
                    self.back(more);
                }
                if c.is_ascii_digit() {
                    return self.number(start, c);
                }
                if c == b'\'' || c == b'"' {
                    return self.string(start, c);
                }
                if c == b'\\' {
                    self.go_on()?;
                    continue;
                }
                return self.sign(start, c);
            }
        }
    }

    fn name(&mut self, start: usize, first: u8) -> Read<Token> {
        // `b"`, `rb"`, `f"` and their like begin a text
        let (mut b, mut r, mut u, mut f) = (false, false, false, false);
        let mut c = Some(first);
        loop {
            match c.map(|c| c.to_ascii_lowercase()) {
                Some(b'b') if !(b || u || f) => b = true,
                Some(b'u') if !(b || u || r || f) => u = true,
                Some(b'r') if !(r || u) => r = true,
                Some(b'f') if !(f || b || u) => f = true,
                _ => break,
            }
            c = self.next();
            if let Some(quote @ (b'\'' | b'"')) = c {
                return if f {
                    self.text_start(start, quote)
                } else {
                    self.string(start, quote)
                };
            }
        }
        let mut ascii = true;
        while in_name(c) {
            ascii &= c.is_some_and(|c| c < 128);
            c = self.next();
        }
        self.back(c);
        let mut token = self.token(Tok::Name, Some((start, self.cur)));
        if !ascii {
            self.check_name(&token.text)?;
        } else if KEYWORDS.binary_search(&&*token.text).is_ok() {
            token.kind = Tok::Keyword;
        }
        Ok(token)
    }

    fn check_name(&mut self, name: &str) -> Read<()> {
        let fits = |n: usize, c: char| {
            c == '_'
                || if n == 0 {
                    unicode_ident::is_xid_start(c)
                } else {
                    unicode_ident::is_xid_continue(c)
                }
        };
        match name.chars().enumerate().find(|(n, c)| !fits(*n, *c)) {
            None => Ok(()),
            Some((_, c)) if c.is_printable() => {
                self.wrong(format!("invalid character '{c}' (U+{:04X})", c as u32))
            }
            Some((_, c)) => self.strange(c),
        }
    }

    fn strange<T>(&mut self, c: char) -> Read<T> {
        self.wrong(format!(
            "invalid non-printable character U+{:04X}",
            c as u32
        ))
    }

    // ---- numbers

    /// The digits behind the first one. Gives what stands behind them.
    fn digits(&mut self, is: impl Fn(u8) -> bool, sort: &str) -> Read<Option<u8>> {
        loop {
            let mut c = self.next();
            while c.is_some_and(&is) {
                c = self.next();
            }
            if c != Some(b'_') {
                return Ok(c);
            }
            c = self.next();
            if !c.is_some_and(&is) {
                self.back(c);
                return self.wrong(format!("invalid {sort} literal"));
            }
        }
    }

    /// Behind a number no letter may stand, unless it begins a word such as `if`.
    fn end_number(&mut self, start: usize, c: Option<u8>, sort: &str) -> Read<Token> {
        self.back(c);
        let rest = &self.text[self.cur..];
        let words: [&[u8]; 8] = [b"and", b"else", b"for", b"if", b"in", b"is", b"or", b"not"];
        let word = words.iter().any(|word| rest.starts_with(word));
        if !word && c.is_some_and(|c| c < 128) && in_name(c) {
            return self.wrong(format!("invalid {sort} literal"));
        }
        Ok(self.token(Tok::Number, Some((start, self.cur))))
    }

    fn number(&mut self, start: usize, first: u8) -> Read<Token> {
        const DECIMAL: fn(u8) -> bool = |c| c.is_ascii_digit();
        if first != b'0' {
            let c = self.digits(DECIMAL, "decimal")?;
            return self.behind_digits(start, c);
        }
        let mut c = self.next();
        let (sort, most): (&str, u8) = match c {
            Some(b'x' | b'X') => ("hexadecimal", 16),
            Some(b'o' | b'O') => ("octal", 8),
            Some(b'b' | b'B') => ("binary", 2),
            _ => ("decimal", 10),
        };
        if most != 10 {
            let is = move |c: u8| (c as char).is_digit(u32::from(most));
            c = self.next();
            loop {
                if c == Some(b'_') {
                    c = self.next();
                }
                if !c.is_some_and(is) {
                    if digit(c) {
                        return self.no_digit(c, sort);
                    }
                    self.back(c);
                    return self.wrong(format!("invalid {sort} literal"));
                }
                while c.is_some_and(is) {
                    c = self.next();
                }
                if c != Some(b'_') {
                    break;
                }
            }
            if digit(c) {
                return self.no_digit(c, sort);
            }
            return self.end_number(start, c, sort);
        }
        // `0`, `00`, and `0.5`
        let mut nonzero = false;
        loop {
            if c == Some(b'_') {
                c = self.next();
                if !digit(c) {
                    self.back(c);
                    return self.wrong("invalid decimal literal");
                }
            }
            if c != Some(b'0') {
                break;
            }
            c = self.next();
        }
        if digit(c) {
            nonzero = true;
            c = self.digits(DECIMAL, "decimal")?;
        }
        if nonzero && !matches!(c, Some(b'.' | b'e' | b'E' | b'j' | b'J')) {
            self.back(c);
            return self.wrong(
                "leading zeros in decimal integer literals are not permitted; use an 0o prefix for octal integers",
            );
        }
        self.behind_digits(start, c)
    }

    fn no_digit<T>(&mut self, c: Option<u8>, sort: &str) -> Read<T> {
        let c = c.unwrap_or(b'?') as char;
        self.wrong(format!("invalid digit '{c}' in {sort} literal"))
    }

    fn behind_digits(&mut self, start: usize, c: Option<u8>) -> Read<Token> {
        match c {
            Some(b'.') => {
                let c = self.next();
                self.fraction(start, c)
            }
            Some(b'e' | b'E') => self.exponent(start, c),
            Some(b'j' | b'J') => {
                let c = self.next();
                self.end_number(start, c, "imaginary")
            }
            _ => self.end_number(start, c, "decimal"),
        }
    }

    /// Behind the point. `c`: what has been read there.
    fn fraction(&mut self, start: usize, mut c: Option<u8>) -> Read<Token> {
        if digit(c) {
            c = self.digits(|c| c.is_ascii_digit(), "decimal")?;
        }
        match c {
            Some(b'.') => self.end_number(start, c, "decimal"),
            _ => self.behind_digits(start, c),
        }
    }

    fn exponent(&mut self, start: usize, e: Option<u8>) -> Read<Token> {
        let mut c = self.next();
        if matches!(c, Some(b'+' | b'-')) {
            c = self.next();
            if !digit(c) {
                self.back(c);
                return self.wrong("invalid decimal literal");
            }
        } else if !digit(c) {
            self.back(c);
            return self.end_number(start, e, "decimal");
        }
        let c = self.digits(|c| c.is_ascii_digit(), "decimal")?;
        if matches!(c, Some(b'j' | b'J')) {
            let c = self.next();
            return self.end_number(start, c, "imaginary");
        }
        self.end_number(start, c, "decimal")
    }

    // ---- texts

    fn string(&mut self, start: usize, quote: u8) -> Read<Token> {
        self.first_line = self.line;
        self.first_start = self.line_start;
        let (mut size, mut end) = (1, 0);
        let mut c = self.next();
        if c == Some(quote) {
            c = self.next();
            if c == Some(quote) {
                size = 3;
            } else {
                end = 1; // it is empty
            }
        }
        if c != Some(quote) {
            self.back(c);
        }
        let mut escaped = false;
        while end != size {
            c = self.next();
            if c.is_none() || size == 1 && c == Some(b'\n') {
                let last = self.line;
                self.line = self.first_line;
                self.line_start = self.first_start;
                if let Some(mode) = self.modes.last()
                    && mode.quote == quote
                    && mode.quotes == size
                {
                    return self.wrong("f-string: expecting '}'");
                }
                return self.wrong(match (size, escaped) {
                    (3, _) => format!(
                        "unterminated triple-quoted string literal (detected at line {last})"
                    ),
                    (_, true) => format!(
                        "unterminated string literal (detected at line {last}); perhaps you escaped the end quote?"
                    ),
                    _ => format!("unterminated string literal (detected at line {last})"),
                });
            }
            if c == Some(quote) {
                end += 1;
            } else {
                end = 0;
                if c == Some(b'\\') {
                    c = self.next();
                    escaped |= c == Some(quote);
                }
            }
        }
        Ok(self.token(Tok::String, Some((start, self.cur))))
    }

    fn text_start(&mut self, start: usize, quote: u8) -> Read<Token> {
        let mut quotes = 1;
        let after = self.next();
        if after == Some(quote) {
            let more = self.next();
            if more == Some(quote) {
                quotes = 3;
            } else {
                self.back(more);
                self.back(after);
            }
        } else {
            self.back(after);
        }
        if self.modes.len() + 2 >= TEXTS {
            return self.wrong("too many nested f-strings");
        }
        let raw = self.text[start..self.cur]
            .iter()
            .any(|b| b.eq_ignore_ascii_case(&b'r'));
        self.modes.push(Mode {
            text: true,
            quote,
            quotes,
            raw,
            depth: 0,
            began: -1,
            in_format: false,
            in_debug: false,
            first_line: self.line,
            start,
            expression: None,
        });
        Ok(self.token(Tok::FStart, Some((start, self.cur))))
    }

    fn mode(&mut self) -> &mut Mode {
        let last = self.modes.len() - 1;
        &mut self.modes[last]
    }

    fn expression_begins(&mut self) -> Read<()> {
        self.mode().began += 1;
        if self.mode().began >= EXPRESSIONS {
            return self.wrong("f-string: expressions nested too deeply");
        }
        self.mode().text = false;
        Ok(())
    }

    fn read_text(&mut self) -> Read<Token> {
        let start = self.cur;
        let first_line = self.line;
        let c = self.next();
        if c == Some(b'{') {
            let more = self.next();
            self.back(more);
            self.back(c);
            if more != Some(b'{') {
                self.expression_begins()?;
                return self.read_plain();
            }
        } else {
            self.back(c);
        }
        let (quote, quotes) = (self.mode().quote, self.mode().quotes);
        let mut ends = true;
        for _ in 0..quotes {
            let c = self.next();
            if c != Some(quote) {
                self.back(c);
                ends = false;
                break;
            }
        }
        if ends {
            self.modes.pop();
            return Ok(self.token(Tok::FEnd, Some((start, self.cur))));
        }
        let place = self.middle(start, quote, quotes)?;
        let mut token = self.token(Tok::FMiddle, Some(place));
        token.line = first_line.max(1);
        Ok(token)
    }

    /// The text of an f-string up to its next expression, or to its end.
    fn middle(&mut self, start: usize, quote: u8, quotes: usize) -> Read<(usize, usize)> {
        let (mut end, mut named) = (0, false);
        while end != quotes {
            let c = self.next();
            let in_format = self.mode().in_format && self.is_in_expression();
            if c.is_none() || quotes == 1 && c == Some(b'\n') {
                if in_format && c == Some(b'\n') {
                    return self.wrong(
                        "f-string: newlines are not allowed in format specifiers for single quoted f-strings",
                    );
                }
                let last = self.line;
                self.line = self.mode().first_line;
                let more = if quotes == 3 { "triple-quoted " } else { "" };
                return self.wrong(format!(
                    "unterminated {more}f-string literal (detected at line {last})"
                ));
            }
            if c == Some(quote) {
                end += 1;
                continue;
            }
            end = 0;
            match c {
                Some(b'{') => {
                    self.note(b'{');
                    let more = self.next();
                    if more != Some(b'{') || in_format {
                        self.back(more);
                        self.back(c);
                        self.expression_begins()?;
                        return Ok((start, self.cur));
                    }
                    return Ok((start, self.cur - 1));
                }
                Some(b'}') => {
                    if named {
                        return Ok((start, self.cur));
                    }
                    let more = self.next();
                    if more == Some(b'}') && !in_format && self.mode().depth == 0 {
                        return Ok((start, self.cur - 1));
                    }
                    self.back(more);
                    self.back(c);
                    self.mode().text = false;
                    return Ok((start, self.cur));
                }
                Some(b'\\') => {
                    let more = self.next();
                    if matches!(more, Some(b'{' | b'}')) {
                        self.back(more);
                        continue;
                    }
                    if !self.mode().raw && more == Some(b'N') {
                        let brace = self.next();
                        if brace == Some(b'{') {
                            named = true;
                        } else {
                            self.back(brace);
                        }
                    }
                }
                _ => {}
            }
        }
        self.cur -= quotes;
        Ok((start, self.cur))
    }

    /// Notes where an expression of an f-string begins and ends, for `f"{x=}"`.
    fn note(&mut self, sign: u8) {
        let at = self.cur;
        if sign == b'{' && !self.modes.is_empty() {
            self.mode().expression = Some(at);
        }
    }

    /// The text of the expression that ends here, without its comments.
    fn shown(&mut self) -> Option<Rc<str>> {
        let from = self.mode().expression?;
        let text = String::from_utf8_lossy(&self.text[from..self.cur - 1]).into_owned();
        if !text.contains('#') {
            return Some(text.into());
        }
        let (mut out, mut quote, mut comment) = (String::new(), None, false);
        for c in text.chars() {
            if comment {
                if c == '\n' {
                    comment = false;
                    out.push(c);
                }
                continue;
            }
            match (quote, c) {
                (None, '\'' | '"') => quote = Some(c),
                (Some(open), _) if open == c => quote = None,
                (None, '#') => {
                    comment = true;
                    continue;
                }
                _ => {}
            }
            out.push(c);
        }
        Some(out.into())
    }

    // ---- signs

    fn sign(&mut self, start: usize, c: u8) -> Read<Token> {
        let mut shows = None;
        if self.is_in_expression() && matches!(c, b':' | b'}' | b'!' | b'{') {
            let mode = self.mode();
            let cursor = mode.depth - i32::from(c != b'{');
            let inside = cursor == 1 && (mode.in_debug || mode.in_format);
            let (began, valid) = (mode.began, cursor == 0 || inside);
            if valid && c == b'{' {
                self.note(c);
            }
            if valid && c != b'{' {
                shows = self.shown();
            }
            if c == b':' && cursor == began {
                let mode = self.mode();
                (mode.text, mode.in_format) = (true, true);
                let mut token = self.token(Tok::Op, Some((start, self.cur)));
                token.shows = shows;
                return Ok(token);
            }
        }
        let rest = &self.text[start..self.fetched.min(start + 3)];
        for (size, all) in [(3, THREE), (2, TWO)] {
            if rest.len() >= size && all.iter().any(|one| one.as_bytes() == &rest[..size]) {
                self.cur = start + size;
                return Ok(self.token(Tok::Op, Some((start, self.cur))));
            }
        }
        match c {
            b'(' | b'[' | b'{' => {
                if self.open.len() >= BRACKETS {
                    return self.wrong("too many nested parentheses");
                }
                self.open.push((c, self.line));
                if let Some(mode) = self.modes.last_mut() {
                    mode.depth += 1;
                }
            }
            b')' | b']' | b'}' => self.closes(c)?,
            _ if c < b' ' || c == 127 => return self.strange(c as char),
            b'=' if self.is_in_expression() => self.mode().in_debug = true,
            _ => {}
        }
        let mut token = self.token(Tok::Op, Some((start, self.cur)));
        token.shows = shows;
        Ok(token)
    }

    fn closes(&mut self, c: u8) -> Read<()> {
        let sign = c as char;
        if c == b'}' && self.modes.last().is_some_and(|mode| mode.depth == 0) {
            return self.wrong("f-string: single '}' is not allowed");
        }
        let Some((open, line)) = self.open.pop() else {
            return self.wrong(format!("unmatched '{sign}'"));
        };
        if !matches!((open, c), (b'(', b')') | (b'[', b']') | (b'{', b'}')) {
            if open == b'{'
                && let Some(mode) = self.modes.last()
                && mode.depth - 1 == mode.began
            {
                return self.wrong(format!("f-string: unmatched '{sign}'"));
            }
            let more = if line == self.line {
                String::new()
            } else {
                format!(" on line {line}")
            };
            return self.wrong(format!(
                "closing parenthesis '{sign}' does not match opening parenthesis '{}'{more}",
                open as char
            ));
        }
        if let Some(mode) = self.modes.last_mut() {
            mode.depth -= 1;
            if mode.depth < 0 {
                return self.wrong(format!("f-string: unmatched '{sign}'"));
            }
            if c == b'}' && mode.depth == mode.began {
                mode.began -= 1;
                (mode.text, mode.in_format, mode.in_debug) = (true, false, false);
            }
        }
        Ok(())
    }
}
