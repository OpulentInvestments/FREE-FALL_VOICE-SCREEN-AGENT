//! A task process as the desk has it: it is started ahead of time, gets lines, and is killed when it does not stop.

use serde_json::Value;
use std::{
    ffi::OsStr,
    io::{self, BufRead, BufReader, Write},
    os::windows::{io::AsRawHandle, process::CommandExt},
    path::Path,
    process::{Command, Stdio},
    sync::{
        Arc, Mutex, PoisonError,
        mpsc::{Sender, channel},
    },
    thread,
};
use windows::Win32::{Foundation::HANDLE, System::Threading::TerminateProcess};

/// The argument that makes a task process of the program.
pub const TASK: &str = "--task";
/// No window for a console.
const SILENT: u32 = 0x0800_0000;

/// What comes from a task process.
#[derive(Clone, Debug, PartialEq)]
pub enum Told {
    Event(Value),
    /// It is over. `reported`: it has told a result before that.
    Ended {
        code: i32,
        reported: bool,
    },
}

/// The process as long as it lives. The number is its handle.
type Alive = Arc<Mutex<Option<isize>>>;

pub struct Worker {
    pub pid: u32,
    orders: Sender<Value>,
    alive: Alive,
}

impl Worker {
    /// Start one. `heard` is called in a thread of its own.
    pub fn start(
        program: &Path,
        arg: impl AsRef<OsStr>,
        heard: impl Fn(Told) + Send + 'static,
    ) -> io::Result<Worker> {
        let mut command = Command::new(program);
        command
            .arg(arg)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .creation_flags(SILENT);
        let mut child = command.spawn()?;
        let (pid, handle) = (child.id(), child.as_raw_handle() as isize);
        let (Some(mut input), Some(output)) = (child.stdin.take(), child.stdout.take()) else {
            return Err(io::Error::other("a process without a line"));
        };
        let alive: Alive = Arc::new(Mutex::new(Some(handle)));
        let (orders, left) = channel::<Value>();
        // A process that does not read would hold up the desk, and with it the user's “stop”
        thread::Builder::new()
            .name("orders".into())
            .spawn(move || {
                for order in left {
                    let mut line = order.to_string();
                    line.push('\n');
                    if input
                        .write_all(line.as_bytes())
                        .and_then(|()| input.flush())
                        .is_err()
                    {
                        break;
                    }
                }
            })?;
        let lives = alive.clone();
        thread::Builder::new()
            .name("events".into())
            .spawn(move || {
                let mut reported = false;
                for line in BufReader::new(output).lines() {
                    let Ok(line) = line else { break };
                    if let Ok(event) = serde_json::from_str::<Value>(&line)
                        && event.is_object()
                    {
                        reported |= event["ev"] == "result";
                        heard(Told::Event(event));
                    }
                }
                let code = child.wait().ok().and_then(|how| how.code()).unwrap_or(-1);
                *lives.lock().unwrap_or_else(PoisonError::into_inner) = None;
                drop(child); // from here on the handle belongs to nobody
                heard(Told::Ended { code, reported });
            })?;
        Ok(Worker { pid, orders, alive })
    }

    /// One line for it. It never waits.
    pub fn send(&self, line: Value) {
        _ = self.orders.send(line);
    }

    pub fn is_alive(&self) -> bool {
        self.alive
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .is_some()
    }

    /// End it at once, whatever it is doing.
    pub fn kill(&self) {
        let alive = self.alive.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some(handle) = *alive {
            // SAFETY: as long as the number is there, the handle is open.
            _ = unsafe { TerminateProcess(HANDLE(handle as *mut _), 1) };
        }
    }
}
