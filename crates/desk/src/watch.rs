//! Starts the app and starts it again when it crashes or hangs. A person without hands cannot do that.
//!
//! The app reports every few seconds that it lives, and what it is doing, on its standard output. That text stays in memory and goes to the next
//! start, so the app can say what was interrupted. It never repeats it by itself.

use crate::AGAIN;
use chrono::Local;
use std::{
    fs,
    io::{self, BufRead, BufReader, Write},
    path::PathBuf,
    process::{Command, Stdio},
    sync::mpsc::{RecvTimeoutError, channel},
    thread,
    time::{Duration, Instant},
};
use xenode_py::text::Str;

/// Tells the app that it is watched.
pub const WATCHED: &str = "--watched";
/// What the last one was doing when it broke off.
pub const WAS: &str = "XENODE_WAS";

/// How patient the watcher is, in seconds.
#[derive(Clone, Copy, Debug)]
pub struct Patience {
    /// Between two signs of life.
    pub beat: f64,
    /// That many in a row are a hang. Counting them, a PC that slept is none.
    pub missed: u32,
    /// Before the next start. It grows with each crash.
    pub pause: f64,
    /// More crashes than this in so many seconds: the next tries come slowly, but it never gives up. Nobody else may be there to start it.
    pub tries: usize,
    pub within: f64,
    pub long: f64,
}

impl Default for Patience {
    fn default() -> Patience {
        Patience {
            beat: 5.0,
            missed: 9,
            pause: 1.0,
            tries: 5,
            within: 300.0,
            long: 300.0,
        }
    }
}

/// Run a program until it ends as wanted. `start`: makes the command for it. Gives its last exit code.
pub fn keep(start: impl Fn() -> Command, patience: Patience) -> io::Result<i32> {
    let seconds = Duration::from_secs_f64;
    let (mut crashes, mut was, mut lived): (Vec<Instant>, Option<String>, bool) =
        (Vec::new(), None, false);
    loop {
        let mut command = start();
        command
            .env_remove(WAS)
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::null());
        if let Some(was) = &was {
            command.env(WAS, was);
        }
        let mut app = command.spawn()?;
        let out = app.stdout.take();
        let (tell, news) = channel();
        thread::spawn(move || {
            for line in out
                .into_iter()
                .flat_map(|out| BufReader::new(out).split(b'\n'))
            {
                let Ok(line) = line else { break };
                if tell
                    .send(String::from_utf8_lossy(&line).trim().to_owned())
                    .is_err()
                {
                    break;
                }
            }
        });
        let (mut begun, mut doing, mut silent, mut over) = (false, String::new(), 0, false);
        let mut end = Instant::now() + seconds(patience.beat);
        let code = loop {
            let left = end.saturating_duration_since(Instant::now());
            match news.recv_timeout(left) {
                Ok(line) => {
                    (begun, silent) = (true, 0);
                    // "doing" alone: nothing any more. Python keeps the last one then, and names a task after a crash that was over
                    if let Some(what) = line.strip_prefix("doing") {
                        what.trim().clone_into(&mut doing);
                    }
                    end = Instant::now() + seconds(patience.beat);
                    continue;
                }
                Err(RecvTimeoutError::Timeout) => {
                    silent += u32::from(begun);
                    end = Instant::now() + seconds(patience.beat);
                }
                // It says nothing any more: it has ended, or is about to
                Err(RecvTimeoutError::Disconnected) => {
                    if over {
                        thread::sleep(
                            seconds(0.05).min(end.saturating_duration_since(Instant::now())),
                        );
                    }
                    over = true;
                }
            }
            if silent >= patience.missed {
                _ = app.kill();
            }
            if let Some(status) = if over {
                Some(app.wait()?)
            } else {
                app.try_wait()?
            } {
                break status.code().unwrap_or(-1);
            }
        };
        xenode_float::win::undress(); // it may have ended while the pointer had its look
        if code == 0 {
            return Ok(code);
        }
        was = (code != AGAIN).then_some(doing);
        if code != AGAIN {
            crashes.retain(|at| at.elapsed().as_secs_f64() < patience.within);
            crashes.push(Instant::now());
            lived |= begun;
            if !lived {
                return Ok(code); // it has never even started
            }
            thread::sleep(seconds(if crashes.len() > patience.tries {
                patience.long
            } else {
                patience.pause * crashes.len() as f64
            }));
        }
    }
}

/// Watch this same program.
pub fn watch() -> io::Result<i32> {
    let own = std::env::current_exe()?;
    keep(
        || {
            let mut command = Command::new(&own);
            command.arg(WATCHED);
            command
        },
        Patience::default(),
    )
}

/// From the app to its watcher, if there is one.
pub fn tell(line: &str) {
    if std::env::args().any(|one| one == WATCHED) {
        let mut out = io::stdout();
        let line = line.squash();
        _ = writeln!(out, "{}", line.head(200));
        _ = out.flush();
    }
}

fn problems() -> PathBuf {
    xenode_home::folder().join("logs").join("problems.log")
}

/// What goes wrong inside is noted for a developer: the kind and the place in the code, never a value or a text of the user.
pub fn note_problems() {
    std::panic::set_hook(Box::new(|problem| {
        let place = problem.location().map_or("?".to_owned(), |at| {
            let file = at
                .file()
                .rsplit(['/', '\\'])
                .next()
                .unwrap_or("")
                .to_owned();
            format!("{file}:{}", at.line())
        });
        let thread = thread::current().name().unwrap_or("?").to_owned();
        let line = format!(
            "{} panic {place} in {thread}",
            Local::now().format("%Y-%m-%d %H:%M:%S")
        );
        let file = problems();
        let old = fs::read_to_string(&file).unwrap_or_default();
        let mut all: Vec<&str> = old.lines().collect();
        all.drain(..all.len().saturating_sub(200));
        all.push(&line);
        _ = xenode_home::write(&file, format!("{}\n", all.join("\n")).as_bytes());
    }));
}
