//! Follows the grammar through a program, as the parser of Python does it: one way after the other, the first that fits wins. When none does, it goes
//! through it once more and looks for what somebody may have meant.

use super::{
    ast::Block,
    grammar::{Alt, Grammar, Item, grammar},
    make::Got,
    token::{Done, Reader, Tok, Token, Wrong},
};
use std::{collections::HashMap, rc::Rc};

pub type Read<T> = Result<T, Wrong>;

/// So deep may rules lie in each other.
const DEEPEST: usize = 4000;
const SOFT: &[&str] = &["_", "case", "match", "type"];

pub struct Parser {
    grammar: Rc<Grammar>,
    pub reader: Reader,
    pub tokens: Vec<Token>,
    /// The number of the word or sign that a token is. 0: none that the grammar knows.
    words: Vec<u16>,
    pub mark: usize,
    /// Rules for mistakes are tried as well.
    invalid: bool,
    /// (rule, place) → what came of it, and the place behind it.
    memo: HashMap<(u16, u32), (Option<Got>, usize)>,
    level: usize,
}

/// The syntax tree of a program.
pub fn parse(code: &str) -> Read<Block> {
    let mut parser = Parser {
        grammar: grammar(),
        reader: Reader::new(code),
        tokens: vec![],
        words: vec![],
        mark: 0,
        invalid: false,
        memo: HashMap::new(),
        level: 0,
    };
    match parser.rule(0) {
        Ok(Some(Got::Block(all))) => return Ok(Rc::unwrap_or_clone(all)),
        Ok(_) => {}
        Err(wrong) => return Err(parser.first_of(wrong)),
    }
    // It cannot be read. Once more, with a look at what may have been meant
    let last = parser.tokens.len() - 1;
    (parser.mark, parser.invalid, parser.level) = (0, true, 0);
    parser.memo.clear();
    let wrong = match parser.rule(0) {
        Err(wrong) => wrong,
        Ok(_) => {
            let token = &parser.tokens[last];
            let why = match token.kind {
                Tok::Indent => "unexpected indent",
                Tok::Dedent => "unexpected unindent",
                _ => "invalid syntax",
            };
            let wrong = Wrong {
                line: token.line,
                why: why.into(),
            };
            if why != "invalid syntax" {
                return Err(wrong);
            }
            wrong
        }
    };
    Err(parser.first_of(wrong))
}

impl Parser {
    /// A text without an end or a bracket that is never closed further on is the better explanation.
    fn first_of(&mut self, wrong: Wrong) -> Wrong {
        if self.reader.done != Done::Ok {
            return wrong;
        }
        let line = self.tokens.last().map_or(0, |token| token.line);
        loop {
            match self.reader.read() {
                Ok(token) if token.kind == Tok::End => return wrong,
                Ok(_) => {}
                Err(later) if self.reader.done == Done::Wrong => return later,
                Err(_) => {
                    return match self.reader.open.last() {
                        Some((sign, its)) if line > *its => Wrong {
                            line: *its,
                            why: format!("'{}' was never closed", *sign as char),
                        },
                        _ => wrong,
                    };
                }
            }
        }
    }

    /// A complaint about this line.
    pub fn wrong<T>(&self, line: u32, why: impl Into<String>) -> Read<T> {
        Err(Wrong {
            line,
            why: why.into(),
        })
    }

    /// A complaint about the last word that was read.
    pub fn wrong_last<T>(&self, why: impl Into<String>) -> Read<T> {
        self.wrong(self.tokens.last().map_or(1, |token| token.line), why)
    }

    /// Reads on when nobody has been here yet.
    pub fn fill(&mut self) -> Read<()> {
        if self.mark < self.tokens.len() {
            return Ok(());
        }
        let token = match self.reader.read() {
            Ok(token) => token,
            Err(wrong) => {
                self.tokens.push(Token {
                    kind: Tok::Wrong,
                    text: "".into(),
                    line: self.reader.line,
                    col: -1,
                    end_line: self.reader.line,
                    end_col: -1,
                    level: 0,
                    shows: None,
                });
                self.words.push(0);
                return Err(wrong);
            }
        };
        let known = matches!(token.kind, Tok::Keyword | Tok::Op | Tok::Name);
        let word = known
            .then(|| self.grammar.words.get(&*token.text))
            .flatten();
        self.words.push(word.copied().unwrap_or(0));
        self.tokens.push(token);
        Ok(())
    }

    /// The token at the mark, when it is one of these.
    fn take(&mut self, is: impl Fn(&Token, u16) -> bool) -> Read<Option<Got>> {
        self.fill()?;
        let n = self.mark;
        if !is(&self.tokens[n], self.words[n]) {
            return Ok(None);
        }
        self.mark += 1;
        Ok(Some(Got::Token(n)))
    }

    fn rule(&mut self, n: u16) -> Read<Option<Got>> {
        let grammar = self.grammar.clone();
        let rule = &grammar.rules[n as usize];
        if self.level > DEEPEST {
            return self.wrong(1, "this program is too complex");
        }
        // Without a look for mistakes nothing depends on the way that led here. With it Python's own marks count
        let memo = rule.memo || rule.left || !self.invalid;
        let key = (n, self.mark as u32);
        if memo {
            self.fill()?;
            if let Some((got, mark)) = self.memo.get(&key) {
                self.mark = *mark;
                return Ok(got.clone());
            }
        }
        self.level += 1;
        let start = self.mark;
        let was = self.invalid;
        self.invalid &= !rule.plain;
        let got = if rule.left {
            let mut end = start;
            let mut best = None;
            loop {
                self.memo.insert(key, (best.clone(), self.mark));
                self.mark = start;
                let next = self.alts(&rule.alts)?;
                if next.is_none() || self.mark <= end {
                    break;
                }
                (end, best) = (self.mark, next);
            }
            self.mark = end;
            best
        } else {
            let got = self.alts(&rule.alts)?;
            if memo {
                self.memo.insert(key, (got.clone(), self.mark));
            }
            got
        };
        self.invalid = was;
        self.level -= 1;
        Ok(got)
    }

    fn alts(&mut self, alts: &[Alt]) -> Read<Option<Got>> {
        let start = self.mark;
        for alt in alts {
            if alt.invalid && !self.invalid {
                continue;
            }
            self.mark = start;
            let mut cut = false;
            match self.alt(alt, start, &mut cut)? {
                Some(got) => return Ok(got),
                None if cut => {
                    self.mark = start;
                    return Ok(None);
                }
                None => {}
            }
        }
        self.mark = start;
        Ok(None)
    }

    /// None: it does not fit. Some(None): it fits, but its action wants nothing to do with it. Then no other way is tried.
    fn alt(&mut self, alt: &Alt, start: usize, cut: &mut bool) -> Read<Option<Option<Got>>> {
        let mut bound = vec![];
        let mut only = Got::Yes;
        let names = alt.items.iter().any(|one| one.0);
        for (is_bound, item) in &alt.items {
            if matches!(item, Item::Cut) {
                *cut = true;
                continue;
            }
            let Some(got) = self.item(item)? else {
                return Ok(None);
            };
            if *is_bound {
                bound.push(got);
            } else if !names && !matches!(item, Item::Look(..)) {
                only = got;
            }
        }
        if let Some(act) = alt.act {
            return act(self, start, &bound).map(Some);
        }
        Ok(Some(Some(match bound.pop() {
            Some(got) => got,
            None => only,
        })))
    }

    fn item(&mut self, item: &Item) -> Read<Option<Got>> {
        match item {
            Item::Is(n) => self.take(|token, word| word == *n && token.kind != Tok::Name),
            Item::Soft(n) => self.take(|token, word| word == *n && token.kind == Tok::Name),
            Item::AnySoft => {
                self.take(|token, _| token.kind == Tok::Name && SOFT.contains(&&*token.text))
            }
            Item::Kind(kind) => self.take(|token, _| token.kind == *kind),
            Item::Rule(n) => self.rule(*n),
            Item::Group(alts) => self.alts(alts),
            Item::May(one) => {
                let start = self.mark;
                let got = self.item(one)?;
                if got.is_none() {
                    self.mark = start;
                }
                Ok(Some(got.unwrap_or(Got::No)))
            }
            Item::Many(one, some) => {
                let mut all = vec![];
                loop {
                    let start = self.mark;
                    let Some(got) = self.item(one)? else {
                        self.mark = start;
                        break;
                    };
                    all.push(got);
                }
                Ok((!all.is_empty() || !some).then(|| Got::Many(Rc::new(all))))
            }
            Item::Between(sign, one) => {
                let Some(first) = self.item(one)? else {
                    return Ok(None);
                };
                let mut all = vec![first];
                loop {
                    let start = self.mark;
                    if self.item(&Item::Is(*sign))?.is_some()
                        && let Some(got) = self.item(one)?
                    {
                        all.push(got);
                        continue;
                    }
                    self.mark = start;
                    return Ok(Some(Got::Many(Rc::new(all))));
                }
            }
            Item::Look(there, one) => {
                let start = self.mark;
                let got = self.item(one)?;
                self.mark = start;
                Ok((got.is_some() == *there).then_some(Got::Yes))
            }
            Item::Cut => Ok(Some(Got::Yes)),
            Item::Must(n) => {
                let got = self.item(&Item::Is(*n))?;
                if got.is_some() {
                    return Ok(got);
                }
                let sign = self.grammar.signs[*n as usize - 1].clone();
                self.wrong(self.tokens[self.mark].line, format!("expected '{sign}'"))
            }
        }
    }
}
