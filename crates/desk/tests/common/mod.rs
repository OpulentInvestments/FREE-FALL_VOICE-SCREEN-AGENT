//! A desk in an invented world: nothing of the user is read, nothing appears on the screen, and nobody is asked anything.
#![allow(dead_code)]

use serde_json::{Map, Value, json};
use std::{
    cell::RefCell,
    collections::VecDeque,
    fs, io,
    path::PathBuf,
    rc::Rc,
    sync::{Mutex, MutexGuard, PoisonError},
};
use xenode_cloud::keys;
use xenode_desk::{
    Desk,
    store::Settings,
    world::{Ask, Home, Office, Refused, Wishes, Work, World},
};
use xenode_float::memory::Memory;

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
    pub clipboard: String,
    pub file: Option<PathBuf>,
    /// What was said aloud, whether it still is, and how it sounds.
    pub spoken: Vec<String>,
    pub speaks: bool,
    pub sound: (i32, i32),
    pub trays: Vec<(String, String)>,
    pub shortcuts: Vec<(usize, u32)>,
    pub asked: Vec<(String, String, Ask)>,
    /// What providers and the office answer, one after the other. Nothing left: they never do.
    pub answers: VecDeque<Result<Value, String>>,
    pub offices: Vec<Office>,
    pub told: VecDeque<Result<Value, Refused>>,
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
            clipboard: String::new(),
            file: None,
            spoken: Vec::new(),
            speaks: false,
            sound: (0, 0),
            trays: Vec::new(),
            shortcuts: Vec::new(),
            asked: Vec::new(),
            answers: VecDeque::new(),
            offices: Vec::new(),
            told: VecDeque::new(),
        })))
    }
}

impl World for Invented {
    fn aside(&mut self, work: Work) {
        self.0.borrow_mut().works.push_back(work);
    }

    fn wishes(&self) -> Wishes {
        self.0.borrow().wishes
    }

    fn day(&self) -> String {
        "2026-12-27".into()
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

    fn copy(&mut self, text: &str) {
        self.0.borrow_mut().clipboard = text.to_owned();
    }

    fn paste(&self) -> String {
        self.0.borrow().clipboard.clone()
    }

    fn speak(&mut self, text: &str) -> bool {
        self.0.borrow_mut().spoken.push(text.to_owned());
        true
    }

    fn speaks(&self) -> bool {
        self.0.borrow().speaks
    }

    fn hush(&mut self) {
        self.0.borrow_mut().speaks = false;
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

    fn choose_file(&mut self, _: &str) -> Option<PathBuf> {
        self.0.borrow().file.clone()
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
    folder: PathBuf,
    _alone: MutexGuard<'static, ()>,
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
        let folder = std::env::temp_dir().join(format!("xenode-desk-{}", std::process::id()));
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
            100.0,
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
            self.answer();
            let next = self.desk.tick();
            let waits = self.world.0.borrow().works.is_empty();
            if waits && next >= end {
                break;
            }
            self.desk.now = next.clamp(self.desk.now, end);
            if waits && self.desk.now >= end {
                self.desk.tick();
                break;
            }
        }
        self.desk.now = end;
    }

    /// Everything that runs beside the desk comes to its end.
    pub fn answer(&mut self) {
        loop {
            let work = self.world.0.borrow_mut().works.pop_front();
            let Some(work) = work else { return };
            work()(&mut self.desk);
        }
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
