//! The way to Stockfish, with a stand-in that speaks as it does: this program itself, started once more. Ported from tests/benchmark/test_chess.py.
#![cfg(windows)]

use std::{
    io::{BufRead, Write},
    process::Command,
    time::Instant,
};
use xenode_chess::{
    Game, Way,
    stockfish::{self, Engine, position, written},
};

/// It thinks nothing at all: it plays the first move, or the one that it was told to write.
fn stand_in(args: &[String]) {
    let (mut moves, mut out) = (vec![], std::io::stdout());
    let has = |name: &str| args.iter().any(|one| one == name);
    for line in std::io::stdin().lock().lines() {
        let Ok(line) = line else { return };
        let words: Vec<&str> = line.split_whitespace().collect();
        let answer = match words[0] {
            "uci" => "id name stand-in\nuciok".to_owned(),
            "isready" => "readyok".into(),
            "position" => format!("info string {line}"),
            "go" => {
                moves = words[4..].iter().map(|one| (*one).to_owned()).collect();
                assert_eq!((words[1], words[3]), ("movetime", "searchmoves"));
                let best = args.get(2).unwrap_or(&moves[0]);
                if has("ends") {
                    return;
                }
                if has("endless") {
                    continue;
                }
                format!(
                    "info depth 3 score cp 1 upperbound pv {0}\ninfo depth 9 seldepth 12 score {1} {2} nodes 5 pv {0} e7e5 x\nbestmove {best} ponder e7e5",
                    moves[0], args[0], args[1]
                )
            }
            "stop" => format!("bestmove {}", moves[0]),
            _ => continue,
        };
        _ = writeln!(out, "{answer}");
        _ = out.flush();
    }
}

fn engine(args: &[&str]) -> Engine {
    let mut command = Command::new(std::env::current_exe().expect("this program"));
    command.arg("--stand-in").args(args);
    Engine::start(command).expect("a stand-in")
}

fn way<'a>(seconds: f64) -> Way<'a> {
    Way {
        seconds,
        ..Way::default()
    }
}

fn the_moves_since_the_beginning_are_told() {
    let mut game = Game::default();
    assert_eq!(
        position(&game),
        "position fen rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 0 1"
    );
    for text in ["e4", "e5", "Nf3"] {
        game.play(game.meant(text)[0]);
    }
    assert!(position(&game).ends_with("w KQkq - 0 1 moves e2e4 e7e5 g1f3"));
    let game = Game::read("8/P6k/8/8/8/8/8/K7 w - -").expect("a position");
    assert_eq!(written(game.meant("a8=Q")[0]), "a7a8q");
}

fn its_answer() {
    let game = Game::default();
    let first = engine(&["cp", "35"])
        .think(&game, &way(0.1))
        .expect("a thought");
    assert_eq!((first.worth, first.depth), (35, 9));
    assert!(game.legal().contains(&first.by));
    // The first of all moves is a knight's. What is expected after it goes as far as it is possible
    assert_eq!(
        first
            .line
            .iter()
            .map(|one| written(*one))
            .collect::<Vec<_>>()[1..],
        ["e7e5"]
    );
    for (told, mate) in [("1", 1), ("3", 3), ("-2", -2)] {
        let found = engine(&["mate", told])
            .think(&game, &way(0.1))
            .expect("a thought");
        assert_eq!(found.mate(), mate);
    }
    let mut others = game.legal();
    let only = others.remove(5);
    let avoid = Way {
        avoid: &others,
        ..way(0.1)
    };
    assert_eq!(
        engine(&["cp", "1"])
            .think(&game, &avoid)
            .expect("a thought")
            .by,
        only
    );
    let over = Game::read("7k/5Q2/6K1/8/8/8/8/8 b - -").expect("a position");
    assert!(
        engine(&["cp", "1"])
            .think(&over, &way(0.1))
            .expect("a thought")
            .by
            .is_none()
    );
}

fn stop() {
    let began = Instant::now();
    let found = engine(&["endless", ""]).think(
        &Game::default(),
        &Way {
            stop: &|| true,
            ..way(30.0)
        },
    );
    assert!(!found.expect("a thought").by.is_none());
    assert!(began.elapsed().as_secs_f64() < 5.0);
}

fn when_it_fails_our_own_program_thinks() {
    let game = Game::default();
    assert!(
        engine(&["cp", "1", "a1a9"])
            .think(&game, &way(0.1))
            .is_err()
    );
    assert!(engine(&["ends", ""]).think(&game, &way(0.1)).is_err());
    for wrong in [&["cp", "1", "a1a9"][..], &["ends", ""]] {
        stockfish::take(Some(engine(wrong)));
        assert!(!stockfish::think(&game, &way(0.1), 0.1).by.is_none());
        assert!(stockfish::has_failed());
    }
    stockfish::take(Some(engine(&["cp", "77"])));
    assert_eq!(stockfish::think(&game, &way(0.1), 0.1).worth, 77);
    assert!(!stockfish::has_failed());
    stockfish::take(None);
}

fn where_it_lies() {
    let own = std::env::temp_dir().join(format!("xenode-chess-{}", std::process::id()));
    xenode_home::live_in(&own);
    assert_eq!(stockfish::find(), None);
    let folder = own.join("stockfish/stockfish");
    std::fs::create_dir_all(&folder).expect("a folder");
    for name in [
        "Readme.txt",
        "other.exe",
        "stockfish-notes.txt",
        "Stockfish-windows.exe",
    ] {
        std::fs::write(folder.join(name), "").expect("a file");
    }
    assert_eq!(
        stockfish::find(),
        Some(folder.join("Stockfish-windows.exe"))
    );
    // One that cannot be started does no harm
    stockfish::again();
    assert!(
        !stockfish::think(&Game::default(), &way(0.1), 0.1)
            .by
            .is_none()
    );
    assert!(stockfish::has_failed());
    std::fs::remove_dir_all(own).expect("removed");
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.first().is_some_and(|one| one == "--stand-in") {
        return stand_in(&args[1..]);
    }
    let tests: [(&str, fn()); 5] = [
        (
            "the_moves_since_the_beginning_are_told",
            the_moves_since_the_beginning_are_told,
        ),
        ("its_answer", its_answer),
        ("stop", stop),
        (
            "when_it_fails_our_own_program_thinks",
            when_it_fails_our_own_program_thinks,
        ),
        ("where_it_lies", where_it_lies),
    ];
    for (name, test) in tests {
        test();
        println!("test {name} ... ok");
    }
    println!(
        "\ntest result: ok. {} passed; 0 failed; 0 ignored",
        tests.len()
    );
}
