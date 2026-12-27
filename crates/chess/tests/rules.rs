//! The rules, moves as people say them, and what a player has to find. Ported from tests/benchmark/test_chess.py.

use std::{cell::Cell, time::Instant};
use xenode_chess::{Game, Move, START, Way, called, letter, piece, square, think};

const MIDDLE: &str = "r1bqk2r/ppp2ppp/2n1pn2/3p4/1b1PP3/2N2N2/PPP2PPP/R1BQKB1R b KQkq -";

fn game(fen: &str) -> Game {
    Game::read(fen).expect("a position")
}

fn count(game: &mut Game, depth: u32) -> u64 {
    let mut many = 0;
    for one in game.moves(false) {
        if game.make(one) {
            many += if depth == 1 {
                1
            } else {
                count(game, depth - 1)
            };
            game.back();
        }
    }
    many
}

#[test]
fn as_many_positions_as_everybody_counts() {
    for (fen, numbers) in [
        (START, &[20, 400, 8902, 197_281][..]),
        (
            "r3k2r/p1ppqpb1/bn2pnp1/3PN3/1p2P3/2N2Q1p/PPPBBPPP/R3K2R w KQkq -",
            &[48, 2039, 97862],
        ),
        (
            "8/2p5/3p4/KP5r/1R3p1k/8/4P1P1/8 w - -",
            &[14, 191, 2812, 43238],
        ),
        (
            "r3k2r/Pppp1ppp/1b3nbN/nP6/BBP1P3/q4N2/Pp1P2PP/R2Q1RK1 w kq -",
            &[6, 264, 9467],
        ),
        (
            "rnbq1k1r/pp1Pbppp/2p5/8/2B5/8/PPP1NnPP/RNBQK2R w KQ -",
            &[44, 1486, 62379],
        ),
    ] {
        let mut game = game(fen);
        let before = game.clone();
        let counted: Vec<u64> = (1..=numbers.len())
            .map(|depth| count(&mut game, depth as u32))
            .collect();
        assert_eq!(counted, numbers, "{fen}");
        assert_eq!(game, before, "everything was taken back");
    }
}

#[test]
fn the_end_of_a_game() {
    for (fen, end) in [
        (
            "rnb1kbnr/pppp1ppp/8/4p3/6Pq/5P2/PPPPP2P/RNBQKBNR w KQkq -",
            "checkmate",
        ),
        ("7k/5Q2/6K1/8/8/8/8/8 b - -", "stalemate"),
        ("7k/8/6K1/8/8/8/8/8 b - -", "draw"),
        (START, ""),
    ] {
        assert_eq!(game(fen).over(), end);
    }
    // The same position for the third time
    let mut game = Game::default();
    for text in ["Nf3", "Nf6", "Ng1", "Ng8", "Nf3", "Nf6", "Ng1"] {
        game.play(game.meant(text)[0]);
        assert_eq!(game.over(), "");
    }
    game.play(game.meant("Ng8")[0]);
    assert_eq!(game.over(), "draw");
}

#[test]
fn moves_as_people_say_them() {
    let meant = |fen: &str, text: &str| -> Vec<String> {
        let all = game(fen).meant(text);
        all.iter()
            .map(|one| called(one.from()) + &called(one.to()))
            .collect()
    };
    for (text, moves) in [
        ("Bd6", "b4d6"),
        ("castle", "e8g8"),
        ("O-O", "e8g8"),
        ("dxe4", "d5e4"),
        ("knight takes e4", "f6e4"),
        ("f6-e4", "f6e4"),
        ("bishop takes knight", "b4c3"),
        ("pawn to h5", "h7h5"),
        ("a6", "a7a6"),
        ("knight c6 to e7", "c6e7"),
        ("queen to h4", ""),
        ("Ke4", ""),
    ] {
        assert_eq!(meant(MIDDLE, text).join(" "), moves, "{text}");
    }
    assert_eq!(
        meant("4k3/8/8/8/8/2N3N1/8/4K3 w - -", "knight to e4"),
        ["c3e4", "g3e4"]
    );
    let game = game(MIDDLE);
    let one = game.meant("Bxc3+")[0];
    assert_eq!(
        (game.short(one).as_str(), game.words(one).as_str()),
        ("Bxc3+", "bishop takes c3, check")
    );
}

#[test]
fn squares_and_signs() {
    assert_eq!(
        (square("a1"), square("h8"), square("e4")),
        (Some(0), Some(63), Some(28))
    );
    assert_eq!(
        [
            square("i1"),
            square("a9"),
            square("a"),
            square("a10"),
            square("é")
        ],
        [None; 5]
    );
    for sq in 0..64 {
        assert_eq!(square(&called(sq)), Some(sq));
    }
    for p in -6..=6 {
        assert_eq!(piece(letter(p)), Some(p));
    }
    assert_eq!(
        (letter(0), letter(6), letter(-2), piece('x')),
        ('.', 'K', 'n', None)
    );
}

#[test]
fn what_is_no_position() {
    for text in [
        "",
        "x",
        "8/8/8/8/8/8/8/8 w - z9",
        "ppppppppp/8/8/8/8/8/8/8 w - -",
        "9p/8/8/8/8/8/8/8 w - -",
        "P7/8/8/8/8/8/8/8 w - -",
        "8/8/8/8/8/8/8/zz w - -",
        "k7/8/8/8 w -",
    ] {
        if let Some(game) = Game::read(text) {
            assert!(game.legal().is_empty(), "{text}"); // an empty board is no trouble
        }
    }
    // Nothing breaks, whatever stands there
    let game = game("8/8/8/8/8/8/8/8 b KQkq e3");
    assert_eq!(
        (game.legal(), game.meant("e4"), game.fen().as_str()),
        (vec![], vec![], "8/8/8/8/8/8/8/8 b - e3")
    );
}

#[test]
fn it_finds_what_wins() {
    for (fen, best) in [
        ("6k1/5ppp/8/8/8/8/5PPP/3R2K1 w - -", "Rd8#"),
        (
            "r1bqkb1r/pppp1ppp/2n2n2/4p2Q/2B1P3/8/PPPP1PPP/RNB1K1NR w KQkq -",
            "Qxf7#",
        ),
        (
            "5rk1/1ppb3p/p1pb4/6q1/3P1p1r/2P1R2P/PP1BQ1P1/5RKN w - -",
            "Rg3",
        ),
        (
            "rnbqkb1r/pppp1ppp/8/4P3/6n1/7P/PPPNPPP1/R1BQKBNR b KQkq -",
            "Ne3",
        ),
        ("7k/p7/1R5K/6r1/6p1/6P1/8/8 w - -", "Rb7"),
    ] {
        let game = game(fen);
        let way = Way {
            seconds: 1.5,
            book: false,
            ..Way::default()
        };
        assert_eq!(game.short(think(&game, &way).by), best, "{fen}");
    }
}

#[test]
fn it_can_be_stopped_and_told_what_not_to_do() {
    let game = game(MIDDLE);
    let began = Instant::now();
    let asked = Cell::new(0);
    let stop = || {
        asked.set(asked.get() + 1);
        true
    };
    let thought = think(
        &game,
        &Way {
            seconds: 5.0,
            stop: &stop,
            book: false,
            ..Way::default()
        },
    );
    assert!(game.legal().contains(&thought.by) && asked.get() == 1);
    assert!(began.elapsed().as_secs_f64() < 2.0);
    let (only, others) = (game.legal()[0], game.legal()[1..].to_vec());
    let way = Way {
        seconds: 0.1,
        avoid: &others,
        ..Way::default()
    };
    assert_eq!(think(&game, &way).by, only);
    let over = Game::read("7k/5Q2/6K1/8/8/8/8/8 b - -").expect("a position");
    assert_eq!(think(&over, &Way::default()).by, Move::NONE);
}

#[test]
fn the_time_is_kept() {
    let game = game("r1bq1rk1/ppp2ppp/2np1n2/2b1p3/2B1P3/2NP1N2/PPP2PPP/R1BQ1RK1 w - -");
    for seconds in [0.05, 0.3] {
        let began = Instant::now();
        let thought = think(
            &game,
            &Way {
                seconds,
                ..Way::default()
            },
        );
        let took = began.elapsed().as_secs_f64();
        assert!(took < seconds + 0.25, "{took}");
        assert!(thought.depth > 1 && thought.line[0] == thought.by);
    }
}
