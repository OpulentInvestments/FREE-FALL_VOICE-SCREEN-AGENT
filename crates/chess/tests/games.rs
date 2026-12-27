//! The same games, words and thoughts as the Python app. See migration/games.py.

use serde_json::{Value, json};
use std::{
    cell::Cell,
    sync::{Arc, Mutex},
};
use xenode_chess::{Game, Mind, Move, Thought, Way, dice::Dice};
use xenode_fixtures::sha256;

fn recorded() -> Value {
    let own = concat!(env!("CARGO_MANIFEST_DIR"), "/../../migration/fixtures");
    let folder = std::env::var("XENODE_FIXTURES").unwrap_or(own.into());
    let text = std::fs::read_to_string(format!("{folder}/chess.json")).expect("the games");
    serde_json::from_str(&text).expect("the games")
}

fn each(all: &Value) -> impl Iterator<Item = &Value> {
    all.as_array().into_iter().flatten()
}

fn number(one: &Value) -> i64 {
    one.as_i64().expect("a number")
}

fn moves(all: &Value) -> Vec<Move> {
    each(all).map(|one| Move(number(one) as u16)).collect()
}

fn game(fen: &Value) -> Game {
    Game::read(fen.as_str().expect("a position")).expect("a position")
}

fn joined(all: &[Move]) -> String {
    let all: Vec<String> = all.iter().map(|one| one.0.to_string()).collect();
    all.join(" ")
}

/// All that is known about a position, as one text.
fn facts(game: &Game, long: bool) -> String {
    let legal = game.legal();
    let mut parts = vec![game.fen(), game.key.to_string()];
    parts.extend(game.sums().map(|one| one.to_string()));
    parts.extend([
        game.still.to_string(),
        game.level().to_string(),
        i32::from(game.checked()).to_string(),
        game.over().to_owned(),
        joined(&game.moves(false)),
        joined(&game.moves(true)),
        joined(&legal),
        format!("0 {} {}", game.king(1), game.king(-1)),
        game.past.len().to_string(),
    ]);
    if long {
        for one in legal {
            let written = xenode_chess::stockfish::written(one);
            parts.push(format!(
                "{}, {}, {written}",
                game.short(one),
                game.words(one)
            ));
        }
        parts.push(xenode_chess::stockfish::position(game));
    }
    parts.join("\n")
}

#[test]
fn every_position_of_every_game_is_the_same() {
    let mut many = 0;
    for (seed, one) in each(&recorded()["games"]).enumerate() {
        let mut game = game(&one["fen"]);
        let sums = one["sums"].as_str().expect("sums").as_bytes();
        let all = moves(&one["moves"]);
        let mut check = |game: &Game, n: usize, long: bool| {
            let told = facts(game, long);
            let sum = &sha256(told.as_bytes())[..8];
            let theirs = std::str::from_utf8(&sums[8 * n..8 * n + 8]).expect("a sum");
            assert_eq!(
                sum,
                theirs,
                "game {seed}, move {n}: {}\n{told}",
                joined(&all[..n.min(all.len())])
            );
            many += 1;
        };
        for (n, by) in all.iter().enumerate() {
            check(&game, n, n % 5 == seed % 5);
            assert!(game.make(*by));
        }
        let n = all.len();
        let there = sums.len() / 8 - 1;
        if there > n {
            check(&game, n, n % 5 == seed % 5);
        }
        while !game.past.is_empty() {
            game.back();
        }
        check(&game, there, false);
    }
    println!("{many} positions are the same");
}

#[test]
fn what_somebody_says_means_the_same() {
    let (mut many, mut wrong) = (0, vec![]);
    for one in each(&recorded()["meant"]) {
        let game = game(&one["fen"]);
        for said in each(&one["said"]) {
            many += 1;
            let text = said[0].as_str().expect("a text");
            let (mine, theirs) = (game.meant(text), moves(&said[1]));
            if mine != theirs {
                wrong.push(format!(
                    "{} “{text}”: Python {theirs:?}, Rust {mine:?}",
                    one["fen"]
                ));
            }
        }
    }
    assert!(
        wrong.is_empty(),
        "{} of {many}\n{}",
        wrong.len(),
        wrong.join("\n")
    );
    println!("{many} texts mean the same");
}

/// A player with the clock and the chance of the recording.
struct Player {
    mind: Mind,
    clock: Arc<Mutex<f64>>,
}

impl Player {
    fn new() -> Player {
        let clock = Arc::new(Mutex::new(0.0));
        let own = clock.clone();
        let look = move || {
            let mut now = own.lock().expect("the clock");
            *now += 0.01;
            *now
        };
        Player {
            mind: Mind::new(Dice::new(0), Box::new(look)),
            clock,
        }
    }

    fn think(&mut self, game: &Game, seed: i64, stops: i64, how: &Value) -> Value {
        *self.clock.lock().expect("the clock") = 0.0;
        self.mind.dice = Dice::new(seed as u32);
        let asked = Cell::new(0);
        let stop = || {
            asked.set(asked.get() + 1);
            stops > 0 && asked.get() >= stops
        };
        let avoid = moves(&how["avoid"]);
        let normal = Way::default();
        let found = self.mind.think(
            game,
            &Way {
                seconds: how["seconds"].as_f64().unwrap_or(normal.seconds),
                stop: &stop,
                deepest: how["deepest"]
                    .as_i64()
                    .map_or(normal.deepest, |one| one as i32),
                book: how["book"].as_bool().unwrap_or(normal.book),
                avoid: &avoid,
            },
        );
        let looks = (*self.clock.lock().expect("the clock") / 0.01).round() as i64;
        let Thought {
            by,
            worth,
            line,
            depth,
        } = &found;
        let line: Vec<u16> = line.iter().map(|one| one.0).collect();
        json!({
            "by": by.0, "worth": worth, "line": line, "depth": depth, "mate": found.mate(), "looks": looks,
            "asked": asked.get(), "knows": self.mind.knows(),
        })
    }
}

#[test]
fn it_thinks_the_same() {
    let (all, mut player) = (recorded(), Player::new());
    for (n, one) in each(&all["thoughts"]).enumerate() {
        let mut game = game(&one["fen"]);
        moves(&one["before"])
            .into_iter()
            .for_each(|by| game.play(by));
        player.mind.forget();
        let mine = player.think(
            &game,
            number(&one["seed"]),
            number(&one["stops"]),
            &one["how"],
        );
        assert_eq!(mine, one["found"], "thought {n} about {}", game.fen());
    }
    for one in each(&all["whole"]) {
        player.mind.forget();
        let mut game = Game::default();
        for (n, theirs) in each(&one["moves"]).enumerate() {
            let how = json!({"seconds": one["seconds"]});
            let mine = player.think(&game, number(&one["seed"]) + n as i64, 0, &how);
            assert_eq!(mine, *theirs, "move {n} of a whole game: {}", game.fen());
            game.play(Move(number(&theirs["by"]) as u16));
        }
        assert_eq!(game.over(), one["end"].as_str().expect("an end"));
    }
}
