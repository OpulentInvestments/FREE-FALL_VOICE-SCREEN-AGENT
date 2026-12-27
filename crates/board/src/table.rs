//! Sitting at a chess board on the screen: it reads the position, follows the game, makes moves with the hand of whoever sits there, and looks after
//! each one whether it really happened. The model only says what is wanted: play, make this move, show the best one.
//!
//! Nothing here knows a website. Between two tasks the desk keeps what is known (`note`), so a game that goes on is not read anew.

use crate::{
    Board, Cell, Signs, cells, checkered, find,
    follow::{follow, rows_in},
    shape::Shape,
};
use serde_json::{Map, Value, json};
use xenode_chess::{Game, Move, NAMES, START, Thought, Way, called, letter, piece};
use xenode_hands::{Done, Halt};
use xenode_mind::window::{Area, Window};
use xenode_py::{
    Str,
    number::{round, round_to},
};
use xenode_screen::{
    glance::differs,
    picture::{Box4, Filter, Grey, Picture},
};

/// Seconds for a move of our own program.
const THINK: f64 = 0.8;
/// And of Stockfish.
const STRONG: f64 = 1.5;
/// Seconds until a move that was made has to show on the board.
const TRIED: f64 = 1.1;
/// Seconds that a board may look like nothing that is possible, before somebody has to look at it.
const UNSURE: f64 = 2.5;
/// Seconds that an arrow waits for the move of the other side.
const LATER: f64 = 90.0;
/// Seconds in which nothing has moved, while it is the turn of the other side.
const PATIENCE: f64 = 25.0;
/// What each piece counts, as players say it.
const POINTS: [i32; 7] = [0, 1, 3, 3, 5, 9, 0];
const COVERED: &str = "something lies over the board, or another window came to the front";

/// Who sits at the board: eyes, a hand and a voice.
pub trait Player {
    /// Whether it may go on: the user may have said something, or stop.
    fn check(&self) -> Done<()>;
    fn now(&self) -> f64;
    fn sleep(&self, seconds: f64);
    /// The window in front.
    fn window(&mut self) -> Done<Window>;
    /// This part of the screen, with everything private in black.
    fn shot(&self, part: Box4) -> Done<Picture>;
    /// A small grey picture of it, only to see whether something moved.
    fn glance(&self, part: Box4) -> Option<Grey>;
    /// One click there. False when something else lies over that place.
    fn click(&mut self, win: &Window, at: (i32, i32)) -> Done<bool>;
    fn drag(&mut self, win: &Window, from: (i32, i32), to: (i32, i32)) -> Done<bool>;
    /// A move was made, and is seen on the board.
    fn made(&mut self);
    /// What it is doing, for the user.
    fn says(&mut self, words: String);
    /// A sign of life.
    fn lives(&self);
    /// The model reads the board in this picture.
    fn reads(&mut self, board: &Picture, effort: &str) -> Done<String>;
    fn noted(&self, code: &str, ms: Option<i64>);
    /// An arrow over the board.
    fn arrow(&mut self, from: (i32, i32), to: (i32, i32), width: i64);
    /// The arrow is not wanted any more.
    fn wipe(&mut self);
    /// The user plays with the mouse there: a click on it does not end the task.
    fn leaves(&self, board: Option<Box4>);
    /// The user speaks, or has said stop: nobody waits for a move any more.
    fn busy(&self) -> bool;
    /// The best move. `own`: seconds for our own program, when Stockfish is not there.
    fn think(&self, game: &Game, way: &Way, own: f64) -> Thought;
}

/// Why it goes no further.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Stuck {
    /// It cannot go on alone. The text says why, for the model.
    Lost(String),
    Halt(Halt),
}

impl From<Halt> for Stuck {
    fn from(halt: Halt) -> Stuck {
        Stuck::Halt(halt)
    }
}

pub type Went<T> = Result<T, Stuck>;

fn lost<T>(why: &str) -> Went<T> {
    Err(Stuck::Lost(why.into()))
}

fn name(side: i8) -> &'static str {
    if side > 0 { "White" } else { "Black" }
}

fn reads(fen: &str) -> Went<Game> {
    let game = Game::read(fen);
    game.ok_or_else(|| Halt::Fault("no game can stand like this".into()).into())
}

pub struct Table {
    /// Where the board is, and how its pieces look.
    pub board: Option<Board>,
    pub game: Option<Game>,
    /// Which side is theirs.
    pub mine: i8,
    /// It is known whose turn it is, and not only guessed.
    pub sure: bool,
    /// Seconds that an arrow waits for the move of the other side.
    pub patience: f64,
    /// Seconds for a move of our own program.
    pub thinks: f64,
    /// What is known about it from the last task.
    known: Option<Board>,
    win: Window,
    /// The place of the window that the board was found in.
    window: Area,
    /// Moves that the board did not take, in this position.
    refused: Vec<Move>,
    /// The picture in small, to see whether something moved.
    last: Option<Grey>,
    /// The last sign of life.
    beat: f64,
}

impl Table {
    /// `note`: what the last task knew.
    pub fn new(note: &Value) -> Table {
        let mut table = Table {
            board: None,
            game: None,
            mine: 0,
            sure: true,
            patience: LATER,
            thinks: THINK,
            known: None,
            win: Window::default(),
            window: Area::default(),
            refused: vec![],
            last: None,
            beat: 0.0,
        };
        let Some(game) = note["fen"].as_str().and_then(Game::read) else {
            return table;
        };
        table.game = Some(game);
        table.sure = note["sure"].as_bool().unwrap_or(true);
        table.mine = note["mine"].as_i64().unwrap_or(0).signum() as i8;
        let cell = |one: &Value| {
            Some(Cell {
                part: one[0].as_f64()?,
                light: one[1].as_f64()?,
                shape: Shape::read(one[2].as_str()?)?,
            })
        };
        let looks = note["looks"].as_object().into_iter().flatten();
        table.known = Some(Board {
            turned: note["turned"] == true,
            looks: looks
                .filter_map(|(sign, some)| {
                    let some: Vec<Cell> = some.as_array()?.iter().filter_map(cell).collect();
                    Some((sign.first()?, some)).filter(|one| !one.1.is_empty())
                })
                .collect(),
            ..Board::new(0.0, 0.0, 160.0)
        });
        table
    }

    /// What the next task should know.
    pub fn note(&self) -> Option<Value> {
        let (game, board) = (self.game.as_ref()?, self.board.as_ref()?);
        let looks: Map<String, Value> = board
            .looks
            .iter()
            .map(|(sign, some)| {
                let some = some.iter().map(|one| {
                    json!([
                        round_to(one.part, 3),
                        round_to(one.light, 1),
                        one.shape.written()
                    ])
                });
                (sign.to_string(), some.collect())
            })
            .collect();
        Some(json!({
            "fen": game.fen(), "turned": board.turned, "mine": self.mine, "sure": self.sure, "looks": looks,
        }))
    }

    fn game(&self) -> Went<&Game> {
        let none = || Halt::Fault("no game is known".into()).into();
        self.game.as_ref().ok_or_else(none)
    }

    fn board(&self) -> Went<&Board> {
        let none = || Halt::Fault("no board is known".into()).into();
        self.board.as_ref().ok_or_else(none)
    }

    fn plays(&mut self, by: Move) {
        if let Some(game) = &mut self.game {
            game.play(by);
        }
    }

    // ---- seeing

    /// The rectangle of the board on the screen.
    fn on_screen(&self) -> Went<Box4> {
        let [l, t, r, b] = self.board()?.area();
        let [x, y, ..] = self.window;
        Ok([x + l, y + t, x + r, y + b])
    }

    fn alone(&self, me: &dyn Player) -> Went<Picture> {
        Ok(me.shot(self.on_screen()?)?)
    }

    /// Find the board in the window in front, and read what stands on it.
    pub fn sit(&mut self, me: &mut dyn Player) -> Went<()> {
        let win = me.window()?;
        self.win = win.clone();
        if let Some(board) = &self.board
            && self.window == win.rect
            && checkered(&self.alone(me)?, &Board::new(0.0, 0.0, board.side))
        {
            return self.read(me);
        }
        let Some(mut found) = find(&me.shot(win.rect)?) else {
            return lost(
                "there is no chess board in this window that I can see whole. Open a game, close what lies over the board, or scroll to it",
            );
        };
        if let Some(old) = self.board.as_ref().or(self.known.as_ref()) {
            found.looks.clone_from(&old.looks);
            found.turned = old.turned;
        }
        (self.board, self.window) = (Some(found), win.rect);
        self.read(me)
    }

    fn cells(&self, me: &dyn Player) -> Went<Vec<Cell>> {
        Ok(cells(&self.alone(me)?))
    }

    /// What stands there, from a1 to h8.
    fn seen(&self, cells: &[Cell]) -> Went<Signs> {
        let board = self.board()?;
        Ok(board.sorted(&board.read(cells)))
    }

    /// The board, once nothing slides over it any more.
    fn calm(&self, me: &dyn Player) -> Went<Vec<Cell>> {
        let (end, mut last) = (me.now() + 1.5, None::<Vec<Cell>>);
        loop {
            me.check()?;
            let now = self.cells(me)?;
            let still = last.is_some_and(|last| {
                last.iter()
                    .zip(&now)
                    .all(|(a, b)| (a.part - b.part).abs() < 0.03 && a.shape.apart(&b.shape) < 24)
            });
            if still || me.now() > end {
                return Ok(now);
            }
            last = Some(now);
            me.sleep(0.05);
        }
    }

    /// Whether these are the pieces before the first move. Then it is known which side is at the bottom.
    fn starts(&mut self, cells: &[Cell]) -> bool {
        self.board.as_mut().is_some_and(|board| board.start(cells))
    }

    /// The side at the bottom is theirs.
    fn takes_side(&mut self) {
        let turned = self.board.as_ref().is_some_and(|board| board.turned);
        self.mine = if turned { -1 } else { 1 };
    }

    /// Bring the game to what stands there: the moves since the last look, a new game, or a position read by the model.
    fn read(&mut self, me: &mut dyn Player) -> Went<()> {
        let cells = self.calm(me)?;
        if self.starts(&cells) {
            let new = |game: &Game| game.past.is_empty() && game.fen() == START;
            if !self.game.as_ref().is_some_and(new) {
                self.begin(Game::default());
            }
            self.takes_side();
            return Ok(());
        }
        let knows = !self.board()?.looks.is_empty();
        if knows && self.game.is_some() {
            let signs = self.seen(&cells)?;
            if self.take_in(&signs) {
                return Ok(());
            }
        }
        if let Some(game) = self.board.as_mut().and_then(|board| board.begun(&cells)) {
            self.begin(game);
            self.takes_side();
            return Ok(());
        }
        if knows {
            let signs = self.seen(&cells)?;
            if !signs.contains(&'?') {
                let turn = self.marked(me, &signs)?;
                if self.settle(&signs, 0, turn)? {
                    return Ok(());
                }
            }
        }
        self.ask(me, &cells)
    }

    fn marked(&self, me: &dyn Player, signs: &Signs) -> Went<i8> {
        Ok(self.board()?.turn(&self.alone(me)?, signs))
    }

    /// Whether these signs follow from the game as it is known: the same, one or two moves more, or some moves back.
    pub fn take_in(&mut self, signs: &Signs) -> bool {
        let Some(game) = &self.game else { return false };
        let mut moves = follow(game, signs, true);
        if moves.is_none()
            && !self.sure
            && let Some(other) = self.other_way()
        {
            // It was the turn of the other one
            moves = follow(&other, signs, true).filter(|some| !some.is_empty());
            if moves.is_some() {
                self.game = Some(other);
            }
        }
        let Some(moves) = moves else {
            let Some(mut back) = self.game.clone() else {
                return false;
            };
            for _ in 0..back.past.len().min(8) {
                back.back();
                if follow(&back, signs, false).is_some_and(|some| some.is_empty()) {
                    self.begin(back);
                    return true;
                }
            }
            return false;
        };
        for by in &moves {
            self.plays(*by);
            self.refused.clear();
        }
        self.sure |= !moves.is_empty();
        true
    }

    /// The same position with the other side to move. None when that cannot be: its king could be taken.
    fn other_way(&self) -> Option<Game> {
        let game = self.game.as_ref()?;
        if game.attacked(game.king(game.side), -game.side) {
            return None;
        }
        turned(game)
    }

    fn begin(&mut self, game: Game) {
        (self.game, self.sure) = (Some(game), true);
        self.refused.clear();
    }

    /// A position without a history. False when no game can stand like this. Whose turn it is: `seen` on the board itself, or `turn`, which the
    /// model only believes.
    fn settle(&mut self, signs: &Signs, turn: i8, seen: i8) -> Went<bool> {
        let many = |sign: char| signs.iter().filter(|one| **one == sign).count();
        let edge = signs[..8].iter().chain(&signs[56..]);
        if many('K') != 1 || many('k') != 1 || edge.clone().any(|one| matches!(one, 'P' | 'p')) {
            return Ok(false);
        }
        let row = |y: usize| -> String {
            let row = signs[8 * y..8 * y + 8].iter();
            row.map(|one| if *one == '.' { '1' } else { *one })
                .collect()
        };
        let rows = (0..8).rev().map(row).collect::<Vec<_>>().join("/");
        let turned = self.board()?.turned;
        let mine = match self.mine {
            0 if turned => -1,
            0 => 1,
            mine => mine,
        };
        let game = reads(&format!("{rows} w KQkq -"))?;
        let threatened: Vec<i8> = [1, -1]
            .into_iter()
            .filter(|side| game.attacked(game.king(*side), -side))
            .collect();
        let side = match threatened[..] {
            [_, _] => return Ok(false),
            [side] => side,
            _ => [seen, turn, mine]
                .into_iter()
                .find(|one| *one != 0)
                .unwrap_or(1),
        };
        let who = if side > 0 { 'w' } else { 'b' };
        self.begin(reads(&format!("{rows} {who} KQkq -"))?);
        self.sure = !threatened.is_empty() || seen != 0;
        self.mine = mine;
        Ok(true)
    }

    /// In the middle of a game the model reads the board, once. From then on every piece is known by its look.
    fn ask(&mut self, me: &mut dyn Player, cells: &[Cell]) -> Went<()> {
        let image = self.alone(me)?.resize(768, 768, Filter::Lanczos);
        me.noted("read", None);
        for effort in ["low", "medium"] {
            let answer = me.reads(&image, effort)?;
            me.check()?;
            let (Some((read, black, turn)), Some(board)) = (rows_in(&answer), &mut self.board)
            else {
                continue;
            };
            board.turned = black;
            let (signs, _) = board.agreed(cells, &read);
            let straight = board.sorted(&signs);
            self.mine = 0;
            let seen = self.marked(me, &straight)?;
            if self.settle(&straight, turn, seen)? {
                if let Some(board) = &mut self.board {
                    board.looks.clear();
                    board.learn(cells, &signs);
                }
                return Ok(());
            }
        }
        lost("I could not read this board for sure")
    }

    /// Whether anything is different there since the last time. Cheap: it is asked many times a second.
    fn moved(&mut self, me: &dyn Player) -> Went<bool> {
        let now = me.glance(self.on_screen()?);
        let was = std::mem::replace(&mut self.last, now);
        Ok(was.is_none() || differs(was.as_ref(), self.last.as_ref(), &[]))
    }

    // ---- moving

    fn at(&self, sq: u8) -> Went<(i32, i32)> {
        let (x, y) = self.board()?.place(sq);
        Ok((self.window[0] + x, self.window[1] + y))
    }

    /// One click on a square.
    fn touch(&self, me: &mut dyn Player, sq: u8) -> Went<bool> {
        let good = me.click(&self.win, self.at(sq)?)?;
        me.check()?;
        Ok(good)
    }

    /// Wait until the board shows this position, or what the other side has answered already. The moves of the answer, or None.
    /// `left`: the square that the piece came from. It has to be seen empty, or taken by the answer.
    fn shows(&self, me: &dyn Player, game: &Game, most: f64, left: u8) -> Went<Option<Vec<Move>>> {
        let end = me.now() + most;
        loop {
            me.check()?;
            let signs = self.seen(&self.cells(me)?)?;
            let left = signs[usize::from(left)];
            let moves = follow(game, &signs, false);
            let there = moves
                .as_ref()
                .is_some_and(|moves| left == '.' || !moves.is_empty());
            if there || me.now() > end {
                return Ok(moves.filter(|_| left != '?'));
            }
            me.sleep(0.05);
        }
    }

    /// Carry out a move on the screen, and see whether it is there. False when the board does not take it.
    fn make(&mut self, me: &mut dyn Player, by: Move) -> Went<bool> {
        let (sq, to, becomes) = (by.from(), by.to(), by.becomes() != 0);
        let mut after = self.game()?.clone();
        let words = after.words(by);
        after.play(by);
        me.says(large(&words));
        for clicks in [true, false] {
            let done = if clicks {
                self.touch(me, sq)? && self.touch(me, to)?
            } else {
                me.drag(&self.win, self.at(sq)?, self.at(to)?)?
            };
            if !done {
                return lost(COVERED);
            }
            let mut answer = self.shows(me, &after, if becomes { 0.45 } else { TRIED }, sq)?;
            if answer.is_none() && becomes {
                // Which piece shall it be? The queen is offered on the same square
                self.touch(me, to)?;
                answer = self.shows(me, &after, TRIED, sq)?;
            }
            if let Some(answer) = answer {
                self.plays(by);
                answer.into_iter().for_each(|one| self.plays(one));
                self.refused.clear();
                me.made();
                return Ok(true);
            }
        }
        self.refused.push(by);
        Ok(false)
    }

    // ---- what the model asks for

    /// Play until the game is over, or until somebody has to look. Gives a line for the story.
    pub fn play(&mut self, me: &mut dyn Player, side: i8) -> Went<String> {
        self.sit(me)?;
        if side != 0 {
            self.mine = side;
        }
        let (mut made, mut waits, mut began) = (0, me.now(), me.now());
        loop {
            me.check()?;
            let game = self.game()?;
            let end = game.over();
            if !end.is_empty() {
                return Ok(self.ending(end));
            }
            if game.side != self.mine {
                let whose = name(game.side);
                if self.wait(me)? {
                    waits = me.now();
                } else if me.now() - waits > PATIENCE {
                    return Ok(format!(
                        "{}It is the turn of {whose}, and nothing has moved for 25 seconds. Look whether the game is over or something has to be pressed. Else write chess play again",
                        count(made)
                    ));
                }
                continue;
            }
            let way = Way {
                seconds: STRONG,
                stop: &|| me.busy(),
                avoid: &self.refused,
                ..Way::default()
            };
            let thought = me.think(game, &way, self.thinks);
            me.check()?;
            if thought.by.is_none() {
                return Ok(format!(
                    "{}The board takes no move now. Look why: a message, the end of the game, or the time is over",
                    count(made)
                ));
            }
            if self.make(me, thought.by)? {
                (made, waits) = (made + 1, me.now());
                me.noted("move", Some(round((me.now() - began) * 1000.0)));
                began = me.now();
                continue;
            }
            if self.refused.len() > 2 {
                return Ok(format!(
                    "{}The board did not take my moves. Look why: it is not your turn, a message lies over it, or the game is over",
                    count(made)
                ));
            }
            self.sit(me)?; // what really stands there?
        }
    }

    /// The other side has the move. True once something has happened there.
    fn wait(&mut self, me: &mut dyn Player) -> Went<bool> {
        for _ in 0..12 {
            if self.moved(me)? {
                let since = me.now();
                loop {
                    me.check()?;
                    let cells = self.calm(me)?;
                    if self.starts(&cells) {
                        self.begin(Game::default());
                        self.takes_side();
                        return Ok(true);
                    }
                    let (before, signs) = (self.game()?.key, self.seen(&cells)?);
                    if self.take_in(&signs) {
                        return Ok(self.game()?.key != before);
                    }
                    // Hardly anything there is known: the board is not in this place any more
                    let strange = signs.iter().filter(|sign| **sign == '?').count() > 12;
                    if me.now() - since > if strange { 0.3 } else { UNSURE } {
                        self.sit(me)?; // it stands somewhere else now, or it is another position
                        return Ok(true);
                    }
                }
            }
            me.check()?;
            me.sleep(0.06);
        }
        if me.now() - self.beat > 20.0 {
            self.beat = me.now();
            me.lives(); // a long think of the other side is no hanging program
        }
        Ok(false)
    }

    fn ending(&self, end: &str) -> String {
        let won = -self.game.as_ref().map_or(1, |game| game.side);
        let how = match end {
            "checkmate" if won == self.mine => {
                format!("checkmate, {} has won. That is the user", name(won))
            }
            "checkmate" => format!("checkmate, {} has won. The user has lost", name(won)),
            "stalemate" => "stalemate, a draw".into(),
            _ => "a draw".into(),
        };
        format!("The game is over: {how}")
    }

    /// Make the move that the user says. Gives a line for the story, and whether it is done.
    pub fn moves(&mut self, me: &mut dyn Player, text: &str) -> Went<(String, bool)> {
        self.sit(me)?;
        let mut game = self.game()?.clone();
        let mut some = game.meant(text);
        if some.is_empty()
            && game.side != self.mine
            && let Some(other) = turned(&game)
        {
            // It may have been taken for the other one's turn
            some = other.meant(text);
            if !some.is_empty() {
                self.game = Some(other.clone());
                game = other;
            }
        }
        let Some(by) = some.first().copied() else {
            let low = text.low();
            let named = NAMES
                .iter()
                .position(|name| !name.is_empty() && low.contains(name));
            let sign = || text.bare().first().filter(|sign| "NBRQK".contains(*sign));
            let kind = named.map_or_else(|| sign().and_then(piece).unwrap_or(0), |n| n as i8);
            let ways: Vec<String> = game
                .legal()
                .into_iter()
                .filter(|one| kind == 0 || game.at(one.from()).abs() == kind)
                .map(|one| game.short(one))
                .collect();
            let more = if ways.is_empty() {
                "That piece cannot move".into()
            } else {
                format!("Possible is: {}", ways[..ways.len().min(24)].join(", "))
            };
            return Ok((format!("“{text}” is not possible now. {more}"), false));
        };
        if some.len() > 1 {
            let all: Vec<String> = some
                .iter()
                .take(6)
                .map(|one| format!("{} from {}", game.words(*one), called(one.from())))
                .collect();
            return Ok((
                format!(
                    "“{text}” can mean several moves: {}. Ask which one, or write it with the square it comes from",
                    all.join(", ")
                ),
                false,
            ));
        }
        let words = game.words(by);
        if !self.make(me, by)? {
            return Ok((
                format!(
                    "{words}: the board did not take it. Look why: it is not their turn, or something lies over the board"
                ),
                false,
            ));
        }
        let end = self.game()?.over();
        let more = if end.is_empty() {
            String::new()
        } else {
            format!(". {}", self.ending(end))
        };
        Ok((format!("{words}: made, and seen on the board{more}"), true))
    }

    /// An arrow for the best move of the user, over the board. While the other side has the move it waits for that. `always`: again for each turn,
    /// as long as they play. `side`: which one is theirs, when they have said it. Gives a line for the story.
    pub fn show(&mut self, me: &mut dyn Player, always: bool, side: i8) -> Went<String> {
        self.sit(me)?;
        if side != 0 {
            self.mine = side;
        }
        if self.game()?.side != self.mine
            && !self.sure
            && let Some(other) = self.other_way()
        {
            self.game = Some(other); // nobody knows for sure whose turn it is, and they ask for their move
        }
        let until = me.now() + self.patience;
        me.leaves(Some(self.on_screen()?)); // they make their moves with the mouse. A click there does not end the task
        let out = self.shows_until(me, always, side, until);
        me.leaves(None);
        out
    }

    fn shows_until(
        &mut self,
        me: &mut dyn Player,
        always: bool,
        side: i8,
        until: f64,
    ) -> Went<String> {
        loop {
            me.check()?;
            let game = self.game()?;
            let end = game.over();
            if !end.is_empty() {
                me.wipe();
                return Ok(self.ending(end));
            }
            if game.side == self.mine {
                let way = Way {
                    seconds: STRONG,
                    stop: &|| me.busy(),
                    ..Way::default()
                };
                let thought = me.think(game, &way, self.thinks * 1.3);
                me.check()?;
                let words = game.words(thought.by);
                let width = round(self.board()?.side / 8.0 * 0.075).max(4);
                me.arrow(
                    self.at(thought.by.from())?,
                    self.at(thought.by.to())?,
                    width,
                );
                me.says(format!("Best: {words}"));
                if !always {
                    return Ok(format!(
                        "An arrow shows the best move for the user, who is {}: {words}. {}. That is all that “chess show” does: write done and name this move",
                        name(self.mine),
                        stand(game, &thought)
                    ));
                }
            } else {
                if !always && me.now() > until {
                    return Ok(format!(
                        "It is still the turn of {}, so there is no arrow yet. The user is {}",
                        name(game.side),
                        name(self.mine)
                    ));
                }
                me.says(format!(
                    "{} has the move. Your arrow comes after it",
                    name(game.side)
                ));
            }
            let (key, mine) = (game.key, self.mine);
            loop {
                let game = self.game()?;
                let same = game.key == key && self.mine == mine;
                if !(same && (always || game.side == self.mine || me.now() < until)) {
                    break;
                }
                self.wait(me)?;
                me.check()?;
            }
            me.wipe();
            if side != 0 {
                self.mine = side;
            }
        }
    }

    /// The position and what can be said about it, for a question of the user.
    pub fn tell(&mut self, me: &mut dyn Player) -> Went<String> {
        self.sit(me)?;
        let game = self.game()?;
        let end = game.over();
        if !end.is_empty() {
            return Ok(format!("{}. Position: {}", self.ending(end), game.fen()));
        }
        let (mut best, mut avoid) = (vec![], vec![]);
        for n in 0..3 {
            let way = Way {
                seconds: if n == 0 { STRONG } else { 0.5 },
                stop: &|| me.busy(),
                book: false,
                avoid: &avoid,
                ..Way::default()
            };
            let thought = me.think(game, &way, if n == 0 { self.thinks } else { 0.35 });
            me.check()?;
            if thought.by.is_none() {
                break;
            }
            let (mut line, mut then) = (vec![], game.clone());
            for by in thought.line.iter().take(4) {
                line.push(then.short(*by));
                then.play(*by);
            }
            best.push(format!(
                "{} ({}; {})",
                game.words(thought.by),
                line.join(" "),
                stand(game, &thought)
            ));
            avoid.push(thought.by);
        }
        let points = |side: i8| -> i32 {
            let own = game.b.iter().filter(|man| **man * side > 0);
            own.map(|man| POINTS[usize::from(man.unsigned_abs())]).sum()
        };
        Ok(format!(
            "Position: {}. The user is {}, and it is the turn of {}. Pieces in points: White {}, Black {}. The best moves now, best first, with what may follow: {}",
            game.fen(),
            name(self.mine),
            name(game.side),
            points(1),
            points(-1),
            best.join("; ")
        ))
    }
}

/// The same position with the other side to move.
fn turned(game: &Game) -> Option<Game> {
    let fen = game.fen();
    let castle = fen.words().get(2).copied()?;
    let who = if game.side < 0 { 'w' } else { 'b' };
    Game::read(&format!("{} {who} {castle} -", fen.partition(" ").0))
}

fn count(made: usize) -> String {
    match made {
        0 => String::new(),
        1 => "1 move made. ".into(),
        _ => format!("{made} moves made. "),
    }
}

/// With a large first letter.
fn large(words: &str) -> String {
    words.head(1).to_uppercase() + words.cut(1, isize::MAX)
}

/// Who is ahead, in words.
fn stand(game: &Game, thought: &Thought) -> String {
    let (side, worth) = (game.side, thought.worth);
    let far = thought.mate();
    if far != 0 {
        let who = name(if far > 0 { side } else { -side });
        return format!("{who} can force checkmate in {}", far.abs());
    }
    let ahead = name(if worth > 0 { side } else { -side });
    match worth.abs() {
        ..60 => "It is about even".into(),
        60..160 => format!("{ahead} is a little ahead"),
        160..450 => format!("{ahead} is clearly ahead"),
        _ => format!("{ahead} is winning"),
    }
}

/// The signs of a game, for whoever has no picture.
pub fn signs_of(game: &Game) -> Signs {
    game.b.map(letter)
}
