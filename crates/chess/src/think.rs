//! A player that looks for the best move for about a second. It looks one move further each time, until the time is over.

use crate::{
    Game, MATE, Move, QUEEN,
    dice::Dice,
    level::{Shapes, Table},
    numbers::LINES,
    square,
    tables::{MIDDLE, WORTH, n},
};
use std::{
    collections::HashMap,
    sync::{LazyLock, Mutex, PoisonError},
    time::Instant,
};

/// What came out of it.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Thought {
    /// None: there is no move.
    pub by: Move,
    /// How good it is for who moves, in hundredths of a pawn.
    pub worth: i32,
    /// What both sides are expected to play, this move first.
    pub line: Vec<Move>,
    /// How many moves it has looked ahead.
    pub depth: i32,
}

impl Thought {
    /// In how many moves it is over. Minus: against who moves. 0: not in sight.
    pub fn mate(&self) -> i32 {
        let far = MATE - self.worth.abs();
        if far > 200 {
            0
        } else {
            (far + 1).div_euclid(2) * if self.worth > 0 { 1 } else { -1 }
        }
    }
}

/// How it is to think.
#[derive(Clone, Copy)]
pub struct Way<'a> {
    pub seconds: f64,
    /// Asked again and again: true ends it, with the best that is known by then.
    pub stop: &'a dyn Fn() -> bool,
    pub deepest: i32,
    /// The first moves are those that everybody plays.
    pub book: bool,
    /// Moves that must not be tried.
    pub avoid: &'a [Move],
}

impl Default for Way<'_> {
    fn default() -> Self {
        Way {
            seconds: 0.8,
            stop: &|| false,
            deepest: 60,
            book: true,
            avoid: &[],
        }
    }
}

/// What was found out about a position.
#[derive(Clone, Copy)]
struct Known {
    value: i32,
    first: Move,
    depth: i16,
    /// 0: exactly that. 1: at least. 2: at most.
    kind: u8,
}

/// More are thrown away before it thinks again.
const FULL: usize = 400_000;
/// More are not kept. Python never came so far.
const MOST: usize = 900_000;

/// What the player remembers from one move to the next.
pub struct Mind {
    table: Table<u64, Known>,
    shapes: Shapes,
    pub dice: Dice,
    pub clock: Box<dyn Fn() -> f64 + Send>,
}

impl Default for Mind {
    fn default() -> Mind {
        let began = Instant::now();
        Mind::new(
            Dice::thrown(),
            Box::new(move || began.elapsed().as_secs_f64()),
        )
    }
}

/// Look for the best move, with what this process remembers from the last one.
pub fn think(game: &Game, way: &Way) -> Thought {
    static MIND: LazyLock<Mutex<Mind>> = LazyLock::new(Mutex::default);
    let mut mind = MIND.lock().unwrap_or_else(PoisonError::into_inner);
    mind.think(game, way)
}

/// The time is over, or somebody has said stop.
struct Out;

/// Won or lost in sight, and not only good.
const SOON: i32 = MATE - 200;

impl Mind {
    pub fn new(dice: Dice, clock: Box<dyn Fn() -> f64 + Send>) -> Mind {
        Mind {
            table: Table::default(),
            shapes: Shapes::default(),
            dice,
            clock,
        }
    }

    /// Nothing is known any more.
    pub fn forget(&mut self) {
        self.table.clear();
    }

    /// How many positions it knows.
    pub fn knows(&self) -> usize {
        self.table.len()
    }

    pub fn think(&mut self, game: &Game, way: &Way) -> Thought {
        let mut legal = game.legal();
        legal.retain(|one| !way.avoid.contains(one));
        let Some(first) = legal.first().copied() else {
            return Thought::default();
        };
        if way.book && way.avoid.is_empty() {
            let mut known = opening(game).to_vec();
            known.retain(|one| legal.contains(one));
            if let Some(by) = self.dice.choice(&known).copied() {
                return Thought {
                    by,
                    worth: 20,
                    ..Thought::default()
                };
            }
        }
        if way.book && legal.len() == 1 {
            return Thought {
                by: first,
                worth: game.level(),
                ..Thought::default()
            };
        }
        let end = (self.clock)() + way.seconds;
        if self.table.len() > FULL {
            self.table.clear();
        }
        let level = game.level();
        let mut search = Search {
            game: game.clone(),
            mind: self,
            stop: way.stop,
            end,
            nodes: 0,
            killers: vec![[Move::NONE; 2]; 140],
            history: vec![0; 8192],
            lists: vec![],
        };
        let began = (search.mind.clock)();
        let mut found = Thought {
            by: first,
            worth: level,
            ..Thought::default()
        };
        // The best ones first: what takes much, then what goes to a good place
        let good = |one: &Move| {
            let place = MIDDLE[n(game.at(one.from()))][usize::from(one.to())];
            (WORTH[n(game.at(one.to()))], place * i32::from(game.side))
        };
        legal.sort_by_key(|one| std::cmp::Reverse(good(one)));
        let mut calm = 0;
        for depth in 1..=way.deepest {
            let Ok((by, worth)) = search.round(depth, &mut legal, &mut found) else {
                break;
            };
            calm = if found.by == by { calm + 1 } else { 0 };
            found = Thought {
                by,
                worth,
                line: search.mind.line(game, by),
                depth,
            };
            let clock = &search.mind.clock;
            if worth.abs() > SOON && MATE - worth.abs() <= depth + 1
                || clock() - began > way.seconds * 0.55
            {
                break; // it is decided, or the next round would not be finished
            }
            if calm > 4 && depth > 5 && clock() - began > way.seconds * 0.4 {
                break;
            }
        }
        if found.line.is_empty() {
            found.line = vec![found.by];
        }
        found
    }

    /// The moves that both sides are expected to make, as they were found.
    fn line(&self, game: &Game, by: Move) -> Vec<Move> {
        let (mut out, mut seen, mut game) = (vec![by], vec![], game.alone());
        game.play(by);
        while out.len() < 6 && !seen.contains(&game.key) {
            let next = self.table.get(&game.key).map(|known| known.first);
            let Some(next) = next.filter(|one| !one.is_none() && game.legal().contains(one)) else {
                break;
            };
            seen.push(game.key);
            out.push(next);
            game.play(next);
        }
        out
    }
}

struct Search<'a> {
    game: Game,
    mind: &'a mut Mind,
    stop: &'a dyn Fn() -> bool,
    end: f64,
    nodes: u32,
    /// Quiet moves that were too good for the other side lately, two for each distance.
    killers: Vec<[Move; 2]>,
    /// How often a quiet move was good, for each side.
    history: Vec<i64>,
    /// Lists of moves that nobody uses right now.
    lists: Vec<Vec<(i64, Move)>>,
}

impl Search<'_> {
    /// One more position. Now and then it looks at the clock.
    fn count(&mut self) -> Result<(), Out> {
        self.nodes += 1;
        if self.nodes & 255 == 0 && ((self.mind.clock)() > self.end || (self.stop)()) {
            return Err(Out);
        }
        Ok(())
    }

    fn worth(&self, sq: u8) -> i32 {
        WORTH[n(self.game.at(sq))]
    }

    /// Every move once, so many moves deep. `found` gets the best one as soon as it is known, also when the time ends in the middle of this.
    fn round(
        &mut self,
        depth: i32,
        legal: &mut Vec<Move>,
        found: &mut Thought,
    ) -> Result<(Move, i32), Out> {
        let near = if depth > 3 { 35 } else { MATE };
        let (mut low, mut high) = (
            (found.worth - near).max(-MATE),
            (found.worth + near).min(MATE),
        );
        loop {
            let (mut alpha, mut best, mut choice) = (low, -MATE, Move::NONE);
            for at in 0..legal.len() {
                let one = legal[at];
                self.game.play(one);
                let mut value = 0;
                if at > 0 {
                    let takes = self.game.past.last().is_some_and(|last| last.got != 0);
                    let less = i32::from(depth > 3 && at > 8 && !takes);
                    value = -self.search(depth - 1 - less, -alpha - 1, -alpha, 1, true)?;
                }
                if at == 0 || value > alpha {
                    value = -self.search(depth - 1, -high, -alpha, 1, true)?;
                }
                self.game.back();
                if value <= best {
                    continue;
                }
                (best, choice) = (value, one);
                if value > alpha {
                    alpha = value;
                    legal.remove(at);
                    legal.insert(0, one);
                    if low < value {
                        let line = if one == found.by {
                            std::mem::take(&mut found.line)
                        } else {
                            vec![]
                        };
                        *found = Thought {
                            by: one,
                            worth: value,
                            line,
                            depth,
                        };
                    }
                    if value >= high {
                        break;
                    }
                }
            }
            if best <= low && low > -MATE {
                low = -MATE;
            } else if best >= high && high < MATE {
                high = MATE;
            } else {
                return Ok((choice, best));
            }
        }
    }

    /// Only what is taken now. A position is judged when nothing hangs any more.
    fn quiet(&mut self, mut alpha: i32, beta: i32, ply: usize) -> Result<i32, Out> {
        self.count()?;
        let mut best = self.mind.shapes.level(&self.game);
        if best >= beta || ply > 90 {
            return Ok(best);
        }
        let base = best + 160;
        alpha = alpha.max(best);
        let side = self.game.side;
        let mut order = self.lists.pop().unwrap_or_default();
        order.clear();
        self.game.each(true, |one| {
            let worth = |sq: u8| WORTH[n(self.game.at(sq))];
            let rank = worth(one.to()) * 16 - worth(one.from()) + i32::from(one.becomes()) * 900;
            order.push((i64::from(rank), one));
        });
        order.sort_unstable_by(|a, b| b.cmp(a));
        for &(_, one) in &order {
            let (mut prey, own) = (self.worth(one.to()), self.worth(one.from()));
            if prey == 0 {
                prey = 100;
            }
            if one.becomes() != 0 {
                if one.becomes() != QUEEN {
                    continue;
                }
                prey += 800;
            }
            if base + prey <= alpha {
                continue;
            }
            // It would be lost for less
            if own > prey + 60 && self.game.attacked(one.to(), -side) {
                continue;
            }
            if !self.game.make(one) {
                continue;
            }
            let value = -self.quiet(-beta, -alpha, ply + 1)?;
            self.game.back();
            if value > best {
                best = value;
                if value > alpha {
                    alpha = value;
                    if value >= beta {
                        break;
                    }
                }
            }
        }
        self.lists.push(order);
        Ok(best)
    }

    /// Whether this position was there before, or nothing has happened for too long.
    fn drawn(&self) -> bool {
        let (still, past) = (self.game.still as usize, &self.game.past);
        still > 99
            || (4..=still.min(past.len()))
                .step_by(2)
                .any(|back| past[past.len() - back].key == self.game.key)
    }

    fn search(
        &mut self,
        mut depth: i32,
        mut alpha: i32,
        beta: i32,
        ply: usize,
        may_skip: bool,
    ) -> Result<i32, Out> {
        self.count()?;
        if self.game.still > 3 && self.drawn() {
            return Ok(0);
        }
        let (key, side) = (self.game.key, self.game.side);
        let checked = self.game.checked();
        if checked {
            depth += 1;
        }
        if depth <= 0 {
            return self.quiet(alpha, beta, ply);
        }
        let far = ply as i32;
        let old = self.mind.table.get(&key).copied();
        let first = old.map_or(Move::NONE, |old| old.first);
        if let Some(old) = old.filter(|old| i32::from(old.depth) >= depth) {
            let value = match old.value {
                won if won > SOON => won - far,
                lost if lost < -SOON => lost + far,
                value => value,
            };
            if old.kind == 0 || old.kind == 1 && value >= beta || old.kind == 2 && value <= alpha {
                return Ok(value);
            }
        }
        let wide = beta - alpha > 1;
        let now = if checked {
            0
        } else {
            self.mind.shapes.level(&self.game)
        };
        if !checked && !wide && beta.abs() < SOON {
            if depth < 6 && now - 85 * depth >= beta {
                return Ok(now);
            }
            let men = |game: &Game| game.b.iter().any(|p| (2..6).contains(&(p * side)));
            if may_skip && depth > 2 && now >= beta && self.game.phase > 2 && men(&self.game) {
                self.game.skip();
                let less = 3 + depth / 5 + i32::from(now - beta > 200);
                let value = -self.search(depth - less, -beta, 1 - beta, ply + 1, false)?;
                self.game.back();
                if value >= beta {
                    return Ok(if value > SOON { beta } else { value });
                }
            }
        }
        if first.is_none() && depth > 5 && wide {
            depth -= 1; // nothing is known here yet: look less far first
        }
        if ply >= self.killers.len() {
            self.killers.resize(ply + 1, [Move::NONE; 2]);
        }
        let [one, two] = self.killers[ply];
        let shift = if side > 0 { 0 } else { 4096 };
        let at = |m: Move| usize::from(m.0 & 4095) | shift;
        let mut order = self.lists.pop().unwrap_or_default();
        order.clear();
        self.game.each(false, |m| {
            let got = self.game.at(m.to());
            let rank = if m == first {
                1 << 30
            } else if got != 0 {
                let own = WORTH[n(self.game.at(m.from()))];
                (1 << 28) + i64::from(WORTH[n(got)] * 16 - own)
            } else if m.becomes() == QUEEN {
                1 << 27
            } else if m == one {
                (1 << 26) + 1
            } else if m == two {
                1 << 26
            } else {
                self.history[at(m)]
            };
            order.push((rank, m));
        });
        order.sort_unstable_by(|a, b| b.cmp(a));
        let (mut best, mut choice, start, mut tried) = (-MATE, Move::NONE, alpha, 0);
        let mut silent = 0; // so many quiet moves were tried. They stand at the beginning of the list, which nobody needs any more
        for place in 0..order.len() {
            let (rank, m) = order[place];
            let loud = self.game.at(m.to()) != 0 || m.becomes() != 0;
            if tried > 0
                && !loud
                && !checked
                && best > -SOON
                && (depth < 4 && tried > 5 + 5 * depth * depth
                    || depth < 5 && now + 90 + 95 * depth <= alpha && rank < 1 << 26)
            {
                continue; // late, quiet and far from enough
            }
            if !self.game.make(m) {
                continue;
            }
            tried += 1;
            let mut value;
            if tried == 1 {
                value = -self.search(depth - 1, -beta, -alpha, ply + 1, true)?;
            } else {
                let mut less = 0;
                if depth > 2 && tried > 3 && !loud && !checked {
                    less = 1 + i32::from(tried > 9) + i32::from(depth > 6 && tried > 16)
                        - i32::from(rank >= 1 << 26)
                        - i32::from(wide && tried < 9);
                    less = less.min(depth - 2).max(0);
                }
                value = -self.search(depth - 1 - less, -alpha - 1, -alpha, ply + 1, true)?;
                if value > alpha && less > 0 {
                    value = -self.search(depth - 1, -alpha - 1, -alpha, ply + 1, true)?;
                }
                if alpha < value && value < beta {
                    value = -self.search(depth - 1, -beta, -alpha, ply + 1, true)?;
                }
            }
            self.game.back();
            if value > best {
                (best, choice) = (value, m);
                if value > alpha {
                    alpha = value;
                    if value >= beta {
                        if !loud {
                            if one != m {
                                self.killers[ply] = [m, one];
                            }
                            let gain = i64::from(depth * depth);
                            self.history[at(m)] += gain;
                            for (_, other) in &order[..silent] {
                                self.history[at(*other)] -= gain;
                            }
                        }
                        break;
                    }
                }
            }
            if !loud {
                order[silent].1 = m;
                silent += 1;
            }
        }
        self.lists.push(order);
        if tried == 0 {
            return Ok(if checked { far - MATE } else { 0 });
        }
        let kind = if start < best && best < beta {
            0
        } else if best >= beta {
            1
        } else {
            2
        };
        let known = Known {
            value: match best {
                won if won > SOON => won + far,
                lost if lost < -SOON => lost - far,
                value => value,
            },
            first: if choice.is_none() { first } else { choice },
            depth: depth as i16,
            kind,
        };
        if self.mind.table.len() < MOST || old.is_some() {
            self.mind.table.insert(key, known);
        }
        Ok(best)
    }
}

/// The moves that are known for this position. One that begins several lines stands there several times.
fn opening(game: &Game) -> &'static [Move] {
    static BOOK: LazyLock<HashMap<u64, Vec<Move>>> = LazyLock::new(|| {
        let mut book: HashMap<u64, Vec<Move>> = HashMap::new();
        for line in LINES.lines() {
            let mut game = Game::default();
            for word in line.split(' ') {
                let (Some(from), Some(to)) = (square(&word[..2]), square(&word[2..])) else {
                    break;
                };
                let by = Move::new(from, to, 0);
                book.entry(game.key).or_default().push(by);
                game.play(by);
            }
        }
        book
    });
    BOOK.get(&game.key).map_or(&[], Vec::as_slice)
}
