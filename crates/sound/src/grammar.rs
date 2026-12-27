//! What to listen for, in the form that the recogniser of Windows reads. The Python app gives its rules to System.Speech, and that library makes
//! this out of them. The same words with other weights are understood a little differently, so everything is weighed here as it does it: each
//! phrase of a list counts the same, phrases that begin alike share their beginning, and leaving something out counts half.

use xenode_py::Str;

/// One part of a rule. They come one after the other.
#[derive(Clone, Debug, PartialEq)]
pub enum Piece {
    /// One of these phrases.
    One(Vec<String>),
    /// The same, or nothing.
    Maybe(Vec<String>),
    /// One after the other of these, at least one. Nothing may follow it.
    Many(Vec<String>),
    /// Any other words, or none.
    Anything,
}

/// Arcs with these numbers stand for no word: for nothing, and for any words.
const NOTHING: u32 = 0;
const ANY: u32 = 0x3f_fffe;

#[derive(Clone, Debug, PartialEq)]
struct Arc {
    word: u32,
    /// None: the rule ends here.
    to: Option<usize>,
    weight: f32,
}

#[derive(Default)]
struct Net {
    /// The first one stands for nothing.
    words: Vec<String>,
    states: Vec<Vec<Arc>>,
}

impl Net {
    fn new() -> Net {
        Net {
            words: vec![String::new()],
            states: vec![vec![]],
        }
    }

    fn word(&mut self, word: &str) -> u32 {
        let known = self.words.iter().position(|one| one == word);
        known.unwrap_or_else(|| {
            self.words.push(word.to_owned());
            self.words.len() - 1
        }) as u32
    }

    fn state(&mut self) -> usize {
        self.states.push(vec![]);
        self.states.len() - 1
    }

    fn arc(&mut self, from: usize, word: u32, to: Option<usize>, weight: f32) {
        self.states[from].push(Arc { word, to, weight });
    }

    /// Each of these phrases leads from one state to the other. Those that begin alike go the same way as long as they can.
    fn phrases(&mut self, from: usize, all: &[String], to: Option<usize>) {
        let new = self.states.len();
        for phrase in all {
            let words: Vec<u32> = phrase.words().iter().map(|one| self.word(one)).collect();
            let Some((last, first)) = words.split_last() else {
                continue;
            };
            let mut at = from;
            for word in first {
                let shared = self.states[at]
                    .iter_mut()
                    .find(|one| one.word == *word && one.to.is_some_and(|to| to >= new));
                at = match shared {
                    Some(arc) => {
                        arc.weight += 1.0;
                        arc.to.unwrap_or(at)
                    }
                    None => {
                        let next = self.state();
                        self.arc(at, *word, Some(next), 1.0);
                        next
                    }
                };
            }
            self.arc(at, *last, to, 1.0);
        }
        if to.is_some() {
            self.share_ends(new);
        }
    }

    /// Phrases that go on together afterwards share their last word as well.
    fn share_ends(&mut self, new: usize) {
        for n in new..self.states.len() {
            let twin =
                (new..n).find(|k| !self.states[n].is_empty() && self.states[*k] == self.states[n]);
            let Some(twin) = twin else { continue };
            self.states[n].clear();
            for arc in self.states.iter_mut().flatten() {
                if arc.to == Some(n) {
                    arc.to = Some(twin);
                }
            }
        }
    }

    fn build(pieces: &[Piece]) -> Net {
        let (mut net, mut at) = (Net::new(), 0);
        for (n, piece) in pieces.iter().enumerate() {
            let to = (n + 1 < pieces.len()).then(|| net.state());
            match piece {
                Piece::One(all) => net.phrases(at, all, to),
                Piece::Maybe(all) => {
                    net.arc(at, NOTHING, to, 0.5);
                    net.phrases(at, all, to);
                }
                Piece::Many(all) => {
                    let over = net.state();
                    net.arc(over, NOTHING, to, 1.0);
                    net.arc(over, NOTHING, Some(at), 0.5);
                    net.phrases(at, all, Some(over));
                }
                Piece::Anything => {
                    net.arc(at, NOTHING, to, 0.5);
                    net.arc(at, ANY, to, 0.5);
                }
            }
            at = to.unwrap_or(at);
        }
        for state in &mut net.states {
            let all: f32 = state.iter().map(|one| one.weight).sum();
            state.iter_mut().for_each(|one| one.weight /= all);
            state.sort_by_key(|one| (one.word, one.to.is_some()));
        }
        net
    }
}

/// The size of what stands before the words.
const HEADER: usize = 148;
/// SPGDF_ContextFree: what kind of file this is.
const KIND: u128 = 0x4ddc926d_6ce7_4dc0_99a7_af9e6b6a4e91;

/// The rule as Windows wants it. `language`: the number of it, such as 1033. `id`: another one for each rule.
pub fn compile(pieces: &[Piece], language: u16, id: u128) -> Vec<u8> {
    let net = Net::build(pieces);
    // The first state comes first, the others in the order of their first words
    let mut order: Vec<usize> = (1..net.states.len())
        .filter(|n| !net.states[*n].is_empty())
        .collect();
    order.sort_by_key(|n| net.states[*n][0].word);
    order.insert(0, 0);
    let mut places = vec![0; net.states.len()];
    let mut arcs = 1; // the first arc is none
    for n in &order {
        places[*n] = arcs;
        arcs += net.states[*n].len();
    }
    let text = |all: &[String]| -> Vec<u8> {
        let all = all.iter().flat_map(|one| one.encode_utf16().chain([0]));
        all.flat_map(u16::to_le_bytes).collect()
    };
    let (mut words, names) = (text(&net.words), text(&[String::new(), "r".into()]));
    let letters = words.len() / 2;
    if letters % 2 == 1 {
        words.extend([0xcc; 2]); // what follows begins at a multiple of four
    }
    let at_names = HEADER + words.len();
    let at_rules = (at_names + names.len()).next_multiple_of(4);
    let at_arcs = at_rules + 12;
    let at_weights = at_arcs + 8 * arcs;
    let size = at_weights + 4 * arcs;
    let largest = order.iter().map(|n| net.states[*n].len()).max();

    let numbers = |all: &[usize]| -> Vec<u8> {
        all.iter()
            .flat_map(|one| (*one as u32).to_le_bytes())
            .collect()
    };
    let guid = |one: u128| {
        let (a, b, c) = ((one >> 96) as u32, (one >> 80) as u16, (one >> 64) as u16);
        let rest = (one as u64).to_be_bytes();
        [
            &a.to_le_bytes()[..],
            &b.to_le_bytes(),
            &c.to_le_bytes(),
            &rest,
        ]
        .concat()
    };
    let mut out = Vec::with_capacity(size);
    out.extend(numbers(&[size]));
    out.extend([guid(KIND), guid(id)].concat());
    out.extend([language.to_le_bytes(), [0; 2]].concat());
    let largest = largest.unwrap_or(0);
    out.extend(numbers(&[
        largest,
        letters,
        net.words.len(),
        HEADER,
    ]));
    out.extend(numbers(&[
        names.len() / 2,
        at_names,
        1,
        at_rules,
        arcs,
        at_arcs,
    ]));
    out.extend(numbers(&[at_weights, 0, size]));
    out.resize(HEADER, 0);
    out.extend(&words);
    out.extend(&names);
    out.resize(at_rules, 0);
    // One rule, which is listened for from the beginning, and starts with the arc 1. Its name stands at 1
    for number in [0x8000_0113_u32, 1, 0] {
        out.extend(number.to_le_bytes());
    }
    out.extend([0; 8]);
    let all = || {
        let states = order.iter().map(|n| &net.states[*n]);
        states.flat_map(|state| {
            let last = state.len() - 1;
            state
                .iter()
                .enumerate()
                .map(move |(n, arc)| (n == last, arc))
        })
    };
    for (last, arc) in all() {
        let to = arc.to.map_or(0, |to| places[to] as u32);
        out.extend((u32::from(last) << 1 | arc.word << 5).to_le_bytes());
        out.extend((to << 8).to_le_bytes());
    }
    out.extend([0; 4]);
    for (_, arc) in all() {
        out.extend(arc.weight.to_le_bytes());
    }
    out
}
