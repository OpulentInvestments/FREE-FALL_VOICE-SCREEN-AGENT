//! Which move that was: a game is followed by what is seen on the board.

use xenode_chess::{Game, Move, QUEEN, letter};
use xenode_py::{Str, re};

/// So many squares may be unclear, for example under the pointer.
const DIM: usize = 5;

/// What stands on 64 squares: a sign as in a FEN, "." for nothing, "?" where nothing can be told.
pub type Signs = [char; 64];

/// What the model wrote when it was asked for the board: the signs as in the picture, whether Black is at the bottom, and whose turn it is (1, -1,
/// or 0). None when it is no board.
pub fn rows_in(text: &str) -> Option<(Signs, bool, i8)> {
    let rows: Vec<String> = text
        .splitlines()
        .into_iter()
        .map(|line| re!(r"[\s|]").sub("", line))
        .filter(|row| re!(r"[KQRBNPkqrbnp.]{8}").is(row))
        .collect();
    if rows.len() != 8 {
        return None;
    }
    let signs: Vec<char> = rows.concat().chars().collect();
    let bottom = re!(r"bottom\s*:\s*(white|black)", "i").search(text);
    let turn = re!(r"turn\s*:\s*(white|black)", "i").search(text);
    let black = |one: &str| one.eq_ignore_ascii_case("black");
    Some((
        signs.try_into().ok()?,
        bottom.is_some_and(|m| black(&m[1])),
        turn.map_or(0, |m| if black(&m[1]) { -1 } else { 1 }),
    ))
}

/// The squares that are different after a move.
fn changes(game: &mut Game, by: Move) -> Vec<(usize, char)> {
    let before = game.b;
    game.play(by);
    let now = game.b;
    game.back();
    let other = (0..64).filter(|sq| now[*sq] != before[*sq]);
    other.map(|sq| (sq, letter(now[sq]))).collect()
}

/// The moves that lead from this position to what is seen: none when it is the same one, one move, with `both` also a move and its answer. None
/// when no moves do.
pub fn follow(game: &Game, signs: &Signs, both: bool) -> Option<Vec<Move>> {
    follows(&mut game.clone(), signs, both)
}

fn follows(game: &mut Game, signs: &Signs, both: bool) -> Option<Vec<Move>> {
    if signs.iter().filter(|sign| **sign == '?').count() > DIM {
        return None; // that is not the board
    }
    let want: Vec<(usize, char)> = signs
        .iter()
        .copied()
        .enumerate()
        .filter(|(sq, sign)| *sign != '?' && letter(game.b[*sq]) != *sign)
        .collect();
    if want.is_empty() {
        return Some(vec![]);
    }
    let legal = game.legal();
    let mut some = legal.clone();
    some.retain(|one| {
        let change = changes(game, *one);
        want.iter().all(|one| change.contains(one))
            && change
                .iter()
                .all(|(sq, sign)| signs[*sq] == '?' || signs[*sq] == *sign)
    });
    some.sort_by_key(|one| one.becomes() != QUEEN); // only what becomes of a pawn can be in doubt
    if let Some(one) = some.first() {
        return Some(vec![*one]);
    }
    if both && want.len() <= 8 {
        for one in legal {
            game.play(one);
            let rest = follows(game, signs, false);
            game.back();
            if let Some(rest) = rest.filter(|rest| !rest.is_empty()) {
                return Some([vec![one], rest].concat());
            }
        }
    }
    None
}
