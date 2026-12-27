//! The whole way of a request, with real processes and a real clock: it is typed into the field, goes through the plan into a task process, the
//! questions of that are answered by a stand-in for the AI on this PC, and at the end the text stands in Notepad.
//!
//! The screen is invented, on both ends. This program is both ends as well: with `--task` it is the task process, else it is the desk.
#![cfg(windows)]

mod common;
#[path = "../../thinker/tests/common/mod.rs"]
#[allow(dead_code)]
mod server;

use common::Life;
use serde_json::{Value, json};
use server::Server;
use std::{
    env, fs,
    io::Write,
    path::PathBuf,
    sync::{Arc, mpsc::Receiver},
    thread,
    time::{Duration, Instant},
};
use xenode_desk::{system::System, world::Errand};
use xenode_float::{Act, Input, Key, field::Shape, stage::Piece as Part};
use xenode_task::{serve::serve, worker::TASK};
use xenode_theatre::{Piece, Theatre};

/// The PC of the user: a browser in front, and Notepad in the Start menu, which takes half a second to open.
fn piece() -> Piece {
    if env::var_os(SIGNS_IN).is_some() {
        return sign_in();
    }
    let button = |title: &str, y: i32| json!({"title": title, "kind": 50000, "rect": [40, y, 200, 40], "enabled": true});
    let note = json!({
        "hwnd": 21, "title": "Untitled - Notepad", "exe": "notepad.exe", "cls": "Notepad", "pid": 210, "rect": [80, 60, 900, 660], "page": "paper",
    });
    serde_json::from_value(json!({
        "windows": [{
            "hwnd": 11, "exe": "msedge.exe", "cls": "Chrome_WidgetWin_1", "pid": 110, "rect": [0, 0, 1000, 700],
            "tabs": [{"title": "Planner", "url": "https://planner.example/", "page": "home", "active": true}],
        }],
        "front": 11, "cursor": [640, 400], "screen": [0, 0, 1280, 800], "volume": 40,
        "pages": {
            "home": {"rows": [button("New event", 140), button("Today", 200)]},
            "paper": {"rows": [{"title": "Text editor", "kind": 50030, "rect": [90, 120, 780, 500], "enabled": true, "value": "", "focused": true}]},
        },
        "rules": [{"when": "open notepad.exe", "do": [{"later": [0.5, [{"add": note}]]}]}],
        "apps": [["notepad", "notepad.exe"], ["paint", "mspaint.exe"]],
    }))
    .expect("a piece")
}

/// Set for the task processes, when the user signs in.
const SIGNS_IN: &str = "XENODE_WHOLE_SIGNS_IN";
const SITE: &str = "https://shop.example";
const PASSWORD: &str = "s3cret-Marker";

/// A page to sign in. The one behind it shows the password to everybody.
fn sign_in() -> Piece {
    let row = |title: &str, kind: i32, y: i32| json!({"title": title, "kind": kind, "rect": [40, y, 300, 40], "enabled": true, "value": ""});
    let mut hidden = row("Password", 50004, 200);
    hidden["sealed"] = true.into();
    let shows = json!({"title": "Your password", "kind": 50004, "rect": [40, 200, 300, 40], "enabled": true, "value": PASSWORD});
    let told = format!("Welcome. You signed in with {PASSWORD}");
    serde_json::from_value(json!({
        "windows": [{
            "hwnd": 11, "exe": "msedge.exe", "cls": "Chrome_WidgetWin_1", "pid": 110, "rect": [0, 0, 1000, 700],
            "tabs": [{"title": "Sign in", "url": format!("{SITE}/login"), "page": "form", "active": true}],
        }],
        "front": 11, "cursor": [640, 400], "screen": [0, 0, 1280, 800], "volume": 40,
        "pages": {
            "form": {"rows": [row("Email", 50004, 140), hidden, row("Sign in", 50000, 260)]},
            "in": {"rows": [row(&told, 50020, 140), shows, row("Log out", 50000, 260)]},
        },
        "rules": [{"when": "click Sign in", "do": [{"page": [11, "in"]}]}, {"when": "press enter", "do": [{"page": [11, "in"]}]}],
        "apps": [],
    }))
    .expect("a piece")
}

fn folder() -> PathBuf {
    env::temp_dir().join("xenode-whole")
}

/// The task process: the usual one, but for the screen. At the end it writes down how that looks.
fn child() -> i32 {
    let stage = Arc::new(Theatre::live(piece()));
    let file = folder().join(format!("{}.json", std::process::id()));
    let (seen, log) = (stage.clone(), file.with_extension("txt"));
    let mut log = fs::File::create(log).expect("a file");
    thread::spawn(move || {
        let mut told = 0;
        loop {
            let all = seen.log();
            for line in &all[told..] {
                _ = writeln!(log, "{line}");
            }
            told = all.len();
            thread::sleep(Duration::from_millis(2));
        }
    });
    let code = serve(
        stage.clone(),
        std::io::stdin(),
        Box::new(std::io::stdout()),
        |_| Arc::new(|| Box::new(())),
    );
    let stage = stage.stage();
    let windows: Vec<Value> = stage
        .wins
        .iter()
        .map(|win| {
            let texts: Vec<&str> = win
                .page
                .rows
                .iter()
                .filter_map(|row| row.value.as_deref())
                .collect();
            json!({"title": win.told.title, "exe": win.told.exe, "texts": texts})
        })
        .collect();
    let down = stage.down.is_some() || !stage.held.is_empty();
    fs::write(file, json!({"windows": windows, "down": down}).to_string()).expect("a file");
    code
}

/// The desk, with real task processes and a real way to the AI.
struct Whole {
    life: Life,
    errands: Receiver<Errand>,
    server: Server,
    began: Instant,
    /// How the clock of the desk stood at the beginning.
    first: f64,
}

impl Whole {
    fn new(answers: &[Value]) -> Whole {
        for one in fs::read_dir(folder()).expect("a folder").flatten() {
            _ = fs::remove_file(one.path());
        }
        let server = Server::new(answers.to_vec());
        let settings = json!({
            "cloud_provider": "local", "cloud_models": {"local": "model-1"}, "cloud_endpoints": {"local": server.base}, "local_direct_tasks": true,
            "onboarded": true, "called": "Ada", "agent": "own",
        });
        let (system, errands) = System::new().expect("the world outside");
        let life = Life::with(settings, 1920, 1080, 1.0, |world| world.real = Some(system));
        let first = life.desk.now;
        let mut whole = Whole {
            life,
            errands,
            server,
            began: Instant::now(),
            first,
        };
        let events = whole.life.world.0.borrow().events.clone();
        whole.life.desk.log.live = true;
        whole.life.desk.log.paper = Some(Box::new(move |line| {
            events.borrow_mut().push(json!(["log", line]))
        }));
        whole.life.desk.begin();
        whole.goes_on(1.6); // a task process waits by now
        whole
    }

    /// What the loop of the app does, once.
    fn turn(&mut self) {
        self.life.desk.now = self.first + self.began.elapsed().as_secs_f64();
        while let Ok(errand) = self.errands.try_recv() {
            errand(&mut self.life.desk);
        }
        self.life.answer();
        self.life.desk.tick();
        thread::sleep(Duration::from_millis(2));
    }

    fn goes_on(&mut self, seconds: f64) {
        let end = Instant::now() + Duration::from_secs_f64(seconds);
        while Instant::now() < end {
            self.turn();
        }
    }

    /// Let it go on until this is true, and give how many milliseconds that took.
    fn until(&mut self, what: &str, is: impl Fn(&Whole) -> bool) -> f64 {
        let began = Instant::now();
        while !is(self) {
            assert!(
                began.elapsed().as_secs() < 25,
                "never came: {what}\n{}",
                self.story()
            );
            self.turn();
        }
        began.elapsed().as_secs_f64() * 1000.0
    }

    /// As the user does it: Ctrl+Alt+F, the words, Enter.
    fn write(&mut self, words: &str) {
        let desk = &mut self.life.desk;
        desk.shortcut(2);
        assert_eq!(desk.float.field.shape, Shape::Open);
        desk.input(Part::Field, Input::Focus(true));
        for letter in words.chars() {
            desk.input(Part::Field, Input::Text(letter.into()));
        }
        assert_eq!(desk.float.field.entry.text(), words);
        desk.input(
            Part::Field,
            Input::Key {
                key: Key::Enter,
                shift: false,
                ctrl: false,
            },
        );
        self.turn();
    }

    fn idle(&self) -> bool {
        self.life.desk.tasks.job.is_none() && !self.life.desk.plan.busy()
    }

    fn told(&self) -> String {
        self.life.told()
    }

    fn events(&self) -> Vec<Value> {
        self.life.world.0.borrow().events.borrow().clone()
    }

    fn story(&self) -> String {
        let lines: Vec<String> = self.events().iter().map(ToString::to_string).collect();
        lines.join("\n")
    }

    /// The questions that have arrived at the AI, as text.
    fn asked(&self) -> Vec<String> {
        let last = |one: &Value| {
            one["body"]["messages"]
                .as_array()
                .and_then(|all| all.last().cloned())
                .unwrap_or_default()
        };
        self.server
            .asked()
            .iter()
            .map(|one| match &last(one)["content"] {
                Value::String(text) => text.clone(),
                parts => parts
                    .as_array()
                    .into_iter()
                    .flatten()
                    .filter_map(|part| part["text"].as_str())
                    .collect(),
            })
            .collect()
    }

    /// How the screens of the task processes looked at the end.
    fn screens(&self) -> Vec<Value> {
        fs::read_dir(folder())
            .expect("a folder")
            .flatten()
            .filter(|one| one.path().extension().is_some_and(|kind| kind == "json"))
            .map(|one| {
                serde_json::from_str(&fs::read_to_string(one.path()).expect("a file"))
                    .expect("a screen")
            })
            .collect()
    }

    /// Whether this stands in the notes about what was done on a screen.
    fn did(&self, what: &str) -> bool {
        let texts = fs::read_dir(folder()).expect("a folder").flatten();
        texts
            .filter(|one| one.path().extension().is_some_and(|kind| kind == "txt"))
            .any(|one| {
                fs::read_to_string(one.path())
                    .unwrap_or_default()
                    .contains(what)
            })
    }
}

fn open_notepad_and_write() {
    let mut whole = Whole::new(&[
        json!("now: Write a shopping list\nopen Notepad"),
        json!("type: Milk, bread and six eggs\ndone: Your list is in Notepad."),
        json!("done: Your list is in Notepad."),
    ]);
    whole.write("Open Notepad and write milk, bread and six eggs");
    let first = whole.until("a question to the AI", |all| !all.server.asked().is_empty());
    let end = whole.until("the end", Whole::idle);
    println!(
        "  the AI is asked after {first:.0} ms, and all is done after {:.0} ms",
        first + end
    );
    whole.goes_on(0.3);
    assert_eq!(
        whole.told(),
        "Your list is in Notepad.",
        "{}",
        whole.story()
    );

    // What the AI was asked
    let asked = whole.asked();
    assert!(
        asked[0].contains("Open Notepad and write milk, bread and six eggs"),
        "{}",
        asked[0]
    );
    let guide = whole.server.asked()[0]["body"]["messages"][0]["content"]
        .as_str()
        .unwrap_or("")
        .to_owned();
    assert!(guide.starts_with("You are Freefall."), "{guide:.80}");
    assert!(
        asked[1].contains("Text editor"),
        "it sees Notepad: {}",
        asked[1]
    );

    // What stands on the screen
    let screens = whole.screens();
    assert_eq!(screens.len(), 1, "one task, one process: {screens:?}");
    let paper = screens[0]["windows"]
        .as_array()
        .and_then(|all| all.iter().find(|one| one["exe"] == "notepad.exe"));
    assert_eq!(
        paper.expect("Notepad")["texts"],
        json!(["Milk, bread and six eggs"])
    );
    assert_eq!(screens[0]["down"], false);

    // What the log says
    let story = whole.story();
    for line in [
        "TYPED   Open Notepad and write milk, bread and six eggs",
        "LOOKS",
        "DID     type",
        "END     done",
    ] {
        assert!(story.contains(line), "“{line}” is not in the log:\n{story}");
    }
}

/// The task process works on a long text by now.
fn typing(whole: &mut Whole) {
    whole.write("Write a long story");
    whole.until("letters", |all| all.did("letters"));
}

fn long_story() -> Value {
    json!(format!("type: {}", "Every word of this is typed one after the other, as in a window that takes no text at once. ".repeat(40)))
}

/// Everything is over: no process works, nothing is held down, and the app is ready for the next request.
fn stopped(whole: &mut Whole, name: &str, began: Instant) {
    whole.until("an end of the task", |all| {
        all.idle() && all.life.desk.tasks.job.is_none()
    });
    println!("  {name}: {:.0} ms", began.elapsed().as_secs_f64() * 1000.0);
    assert!(began.elapsed().as_secs_f64() < 1.0, "that took too long");
    for screen in whole.screens() {
        assert_eq!(screen["down"], false, "{name}: something is held down");
    }
}

/// How the user stops it.
type Way = fn(&mut Whole);

fn stop_at_any_moment() {
    // While the AI answers: the shortcut, the round button, and “stop”
    let ways: [(&str, Way); 3] = [
        ("Ctrl+Alt+X while the AI answers", |all| {
            all.life.desk.shortcut(3)
        }),
        ("the round button while the AI answers", |all| {
            all.life.desk.act(Act::StopTask)
        }),
        ("“stop” while the AI answers", |all| {
            all.life.desk.hear("Stop", true)
        }),
    ];
    for (name, way) in ways {
        let mut whole = Whole::new(&[json!({"text": "click New event", "after": 6.0})]);
        whole.write("Create an event");
        whole.until("a question to the AI", |all| !all.server.asked().is_empty());
        whole.goes_on(0.3);
        let began = Instant::now();
        way(&mut whole);
        stopped(&mut whole, name, began);
        assert!(!whole.did("click"), "{name}: it went on");
        // The next request finds a process that waits already
        whole.goes_on(0.8);
        let before = whole.server.asked().len();
        whole.write("Show me today");
        let took = whole.until("the next question", |all| all.server.asked().len() > before);
        println!("  the next request: asked after {took:.0} ms");
        whole.life.desk.shortcut(3);
        whole.until("an end", Whole::idle);
    }
    // While it types
    for (name, way) in ways {
        let name = name.replace("the AI answers", "it types");
        let mut whole = Whole::new(&[long_story()]);
        typing(&mut whole);
        let began = Instant::now();
        way(&mut whole);
        stopped(&mut whole, &name, began);
    }
}

fn words_in_between() {
    let mut whole = Whole::new(&[
        json!({"text": "click Today", "after": 1.5}),
        json!("click New event"),
        json!("done: The new event is open."),
    ]);
    whole.write("Show me today");
    whole.until("a question to the AI", |all| !all.server.asked().is_empty());
    whole.write("No, make a new event");
    whole.until("the end", Whole::idle);
    let asked = whole.asked();
    assert!(asked[1].contains("No, make a new event"), "{}", asked[1]);
    assert!(whole.told().contains("new event"), "{}", whole.story());
    assert!(
        !whole.did("Today"),
        "what they did not want any more was done"
    );
}

fn a_question_and_its_answer() {
    let mut whole = Whole::new(&[
        json!("ask: What shall I write?"),
        json!("open Notepad\ntype: Tea with Asha"),
        json!("done: It is written."),
    ]);
    whole.write("Write a note");
    whole.until("the question", |all| all.told() == "What shall I write?");
    whole.until("a field for the answer", |all| {
        all.life.desk.float.field.shape == Shape::Open
    });
    for letter in "Tea with Asha".chars() {
        whole
            .life
            .desk
            .input(Part::Field, Input::Text(letter.into()));
    }
    whole.life.desk.input(
        Part::Field,
        Input::Key {
            key: Key::Enter,
            shift: false,
            ctrl: false,
        },
    );
    whole.until("the end", |all| all.told() == "It is written.");
    let asked = whole.asked();
    assert!(
        asked[1].contains("What shall I write?") && asked[1].contains("Tea with Asha"),
        "{}",
        asked[1]
    );
    whole.until("the end", Whole::idle);
}

fn a_task_process_that_is_killed() {
    let mut whole = Whole::new(&[long_story()]);
    typing(&mut whole);
    let pid = whole.life.desk.tasks.job.as_ref().and_then(|job| job.pid());
    let pid = pid.expect("a process");
    whole.life.world.0.borrow().events.borrow_mut().clear();
    end(pid);
    whole.until("the end", Whole::idle);
    let story = whole.story();
    assert!(
        story.contains("let go"),
        "keys and buttons are let go of: {story}"
    );
    assert!(
        whole.told().contains("ended before it reported a result"),
        "{}",
        whole.told()
    );
    // The app itself lives on, and does the next thing
    whole.goes_on(1.0);
    let before = whole.server.asked().len();
    whole.write("Show me today");
    whole.until("the next question", |all| all.server.asked().len() > before);
    whole.life.desk.shortcut(3);
    whole.until("an end", Whole::idle);
}

fn the_ai_does_not_answer() {
    let trouble = json!({"status": 500, "text": "no"});
    let mut whole = Whole::new(&vec![trouble; 12]);
    whole.write("Create an event");
    whole.until("the end", Whole::idle);
    whole.goes_on(0.2);
    println!("  it says: {}", whole.told());
    assert!(!whole.told().is_empty(), "{}", whole.story());
    assert!(!whole.did("click"));
}

/// The user signs in with a saved login, and asks something about a page that shows the password. Nobody outside of this PC gets to know it: no
/// question to the AI, no log line, no file, no text on the screen.
fn nobody_is_told_a_password() {
    // SAFETY: the task processes of the test before have ended, and no other thread asks for it now.
    unsafe { env::set_var(SIGNS_IN, "1") };
    let mut whole = Whole::new(&[
        json!("click Sign in #4"),
        json!("done: You are signed in, and it says welcome."),
        json!("done: You are signed in, and it says welcome."),
    ]);
    let mut login = xenode_secrets::Login::new(SITE, "asha@example.com", "aaaa0001".into());
    login.password = PASSWORD.into();
    xenode_secrets::save(
        &xenode_secrets::file(),
        &[login],
        &[],
        &xenode_secrets::OPEN,
    )
    .expect("saved");
    whole.life.world.0.borrow_mut().look = Some(xenode_secrets::Look {
        place: SITE.into(),
        passwords: 1,
        user: true,
        buttons: vec!["Sign in".into()],
        ..Default::default()
    });
    whole.write("Log me in");
    whole.until("an answer", |all| all.idle() && !all.told().is_empty());
    let story = whole.story();
    println!("  it says: {}", whole.told());
    whole.goes_on(0.6);
    // It was really typed, and only into its field
    let typed = whole
        .screens()
        .iter()
        .any(|one| one["windows"][0]["texts"].to_string().contains(PASSWORD));
    assert!(
        typed,
        "it was not filled in: {:?}\n{story}",
        whole.screens()
    );
    assert!(whole.server.asked().is_empty(), "the AI has no part in it");

    // Each task process has a screen of its own here, so this one comes to the page behind the form by a click
    whole.write("Press sign in and tell me what the page says");
    whole.until("a question about the page behind it", |all| {
        all.asked().iter().any(|one| one.contains("Your password"))
    });
    whole.until("the end", Whole::idle);
    whole.goes_on(0.3);
    let asked = json!(whole.server.asked()).to_string();
    assert!(asked.contains("Welcome. You signed in with"), "{asked}");
    for (what, text) in [
        ("a question to the AI", asked),
        ("the log, or a line to a process", whole.story()),
        ("the screen", whole.told()),
    ] {
        let orders: Vec<&str> = text
            .lines()
            .filter(|line| line.contains(PASSWORD))
            .collect();
        assert!(orders.is_empty(), "{what} has it: {orders:?}");
    }
    let mut folders = vec![whole.life.folder.clone()];
    while let Some(folder) = folders.pop() {
        for file in fs::read_dir(folder).expect("a folder").flatten() {
            if file.path().is_dir() {
                folders.push(file.path());
                continue;
            }
            let bytes = fs::read(file.path()).unwrap_or_default();
            let wide: Vec<u8> = PASSWORD.encode_utf16().flat_map(u16::to_le_bytes).collect();
            for some in [PASSWORD.as_bytes(), &wide] {
                let lies = bytes.windows(some.len()).any(|part| part == some);
                assert!(!lies, "it lies in {}", file.path().display());
            }
        }
    }
    // SAFETY: as above.
    unsafe { env::remove_var(SIGNS_IN) };
}

/// End a process of this test, as a crash would do it.
fn end(pid: u32) {
    use windows::Win32::System::Threading::{OpenProcess, PROCESS_TERMINATE, TerminateProcess};
    // SAFETY: a process that this test has started, and a handle that is used at once.
    unsafe {
        let process = OpenProcess(PROCESS_TERMINATE, false, pid).expect("the process");
        TerminateProcess(process, 9).expect("it ends");
        _ = windows::Win32::Foundation::CloseHandle(process);
    }
}

fn main() {
    if env::args().nth(1).as_deref() == Some(TASK) {
        std::process::exit(child());
    }
    if env::var_os("XENODE_NO_CLOCK").is_some() {
        return println!("left out: it looks at the clock, and runs alone later");
    }
    _ = fs::create_dir_all(folder());
    // SAFETY: nothing else runs yet.
    unsafe {
        env::set_var("XENODE_HARMLESS", "1");
        // The task processes find the things of this test, and never those of the user
        env::set_var("XENODE_HOME", common::folder());
    }
    let all: [(&str, fn()); 7] = [
        ("open Notepad and write", open_notepad_and_write),
        ("stop at any moment", stop_at_any_moment),
        ("words in between", words_in_between),
        ("a question and its answer", a_question_and_its_answer),
        (
            "a task process that is killed",
            a_task_process_that_is_killed,
        ),
        ("the AI does not answer", the_ai_does_not_answer),
        ("nobody is told a password", nobody_is_told_a_password),
    ];
    let only = env::args().nth(1).unwrap_or_default();
    let mut many = 0;
    for (name, test) in all {
        if name.contains(&only) || only.starts_with('-') {
            println!("test {name}");
            test();
            many += 1;
        }
    }
    _ = fs::remove_dir_all(folder());
    println!("test result: ok. {many} passed; 0 failed; 0 ignored");
}
