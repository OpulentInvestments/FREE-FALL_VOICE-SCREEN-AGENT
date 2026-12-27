//! Stockfish as the thinker at the chess board, when it is there: the strongest chess program that is open (GPL 3, stockfishchess.org).
//!
//! It runs as a program of its own beside the app and is asked by the usual protocol (UCI). It gets positions and nothing else, and has no use for the
//! internet. Without it, or when it fails, the app thinks by itself.

use crate::{Game, MATE, Move, Thought, Way, called};
use std::{
    collections::HashMap,
    io::{self, BufRead, BufReader, Write},
    os::windows::process::CommandExt,
    path::{Path, PathBuf},
    process::{Child, ChildStdin, Command, Stdio},
    sync::{
        Mutex, MutexGuard, PoisonError,
        mpsc::{Receiver, RecvTimeoutError, channel},
    },
    thread,
    time::{Duration, Instant},
};
use xenode_group::Group;
use xenode_py::number::round;

/// No window, and behind everything that the user does.
const BEHIND: u32 = 0x0800_0000 | 0x0000_4000;
/// How often somebody looks whether it shall stop.
const LOOKS: Duration = Duration::from_millis(30);

/// The program, when it lies in the folder of the app or of the user.
pub fn find() -> Option<PathBuf> {
    [xenode_home::beside(), xenode_home::folder()]
        .iter()
        .find_map(|one| inside(&one.join("stockfish")))
}

/// The first one in this folder or below it.
fn inside(folder: &Path) -> Option<PathBuf> {
    let (mut all, mut folders) = (vec![], vec![folder.to_owned()]);
    while let Some(one) = folders.pop() {
        for file in std::fs::read_dir(one).into_iter().flatten().flatten() {
            let path = file.path();
            if path.is_dir() {
                folders.push(path);
            } else {
                all.push(path);
            }
        }
    }
    let low = |path: &Path| path.to_string_lossy().to_lowercase();
    all.sort_by_key(|path| {
        path.iter()
            .map(|part| low(Path::new(part)))
            .collect::<Vec<_>>()
    });
    all.into_iter().find(|path| {
        let name = low(Path::new(path.file_name().unwrap_or_default()));
        name.starts_with("stockfish") && name.ends_with(".exe")
    })
}

/// A move as the protocol has it: e2e4, e7e8q.
pub fn written(by: Move) -> String {
    let new = match by.becomes() {
        0 => String::new(),
        kind => crate::letter(-kind).to_string(),
    };
    called(by.from()) + &called(by.to()) + &new
}

/// From where it began, with every move since: a position that comes again is a draw, and only who knows the moves can see that.
pub fn position(game: &Game) -> String {
    let mut start = game.clone();
    let moves: Vec<String> = game.past.iter().map(|one| written(one.by)).collect();
    while !start.past.is_empty() {
        start.back();
    }
    let text = format!("position fen {} {} 1", start.fen(), start.still);
    if moves.is_empty() {
        text
    } else {
        format!("{text} moves {}", moves.join(" "))
    }
}

/// What it has told about a line.
#[derive(Default)]
struct Told {
    worth: i32,
    line: Vec<String>,
    depth: i32,
}

/// One line that it tells while it thinks. None: it says nothing about that.
fn told(line: &str) -> Option<Told> {
    let words: Vec<&str> = line.split_whitespace().collect();
    let place = |name: &str| words.iter().position(|one| *one == name);
    let number = |at: usize| words.get(at)?.parse::<i32>().ok();
    if words.first() != Some(&"info") || place("lowerbound").or(place("upperbound")).is_some() {
        return None;
    }
    let (score, line) = (place("score")?, place("pv")?);
    let value = number(score + 2)?;
    let worth = match words[score + 1] {
        "cp" => value,
        _ if value > 0 => MATE - (2 * value - 1),
        _ => -MATE - 2 * value,
    };
    Some(Told {
        worth,
        depth: number(place("depth")? + 1)?,
        line: words[line + 1..]
            .iter()
            .map(|one| (*one).to_owned())
            .collect(),
    })
}

fn fails(why: &str) -> io::Error {
    io::Error::other(why.to_owned())
}

/// The program that runs.
pub struct Engine {
    child: Child,
    paper: ChildStdin,
    lines: Receiver<String>,
    _group: Option<Group>,
}

impl Drop for Engine {
    fn drop(&mut self) {
        _ = self.child.kill();
        _ = self.child.wait();
    }
}

impl Engine {
    pub fn start(mut command: Command) -> io::Result<Engine> {
        let mut child = command
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .creation_flags(BEHIND)
            .spawn()?;
        let group = Group::of(&child).ok(); // Windows ends it with this process
        let (Some(paper), Some(out)) = (child.stdin.take(), child.stdout.take()) else {
            return Err(fails("Stockfish cannot be asked"));
        };
        let (put, lines) = channel();
        let mut engine = Engine {
            child,
            paper,
            lines,
            _group: group,
        };
        thread::Builder::new()
            .name("stockfish".into())
            .spawn(move || {
                let mut out = BufReader::new(out);
                let mut line = vec![];
                while out.read_until(b'\n', &mut line).is_ok_and(|many| many > 0) {
                    let text = String::from_utf8_lossy(&line).trim().to_owned();
                    if put.send(text).is_err() {
                        break;
                    }
                    line.clear();
                }
            })?;
        let ten = Duration::from_secs(10);
        engine.tell("uci")?;
        engine.until("uciok", ten, |_| {})?;
        let threads = thread::available_parallelism().map_or(2, usize::from) / 2;
        engine.tell(&format!("setoption name Threads value {}", threads.max(1)))?;
        engine.tell("setoption name Hash value 256")?;
        engine.tell("isready")?;
        engine.until("readyok", ten, |_| {})?;
        Ok(engine)
    }

    fn tell(&mut self, line: &str) -> io::Result<()> {
        writeln!(self.paper, "{line}")?;
        self.paper.flush()
    }

    /// The next line of it that begins with this word. `each` gets every line on the way.
    fn until(&mut self, word: &str, most: Duration, each: impl FnMut(&str)) -> io::Result<String> {
        self.wait(word, most, &|| false, each)
    }

    fn wait(
        &mut self,
        word: &str,
        most: Duration,
        stop: &dyn Fn() -> bool,
        mut each: impl FnMut(&str),
    ) -> io::Result<String> {
        let (end, mut stopped) = (Instant::now() + most, false);
        let mut look = Instant::now() + LOOKS;
        loop {
            let now = Instant::now();
            if now > end {
                return Err(fails("Stockfish does not answer"));
            }
            if now >= look {
                look = now + LOOKS;
                if !stopped && stop() {
                    stopped = true;
                    self.tell("stop")?;
                }
            }
            match self.lines.recv_timeout(LOOKS.min(end - now)) {
                Ok(line) => {
                    each(&line);
                    if line.split(' ').next() == Some(word) {
                        return Ok(line);
                    }
                }
                Err(RecvTimeoutError::Timeout) => {}
                Err(RecvTimeoutError::Disconnected) => return Err(fails("Stockfish has ended")),
            }
        }
    }

    pub fn think(&mut self, game: &Game, way: &Way) -> io::Result<Thought> {
        let mut legal = game.legal();
        legal.retain(|one| !way.avoid.contains(one));
        if legal.is_empty() {
            return Ok(Thought::default());
        }
        let names: Vec<String> = legal.iter().copied().map(written).collect();
        let by_name: HashMap<&str, Move> = names
            .iter()
            .map(String::as_str)
            .zip(legal.iter().copied())
            .collect();
        self.tell(&position(game))?;
        self.tell(&format!(
            "go movetime {} searchmoves {}",
            round(way.seconds * 1000.0),
            names.join(" ")
        ))?;
        let mut found = Told::default();
        let most = Duration::from_secs_f64(way.seconds.max(0.0) + 10.0);
        let end = self.wait("bestmove", most, way.stop, |line| {
            if let Some(one) = told(line) {
                found = one;
            }
        })?;
        let best = end.split_whitespace().nth(1).unwrap_or("");
        let Some(by) = by_name.get(best).copied() else {
            return Err(fails("Stockfish wrote a move that is not possible"));
        };
        let expected = if found.line.first().is_some_and(|one| one == best) {
            found.line.iter().take(6).skip(1)
        } else {
            [].iter().take(0).skip(1)
        };
        let (mut line, mut game) = (vec![by], game.clone());
        game.play(by);
        for word in expected {
            let Some(next) = game.legal().into_iter().find(|one| written(*one) == *word) else {
                break;
            };
            line.push(next);
            game.play(next);
        }
        Ok(Thought {
            by,
            worth: found.worth,
            line,
            depth: found.depth,
        })
    }
}

/// The program that is there for the whole life of this process, and whether it has failed once.
#[derive(Default)]
struct Kept {
    engine: Option<Engine>,
    broken: bool,
}

static KEPT: Mutex<Kept> = Mutex::new(Kept {
    engine: None,
    broken: false,
});

fn kept() -> MutexGuard<'static, Kept> {
    KEPT.lock().unwrap_or_else(PoisonError::into_inner)
}

/// Take this program from now on, or none at all. For tests.
pub fn take(engine: Option<Engine>) {
    let mut kept = kept();
    (kept.broken, kept.engine) = (engine.is_none(), engine);
}

/// Look for it once more.
pub fn again() {
    *kept() = Kept::default();
}

/// Whether it did not do what it should. Then our own program thinks, as long as this process lives.
pub fn has_failed() -> bool {
    kept().broken
}

/// The best move: by Stockfish in the seconds of `way`, else by our own program in `own`.
pub fn think(game: &Game, way: &Way, own: f64) -> Thought {
    let mut kept = kept();
    if !kept.broken {
        if kept.engine.is_none()
            && let Some(program) = find()
        {
            kept.engine = Engine::start(Command::new(program)).ok();
            kept.broken = kept.engine.is_none();
        }
        if let Some(engine) = &mut kept.engine {
            match engine.think(game, way) {
                Ok(thought) => return thought,
                Err(_) => (kept.broken, kept.engine) = (true, None),
            }
        }
    }
    drop(kept);
    crate::think(
        game,
        &Way {
            seconds: own,
            ..*way
        },
    )
}
