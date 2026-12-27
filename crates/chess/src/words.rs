//! Moves in words: as players write them, as one says them, and what somebody can mean.

use crate::{Game, KING, Move, NAMES, PAWN, QUEEN, called, letter, piece};
use xenode_py::{Re, Str, re};

impl Game {
    fn takes(&self, by: Move) -> bool {
        self.at(by.to()) != 0 || self.at(by.from()).abs() == PAWN && by.to() == self.ep
    }

    /// Two squares at once: only a king that castles does that.
    fn castles(&self, by: Move) -> bool {
        self.at(by.from()).abs() == KING && by.from().abs_diff(by.to()) == 2
    }

    /// As players write it: Nf3, exd5, O-O, e8=Q+.
    pub fn short(&self, by: Move) -> String {
        let (sq, to, new) = (by.from(), by.to(), by.becomes());
        let kind = self.at(sq).abs();
        let takes = if self.takes(by) { "x" } else { "" };
        let mut text = if self.castles(by) {
            if to > sq { "O-O" } else { "O-O-O" }.to_owned()
        } else if kind == PAWN {
            let from = if takes.is_empty() {
                String::new()
            } else {
                called(sq).head(1).to_owned()
            };
            let becomes = if new == 0 {
                String::new()
            } else {
                format!("={}", letter(new))
            };
            format!("{from}{takes}{}{becomes}", called(to))
        } else {
            let same = |one: &Move| {
                one.to() == to && one.from() != sq && self.at(one.from()) == self.at(sq)
            };
            let others: Vec<u8> = self
                .legal()
                .iter()
                .filter(|one| same(one))
                .map(|one| one.from())
                .collect();
            let from = called(sq);
            let which = if others.is_empty() {
                ""
            } else if others.iter().all(|one| one & 7 != sq & 7) {
                from.head(1)
            } else if others.iter().all(|one| one >> 3 != sq >> 3) {
                from.tail(1)
            } else {
                &from
            };
            format!("{}{which}{takes}{}", letter(kind), called(to))
        };
        let mut then = self.alone();
        then.play(by);
        if then.checked() {
            text += if then.legal().is_empty() { "#" } else { "+" };
        }
        text
    }

    /// As one says it: knight to f3, pawn takes d5, castles.
    pub fn words(&self, by: Move) -> String {
        let name = |kind: i8| NAMES[usize::from(kind.unsigned_abs())];
        let mut text = if self.castles(by) {
            let far = if by.to() > by.from() { "short" } else { "long" };
            format!("castles {far}")
        } else {
            let does = if self.takes(by) { "takes" } else { "to" };
            format!("{} {does} {}", name(self.at(by.from())), called(by.to()))
        };
        if by.becomes() != 0 {
            text += &format!(" and becomes a {}", name(by.becomes()));
        }
        text += match self.short(by).last() {
            Some('#') => ", checkmate",
            Some('+') => ", check",
            _ => "",
        };
        text
    }

    /// The moves that a text can mean: “Nf3”, “g1f3”, “knight to f3”, “castle”, “exd5”, “e8=Q”.
    pub fn meant(&self, text: &str) -> Vec<Move> {
        let said = re!(r"[+#!?]|\be\.?p\.?\b").sub("", text);
        let said = said.bare();
        let legal = self.legal();
        let written = said.replace('0', "O");
        if let Some(one) = legal
            .iter()
            .find(|one| written == self.short(**one).rstrip("+#"))
        {
            return vec![*one];
        }
        let low = said.low().replace('-', " ").replace('0', "o").squash();
        if re!(r"\bcastl|^o o\b").has(&low) {
            let far = re!(r"o o o|long|queen").has(&low);
            let near = re!(r"short|king ?side|kings side").has(&low) || low == "o o";
            let fits = |one: &Move| {
                self.castles(*one) && (!(far || near) || (one.to() < one.from()) == far)
            };
            return legal.into_iter().filter(fits).collect();
        }
        let apart =
            re!(r"\b([nbrqkp])(?=x?[a-h]?[1-8]?x?[a-h][1-8])").sub(r"\1 ", &low.replace('x', " "));
        let spots: Vec<String> = re!(r"(?<![a-z])([a-h]) ?([1-8])(?!\d)")
            .iter(&apart)
            .map(|one| format!("{}{}", &one[1], &one[2]))
            .collect();
        let new = re!(
            r"(?:=|\bbecomes? an? |\bpromot\w* to an? |\binto an? )\s*(queen|rook|bishop|knight|[qrbn]\b)"
        )
        .search(&low);
        let rest = new.as_ref().map_or(low.as_str(), |one| one.before());
        let mut kind = named(rest);
        if kind == 0
            && let Some(one) = re!(r"([NBRQKP])(?=[a-h1-8x ])").matches(said)
        {
            kind = one[1].first().and_then(piece).unwrap_or(0);
        }
        let on = |sq: u8| self.at(sq).abs();
        let mut some: Vec<Move> = legal.clone();
        some.retain(|one| kind == 0 || on(one.from()) == kind);
        if let [first, .., last] = &spots[..] {
            some.retain(|one| called(one.from()) == *first && called(one.to()) == *last);
        } else if let [only] = &spots[..] {
            some.retain(|one| called(one.to()) == *only);
            if kind == 0 && re!(r"(?:to )?[a-h] ?[1-8]").is(&low) {
                narrow(&mut some, |one| on(one.from()) == PAWN);
            }
            // Nbd2, exd5
            if let Some(from) = re!(r"(?:[NBRQKP]\s*)?([a-h1-8])\s*x?\s*[a-h][1-8]").matches(said) {
                narrow(&mut some, |one| called(one.from()).contains(&from[1]));
            } else if let Some(file) = re!(r"\b([a-h]) pawn\b").search(&low) {
                some.retain(|one| called(one.from()).head(1) == &file[1]);
            }
        } else {
            let takes = re!(r"\b(?:takes?|captures?|x)\b(.*)").search(&low);
            let prey = |one: &xenode_py::Caps| (1..7).find(|n| one[1].contains(NAMES[*n]));
            let found = takes.and_then(|one| Some((prey(&one)? as i8, named(one.before()))));
            if let Some((prey, mover)) = found {
                some = legal;
                some.retain(|one| on(one.to()) == prey && (mover == 0 || on(one.from()) == mover));
            } else if kind == 0 {
                return vec![];
            }
        }
        if some.iter().any(|one| one.becomes() != 0) {
            let wanted = match new.as_ref().map(|one| &one[1]) {
                None => QUEEN,
                Some("knight") => crate::KNIGHT,
                Some(name) => name.first().and_then(piece).unwrap_or(QUEEN).abs(),
            };
            some.retain(|one| [0, wanted].contains(&one.becomes()));
        }
        some
    }
}

/// The first piece, in the order of their numbers, whose name stands there. 0: none.
fn named(text: &str) -> i8 {
    let there = |n: &usize| Re::of(&format!(r"\b{}\b", NAMES[*n]), "").has(text);
    (1..7).find(there).unwrap_or(0) as i8
}

/// Only those, when there are any.
fn narrow(some: &mut Vec<Move>, fits: impl Fn(&Move) -> bool) {
    if some.iter().any(&fits) {
        some.retain(fits);
    }
}
