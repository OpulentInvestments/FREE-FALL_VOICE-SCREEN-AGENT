//! What a line “chess …” of the model asks for, and which side the user plays.

use xenode_py::{Str, re};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    /// Play until the game is over.
    Play,
    /// Make this one move.
    Move,
    /// An arrow for the best one.
    Show,
    /// Tell who stands where.
    Look,
}

impl Kind {
    pub fn name(self) -> &'static str {
        match self {
            Kind::Play => "play",
            Kind::Move => "move",
            Kind::Show => "show",
            Kind::Look => "look",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Want {
    pub kind: Kind,
    /// 1 White, -1 Black, 0: nothing is said about it.
    pub side: i8,
    /// Again for each turn.
    pub always: bool,
    /// The move, as it was written.
    pub by: String,
}

/// What a line “chess …” asks for. None when it says nothing that is known.
pub fn wanted(text: &str) -> Option<Want> {
    let words = text.squash();
    let low = words.low();
    let (kind, _, rest) = low.strip(" .").partition(" ");
    let side = if rest.contains("black") {
        -1
    } else {
        i8::from(rest.contains("white"))
    };
    let want = |kind, side| Want {
        kind,
        side,
        always: false,
        by: String::new(),
    };
    Some(match kind {
        "play" => want(Kind::Play, side),
        "show" | "best" | "hint" => Want {
            always: rest
                .words()
                .iter()
                .any(|one| ["always", "again", "each", "every"].contains(one)),
            ..want(Kind::Show, side)
        },
        "look" | "read" | "tell" => want(Kind::Look, side),
        "move" if !rest.is_empty() => Want {
            by: words.partition(" ").2.strip(" .:").to_owned(),
            ..want(Kind::Move, 0)
        },
        _ => return None,
    })
}

/// Which side is theirs, by their own words: 1 White, -1 Black, 0 when they do not say it.
pub fn side_of(text: &str) -> i8 {
    let text = text.low().squash();
    let side = |name: &str| if name == "black" { -1 } else { 1 };
    let own = re!(
        r"\b(?:i|i'm|i’m|my|me|we)\b(?:(?!\b(?:against|versus|opponent\w*)\b)[^.,;!?]){0,25}?\b(white|black)\b"
    );
    if let Some(last) = own.all(&text).last() {
        return side(last);
    }
    let theirs = re!(
        r"\b(?:against|versus|vs|opponent\w*|enemy|he|she|they|computer|bot)\b(?:(?!\b(?:i|i'm|my|me)\b)[^.,;!?]){0,25}?\b(white|black)\b"
    );
    if let Some(last) = theirs.all(&text).last() {
        return -side(last);
    }
    let said = re!(r"\b(white|black)\b").all(&text);
    match said.first() {
        Some(first) if said.iter().all(|one| one == first) => side(first),
        _ => 0,
    }
}
