//! A desk in an invented world: nothing of the user is read, nothing appears on the screen, and nobody is asked anything.
#![allow(dead_code)]

use serde_json::{Map, Value, json};
use std::{
    cell::Cell,
    cell::RefCell,
    collections::VecDeque,
    fs, io,
    path::{Path, PathBuf},
    rc::Rc,
    sync::{Arc, Mutex, MutexGuard, PoisonError},
};
use xenode_cloud::keys;
use xenode_desk::{
    Desk,
    store::Settings,
    system::System,
    world::{
        Ask, Ear, Found, Heard, Home, Microphone, Office, Refused, Thought, Wishes, Work, Worker,
        World,
    },
};
use xenode_float::memory::Memory;
use xenode_hands::world::World as Screen;
use xenode_mind::{veil::Veil, window::Window};
use xenode_secrets::Look;
use xenode_theatre::{Piece, Theatre};
use xenode_thinker::Set;
use xenode_update::{Newest, No};

/// What a test can see and set of the world outside.
pub struct Outside {
    pub works: VecDeque<Work>,
    pub wishes: Wishes,
    pub starts: bool,
    /// Windows lets the app start with it, and lets it have a shortcut.
    pub lets: bool,
    pub model: bool,
    pub reads: bool,
    pub homes: Vec<Home>,
    pub opened: Vec<String>,
    pub file: Option<PathBuf>,
    /// What was said aloud, whether it still is, and how it sounds.
    pub spoken: Vec<String>,
    pub speaks: bool,
    /// There is no loudspeaker, and no task process can be started without a crash inside.
    pub mute: bool,
    pub breaks: bool,
    pub sound: (i32, i32),
    pub trays: Vec<(String, String)>,
    pub shortcuts: Vec<(usize, u32)>,
    pub asked: Vec<(String, String, Ask)>,
    /// What providers and the office answer, one after the other. Nothing left: they never do.
    pub answers: VecDeque<Result<Value, String>>,
    pub offices: Vec<Office>,
    pub told: VecDeque<Result<Value, Refused>>,
    /// The screen of the user.
    pub screen: Arc<Theatre>,
    /// What task processes were told, what was let go of, and what the log says, one after the other.
    pub events: Events,
    /// Questions of task processes that wait for an answer.
    pub thoughts: VecDeque<Thought>,
    pub set: Option<(Set, Veil)>,
    /// An answer in words is still to come, and this gives it.
    pub held: Option<Work>,
    pub answer: Arc<Mutex<Option<Result<Value, String>>>>,
    holds: bool,
    /// Starts real task processes, on an invented screen.
    pub workers: Option<Workers>,
    /// Task processes and whoever thinks are the real ones. Everything else stays invented.
    pub real: Option<System>,
    /// What is found when it looks for new versions, one after the other. None: nobody has set where they are.
    pub versions: Option<VecDeque<Found>>,
    pub brought: Result<PathBuf, No>,
    pub installs: Result<(), No>,
    pub installed: Vec<String>,
    pub day: String,
    pub mic: Rc<RefCell<Mic>>,
    /// What the ear process gets is noted among the events.
    pub hears: bool,
    /// The number of the last ear process, whether it lives, and what it was told when it began.
    pub ear: u64,
    pub ear_lives: Rc<Cell<bool>>,
    pub how: Vec<String>,
    /// No ear process can be started.
    pub deaf: bool,
    /// Letters count now, and nothing may leave this PC.
    pub signs: (bool, bool),
    pub awake: bool,
    pub prompted: bool,
    /// What the page in front wants from somebody who signs in, and what stands there as the name of a new account.
    pub look: Option<Look>,
    pub typed: Option<String>,
    pub documents: PathBuf,
    /// The passphrase of the logins, for the test itself.
    pub phrase: String,
    /// Chance that is the same each time.
    pub seed: u64,
    /// So many bytes of sound were given to ear processes, and whether they take no more.
    pub sent: Rc<Cell<usize>>,
    pub full: Rc<Cell<bool>>,
}

/// An invented microphone. Nothing of the user's is ever opened.
#[derive(Default)]
pub struct Mic {
    /// There is none, or it stops working.
    pub broken: bool,
    /// How far the samples swing. None: it gives nothing at all.
    pub level: Option<i16>,
    /// Seconds without any sound at all.
    pub silent: f64,
    pub cleaning: bool,
    pub clean: bool,
    pub open: bool,
}

struct Plug(Rc<RefCell<Mic>>);

impl Microphone for Plug {
    fn read(&mut self) -> io::Result<Vec<u8>> {
        let mic = self.0.borrow();
        if mic.broken {
            return Err(io::Error::other("no microphone"));
        }
        let level = mic.level.map(|level| level.to_le_bytes().repeat(1600));
        Ok(level.unwrap_or_default())
    }

    fn clean(&mut self, on: bool) {
        self.0.borrow_mut().clean = on;
    }

    fn cleaning(&self) -> bool {
        self.0.borrow().cleaning
    }

    fn silent(&self) -> f64 {
        self.0.borrow().silent
    }
}

impl Drop for Plug {
    fn drop(&mut self) {
        self.0.borrow_mut().open = false;
    }
}

/// An ear process that only writes down how it is treated.
struct Listens {
    events: Events,
    noted: bool,
    lives: Rc<Cell<bool>>,
    sent: Rc<Cell<usize>>,
    full: Rc<Cell<bool>>,
}

impl Ear for Listens {
    fn hear(&self, sound: &[u8]) -> bool {
        if self.full.get() {
            return false;
        }
        self.sent.set(self.sent.get() + sound.len());
        true
    }

    fn kill(&self) {
        if self.lives.replace(false) && self.noted {
            self.events.borrow_mut().push(json!(["ear ends"]));
        }
    }
}

pub type Workers = Rc<dyn Fn(u64) -> io::Result<Box<dyn Worker>>>;

pub type Events = Rc<RefCell<Vec<Value>>>;

/// A task process that only writes down what it is told.
struct Pretend {
    number: u64,
    events: Events,
    alive: Cell<bool>,
}

impl Worker for Pretend {
    fn pid(&self) -> u32 {
        self.number as u32
    }

    fn send(&self, mut line: Value) {
        let told = if line["task"].is_object() {
            let order = line["task"].clone();
            let mut told = json!({"text": order["text"]});
            if order["step"].is_object() {
                told["step"] = order["step"].clone();
            } else if order["sees"] == true {
                told["sees"] = true.into();
                let mut memo = order["memo"].clone();
                for name in ["ink", "home"] {
                    memo.as_object_mut().expect("a memo").shift_remove(name);
                }
                told["memo"] = memo;
            }
            for name in ["asks_first", "picture_always", "flight"] {
                assert!(order[name].is_boolean(), "{name}");
            }
            json!(["task", told])
        } else if line["cmd"].is_string() {
            json!(["send", line])
        } else {
            let all = line.as_object_mut().expect("a line");
            all.shift_remove("own");
            if all.contains_key("prepare") {
                all.insert("prepare".into(), 0.into());
            }
            json!(["spare", line])
        };
        self.events.borrow_mut().push(told);
    }

    fn is_alive(&self) -> bool {
        self.alive.get()
    }

    fn kill(&self) {
        self.alive.set(false);
        self.events.borrow_mut().push(json!(["kill"]));
    }
}

/// A screen with one window, in which somebody works.
pub fn screen(more: Value) -> Arc<Theatre> {
    let mut piece = json!({
        "windows": [{"hwnd": 42, "title": "Notes", "exe": "notes.exe", "cls": "Notes", "pid": 420, "rect": [0, 0, 1000, 700], "page": "all"}],
        "front": 42, "cursor": [500, 300], "screen": [0, 0, 1920, 1080], "volume": 40, "pages": {"all": {"rows": []}},
    });
    for (name, value) in more.as_object().into_iter().flatten() {
        piece[name] = value.clone();
    }
    let piece: Piece = serde_json::from_value(piece).expect("a piece");
    Arc::new(Theatre::new(piece))
}

#[derive(Clone)]
pub struct Invented(pub Rc<RefCell<Outside>>);

impl Default for Invented {
    fn default() -> Invented {
        Invented(Rc::new(RefCell::new(Outside {
            works: VecDeque::new(),
            wishes: Wishes {
                dark: true,
                reduce: true,
            },
            starts: false,
            lets: true,
            model: false,
            reads: true,
            homes: Vec::new(),
            opened: Vec::new(),
            file: None,
            spoken: Vec::new(),
            speaks: false,
            mute: false,
            breaks: false,
            sound: (0, 0),
            trays: Vec::new(),
            shortcuts: Vec::new(),
            asked: Vec::new(),
            answers: VecDeque::new(),
            offices: Vec::new(),
            told: VecDeque::new(),
            screen: screen(json!({})),
            events: Events::default(),
            thoughts: VecDeque::new(),
            set: None,
            held: None,
            answer: Arc::default(),
            holds: false,
            workers: None,
            real: None,
            versions: None,
            brought: Ok("setup.exe".into()),
            installs: Ok(()),
            installed: Vec::new(),
            day: "2026-12-27".into(),
            mic: Rc::new(RefCell::new(Mic {
                level: Some(0),
                ..Mic::default()
            })),
            hears: false,
            ear: 0,
            ear_lives: Rc::default(),
            how: Vec::new(),
            deaf: false,
            signs: (false, false),
            awake: false,
            prompted: false,
            look: None,
            typed: None,
            documents: PathBuf::new(),
            phrase: String::new(),
            seed: 0,
            sent: Rc::default(),
            full: Rc::default(),
        })))
    }
}

impl World for Invented {
    fn aside(&mut self, work: Work) {
        let mut world = self.0.borrow_mut();
        if std::mem::take(&mut world.holds) {
            world.held = Some(work);
        } else {
            world.works.push_back(work);
        }
    }

    fn screen(&self) -> Arc<dyn Screen> {
        self.0.borrow().screen.clone()
    }

    fn worker(&mut self, number: u64) -> io::Result<Box<dyn Worker>> {
        let workers = self.0.borrow().workers.clone();
        if let Some(start) = workers {
            return start(number);
        }
        if let Some(real) = &mut self.0.borrow_mut().real {
            return real.worker(number);
        }
        assert!(!self.0.borrow().breaks, "private words");
        let events = self.0.borrow().events.clone();
        Ok(Box::new(Pretend {
            number,
            events,
            alive: Cell::new(true),
        }))
    }

    fn let_go(&mut self) {
        let events = self.0.borrow().events.clone();
        events.borrow_mut().push(json!(["let go"]));
    }

    fn think(&mut self, question: Thought) {
        let mut world = self.0.borrow_mut();
        let e = &question.event;
        let told = json!(["ask", {"use": e["use"], "text": e["text"]}]);
        world.events.borrow_mut().push(told);
        match &mut world.real {
            Some(real) => real.think(question),
            None => world.thoughts.push_back(question),
        }
    }

    fn thinks(&mut self, set: Set, veil: &Veil) {
        let mut world = self.0.borrow_mut();
        if let Some(real) = &mut world.real {
            real.thinks(set.clone(), veil);
        }
        world.set = Some((set, veil.clone()));
    }

    fn warm(&mut self, agent: bool) {
        if let Some(real) = &mut self.0.borrow_mut().real {
            real.warm(agent);
        }
        let world = self.0.borrow();
        if world.hears && !agent {
            world.events.borrow_mut().push(json!(["warm"]));
        }
    }

    fn rest(&mut self) {
        if let Some(real) = &mut self.0.borrow_mut().real {
            real.rest();
        }
    }

    fn task_over(&mut self, outcome: &Value) {
        if let Some(real) = &mut self.0.borrow_mut().real {
            real.task_over(outcome);
        }
    }

    fn whereabouts(&self) -> String {
        "Friday 25 December 2026, 10:00 where the user is (Z), in the country IN".into()
    }

    fn newest(&self) -> Option<Box<dyn FnOnce() -> Found + Send>> {
        let world = self.0.clone();
        world.borrow().versions.as_ref()?;
        let found = world.borrow().versions.as_ref()?.front().cloned();
        Some(Box::new(move || found.unwrap_or(Err(No::Away))))
    }

    fn bring(&self, _: &Newest) -> Box<dyn FnOnce() -> Result<PathBuf, No> + Send> {
        let brought = self.0.borrow().brought.clone();
        Box::new(move || brought)
    }

    fn install(&mut self, file: &Path, newest: &Newest) -> Result<(), No> {
        let mut world = self.0.borrow_mut();
        world
            .installed
            .push(format!("{} {}", file.display(), newest.version));
        world.installs
    }

    fn microphone(&mut self) -> io::Result<Box<dyn Microphone>> {
        let mic = self.0.borrow().mic.clone();
        if mic.borrow().broken {
            return Err(io::Error::other("no microphone"));
        }
        (mic.borrow_mut().open, mic.borrow_mut().clean) = (true, true);
        Ok(Box::new(Plug(mic)))
    }

    fn ear(&mut self, number: u64, how: &[String]) -> io::Result<Box<dyn Ear>> {
        let mut world = self.0.borrow_mut();
        if world.deaf {
            return Err(io::Error::other("no process"));
        }
        (world.ear, world.how) = (number, how.to_vec());
        world.ear_lives = Rc::new(Cell::new(true));
        if world.hears {
            // Without what is another one on each PC and in each process
            let mut told = how[1..].to_vec();
            for name in ["--asked", "--words", "--here", "--own"] {
                if let Some(n) = told.iter().position(|one| one == name) {
                    told[n + 1] = name[2..].into();
                }
            }
            world.events.borrow_mut().push(json!(["ear", told]));
        }
        Ok(Box::new(Listens {
            events: world.events.clone(),
            noted: world.hears,
            lives: world.ear_lives.clone(),
            sent: world.sent.clone(),
            full: world.full.clone(),
        }))
    }

    fn signs(&mut self, letters: bool, here: bool) {
        let mut world = self.0.borrow_mut();
        world.signs = (letters, here);
        if world.hears {
            let told = json!(["signs", letters, here]);
            world.events.borrow_mut().push(told);
        }
    }

    fn owned(&mut self) {
        let world = self.0.borrow();
        if world.hears {
            world.events.borrow_mut().push(json!(["owned"]));
        }
    }

    fn stay_awake(&mut self, on: bool) {
        let mut world = self.0.borrow_mut();
        world.awake = on;
        if world.hears {
            world.events.borrow_mut().push(json!(["awake", on]));
        }
    }

    fn prompted(&self) -> bool {
        self.0.borrow().prompted
    }

    fn sign_in(&self, _: &Window) -> Box<dyn FnOnce() -> Option<Look> + Send> {
        let look = self.0.borrow().look.clone();
        Box::new(move || look)
    }

    fn written_name(&self, _: &Window) -> Box<dyn FnOnce() -> Option<String> + Send> {
        let typed = self.0.borrow().typed.clone();
        Box::new(move || typed)
    }

    fn documents(&self) -> PathBuf {
        self.0.borrow().documents.clone()
    }

    fn date(&self) -> f64 {
        1_800_000_000.25
    }

    fn dice(&mut self, below: usize) -> usize {
        let mut world = self.0.borrow_mut();
        world.seed = (world.seed * 1_103_515_245 + 12_345) % (1 << 31);
        (world.seed >> 8) as usize % below
    }

    fn wishes(&self) -> Wishes {
        self.0.borrow().wishes
    }

    fn day(&self) -> String {
        self.0.borrow().day.clone()
    }

    fn starts(&self) -> io::Result<bool> {
        Ok(self.0.borrow().starts)
    }

    fn start(&mut self, on: bool) -> io::Result<()> {
        let mut world = self.0.borrow_mut();
        if !world.lets {
            return Err(io::Error::other("no"));
        }
        world.starts = on;
        Ok(())
    }

    fn open(&mut self, what: &str) {
        self.0.borrow_mut().opened.push(what.to_owned());
    }

    fn speak(&mut self, text: &str) -> bool {
        if self.0.borrow().mute {
            return false;
        }
        let mut world = self.0.borrow_mut();
        world.spoken.push(text.to_owned());
        if world.hears {
            world.speaks = true; // until a step says that it has finished
        }
        world.events.borrow_mut().push(json!(["voice", text]));
        true
    }

    fn speaks(&self) -> bool {
        self.0.borrow().speaks
    }

    fn hush(&mut self) {
        let mut world = self.0.borrow_mut();
        world.speaks = false;
        if world.hears {
            world.events.borrow_mut().push(json!(["hush"]));
        }
    }

    fn tune_voice(&mut self, rate: i32, volume: i32) {
        self.0.borrow_mut().sound = (rate, volume);
    }

    fn tray(&mut self, tip: &str, set: &str) {
        self.0
            .borrow_mut()
            .trays
            .push((tip.to_owned(), set.to_owned()));
    }

    fn shortcut(&mut self, number: usize, key: u32) -> bool {
        let mut world = self.0.borrow_mut();
        world.shortcuts.push((number, key));
        world.lets
    }

    fn choose_file(&self, _: &str) -> Box<dyn FnOnce() -> Option<PathBuf> + Send> {
        let file = self.0.borrow().file.clone();
        Box::new(move || file)
    }

    fn speech_model(&self) -> bool {
        self.0.borrow().model
    }

    fn reads(&self) -> bool {
        self.0.borrow().reads
    }

    fn servers(&self) -> Box<dyn FnOnce() -> Vec<Home> + Send> {
        let homes = self.0.borrow().homes.clone();
        Box::new(move || homes)
    }

    fn ask(
        &self,
        provider: &str,
        base: &str,
        ask: Ask,
    ) -> Box<dyn FnOnce() -> Result<Value, String> + Send> {
        let mut world = self.0.borrow_mut();
        if let Ask::Answer { model, text } = &ask {
            let told = json!(["question", {"model": model, "text": text}]);
            world.events.borrow_mut().push(told);
            world.holds = true;
            let answer = world.answer.clone();
            return Box::new(move || {
                let answer = answer.lock().expect("an answer").take();
                answer.expect("an answer")
            });
        }
        world
            .asked
            .push((provider.to_owned(), base.to_owned(), ask));
        let answer = world
            .answers
            .pop_front()
            .unwrap_or(Err("nobody answers".into()));
        Box::new(move || answer)
    }

    fn office(&self, ask: Office) -> Box<dyn FnOnce() -> Result<Value, Refused> + Send> {
        let mut world = self.0.borrow_mut();
        world.offices.push(ask);
        let answer = world
            .told
            .pop_front()
            .unwrap_or(Err(Refused::new("nobody answers", "away")));
        Box::new(move || answer)
    }
}

/// The folder and the keys are the same for the whole process. So one test goes after the other.
static ONE: Mutex<()> = Mutex::new(());

pub struct Life {
    pub desk: Desk,
    pub stage: Memory,
    pub world: Invented,
    pub folder: PathBuf,
    _alone: MutexGuard<'static, ()>,
}

/// Where the things of the invented user lie.
pub fn folder() -> PathBuf {
    std::env::temp_dir().join(format!("xenode-desk-{}", std::process::id()))
}

impl Life {
    pub fn new(s: Value) -> Life {
        Life::on(s, 1920, 1080, 1.0)
    }

    pub fn on(s: Value, wide: i32, high: i32, ratio: f64) -> Life {
        Life::with(s, wide, high, ratio, |_| {})
    }

    /// `first`: how the world is before the desk is there.
    pub fn with(
        s: Value,
        wide: i32,
        high: i32,
        ratio: f64,
        first: impl FnOnce(&mut Outside),
    ) -> Life {
        let alone = ONE.lock().unwrap_or_else(PoisonError::into_inner);
        let folder = folder();
        _ = fs::remove_dir_all(&folder);
        fs::create_dir_all(&folder).expect("a folder");
        xenode_home::live_in(&folder);
        keys::invent(&[]);
        let (stage, world) = (Memory::new(wide, high, ratio), Invented::default());
        first(&mut world.0.borrow_mut());
        let own = s.as_object().cloned().unwrap_or(Map::new());
        let mut desk = Desk::new(
            Box::new(stage.clone()),
            Box::new(world.clone()),
            Settings::new(&own),
            1000.0, // as in migration/talks.py: other sums of seconds are rounded in another way
        );
        desk.plain = true;
        Life {
            desk,
            stage,
            world,
            folder,
            _alone: alone,
        }
    }

    pub fn write(&self, name: &str, text: &str) {
        let file = self.folder.join(name);
        fs::create_dir_all(file.parent().expect("a folder")).expect("a folder");
        fs::write(file, text).expect("written");
    }

    /// Let so many seconds go by. What was asked beside the desk is answered at once.
    pub fn wait(&mut self, seconds: f64) {
        let end = self.desk.now + seconds;
        loop {
            self.queue();
            let next = self.desk.tick();
            if !self.world.0.borrow().works.is_empty() {
                continue;
            }
            if next > end + 1e-6 {
                break;
            }
            // No clock wakes anybody too early
            if next > self.desk.now {
                self.desk.now = next + 1e-7;
            }
        }
        self.desk.now = self.desk.now.max(end);
    }

    /// What was asked beside the desk comes back in its turn.
    pub fn queue(&mut self) {
        let works = std::mem::take(&mut self.world.0.borrow_mut().works);
        for work in works {
            self.desk.after(0.0, move |desk| work()(desk));
        }
    }

    /// Everything that runs beside the desk comes to its end.
    pub fn answer(&mut self) {
        loop {
            let work = self.world.0.borrow_mut().works.pop_front();
            let Some(work) = work else { return };
            work()(&mut self.desk);
        }
    }

    /// The ear process that is there tells this.
    pub fn ear(&mut self, event: Value) {
        let number = self.world.0.borrow().ear;
        self.desk.ear_told(number, Heard::Event(event));
    }

    /// Somebody says this, and the ear understands it.
    pub fn say(&mut self, text: &str) {
        self.ear(json!({"event": "hearing"}));
        self.ear(json!({"event": "quiet"}));
        self.ear(json!({"event": "final", "text": text}));
    }

    /// What the captions show.
    pub fn told(&self) -> String {
        self.desk.float.caption.text.clone()
    }
}

impl Drop for Life {
    fn drop(&mut self) {
        _ = fs::remove_dir_all(&self.folder);
    }
}

/// The settings that most of the recorded moments have.
pub fn fire() -> Value {
    json!({"called": "Ada", "cloud_provider": "fireworks", "ear_server": "sarvam", "speech": "ta"})
}
