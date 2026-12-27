//! The same invented boards, looked at by Rust and by the live Python app: where they are, what stands on them, and which move that was. Every
//! digit counts. See migration/boards.py.
#![cfg(windows)]

use base64::{Engine, engine::general_purpose::STANDARD};
use serde_json::{Value, json};
use std::{collections::BTreeMap, sync::LazyLock};
use xenode_board::{
    Board, Cell, Shape, Signs, cells, checkered, find, follow, rows_in, side_of, signs_of, wanted,
};
use xenode_chess::{Game, Move, called};
use xenode_py::number::{repr, round_to};
use xenode_screen::picture::{Grey, Picture};
use xenode_theatre::{Piece, Theatre};

static ALL: LazyLock<Value> = LazyLock::new(|| {
    let file = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../migration/fixtures/boards.json");
    serde_json::from_str(&std::fs::read_to_string(file).expect("boards")).expect("boards")
});

fn list(name: &str) -> &'static [Value] {
    let all = ALL[name].as_array().expect("a list");
    assert!(!all.is_empty());
    all
}

fn picture(piece: &Value) -> Picture {
    let piece: Piece = serde_json::from_value(piece.clone()).expect("a piece");
    let [_, _, r, b] = piece.screen;
    let stage = Theatre::new(piece);
    stage
        .pictured([0, 0, r, b], 0, true)
        .expect("a picture")
        .picture
}

fn sha(text: &str) -> String {
    xenode_fixtures::sha256(text.as_bytes())
}

fn told(cells: &[Cell]) -> String {
    let one = |cell: &Cell| {
        format!(
            "{},{},{}",
            repr(cell.part),
            repr(cell.light),
            cell.shape.written()
        )
    };
    sha(&cells.iter().map(one).collect::<Vec<_>>().join(";"))
}

fn text(signs: &Signs) -> String {
    signs.iter().collect()
}

fn signs(text: &str) -> Signs {
    text.chars()
        .collect::<Vec<_>>()
        .try_into()
        .expect("64 signs")
}

fn name(by: Move) -> String {
    let new = ["", "", "n", "b", "r", "q"][by.becomes() as usize];
    called(by.from()) + &called(by.to()) + new
}

/// As Python's json writes it, so that both have the same number.
fn looks(board: &Board) -> String {
    let some = board.looks.iter().map(|(sign, some)| {
        let all = some.iter().map(|one| {
            format!(
                "[{}, {}, \"{}\"]",
                repr(round_to(one.part, 3)),
                repr(round_to(one.light, 1)),
                one.shape.written()
            )
        });
        format!("\"{sign}\": [{}]", all.collect::<Vec<_>>().join(", "))
    });
    sha(&format!("{{{}}}", some.collect::<Vec<_>>().join(", ")))
}

struct Wrong(Vec<String>, usize);

impl Wrong {
    fn same(&mut self, what: &str, rust: Value, python: &Value) {
        self.1 += 1;
        if rust != *python {
            self.0
                .push(format!("{what}\n  Python {python}\n  Rust   {rust}"));
        }
    }

    fn over(self, what: &str) {
        let (bad, all) = (self.0.len(), self.1);
        println!("{what}: {} of {all} the same", all - bad);
        assert!(
            bad == 0,
            "{bad} of {all} are different\n{}",
            self.0[..bad.min(12)].join("\n")
        );
    }
}

#[test]
fn a_piece_is_cut_out_like_in_python() {
    let mut wrong = Wrong(vec![], 0);
    for one in list("shapes") {
        let shape = Shape::read(one[0].as_str().expect("a shape")).expect("a shape");
        wrong.same("outline", shape.outline().written().into(), &one[1]);
    }
    wrong.over("shapes");
}

#[test]
fn pictures_get_smaller_like_in_pillow() {
    let mut wrong = Wrong(vec![], 0);
    for one in list("smaller") {
        let dots = STANDARD
            .decode(one[1].as_str().expect("dots"))
            .expect("dots");
        let size = |at: &Value| {
            (
                at[0].as_u64().expect("a number") as usize,
                at[1].as_u64().expect("a number") as usize,
            )
        };
        let (wide, high) = size(&one[0]);
        let grey = Grey { wide, high, dots };
        let small = grey.reduce(one[2].as_u64().expect("a number") as usize);
        assert_eq!((small.wide, small.high), size(&one[3]));
        wrong.same("smaller", STANDARD.encode(&small.dots).into(), &one[4]);
        wrong.same("columns", json!(grey.columns()), &one[5]);
        wrong.same(
            "turned",
            STANDARD.encode(&grey.transpose().dots).into(),
            &one[6],
        );
    }
    wrong.over("smaller pictures");
}

#[test]
fn words_mean_the_same() {
    let mut wrong = Wrong(vec![], 0);
    let words: BTreeMap<String, Vec<(String, Value)>> =
        serde_json::from_value(ALL["words"].clone()).expect("words");
    for (said, side) in &words["side_of"] {
        wrong.same(said, side_of(said).into(), side);
    }
    for (said, want) in &words["wanted"] {
        let rust = wanted(said).map(|one| json!([one.kind.name(), one.side, one.always, one.by]));
        wrong.same(said, json!(rust), want);
    }
    for (said, rows) in &words["rows_in"] {
        let rust = rows_in(said).map(|(signs, turned, turn)| json!([text(&signs), turned, turn]));
        wrong.same(said, json!(rust), rows);
    }
    wrong.over("texts");
}

#[test]
fn a_game_is_followed_like_in_python() {
    let mut wrong = Wrong(vec![], 0);
    for one in list("follow") {
        let game = Game::read(one[0].as_str().expect("a game")).expect("a game");
        let seen = signs(one[1].as_str().expect("signs"));
        for (both, python) in [(false, &one[2]), (true, &one[3])] {
            let rust =
                follow(&game, &seen, both).map(|all| all.into_iter().map(name).collect::<Vec<_>>());
            wrong.same(
                &format!("{} {} {both}", one[0], one[1]),
                json!(rust),
                python,
            );
        }
    }
    wrong.over("moves");
}

fn placed(board: Option<&Board>) -> Value {
    json!(board.map(|one| [one.left, one.top, one.side]))
}

#[test]
fn a_board_is_found_or_not() {
    let mut wrong = Wrong(vec![], 0);
    for (n, one) in list("others").iter().enumerate() {
        let found = find(&picture(&one[0]));
        wrong.same(&format!("picture {n}"), placed(found.as_ref()), &one[1]);
    }
    wrong.over("pictures");
}

#[test]
fn every_board_is_read_like_in_python() {
    let games = list("games");
    let threads: Vec<_> = (0..6)
        .map(|part| {
            std::thread::spawn(move || {
                let mut wrong = Wrong(vec![], 0);
                for (n, game) in games.iter().enumerate().filter(|one| one.0 % 6 == part) {
                    let mut board = None;
                    for (k, one) in game.as_array().expect("a game").iter().enumerate() {
                        seen(
                            &mut wrong,
                            &format!("game {n}, picture {k}"),
                            &mut board,
                            one,
                        );
                    }
                }
                wrong
            })
        })
        .collect();
    let mut all = Wrong(vec![], 0);
    for one in threads {
        let part = one.join().expect("no crash");
        all.0.extend(part.0);
        all.1 += part.1;
    }
    all.over("boards");
}

fn seen(wrong: &mut Wrong, which: &str, old: &mut Option<Board>, one: &Value) {
    let image = picture(&one["piece"]);
    let found = find(&image);
    wrong.same(
        &format!("{which}: place"),
        placed(found.as_ref()),
        &one["found"],
    );
    let Some(mut board) = found else { return };
    if let Some(old) = old.take() {
        (board.looks, board.turned) = (old.looks, old.turned);
    }
    let mut same =
        |what: &str, rust: Value| wrong.same(&format!("{which}: {what}"), rust, &one[what]);
    same("box", json!(board.area()));
    let alone = image.crop(board.area());
    let cells = cells(&alone);
    same("cells", told(&cells).into());
    same(
        "checkered",
        checkered(&alone, &Board::new(0.0, 0.0, board.side)).into(),
    );
    let mut fresh = Board::new(0.0, 0.0, board.side);
    let begun = fresh.begun(&cells).map(|game| {
        let path: Vec<String> = game.past.iter().map(|one| name(one.by)).collect();
        json!([path, fresh.turned])
    });
    same("begun", json!(begun));
    same("start", board.start(&cells).into());
    same("turned", board.turned.into());
    same("looks", looks(&board).into());
    let read = board.read(&cells);
    same("read", text(&read).into());
    same("places", json!([0u8, 7, 28, 63].map(|sq| board.place(sq))));
    same("turn", board.turn(&alone, &board.sorted(&read)).into());
    let rows = one["piece"]["pages"]["game"]["boards"][0]["rows"]
        .as_str()
        .expect("rows");
    let game = Game::read(&format!("{rows} w - -")).expect("a position");
    same("true", board.turn(&alone, &signs_of(&game)).into());
    let (agreed, many) = board.agreed(&cells, &signs(one["wrong"].as_str().expect("signs")));
    same("agreed", json!([text(&agreed), many]));
    *old = Some(board);
}
