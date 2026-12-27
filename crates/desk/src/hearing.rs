//! The ear process as it really is: the program itself, started with `--ear` and what it has to know. It gets the sound through its standard
//! input, as it comes from the microphone, and tells one line of JSON for everything that it has understood.

use crate::{
    ear::KEEP,
    listener::sign,
    world::{Ear, Heard},
};
use serde_json::Value;
use std::{
    io::{self, BufRead, BufReader, Write},
    os::windows::process::CommandExt,
    path::Path,
    process::{Child, Command, Stdio},
    sync::{
        Arc, Mutex, MutexGuard, PoisonError,
        atomic::{AtomicUsize, Ordering},
        mpsc::{Sender, channel},
    },
    thread,
};
use windows::{
    Win32::{
        Foundation::{CloseHandle, HANDLE},
        System::{
            Power::{
                ES_CONTINUOUS, ES_DISPLAY_REQUIRED, ES_SYSTEM_REQUIRED, SetThreadExecutionState,
            },
            Threading::{CreateEventW, ResetEvent, SetEvent},
        },
    },
    core::HSTRING,
};

/// The argument that makes an ear of the program.
pub const EAR: &str = "--ear";
/// No window for a console.
const SILENT: u32 = 0x0800_0000;

pub struct Process {
    pub pid: u32,
    sound: Sender<Vec<u8>>,
    /// So many bytes wait for it.
    waits: Arc<AtomicUsize>,
    child: Arc<Mutex<Child>>,
}

fn own(child: &Mutex<Child>) -> MutexGuard<'_, Child> {
    child.lock().unwrap_or_else(PoisonError::into_inner)
}

/// What one line of it says.
fn read(line: &[u8]) -> Heard {
    match serde_json::from_slice::<Value>(line) {
        Ok(event) if event["event"].is_string() => Heard::Event(event),
        _ => Heard::Garbled,
    }
}

impl Process {
    /// Start one. `heard` is called in a thread of its own.
    pub fn start(
        program: &Path,
        how: &[String],
        heard: impl Fn(Heard) + Send + 'static,
    ) -> io::Result<Process> {
        let mut child = Command::new(program)
            .arg(EAR)
            .args(how)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .creation_flags(SILENT)
            .spawn()?;
        let (Some(mut input), Some(output)) = (child.stdin.take(), child.stdout.take()) else {
            return Err(io::Error::other("a process without a line"));
        };
        let pid = child.id();
        let (child, waits) = (Arc::new(Mutex::new(child)), Arc::new(AtomicUsize::new(0)));
        let (sound, comes) = channel::<Vec<u8>>();
        let left = waits.clone();
        // An ear that does not read would hold up the desk, and with it everything that the user can still do
        thread::Builder::new().name("sound".into()).spawn(move || {
            for some in comes {
                if input.write_all(&some).and_then(|()| input.flush()).is_err() {
                    break;
                }
                left.fetch_sub(some.len(), Ordering::SeqCst);
            }
        })?;
        let lives = child.clone();
        thread::Builder::new().name("words".into()).spawn(move || {
            let mut output = BufReader::new(output);
            let mut line = vec![];
            while output
                .read_until(b'\n', &mut line)
                .is_ok_and(|many| many > 0)
            {
                heard(read(&line));
                line.clear();
            }
            // One that says nothing any more is of no use
            {
                let mut child = own(&lives);
                _ = child.kill();
                _ = child.wait();
            }
            heard(Heard::Ended);
        })?;
        Ok(Process {
            pid,
            sound,
            waits,
            child,
        })
    }
}

impl Ear for Process {
    fn hear(&self, sound: &[u8]) -> bool {
        if self.waits.load(Ordering::SeqCst) > KEEP {
            return false; // it hangs
        }
        self.waits.fetch_add(sound.len(), Ordering::SeqCst);
        self.sound.send(sound.to_vec()).is_ok()
    }

    fn kill(&self) {
        _ = own(&self.child).kill();
    }
}

impl Drop for Process {
    fn drop(&mut self) {
        self.kill();
    }
}

/// Signs that the ear process sees without a line, and at once.
pub struct Signs {
    letters: HANDLE,
    here: HANDLE,
    own: HANDLE,
}

impl Signs {
    pub fn new() -> windows::core::Result<Signs> {
        // SAFETY: plain calls. The handles are closed in `drop`.
        let make = |what: &str, stays: bool| unsafe {
            CreateEventW(None, stays, false, &HSTRING::from(sign(what)))
        };
        Ok(Signs {
            letters: make("letters", true)?,
            here: make("here", true)?,
            own: make("own", false)?, // up until the ear has seen it once
        })
    }

    pub fn show(&self, letters: bool, here: bool) {
        for (up, sign) in [(letters, self.letters), (here, self.here)] {
            // SAFETY: the handles are open as long as this lives.
            unsafe { _ = if up { SetEvent(sign) } else { ResetEvent(sign) } };
        }
    }

    pub fn owned(&self) {
        // SAFETY: the handle is open as long as this lives.
        unsafe { _ = SetEvent(self.own) };
    }
}

impl Drop for Signs {
    fn drop(&mut self) {
        for one in [self.letters, self.here, self.own] {
            // SAFETY: nobody uses them any more.
            unsafe { _ = CloseHandle(one) };
        }
    }
}

/// Asleep, the PC could not hear the user, who could not wake it either. It ends with this thread.
pub fn stay_awake(on: bool) {
    let more = if on {
        ES_SYSTEM_REQUIRED | ES_DISPLAY_REQUIRED
    } else {
        Default::default()
    };
    // SAFETY: a plain call.
    unsafe { SetThreadExecutionState(ES_CONTINUOUS | more) };
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn a_line_that_nobody_can_read_is_garbled() {
        for line in ["nonsense\n", "[]\n", "{}\n", "{\"event\": 3}\n", "\n"] {
            assert_eq!(read(line.as_bytes()), Heard::Garbled, "{line}");
        }
        assert_eq!(read(b"\xff\xfe{\n"), Heard::Garbled);
        let event = json!({"event": "final", "text": "Open Paint."});
        assert_eq!(read(event.to_string().as_bytes()), Heard::Event(event));
    }
}
