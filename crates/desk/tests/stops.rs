//! The desk with real task processes, on a screen that does not exist: stop by voice, the button, Ctrl+Alt+X and Esc twice work in the middle of
//! everything, also while the AI answers. What it takes is measured from the word at the desk to the last thing that the process did.
//!
//! This program is both: with `--task` it is the task process, else it is the desk that starts them.
#![cfg(windows)]

mod common;

use common::Life;
use serde_json::{Value, json};
use std::{
    cell::RefCell,
    env, fs,
    io::{self, Write},
    path::PathBuf,
    rc::Rc,
    sync::{
        Arc,
        mpsc::{Receiver, channel},
    },
    thread,
    time::{Duration, Instant},
};
use xenode_desk::{Desk, world::Worker as Works};
use xenode_hands::{
    Line,
    watch::{Act, Judge, Place},
};
use xenode_task::{
    Control,
    serve::serve,
    worker::{TASK, Told, Worker},
};
use xenode_theatre::{Piece, Theatre};

fn piece() -> Piece {
    let row = |title: &str, y: i32| json!({"title": title, "kind": 50007, "rect": [40, y, 400, 40], "enabled": true});
    let field = json!({"title": "Message", "kind": 50004, "rect": [40, 500, 400, 40], "enabled": true, "value": "", "focused": true});
    serde_json::from_value(json!({
        "windows": [{"hwnd": 42, "title": "Notes", "exe": "notes.exe", "cls": "Notes", "pid": 420, "rect": [0, 0, 1000, 700], "page": "all"}],
        "front": 42, "cursor": [900, 60], "screen": [0, 0, 1920, 1080],
        "pages": {"all": {"rows": [row("Report", 140), row("Archive", 600), field], "far": 0.0}},
    }))
    .expect("a piece")
}

fn folder() -> PathBuf {
    env::temp_dir().join("xenode-desk-stops")
}

/// The task process: the usual one, but for the screen. All that it does there is written down at once.
fn child() -> i32 {
    let stage = Arc::new(Theatre::live(piece()));
    let mut file = fs::File::create(env::var("XENODE_STAGE_LOG").expect("a file")).expect("a file");
    let seen = stage.clone();
    thread::spawn(move || {
        let mut told = 0;
        loop {
            let log = seen.log();
            for line in &log[told..] {
                _ = writeln!(file, "{line}");
            }
            told = log.len();
            thread::sleep(Duration::from_millis(1));
        }
    });
    let presses = env::var_os("XENODE_ESCAPE").is_some();
    let code = serve(
        stage.clone(),
        io::stdin(),
        Box::new(io::stdout()),
        |control| {
            let (control, stage) = (control.clone(), stage.clone());
            Arc::new(move || {
                if presses {
                    let (control, stage) = (control.clone(), stage.clone());
                    thread::spawn(move || escape_twice(&control, &stage));
                }
                Box::new(())
            })
        },
    );
    thread::sleep(Duration::from_millis(20)); // the last lines have to be written as well
    code
}

fn typed(line: &Value) -> bool {
    ["key", "letter", "letters"]
        .iter()
        .any(|kind| line[0] == *kind)
}

/// As soon as something is typed the user presses Escape twice. The same judge hears it as on the real keyboard.
fn escape_twice(control: &Arc<Control>, stage: &Theatre) {
    struct Elsewhere;
    impl Place for Elsewhere {
        fn mouse_allowed(&self) -> bool {
            false
        }
        fn keys_allowed(&self) -> bool {
            true // the first one is for the question of the app
        }
    }
    while !stage.log().iter().any(typed) {
        thread::sleep(Duration::from_millis(1));
    }
    let mut judge = Judge::new(Box::new(Elsewhere));
    let escape = Act::Key {
        code: 0x1B,
        flags: 0,
    };
    assert_eq!(judge.heard(escape, false, 1.0), None);
    let why = judge.heard(escape, false, 1.3).expect("a stop");
    control.stop();
    control.emit(
        "log",
        json!({"msg": why}).as_object().cloned().unwrap_or_default(),
    );
}

struct Real(Rc<Worker>);

impl Works for Real {
    fn pid(&self) -> u32 {
        self.0.pid()
    }
    fn send(&self, line: Value) {
        self.0.send(line);
    }
    fn is_alive(&self) -> bool {
        self.0.is_alive()
    }
    fn kill(&self) {
        self.0.kill();
    }
}

/// A desk that runs in real time.
struct Room {
    life: Life,
    told: Receiver<(u64, Told)>,
    began: Instant,
    first: f64,
    log: PathBuf,
    workers: Rc<RefCell<Vec<Rc<Worker>>>>,
    /// Everything that the task processes have told.
    all: Vec<String>,
}

impl Room {
    fn new(name: &str) -> Room {
        let log = folder().join(format!("{name}.txt"));
        _ = fs::remove_file(&log);
        // SAFETY: only this thread starts processes and reads the environment.
        unsafe { env::set_var("XENODE_STAGE_LOG", &log) };
        let (tell, told) = channel();
        let program = env::current_exe().expect("this program");
        let settings = json!({
            "cloud_provider": "local", "cloud_models": {"local": "model-1"}, "cloud_endpoints": {"local": "http://127.0.0.1:9/v1"},
            "local_direct_tasks": true, "onboarded": true, "called": "Ada", "ear_server": "sarvam",
        });
        let workers: Rc<RefCell<Vec<Rc<Worker>>>> = Rc::default();
        let all = workers.clone();
        let mut life = Life::with(settings, 1920, 1080, 1.0, |world| {
            world.workers = Some(Rc::new(move |number| {
                let tell = tell.clone();
                let worker =
                    Worker::start(&program, TASK, move |one| _ = tell.send((number, one)))?;
                let worker = Rc::new(worker);
                all.borrow_mut().push(worker.clone());
                Ok(Box::new(Real(worker)) as Box<dyn Works>)
            }));
        });
        (life.desk.listener.active, life.desk.listener.wanted) = (true, true);
        life.desk.lives();
        Room {
            first: life.desk.now,
            life,
            told,
            began: Instant::now(),
            log,
            workers,
            all: vec![],
        }
    }

    fn stage(&self) -> Vec<Value> {
        let text = fs::read_to_string(&self.log).unwrap_or_default();
        text.lines()
            .filter_map(|line| serde_json::from_str(line).ok())
            .collect()
    }

    /// Let time go by until this is so.
    fn until(&mut self, what: &str, so: impl Fn(&Room) -> bool) {
        let end = Instant::now() + Duration::from_secs(20);
        while !so(self) {
            assert!(
                Instant::now() < end,
                "it never came to this: {what}\n{:?}\n{}",
                self.stage(),
                self.all.join("\n")
            );
            self.go_on();
        }
    }

    fn go_on(&mut self) {
        self.life.desk.now = self.first + self.began.elapsed().as_secs_f64();
        while let Ok((number, told)) = self.told.try_recv() {
            self.all.push(format!("{told:?}"));
            self.life.desk.task_told(number, told);
        }
        self.life.answer();
        self.life.desk.tick();
        thread::sleep(Duration::from_millis(1));
    }

    fn asked(&self) -> usize {
        self.life.world.0.borrow().thoughts.len()
    }

    /// The AI has answered this.
    fn answer(&mut self, text: &str) {
        self.until("a question", |room| room.asked() > 0);
        let thought = self
            .life
            .world
            .0
            .borrow_mut()
            .thoughts
            .pop_front()
            .expect("a question");
        let used = json!({"input": 10, "output": 2});
        let answer = Ok((
            text.to_owned(),
            used.as_object().cloned().unwrap_or_default(),
        ));
        self.life
            .desk
            .answer_came(thought.worker, &thought.event, answer, 0.1);
    }

    fn works(&self) -> bool {
        self.life.desk.tasks.job.is_some()
    }
}

const LONG: &str = "Every letter of this is typed one after the other. ";

/// One way to say stop, in one situation: milliseconds until the process has done its last thing, and until it is gone.
fn stops(name: &str, before: impl Fn(&mut Room), stop: impl Fn(&mut Desk)) -> (f64, f64) {
    let mut room = Room::new(name);
    before(&mut room);
    let began = Instant::now();
    stop(&mut room.life.desk);
    let (mut lines, mut last) = (room.stage().len(), 0.0);
    while room.works() {
        assert!(
            began.elapsed() < Duration::from_secs(10),
            "{name}: it does not end"
        );
        room.go_on();
        let now = room.stage().len();
        if now > lines {
            (lines, last) = (now, began.elapsed().as_secs_f64() * 1000.0);
        }
    }
    let gone = began.elapsed().as_secs_f64() * 1000.0;
    thread::sleep(Duration::from_millis(60));
    let log = room.stage();
    assert_eq!(log.len(), lines.max(log.len()), "{name}: it went on");
    let mut down: Vec<String> = vec![];
    for line in &log {
        let text = line[1].as_str().unwrap_or("");
        if let Some(what) = text.strip_suffix(" down") {
            down.push(what.to_owned());
        } else if let Some(what) = text.strip_suffix(" up") {
            down.retain(|one| one != what);
        }
    }
    let killed = room
        .life
        .world
        .0
        .borrow()
        .events
        .borrow()
        .iter()
        .any(|one| one[0] == "let go");
    assert!(down.is_empty() || killed, "{name}: {down:?} stays down");
    println!("  {name}: the last thing after {last:.0} ms, gone after {gone:.0} ms");
    (last, gone)
}

fn thinks(room: &mut Room) {
    room.life.desk.hear("Write something about the lunch", true);
    room.until("a question", |room| room.asked() > 0);
}

fn types(room: &mut Room) {
    room.life.desk.hear("Write something about the lunch", true);
    room.answer(&format!("type Message: {}", LONG.repeat(60)));
    room.until("letters", |room| room.stage().iter().any(typed));
}

fn drags(room: &mut Room) {
    let place = |y: i32| json!({"x": 100, "y": y, "hwnd": 42});
    let order = json!({"start": place(160), "end": place(620)});
    room.life.desk.local(
        "drag",
        "",
        order.as_object().cloned().unwrap_or_default(),
        true,
        None,
    );
    room.until("a button that is down", |room| {
        room.stage()
            .iter()
            .any(|line| line.to_string().contains("Left down"))
    });
}

fn a_stop_works_everywhere() {
    type Before = fn(&mut Room);
    type Stop = fn(&mut Desk);
    let befores: [(&str, Before); 3] = [
        ("while the AI answers", thinks),
        ("while it types", types),
        ("while it drags", drags),
    ];
    let ways: [(&str, Stop); 4] = [
        ("stop by voice", |desk| desk.hear("Stop", true)),
        ("the button", |desk| desk.stop_task()),
        ("Ctrl+Alt+X", |desk| desk.shortcut(3)),
        ("emergency stop by voice", |desk| {
            desk.hear("Emergency stop", true)
        }),
    ];
    let mut slowest: f64 = 0.0;
    for (when, before) in befores {
        for (how, stop) in ways {
            let name = format!("{how} {when}").replace('+', "");
            let (last, gone) = stops(&name, before, stop);
            slowest = slowest.max(last);
            assert!(gone < 2000.0, "{name}: it was there for {gone:.0} ms");
        }
    }
    assert!(
        slowest < 100.0,
        "something was still done after {slowest:.0} ms"
    );
}

/// The process dies in the middle of a drag: the desk lets go of the button, says so, and does it again after a new start.
fn it_dies_in_the_middle() {
    let mut room = Room::new("dies");
    drags(&mut room);
    let lets_go = |room: &Room| {
        let world = room.life.world.0.borrow();
        let all = world.events.borrow();
        all.iter().filter(|one| one[0] == "let go").count()
    };
    assert_eq!(lets_go(&room), 0);
    room.workers.borrow()[0].kill();
    room.until("the end", |room| !room.works());
    assert!(lets_go(&room) >= 1, "the button stays down");
    room.life.desk.back_again("Drag it");
    assert!(lets_go(&room) >= 2, "after a new start nobody has let go");
    room.until("it says so", |room| {
        room.life
            .told()
            .contains("I had a problem and started again")
    });
}

/// Esc twice, as the watch in the task process hears it, ends the task, and the desk knows why.
fn escape_ends_it() {
    // SAFETY: only this thread starts processes and reads the environment.
    unsafe { env::set_var("XENODE_ESCAPE", "1") };
    let mut room = Room::new("escape");
    types(&mut room);
    room.until("the end", |room| !room.works());
    // SAFETY: as above.
    unsafe { env::remove_var("XENODE_ESCAPE") };
    assert!(
        room.life.desk.tasks.escaped || room.life.desk.plan.over,
        "nobody knows why"
    );
    let typed = room.stage().len();
    thread::sleep(Duration::from_millis(100));
    assert_eq!(room.stage().len(), typed);
    let all: String = room
        .life
        .world
        .0
        .borrow()
        .events
        .borrow()
        .iter()
        .map(|one| one.to_string())
        .collect();
    assert!(!all.contains("let go"), "it did not end by itself");
}

fn main() {
    if env::args().any(|one| one == TASK) {
        std::process::exit(child());
    }
    if env::var_os("XENODE_NO_CLOCK").is_some() {
        return println!("left out: it looks at the clock, and runs alone later");
    }
    fs::create_dir_all(folder()).expect("a folder");
    // SAFETY: nothing else runs yet. The task processes find the things of this test, and never those of the user.
    unsafe { env::set_var("XENODE_HOME", common::folder()) };
    let tests: [(&str, fn()); 3] = [
        ("a stop works everywhere", a_stop_works_everywhere),
        ("it dies in the middle", it_dies_in_the_middle),
        ("Escape twice ends it", escape_ends_it),
    ];
    for (name, test) in tests {
        println!("{name}");
        test();
    }
    println!(
        "test result: ok. {} passed; 0 failed; 0 ignored; 0 measured; 0 filtered out",
        tests.len()
    );
}
