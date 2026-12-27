//! The process as it runs: the sound of the microphone comes in, a tenth of a second at a time, and what is heard goes out as lines of JSON.

use crate::{
    away::{self, Far},
    ear::{Ear, Flag, Heard, Job, Names, Ways},
    here::{Near, Tools},
    line::Line,
    names::on_screen,
    pc,
    phrase::{BEAT, FRAME, brisk, frames_of},
    sarvam::{self, Sarvam, Whose},
    server::{self, Server},
};
use serde_json::{Map, Value, json};
use std::{
    io::{self, Read, Write},
    path::PathBuf,
    sync::{Arc, Condvar, Mutex, PoisonError, mpsc},
    thread,
    time::{Duration, Instant},
};
use windows::{
    Win32::{
        Foundation::{HANDLE, WAIT_OBJECT_0},
        System::Threading::{OpenEventW, SYNCHRONIZATION_SYNCHRONIZE, WaitForSingleObject},
    },
    core::HSTRING,
};
use xenode_cloud::{keys, office};
use xenode_hands::{Body, fault, real::Real, world::World};
use xenode_mind::{called::Called, tongues};
use xenode_py::{Str, json::plain, number::round_to};
use xenode_sound::indic::own_words;

/// How the program is started for this.
pub const EAR: &str = "--ear";

/// What the desk has said at the start. A sign without a value, such as `--auto`, may stand anywhere.
struct Options(Vec<String>);

impl Options {
    fn has(&self, name: &str) -> bool {
        self.0.iter().any(|one| one == name)
    }

    fn get(&self, name: &str) -> &str {
        let at = self.0.iter().rposition(|one| one == name);
        at.and_then(|at| self.0.get(at + 1))
            .map_or("", String::as_str)
    }
}

/// What this PC has to know before it can listen by itself.
#[derive(Clone)]
pub struct Told {
    /// The code of the language that is spoken, such as "ta".
    pub language: String,
    pub called: Called,
    /// The file with the user's own words.
    pub words: PathBuf,
    /// Something secret is asked for right now.
    pub asked: Flag,
    /// What this PC can open, by small names.
    pub apps: Arc<dyn Fn() -> Vec<String> + Send + Sync>,
}

/// Everything around the process. The tests have an invented one.
pub struct Outside {
    pub world: Arc<dyn World>,
    pub tools: fn(Told) -> Arc<dyn Tools>,
    /// Where Sarvam is.
    pub sarvam: String,
    pub sarvam_times: sarvam::Times,
    pub server_times: server::Times,
    /// Seconds that a phrase waits for a connection that has just broken off.
    pub back: f64,
    /// Seconds between two signs of life while the model loads.
    pub beat: f64,
}

impl Outside {
    /// The real one.
    pub fn new() -> Outside {
        Outside {
            world: Arc::new(Real::new()),
            tools: pc::tools,
            sarvam: sarvam::WAY.to_owned(),
            sarvam_times: sarvam::Times::default(),
            server_times: server::Times::default(),
            back: away::BACK,
            beat: BEAT,
        }
    }
}

impl Default for Outside {
    fn default() -> Outside {
        Outside::new()
    }
}

/// A sign that the desk gives without a word: while it is up, somebody is asked for a password or a code, for example.
pub fn flag(name: &str) -> Flag {
    if name.is_empty() {
        return Arc::new(|| false);
    }
    // SAFETY: the name lives until the call is over. The handle stays open as long as this process lives.
    let event = unsafe { OpenEventW(SYNCHRONIZATION_SYNCHRONIZE, false, &HSTRING::from(name)) };
    match event {
        // SAFETY: the handle is open, and nothing is waited for.
        Ok(event) => {
            let event = event.0 as isize;
            Arc::new(move || unsafe { WaitForSingleObject(HANDLE(event as _), 0) } == WAIT_OBJECT_0)
        }
        Err(_) => Arc::new(|| false),
    }
}

/// Where the lines go.
type Emit = Arc<dyn Fn(Value) + Send + Sync>;

fn emitter(output: Box<dyn Write + Send>) -> Emit {
    let output = Mutex::new(output);
    Arc::new(move |event: Value| {
        let mut output = output.lock().unwrap_or_else(PoisonError::into_inner);
        // When the desk is gone, the sound ends as well, and then this process
        _ = writeln!(output, "{}", plain(&event)).and_then(|()| output.flush());
    })
}

/// Says that it is still at it, as long as it lives.
struct Beating(Arc<(Mutex<bool>, Condvar)>, Option<thread::JoinHandle<()>>);

impl Beating {
    fn start(emit: &Emit, every: f64) -> Beating {
        let loaded: Arc<(Mutex<bool>, Condvar)> = Arc::default();
        let (seen, emit) = (loaded.clone(), emit.clone());
        let beats = thread::spawn(move || {
            let mut state = seen.0.lock().unwrap_or_else(PoisonError::into_inner);
            let mut next = Instant::now() + Duration::from_secs_f64(every);
            while !*state {
                let left = next.saturating_duration_since(Instant::now());
                if left.is_zero() {
                    emit(json!({"event": "loading"}));
                    next += Duration::from_secs_f64(every);
                } else {
                    let woken = seen.1.wait_timeout(state, left);
                    state = woken.unwrap_or_else(PoisonError::into_inner).0;
                }
            }
        });
        Beating(loaded, Some(beats))
    }
}

impl Drop for Beating {
    fn drop(&mut self) {
        *self.0.0.lock().unwrap_or_else(PoisonError::into_inner) = true;
        self.0.1.notify_all();
        _ = self.1.take().map(thread::JoinHandle::join);
    }
}

fn error(text: &str) -> Value {
    json!({"event": "error", "why": "local", "text": text.head(200)})
}

/// The open line to whoever writes down speech, when the desk names one and this PC has a key for it. None: this PC listens by itself.
fn distant(
    options: &Options,
    spoken: &str,
    outside: &Outside,
    here: bool,
) -> io::Result<Option<Arc<dyn Line>>> {
    let server = options.get("--server");
    // In a trial of the program nobody is asked
    if server.is_empty() || std::env::var_os("XENODE_HARMLESS").is_some() {
        return Ok(None);
    }
    let (paid, plan) = (server == sarvam::NAME, server == office::NAME);
    let key = if plan {
        office::key()
    } else {
        let place = if paid {
            keys::key(sarvam::NAME, sarvam::BASE)
        } else {
            keys::key("ear", server)
        };
        place.ok().flatten().unwrap_or_default()
    };
    if key.is_empty() || key == "none" {
        if here {
            return Ok(None);
        }
        return Err(io::Error::other(if plan {
            "This PC is not connected to your account. Somebody can do that in the settings, on the page Plan."
        } else if paid {
            "This PC has no key for Sarvam."
        } else {
            "This PC has no key for the speech server."
        }));
    }
    if !(paid || plan) {
        // The shorter way to it, found the last time
        let kept = xenode_home::file("ear.json");
        let known = xenode_home::text(&kept)
            .ok()
            .and_then(|text| serde_json::from_str::<Value>(&text).ok());
        let address = known.and_then(|all| Some(all[server].as_str()?.to_owned()));
        let name = server.to_owned();
        return Ok(Some(Arc::new(Server::new(server::Setup {
            server: server.to_owned(),
            key,
            address: address.unwrap_or_default(),
            keep: Box::new(move |address| {
                let all = Map::from_iter([(name.clone(), address.into())]);
                // Without it the longer way is taken the next time
                _ = xenode_home::write(&kept, plain(&all.into()).as_bytes());
            }),
            times: outside.server_times,
        }))));
    }
    let words = PathBuf::from(options.get("--words"));
    Ok(Some(Arc::new(Sarvam::new(sarvam::Setup {
        whose: if plan { Whose::Plan } else { Whose::Own },
        key,
        code: if options.has("--auto") {
            "auto"
        } else {
            spoken
        }
        .to_owned(),
        // Only the user's own words are hints. Never a name of the app: the service then hears it in every short command that is not clear. With
        // music under it “pause it” became the name of the app. It knows that name without a hint: 28 of 28 calls
        hints: Box::new(move || own_words(&words).into_iter().rev().collect()),
        way: if plan {
            format!("{}/speech?", office::gate().replacen("http", "ws", 1))
        } else {
            outside.sarvam.clone()
        },
        times: outside.sarvam_times,
    }))))
}

type Reads = Box<dyn FnMut(&Job) -> io::Result<Heard> + Send>;

/// Everything loaded: who finds the phrases, and who writes them down.
struct Ready {
    ear: Arc<Ear>,
    read: Reads,
    line: Option<Arc<dyn Line>>,
}

fn load(own: u32, options: &Options, outside: &Outside, emit: &Emit) -> io::Result<Ready> {
    // Each language works together with English
    let spoken = tongues::code(match options.get("--language") {
        "" => "en",
        language => language,
    });
    let called = Called::new(options.get("--called"));
    let (apps, asked) = (outside.world.clone(), flag(options.get("--asked")));
    let told = Told {
        language: spoken.to_owned(),
        called: called.clone(),
        words: options.get("--words").into(),
        asked: asked.clone(),
        apps: Arc::new(move || {
            apps.apps(false)
                .start
                .iter()
                .map(|one| one.0.clone())
                .collect()
        }),
    };
    let here = flag(options.get("--here"));
    let tools = (outside.tools)(told.clone());
    let line = distant(options, spoken, outside, tools.there())?;
    let mut far = None;
    let read: Reads = if let Some(line) = &line {
        let (tell, apps) = (emit.clone(), told.apps.clone());
        let (mut reads, sends) = Far::new(away::Setup {
            line: line.clone(),
            near: Near::new(tools.clone()),
            language: told.language.clone(),
            words: told.words.clone(),
            apps: Box::new(move || apps()),
            here: here.clone(),
            asked: asked.clone(),
            tell: Box::new(move |text| tell(json!({"event": "notice", "text": text}))),
            back: outside.back,
        });
        far = Some(Box::new(sends) as _);
        Box::new(move |job| reads.read(job))
    } else {
        let mut model = tools.model(options.has("--processor"))?;
        Box::new(move |job| Ok(model.read(job.sound, job.names)?.into()))
    };
    let detector = tools.detector()?;
    // What that needs is loaded now, and not while somebody speaks
    _ = brisk("scroll down", &outside.world.apps(false));
    let body = Body {
        world: outside.world.clone(),
        line: Arc::new(crate::names::Nobody),
        own,
    };
    // It is spelled like that, however it was heard
    let mine: Vec<String> = Some(called.name().to_owned())
        .into_iter()
        .filter(|name| !name.is_empty())
        .collect();
    let names: Names = Arc::new(move || mine.iter().cloned().chain(on_screen(&body)).collect());
    let (world, began) = (outside.world.clone(), Instant::now());
    let ear = Ear::new(Ways {
        detector,
        notify: emit.clone(),
        names: (own != 0).then_some(names),
        pause: frames_of(options.get("--pause")),
        secret: if line.is_some() {
            Arc::new(move || here() && asked())
        } else {
            Arc::new(|| false) // it stays here in any case
        },
        owned: if line.is_some() {
            flag(options.get("--own"))
        } else {
            Arc::new(|| false)
        },
        far,
        called,
        apps: Arc::new(move || world.apps(false)),
        clock: Arc::new(move || began.elapsed().as_secs_f64() + 1.0),
    });
    Ok(Ready { ear, read, line })
}

/// Listen until the sound ends. Gives how the process ends. `args`: the process of the desk, and what it has said.
pub fn serve(
    args: &[String],
    outside: &Outside,
    mut input: impl Read,
    output: Box<dyn Write + Send>,
) -> i32 {
    let own = args.first().and_then(|one| one.parse().ok()).unwrap_or(0);
    let options = Options(args.to_vec());
    let emit = emitter(output);
    let ready = {
        let _beating = Beating::start(&emit, outside.beat);
        load(own, &options, outside, &emit)
    };
    let Ready {
        ear,
        mut read,
        line,
    } = match ready {
        Ok(ready) => ready,
        Err(why) => {
            emit(error(&why.to_string()));
            return 0;
        }
    };
    let (failed, fails) = mpsc::channel::<()>();
    let (works, tells, pays) = (ear.clone(), emit.clone(), line.clone());
    let worker = thread::spawn(move || {
        let mut write = |job: &Job| {
            let heard = read(job)?;
            let seconds = pays
                .as_ref()
                .filter(|_| job.rank < 2)
                .map_or(0.0, |line| line.spent());
            if seconds > 0.0 {
                tells(json!({"event": "usage", "meters": {"speech": round_to(seconds, 2)}}));
            }
            Ok(heard)
        };
        let why = match fault::caught(|| works.work(&mut write)) {
            Ok(Ok(())) => return, // the sound is over
            Ok(Err(why)) => why.to_string(),
            // Whatever it is: listening on without understanding a word is worse
            Err(place) => format!("The ear stopped working ({place})."),
        };
        tells(error(&why));
        _ = failed.send(());
    });
    emit(json!({"event": "ready"}));
    let (mut frame, mut code) = (vec![0; FRAME], 0);
    while fails.try_recv().is_err() && input.read_exact(&mut frame).is_ok() {
        if ear.feed(&frame).is_err() {
            code = 1; // nothing tells a voice from silence any more. The desk starts another ear
            break;
        }
    }
    ear.close();
    let end = Instant::now() + Duration::from_secs(2);
    while !worker.is_finished() && Instant::now() < end {
        thread::sleep(Duration::from_millis(5));
    }
    if let Some(line) = line {
        line.close();
    }
    code
}
