//! Reads `grammar.txt` once, into rules that the parser follows.

use super::{
    make::{self, Act},
    token::Tok,
};
use std::{collections::HashMap, rc::Rc};

pub enum Item {
    /// This word or this sign.
    Is(u16),
    /// A name that is a word of the language only here.
    Soft(u16),
    /// Any of the names that can be such a word.
    AnySoft,
    Kind(Tok),
    Rule(u16),
    Group(Vec<Alt>),
    May(Box<Item>),
    Many(Box<Item>, bool),
    /// Several with this sign between them.
    Between(u16, Box<Item>),
    Look(bool, Box<Item>),
    /// No other way from here on.
    Cut,
    /// It has to come, else that is the complaint.
    Must(u16),
}

pub struct Alt {
    /// Whether the action gets what it is.
    pub items: Vec<(bool, Item)>,
    pub act: Option<Act>,
    /// Only tried when somebody looks for a mistake.
    pub invalid: bool,
}

pub struct Rule {
    pub name: String,
    pub memo: bool,
    pub left: bool,
    /// In it nobody looks for mistakes.
    pub plain: bool,
    pub alts: Vec<Alt>,
}

pub struct Grammar {
    pub rules: Vec<Rule>,
    /// The words and signs that it knows. The number is their place, beginning with 1.
    pub words: HashMap<String, u16>,
    pub signs: Vec<String>,
}

struct Reader {
    tokens: Vec<String>,
    at: usize,
    numbers: HashMap<String, u16>,
    words: HashMap<String, u16>,
    signs: Vec<String>,
}

thread_local!(static GRAMMAR: Rc<Grammar> = Rc::new(read()));

pub fn grammar() -> Rc<Grammar> {
    GRAMMAR.with(Rc::clone)
}

/// The words and signs of the notation itself.
fn cut(line: &str) -> Vec<&str> {
    let mut out = vec![];
    let mut rest = line;
    while let Some(c) = rest.chars().next() {
        let size = match c {
            ' ' => {
                rest = &rest[1..];
                continue;
            }
            '\'' | '"' => rest[1..].find(c).map_or(rest.len(), |n| n + 2),
            '&' if rest.starts_with("&&") => 2,
            _ if c.is_alphanumeric() || c == '_' => rest
                .find(|c: char| !(c.is_alphanumeric() || c == '_'))
                .unwrap_or(rest.len()),
            _ => 1,
        };
        out.push(&rest[..size]);
        rest = &rest[size..];
    }
    out
}

fn read() -> Grammar {
    let text = include_str!("grammar.txt");
    // A rule begins at the edge, and goes on in the lines that do not
    let mut rules: Vec<(&str, String)> = vec![];
    for line in text.lines().filter(|line| !line.starts_with('#')) {
        if line.trim().is_empty() {
            continue;
        }
        if line.starts_with(' ') {
            if let Some(last) = rules.last_mut() {
                last.1 += " ";
                last.1 += line.trim();
            }
        } else if let Some((name, body)) = line.split_once(':') {
            rules.push((name, body.trim().to_owned()));
        }
    }
    let bare = |head: &'static str| head.split(' ').next().unwrap_or(head);
    let numbers = (0u16..)
        .zip(&rules)
        .map(|(n, (head, _))| (bare(head).to_owned(), n))
        .collect();
    let mut reader = Reader {
        tokens: vec![],
        at: 0,
        numbers,
        words: HashMap::new(),
        signs: vec![],
    };
    let mut out = vec![];
    for (head, body) in &rules {
        reader.tokens = cut(body).into_iter().map(str::to_owned).collect();
        reader.at = 0;
        let alts = reader.alts();
        out.push(Rule {
            name: bare(head).to_owned(),
            memo: head.contains("(memo)"),
            left: head.contains("(left)"),
            plain: head.contains("(plain)"),
            alts,
        });
    }
    let mut grammar = Grammar {
        rules: out,
        words: reader.words,
        signs: reader.signs,
    };
    let invalid: Vec<bool> = grammar
        .rules
        .iter()
        .map(|rule| rule.name.starts_with("invalid_"))
        .collect();
    for rule in &mut grammar.rules {
        for alt in &mut rule.alts {
            alt.invalid = matches!(&alt.items[..], [(_, Item::Rule(n))] if invalid[*n as usize]);
        }
    }
    grammar
}

impl Reader {
    fn peek(&self) -> &str {
        self.tokens.get(self.at).map_or("", String::as_str)
    }

    fn eat(&mut self, sign: &str) -> bool {
        let there = self.peek() == sign;
        self.at += usize::from(there);
        there
    }

    fn alts(&mut self) -> Vec<Alt> {
        let mut out = vec![];
        self.eat("|");
        loop {
            out.push(self.alt());
            if !self.eat("|") {
                return out;
            }
        }
    }

    fn alt(&mut self) -> Alt {
        let mut items = vec![];
        let mut act = None;
        while !matches!(self.peek(), "|" | ")" | "") {
            if self.eat("{") {
                act = Some(make::act(self.peek()));
                self.at += 2;
                break;
            }
            let bound = self.tokens.get(self.at + 1).is_some_and(|one| one == "=");
            self.at += if bound { 2 } else { 0 };
            items.push((bound, self.item()));
        }
        Alt {
            items,
            act,
            invalid: false,
        }
    }

    fn item(&mut self) -> Item {
        if self.eat("~") {
            return Item::Cut;
        }
        if self.eat("&&") {
            return match self.one() {
                Item::Is(n) => Item::Must(n),
                other => other,
            };
        }
        for (sign, there) in [("&", true), ("!", false)] {
            if self.eat(sign) {
                return Item::Look(there, Box::new(self.one()));
            }
        }
        let one = self.one();
        if self.eat(".") {
            let Item::Is(sign) = one else { return one };
            let what = self.one();
            self.eat("+");
            return Item::Between(sign, Box::new(what));
        }
        if self.eat("?") {
            Item::May(Box::new(one))
        } else if self.eat("*") {
            Item::Many(Box::new(one), false)
        } else if self.eat("+") {
            Item::Many(Box::new(one), true)
        } else {
            one
        }
    }

    fn word(&mut self, text: &str) -> u16 {
        if let Some(n) = self.words.get(text) {
            return *n;
        }
        self.signs.push(text.to_owned());
        let n = self.signs.len() as u16;
        self.words.insert(text.to_owned(), n);
        n
    }

    fn one(&mut self) -> Item {
        let token = self.peek().to_owned();
        self.at += 1;
        if let Some(text) = token.strip_prefix('\'') {
            return Item::Is(self.word(text.trim_end_matches('\'')));
        }
        if let Some(text) = token.strip_prefix('"') {
            return Item::Soft(self.word(text.trim_end_matches('"')));
        }
        if token == "(" {
            let alts = self.alts();
            self.eat(")");
            return Item::Group(alts);
        }
        Item::Kind(match &*token {
            "NAME" => Tok::Name,
            "NUMBER" => Tok::Number,
            "STRING" => Tok::String,
            "FSTART" => Tok::FStart,
            "FMIDDLE" => Tok::FMiddle,
            "FEND" => Tok::FEnd,
            "NEWLINE" => Tok::Newline,
            "INDENT" => Tok::Indent,
            "DEDENT" => Tok::Dedent,
            "END" => Tok::End,
            "SOFT" => return Item::AnySoft,
            name => match self.numbers.get(name) {
                Some(n) => return Item::Rule(*n),
                None => panic!("the grammar knows no rule {name}"),
            },
        })
    }
}
