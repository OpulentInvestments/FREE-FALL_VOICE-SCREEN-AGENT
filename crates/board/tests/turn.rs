//! 26 December 2026: they played White, and the arrows were for Black. The class `Turn` of test_chess.py by meaning: here the board is there, and
//! its moves are seen, where Python's test gives them to the table.
#![cfg(windows)]

use serde_json::{Value, json};
use std::sync::Arc;
use xenode_board::{Player, Table, side_of, signs_of};
use xenode_chess::{Game, Move, START, Thought, Way};
use xenode_hands::{Done, Halt, world::World};
use xenode_mind::window::Window;
use xenode_screen::picture::{Box4, Grey, Picture};
use xenode_theatre::Theatre;

/// Sees the invented board, and touches nothing.
struct Sits {
    stage: Arc<Theatre>,
    /// Whose turn it was at each arrow, and from where to where it went.
    arrows: Vec<((i32, i32), (i32, i32))>,
}

impl Player for Sits {
    fn check(&self) -> Done<()> {
        Ok(())
    }
    fn now(&self) -> f64 {
        self.stage.now()
    }
    fn sleep(&self, seconds: f64) {
        self.stage.sleep(seconds);
    }
    fn window(&mut self) -> Done<Window> {
        Ok(self.stage.info(self.stage.front()).expect("a window"))
    }
    fn shot(&self, part: Box4) -> Done<Picture> {
        Ok(self.stage.shot(part, 0, false)?.picture)
    }
    fn glance(&self, part: Box4) -> Option<Grey> {
        self.stage.glance(part)
    }
    fn click(&mut self, _: &Window, _: (i32, i32)) -> Done<bool> {
        panic!("an arrow moves nothing")
    }
    fn drag(&mut self, _: &Window, _: (i32, i32), _: (i32, i32)) -> Done<bool> {
        panic!("an arrow moves nothing")
    }
    fn made(&mut self) {}
    fn says(&mut self, _: String) {}
    fn lives(&self) {}
    fn reads(&mut self, _: &Picture, _: &str) -> Done<String> {
        Err(Halt::Fault("the model is not needed here".into()))
    }
    fn noted(&self, _: &str, _: Option<i64>) {}
    fn arrow(&mut self, from: (i32, i32), to: (i32, i32), _: i64) {
        self.arrows.push((from, to));
    }
    fn wipe(&mut self) {}
    fn leaves(&self, _: Option<Box4>) {}
    fn busy(&self) -> bool {
        false
    }
    fn think(&self, game: &Game, _: &Way, _: f64) -> Thought {
        Thought {
            by: game.legal()[0],
            ..Thought::default()
        }
    }
}

/// A game after these moves.
fn played(moves: &[&str]) -> Game {
    let mut game = Game::default();
    for by in moves {
        game.play(game.meant(by)[0]);
    }
    game
}

fn name(by: Move) -> String {
    xenode_chess::called(by.from()) + &xenode_chess::called(by.to())
}

/// Somebody sits at a board from its first move on. `moves` are made at once, `coming` 3 seconds later. The table knows the game after `moves`.
fn table(moves: &[&str], coming: &[&str]) -> (Table, Sits) {
    let (mut game, mut line) = (Game::default(), vec![]);
    for (n, word) in moves.iter().chain(coming).enumerate() {
        let by = game.meant(word)[0];
        line.push(json!([name(by), if n < moves.len() { 0.4 } else { 3.0 }]));
        game.play(by);
    }
    let piece: Value = json!({
        "windows": [{"hwnd": 5, "title": "Chess", "exe": "chess.exe", "cls": "Chess", "pid": 50, "rect": [0, 0, 1000, 700], "page": "game"}],
        "front": 5, "cursor": [900, 650], "screen": [0, 0, 1280, 800],
        "pages": {"game": {"rows": [], "boards": [{"at": [200, 100, 512], "rows": START.split(' ').next(), "line": line}]}},
    });
    let stage = Arc::new(Theatre::new(
        serde_json::from_value(piece).expect("a piece"),
    ));
    let mut me = Sits {
        stage,
        arrows: vec![],
    };
    let mut table = Table::new(&Value::Null);
    let there = played(moves).b;
    while table.game.as_ref().is_none_or(|game| game.b != there) {
        assert!(me.stage.now() < 1000.0, "the board never shows these moves");
        table.sit(&mut me).expect("a board");
        me.stage.sleep(0.1);
    }
    table.patience = 6.0;
    (table, me)
}

/// The sides whose men the arrows began at.
fn sides(table: &Table, me: &Sits, game: &Game) -> Vec<i8> {
    let board = table.board.as_ref().expect("a board");
    let at = |place: (i32, i32)| {
        (0..64u8).find(|sq| {
            let (x, y) = board.place(*sq);
            (x, y) == place
        })
    };
    let man = |one: &((i32, i32), (i32, i32))| game.at(at(one.0).expect("a square")).signum();
    me.arrows.iter().map(man).collect()
}

#[test]
fn the_arrow_is_for_their_side() {
    let (mut table, mut me) = table(&["e4", "d5"], &[]);
    let said = table.show(&mut me, false, 0).expect("an arrow");
    assert_eq!(sides(&table, &me, &played(&["e4", "d5"])), [1]);
    assert!(said.contains("White"), "{said}");
}

#[test]
fn it_waits_for_the_other_side() {
    let (mut one, mut me) = table(&["e4", "d5", "exd5"], &["c6"]);
    let said = one.show(&mut me, false, 0).expect("an arrow");
    assert!(said.contains("White"), "{said}");
    assert_eq!(sides(&one, &me, &played(&["e4", "d5", "exd5", "c6"])), [1]);
    let (mut one, mut me) = table(&["e4", "d5", "exd5"], &[]);
    let said = one.show(&mut me, false, 0).expect("an answer");
    assert!(said.contains("turn of Black"), "{said}");
    assert!(me.arrows.is_empty(), "never an arrow for the other side");
}

/// The same position, and it is believed that the other side has the move.
fn guessed(table: &mut Table) {
    let game = table.game.as_ref().expect("a game");
    table.game = Game::read(&game.fen().replace(" w ", " b "));
    assert_eq!(table.game.as_ref().expect("a game").side, -1);
    table.sure = false;
}

#[test]
fn a_turn_that_was_only_guessed_gives_way() {
    let moves = ["e4", "d5", "exd5", "c6"];
    let (mut one, mut me) = table(&moves, &[]);
    guessed(&mut one);
    one.show(&mut me, false, 0).expect("an arrow");
    assert_eq!(sides(&one, &me, &played(&moves)), [1]);
    let (mut one, _) = table(&moves, &[]);
    guessed(&mut one);
    let next = signs_of(&played(&["e4", "d5", "exd5", "c6", "dxc6"]));
    assert!(
        one.take_in(&next),
        "the next move shows that the guess was wrong"
    );
    assert_eq!((one.game.expect("a game").side, one.sure), (-1, true));
}

#[test]
fn what_they_say_counts() {
    let moves = ["e4", "d5", "exd5"];
    let (mut one, mut me) = table(&moves, &[]);
    assert_eq!(one.mine, 1);
    let side = side_of("I'm black, what should I play");
    one.show(&mut me, false, side).expect("an arrow");
    assert_eq!(
        (sides(&one, &me, &played(&moves)), one.mine),
        (vec![-1], -1)
    );
}
