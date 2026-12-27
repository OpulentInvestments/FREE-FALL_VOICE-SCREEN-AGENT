//! The game on the board in this window. It is read and played exactly, without the model: that one is a good reader, and a bad player.

use crate::{Drawing, Eyes, Photo, Question, Step, end};
use xenode_board::{Kind, Player, Stuck, Table, Want, Went, side_of, wanted};
use xenode_chess::{Game, Thought, Way};
use xenode_hands::{Done, Halt, Outcome};
use xenode_lines::listed::Order;
use xenode_mind::window::Window;
use xenode_py::{Str, re};
use xenode_screen::picture::{Box4, Grey, Picture};

/// The arrow over the board, and its colour.
const ARROW: &str = "chess-move";
const INK: &str = "#2f9e57";
/// How good the picture of a board is that the model reads.
const QUALITY: u8 = 80;

impl Player for Eyes {
    fn check(&self) -> Done<()> {
        Eyes::check(self)
    }

    fn now(&self) -> f64 {
        Eyes::now(self)
    }

    fn sleep(&self, seconds: f64) {
        Eyes::sleep(self, seconds);
    }

    fn window(&mut self) -> Done<Window> {
        Eyes::window(self)
    }

    fn shot(&self, part: Box4) -> Done<Picture> {
        Ok(self.world().shot(part, 0, false)?.picture)
    }

    fn glance(&self, part: Box4) -> Option<Grey> {
        self.world().glance(part)
    }

    fn click(&mut self, win: &Window, at: (i32, i32)) -> Done<bool> {
        self.held(|eyes| Ok(eyes.tap(win, at, "click", None)?.ok))
    }

    fn drag(&mut self, win: &Window, from: (i32, i32), to: (i32, i32)) -> Done<bool> {
        self.held(|eyes| eyes.pull(win, from, to))
    }

    fn made(&mut self) {
        self.did();
        self.good += 1;
    }

    fn says(&mut self, words: String) {
        self.saying = words;
        self.progress();
    }

    fn lives(&self) {
        self.progress();
    }

    fn reads(&mut self, board: &Picture, effort: &str) -> Done<String> {
        let (wide, high) = (board.wide, board.high);
        let jpeg = xenode_cloud::sight::jpeg(board.dots.as_flattened(), wide, high, QUALITY)
            .ok_or_else(|| Halt::Fault("the board could not be packed".into()))?;
        let photo = Photo {
            jpeg,
            scale: 1.0,
            size: (wide as i32, high as i32),
            grey: board.grey(),
        };
        crate::ask::heard(self.desk.ask(
            &Question {
                text: "Which board is this?",
                kind: "board",
                effort,
                photo: Some(&photo),
                parts: None,
            },
            None,
        ))
    }

    fn noted(&self, code: &str, ms: Option<i64>) {
        match ms {
            Some(ms) => self.trace("chess", [("code", code.into()), ("ms", ms.into())]),
            None => self.trace("chess", [("code", code.into())]),
        }
    }

    fn arrow(&mut self, from: (i32, i32), to: (i32, i32), width: i64) {
        self.draws(Drawing {
            name: ARROW.into(),
            kind: "arrow".into(),
            points: Some(
                vec![from, to]
                    .into_iter()
                    .map(|(x, y)| (x.into(), y.into()))
                    .collect(),
            ),
            width: Some(width),
            filled: Some(false),
            color: Some(INK.into()),
            ..Drawing::default()
        });
    }

    fn wipe(&mut self) {
        let many = self.ink.len();
        self.ink.retain(|one| one.name != ARROW);
        if self.ink.len() < many {
            self.emit("ink", [("do", "erase".into()), ("name", ARROW.into())]);
        }
    }

    fn leaves(&self, board: Option<Box4>) {
        self.desk.leaves(board);
    }

    fn busy(&self) -> bool {
        self.body().line.stopped() || self.desk.talking() || self.desk.has_words()
    }

    fn think(&self, game: &Game, way: &Way, own: f64) -> Thought {
        self.desk.thinks(game, way, own)
    }
}

/// What came of it: a line for the story and whether that was all, or an answer that was there already.
enum Came {
    Said(String, bool),
    Known(String),
}

impl Eyes {
    pub(crate) fn on_chess(&mut self, order: &Order) -> Step {
        let Some(want) = wanted(&order.text) else {
            return self.refuse(format!(
                "chess {}: there is only play, move, show and look",
                order.text.head(40)
            ));
        };
        if self.t.moved {
            self.look()?;
        }
        // Their own words count more than what the model makes of them
        let own = self.task.splitlines();
        let side = own
            .iter()
            .rev()
            .filter(|line| !line.starts_with("You asked:"))
            .map(|line| side_of(line))
            .find(|side| *side != 0)
            .unwrap_or(want.side);
        let table = self.table.take();
        let mut table = table.unwrap_or_else(|| Table::new(&self.chess));
        let came = self.at_the_board(&mut table, &want, side);
        self.table = Some(table);
        let kind = want.kind.name();
        let (said, done) = match came {
            Ok(Came::Said(said, done)) => (said, done),
            Ok(Came::Known(summary)) => return end(Outcome::done(summary)),
            Err(Stuck::Lost(why)) => return self.refuse(format!("chess {kind}: not done, {why}")),
            Err(Stuck::Halt(halt)) => return Err(halt),
        };
        self.t.moved |= want.kind != Kind::Look;
        self.kept = None;
        self.good += 1;
        self.story.push(format!("chess {kind}: {said}"));
        self.then(done)
    }

    fn at_the_board(&mut self, table: &mut Table, want: &Want, side: i8) -> Went<Came> {
        let (said, done) = match want.kind {
            Kind::Play => (table.play(self, side)?, false),
            Kind::Move => table.moves(self, &want.by)?,
            Kind::Look => (table.tell(self)?, false),
            Kind::Show => {
                if let Some((key, summary)) = self.shown_for.clone()
                    && table.game.is_some()
                    && !want.always
                {
                    table.sit(self)?;
                    if table.game.as_ref().is_some_and(|game| game.key == key) {
                        // The arrow for this position is there. Asked for again, it would be the same one
                        return Ok(Came::Known(summary));
                    }
                }
                let said = table.show(self, want.always, side)?;
                let best = re!(r"best move for the user, who is \w+: (.+?)\. ").search(&said);
                if let (Some(best), Some(game)) = (best, &table.game) {
                    self.shown_for = Some((game.key, format!("Your best move: {}.", &best[1])));
                }
                (said, true)
            }
        };
        Ok(Came::Said(said, done))
    }
}
