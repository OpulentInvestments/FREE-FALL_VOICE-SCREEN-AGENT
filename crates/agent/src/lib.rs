//! The agent that sees the screen and hears the user. One model gets the user's own words together with the window in front, and decides what they
//! mean. Nothing in here knows a website, or a kind of request.
//!
//! Every click and key is looked at once more before it is sent.
//! - No planner and no fixed route comes before it.
//! - The user may speak at any time. It holds still while they do, and what they say changes what it does next. An answer of the model that was
//!   on its way then is dropped.
//! - What only a picture shows counts as well: a game or a drawing tells Windows nothing about itself.
//! - Windows and tabs that come up by themselves are looked at, not run away from.
#![cfg(windows)]

mod act;
mod ask;
mod chess;
mod click;
mod decide;
pub mod desk;
mod done;
mod effect;
mod fast;
mod go;
pub mod ink;
mod look;
mod order;
mod press;
pub mod quick;
pub mod ready;
#[rustfmt::skip]
mod words;
mod work;
mod write;

pub use desk::{Desk, Parts, Photo, Question, Secret, Silence};
pub use ink::Drawing;
pub use ready::Ahead;
pub use words::LONG;

use desk::Listening;
use serde::Deserialize;
use serde_json::{Map, Value};
use std::{
    collections::{BTreeSet, HashMap, HashSet},
    sync::{Arc, Mutex},
};
use xenode_board::Table;
use xenode_hands::{
    Body, Done, Halt, Line, Outcome,
    ground::Click,
    steps::{Hands, Note},
    world::World,
};
use xenode_lines::listed::{Order, Point};
use xenode_mind::{
    rows::{Rect, Row},
    window::Window,
};
use xenode_screen::{picture::Grey, windows::AI_CHATS};

/// An address that a page or the user has given: its number, the name of the link, the address.
pub type Link = (usize, String, String);

/// What is known from an earlier try, and what the user has set.
#[derive(Clone, Debug, Deserialize)]
#[serde(default)]
pub struct Memo {
    pub story: Vec<String>,
    pub facts: Vec<String>,
    /// About the user, the day and this PC.
    pub context: String,
    /// The language and the letters of what the user reads.
    pub style: String,
    /// What a yes has opened before: programs, and "app:NAME".
    pub permitted: Vec<String>,
    /// Buttons of forms that were handed in without any sign.
    pub silent: Vec<String>,
    pub links: Vec<Link>,
    /// What is drawn over the apps.
    pub ink: Vec<Drawing>,
    /// Where the pointer of the agent is.
    pub home: Option<(i32, i32)>,
    /// Windows whose picture was needed a moment ago.
    pub sighted: Vec<String>,
    /// A game of chess on the screen, as it was known at the end of the last task.
    pub chess: Value,
    /// What is known about the user, as the model has it before it with numbers.
    pub known: Vec<String>,
    /// How messages to other people are written.
    pub writes: String,
    /// What the last page said that was read.
    pub found: String,
    /// It may note things by itself.
    pub learns: bool,
    /// The model may write programs that run at the speed of the screen.
    pub reflexes: bool,
    pub trouble: i32,
}

impl Default for Memo {
    fn default() -> Memo {
        Memo {
            story: vec![],
            facts: vec![],
            context: String::new(),
            style: String::new(),
            permitted: vec![],
            silent: vec![],
            links: vec![],
            ink: vec![],
            home: None,
            sighted: vec![],
            chess: Value::Null,
            known: vec![],
            writes: String::new(),
            found: String::new(),
            learns: true,
            reflexes: true,
            trouble: 0,
        }
    }
}

/// How the user has set it, and how this model is.
#[derive(Clone, Debug, Default)]
pub struct Ways {
    /// A question before everything that sends, pays or deletes.
    pub asks_first: bool,
    /// The picture goes along each time.
    pub always: bool,
    /// How this model counts places in a picture, as the eye test found: "norm1000" is 0 to 1000 across and down. "none": it sees no pictures.
    pub sight: String,
}

/// What comes of one line of the model.
#[derive(Clone, Debug, PartialEq)]
enum Next {
    /// The next line may follow.
    On,
    /// The rest of the answer no longer fits the screen: look and ask anew.
    Again,
    /// The task is over.
    End(Box<Outcome>),
    /// It is carried out, but what follows from it depends on the lines behind it, and they are not there yet.
    Later(Follow),
}

/// What was put off until the whole answer is there.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Follow {
    Then { sure: bool },
    GoOn,
    Always,
}

type Step = Done<Next>;

fn end(out: Outcome) -> Step {
    Ok(Next::End(Box::new(out)))
}

/// The next line may follow when this went well.
fn on_if(good: bool) -> Step {
    Ok(if good { Next::On } else { Next::Again })
}

/// How a window looked: what tells one state from another.
#[derive(Clone, Debug, PartialEq)]
struct Sign {
    hwnd: isize,
    title: String,
    rows: Vec<State>,
}

/// (name, kind, chosen, switched on, value, open, place)
type State = (
    String,
    i32,
    bool,
    Option<i32>,
    Option<String>,
    Option<i32>,
    Rect,
);

/// (how, name, place, screen) of a click.
type Pressed = (String, String, Option<(i32, i32)>, u64);
/// The texts that are in the fields.
type Texts = BTreeSet<(String, String)>;
/// What was saved, sent, paid or deleted: (button, what stands above it, the texts that were in the fields then).
type Given = (String, Option<String>, Texts);

/// How often something was, in the order in which it came first.
#[derive(Clone, Debug)]
struct Counts<K>(Vec<(K, usize)>);

impl<K> Default for Counts<K> {
    fn default() -> Self {
        Counts(vec![])
    }
}

impl<K: PartialEq> Counts<K> {
    fn get(&self, key: &K) -> usize {
        self.0
            .iter()
            .find(|one| one.0 == *key)
            .map_or(0, |one| one.1)
    }

    fn set(&mut self, key: K, many: usize) {
        match self.0.iter_mut().find(|one| one.0 == key) {
            Some(one) => one.1 = many,
            None => self.0.push((key, many)),
        }
    }

    fn add(&mut self, key: K, many: usize) {
        let now = self.get(&key);
        self.set(key, now + many);
    }
}

/// What this answer is about, and what came of it.
#[derive(Clone, Debug, Default)]
struct Turn {
    win: Window,
    rows: Vec<Row>,
    /// What the model saw, with the same numbers.
    listing: Vec<Row>,
    view: Option<Arc<Photo>>,
    orders: Vec<Order>,
    /// The line that is being carried out.
    at: usize,
    /// Something was done, so places may be out of date.
    moved: bool,
    /// The last thing had no effect.
    still: bool,
    agreed: String,
    /// Windows itself has confirmed everything so far.
    sure: bool,
    did: Vec<String>,
    typed: Vec<String>,
    /// All of the answer is there.
    whole: bool,
    rolled: String,
}

/// A long text that is typed while it is being written: where, and how far.
struct Flow {
    kind: &'static str,
    win: Window,
    sent: String,
    newline: &'static [u16],
}

/// (window, title, name, text) of a page.
type Page = (isize, String, String, String);
/// The lines of one answer, and what stood on the screen then.
type Trail = (String, HashSet<(i32, String)>);
/// What a question was about: the window, its list, the number of its picture.
type Seen = (isize, String, Option<usize>);
/// The task, what was seen, and how much trouble there was.
type About = (String, Option<Seen>, i32);

#[derive(Clone, Debug)]
enum Answer {
    Text(String),
    /// It is still to come.
    Token(String),
}

/// What the question on its way is about.
type Asking = (Window, Vec<Row>, Option<Arc<Photo>>);

/// Does something beside the task. In tests it is done at once.
pub type Beside = Arc<dyn Fn(Box<dyn FnOnce() + Send>) + Send + Sync>;

/// (title, whether it is the one in front)
type Tabs = Vec<(String, bool)>;

pub struct Eyes {
    hands: Hands,
    line: Arc<Listening>,
    desk: Arc<dyn Desk>,
    beside: Beside,
    ways: Ways,
    ahead: Ahead,
    task: String,
    context: String,
    style: String,

    // ---- the story
    story: Vec<String>,
    facts: Vec<String>,
    saying: String,
    /// Questions that were asked, and actions that were done.
    asks: usize,
    count: usize,
    doubts: usize,
    trouble: i32,
    /// How much was done when the model last said that it cannot be done.
    stuck: Option<usize>,
    /// How often this screen was seen, and clicks without effect.
    places: HashMap<u64, i32>,
    dead: HashMap<Pressed, usize>,
    spot: u64,
    /// It had to be waited for the app.
    hung: bool,
    /// The app was silent after the last action.
    slow: bool,
    /// What the last check of the result found wrong.
    found: String,
    /// Texts in fields, and those that were saved or sent.
    typed: Vec<(String, String)>,
    taken: HashSet<(String, String)>,
    /// What the last actions did.
    saw: Vec<String>,
    given: Counts<Given>,
    sent: HashSet<String>,
    hinted: usize,
    /// Forms that were handed in without any sign, and their buttons.
    silent: Counts<Given>,
    unsure: BTreeSet<String>,
    /// The folder of the last file that was saved.
    kept_in: String,
    /// What was refused or told once already.
    warned: HashSet<String>,
    known: HashMap<String, bool>,
    /// All is carried out, and only the proof is looked for.
    sought: bool,
    asked_again: bool,
    /// What had worked when a check said that the result is not right.
    worked: Vec<Given>,
    cursor: String,
    options: Vec<String>,
    /// Windows of this task by name. The last one is the one that is worked in.
    been: Vec<(String, isize)>,
    here_now: Option<Page>,
    /// Name and text of the page before this one.
    left: Option<(String, String)>,
    pages: Vec<Page>,
    /// What came of the last click. None when nothing was clicked.
    clicked: Option<Click>,
    waits: usize,
    /// What was typed is written at the end, the old text is still there.
    kept_text: bool,

    // ---- what is seen
    t: Turn,
    turns: usize,
    /// The browser says that the page is still coming.
    loading: bool,
    /// Used when nothing has changed since it was asked.
    answer: Option<(About, Answer)>,
    /// The same from before the user's last words, in case these are not meant for us.
    earlier: Option<(About, Answer)>,
    about: Option<Seen>,
    noted: Option<Note>,
    /// Why what is in front may not be used.
    bare: String,
    /// The window in small, as it was seen last, and before the action that is being looked at.
    shot: Option<Grey>,
    shot0: Option<Grey>,
    /// How large the last picture for the model was.
    size: Option<(i32, i32)>,
    /// The part of the small picture that the pointer is on.
    under: Option<[i32; 4]>,
    /// It changes by itself: a film, an advertisement, a game that runs.
    restless: bool,
    quick: bool,
    /// Only the picture told that something changed.
    pictured: bool,
    /// The last action was a "key" of a game or a "place" in the picture.
    loose: &'static str,
    /// (number, what a window of this task looked like)
    scenes: Vec<(usize, Grey)>,
    typing: bool,
    /// The next look takes more time: something was just opened.
    patient: bool,
    /// The window as it was seen a moment ago, holding still.
    kept: Option<(f64, Window, Vec<Row>)>,
    /// The task and the story before the last words came.
    late: Option<(String, usize)>,
    back_to: Option<(String, usize)>,
    /// The window in front at the last look, what was done by then, and the one that a key is for.
    front: isize,
    counted: usize,
    expect: isize,
    why: String,
    /// Something of the user's was changed: somebody else looks at the result too.
    weighty: bool,
    /// Addresses by their number: they are written by this program, never by the model.
    links: Vec<Link>,
    /// What is drawn over the apps, in pixels of the screen.
    ink: Vec<Drawing>,
    /// Where the agent's own pointer is.
    mine: Option<(i32, i32)>,
    /// How a place of the picture becomes one of the screen: left, top, scale.
    board: (f64, f64, f64),
    /// Keys that are held down for the click that is on its way.
    holding: Vec<&'static str>,
    /// (place, notches) of the scrolling that is on its way.
    wheel: Option<(Option<(i32, i32)>, i32)>,
    /// The taskbar was opened: the window that was in front before, or -1.
    bar: isize,
    /// Something goes on by itself, and is watched.
    following: bool,
    watched: usize,
    /// Places that looked different once already.
    differed: Vec<Point>,
    sights: HashSet<String>,
    asked_to_see: Vec<String>,
    asking: Option<Asking>,
    /// Buttons that no word of the user names, and whether they want them all the same.
    judged: HashMap<(String, String, String), bool>,
    unasked: HashMap<String, usize>,
    /// The ends of the line that was drawn last, while nothing else has happened.
    stroke: Option<(Point, Point)>,
    /// What was drawn in the last answer, and how often nearly the same came again.
    strokes: Vec<(Point, Point)>,
    alike: usize,
    /// What was carried out while the answer was still being written, and how it ended.
    begun: Vec<(Order, Next)>,
    /// The pointer has set out already.
    sets_out: bool,
    flow: Option<Flow>,
    /// Something that the user did not ask for, and that was not done therefore.
    unwished: String,
    /// Where the page of a browser is, on the screen.
    sheet: Option<Rect>,
    /// Where was clicked in this task until now. None once something else was done.
    way: Option<Vec<(i32, i32)>>,
    /// This line and the next one, or the one before, belong to the same picture: nothing has to be looked at in between.
    hurry: bool,
    serial: bool,
    about_them: Vec<String>,
    writes: String,
    rewrote: bool,
    /// What was typed and chosen since something was saved last: field -> value.
    entered: Vec<(String, String)>,
    /// The form as it was -> what was wrong in it, and how often in a row.
    proofs: HashMap<String, String>,
    refuted: usize,
    /// Something was searched, and an answer from that sent back once.
    looked_up: bool,
    checked: bool,
    found_out: String,
    learns: bool,
    /// The model may write programs that run at the speed of the screen, those of this task, and the one that is run from memory right now.
    reflexes: bool,
    moves: Vec<fast::Moved>,
    habit: Option<Value>,
    /// How the first screen of the task looked.
    opening: Option<fast::Opening>,
    /// How much of the story the model has been told already, and what the user has said since.
    known_to: usize,
    lately: Vec<String>,
    /// Actions of this answer that did something.
    good: usize,
    /// The lines of the last answers. The circle in them that the model was told of, and how often it was gone on since.
    trail: Vec<Trail>,
    ring: Option<(Vec<Trail>, usize)>,
    /// The page before the last click, when something is to be opened.
    was_at: String,
    refused_done: usize,
    /// Something was pressed that closes or leaves. Which tabs were gone when that was told last.
    shutting: bool,
    compared: Vec<String>,
    /// The tabs of each browser window, when it was seen first.
    first: Arc<Mutex<Vec<(isize, Tabs)>>>,
    /// Where a browser shows the address of the link under the pointer.
    strip: Option<[i32; 4]>,
    /// A link was just followed.
    led: bool,
    /// What was done without the hands since the user's last words.
    deeds: usize,
    /// How many of their words there were when something was sent last.
    sent_at: Option<usize>,
    held_back: usize,
    /// The last line, when it did not work.
    failed: String,
    /// What was done before the user's last words.
    acted_by: usize,
    questioned: bool,
    start_windows: HashSet<isize>,
    /// Small windows that lie on top of the one in front.
    small: Vec<Window>,
    /// The password fields that were found last.
    seals: Option<(isize, Vec<String>, f64, Vec<Row>)>,
    /// A code out of a message. It stays in this process.
    code: String,
    opened_up: Vec<String>,
    /// A game of chess, as the last task left it, and the board that somebody sits at now.
    chess: Value,
    table: Option<Table>,
    /// The position that an arrow of “chess show” stands for, and what it says.
    shown_for: Option<(u64, String)>,
}

/// What a task needs to begin.
pub struct Start<'a> {
    pub world: Arc<dyn World>,
    pub line: Arc<dyn Line>,
    pub desk: Arc<dyn Desk>,
    pub beside: Beside,
    /// The process of the desk.
    pub own: u32,
    /// The window that was in front when the user began.
    pub focus: isize,
    pub task: &'a str,
    pub memo: Memo,
    pub ways: Ways,
    pub ahead: Ahead,
}

impl Eyes {
    pub fn new(start: Start) -> Eyes {
        let memo = start.memo;
        let line = Arc::new(Listening::new(
            start.line,
            start.desk.clone(),
            start.world.clone(),
        ));
        let body = Body {
            world: start.world,
            line: line.clone(),
            own: start.own,
        };
        let world = body.world.clone();
        for one in &memo.permitted {
            match one.strip_prefix("app:") {
                Some(app) => world.allow(app),
                None => world.permit(one),
            }
        }
        let mut hands = Hands::new(body, start.focus);
        // The user speaks about what is in front, also in a chat with an assistant
        hands.named = xenode_mind::privacy::named_apps(start.task)
            .into_iter()
            .chain(AI_CHATS.iter().map(|one| (*one).to_owned()))
            .collect();
        let sent = memo.story.iter().flat_map(|line| {
            let done = xenode_py::re!(
                r#"^(?:click|double|press \S+ (?:in|on)) "([^"]*)": (?!refused|not done|that did not work)"#
            );
            done.search(line).map(|m| m[1].to_owned())
        });
        let mut eyes = Eyes {
            line,
            desk: start.desk,
            beside: start.beside,
            ways: start.ways,
            ahead: start.ahead,
            task: start.task.to_owned(),
            context: memo.context,
            style: memo.style,
            sent: sent.collect(),
            story: memo.story,
            facts: memo.facts,
            saying: String::new(),
            asks: 0,
            count: 0,
            doubts: 0,
            trouble: memo.trouble,
            stuck: None,
            places: HashMap::new(),
            dead: HashMap::new(),
            spot: 0,
            hung: false,
            slow: false,
            found: String::new(),
            typed: vec![],
            taken: HashSet::new(),
            saw: vec![],
            given: Counts::default(),
            hinted: 0,
            silent: Counts::default(),
            unsure: memo.silent.into_iter().collect(),
            kept_in: String::new(),
            warned: HashSet::new(),
            known: HashMap::new(),
            sought: false,
            asked_again: false,
            worked: vec![],
            cursor: String::new(),
            options: vec![],
            been: vec![],
            here_now: None,
            left: None,
            pages: vec![],
            clicked: None,
            waits: 0,
            kept_text: false,
            t: Turn {
                sure: true,
                ..Turn::default()
            },
            turns: 0,
            loading: false,
            answer: None,
            earlier: None,
            about: None,
            noted: None,
            bare: String::new(),
            shot: None,
            shot0: None,
            size: None,
            under: None,
            restless: false,
            quick: false,
            pictured: false,
            loose: "",
            scenes: vec![],
            typing: false,
            patient: false,
            kept: None,
            late: None,
            back_to: None,
            front: 0,
            counted: 0,
            expect: 0,
            why: String::new(),
            weighty: false,
            links: memo.links,
            ink: memo.ink,
            mine: memo.home,
            board: (0.0, 0.0, 1.0),
            holding: vec![],
            wheel: None,
            bar: 0,
            following: false,
            watched: 0,
            differed: vec![],
            sights: memo.sighted.into_iter().collect(),
            asked_to_see: vec![],
            asking: None,
            judged: HashMap::new(),
            unasked: HashMap::new(),
            stroke: None,
            strokes: vec![],
            alike: 0,
            begun: vec![],
            sets_out: false,
            flow: None,
            unwished: String::new(),
            sheet: None,
            way: Some(vec![]),
            hurry: false,
            serial: false,
            about_them: memo.known,
            writes: memo.writes,
            rewrote: false,
            entered: vec![],
            proofs: HashMap::new(),
            refuted: 0,
            looked_up: false,
            checked: false,
            found_out: memo.found,
            learns: memo.learns,
            reflexes: memo.reflexes,
            moves: vec![],
            habit: None,
            opening: None,
            known_to: 0,
            lately: vec![],
            good: 0,
            trail: vec![],
            ring: None,
            was_at: String::new(),
            refused_done: 0,
            shutting: false,
            compared: vec![],
            first: Arc::default(),
            strip: None,
            led: false,
            deeds: 0,
            sent_at: None,
            held_back: 0,
            failed: String::new(),
            acted_by: 0,
            questioned: false,
            start_windows: world.top_windows().iter().map(|w| w.hwnd).collect(),
            small: vec![],
            seals: None,
            code: String::new(),
            opened_up: vec![],
            chess: memo.chess,
            table: None,
            shown_for: None,
            hands,
        };
        if world.taskbar().2 {
            let hides =
                "The taskbar of Windows hides itself on this PC. “open taskbar” brings it up";
            eyes.context = format!("{}\n{hides}", eyes.context).trim().to_owned();
        }
        eyes
    }

    fn body(&self) -> &Body {
        &self.hands.body
    }

    fn world(&self) -> Arc<dyn World> {
        self.hands.body.world.clone()
    }

    fn check(&self) -> Done<()> {
        self.hands.body.check()
    }

    fn now(&self) -> f64 {
        self.hands.body.now()
    }

    fn sleep(&self, seconds: f64) {
        self.hands.body.sleep(seconds);
    }

    /// The user's own yes or no. For what cannot be told from their words.
    fn permits(&self, what: &str, why: &str) -> bool {
        self.hands.body.line.permit(what, why)
    }

    /// One line of the story that every later question carries.
    fn tell(&mut self, line: impl Into<String>, good: bool) {
        self.story.push(line.into());
        self.trouble += i32::from(!good);
    }

    /// The same, and the screen has to be looked at before anything else is done.
    fn refuse(&mut self, line: impl Into<String>) -> Step {
        self.tell(line, false);
        Ok(Next::Again)
    }

    /// 0: names are enough. After trouble it looks at a picture as well, and thinks longer.
    fn level(&self) -> i32 {
        (self.trouble / 2).min(2)
    }

    fn trace<const N: usize>(&self, stage: &str, more: [(&str, Value); N]) {
        let mut all = xenode_hands::said(more);
        all.insert("stage".into(), stage.into());
        self.hands.body.line.emit("trace", all);
    }

    fn emit<const N: usize>(&self, event: &str, more: [(&str, Value); N]) {
        self.hands.body.emit(event, more);
    }

    fn emit_all(&self, event: &str, more: Map<String, Value>) {
        self.hands.body.line.emit(event, more);
    }

    /// The window that is being worked in, and its list as it was before something is done.
    fn before(&self) -> (Window, Vec<Row>) {
        (self.t.win.clone(), self.t.rows.clone())
    }

    fn texts(&self) -> Texts {
        self.typed.iter().cloned().collect()
    }

    /// Something was done with the hands. What was asked before is about another screen.
    fn did(&mut self) {
        (self.answer, self.earlier) = (None, None);
        self.count += 1;
        self.t.moved = true;
    }
}

/// Why it cannot go on in this window, when that is something the user has to know.
fn for_the_user(problem: &Halt) -> bool {
    matches!(problem, Halt::Unexpected { why, sign_in } if *sign_in || why.contains("does not answer"))
}

/// The first letters of something, as a text of its own.
fn first(text: &str, many: isize) -> String {
    xenode_py::Str::head(text, many).to_owned()
}

/// `value` under this name: at its old place when it is there.
fn put_in(all: &mut Vec<(String, String)>, name: &str, value: &str) {
    match all.iter_mut().find(|one| one.0 == name) {
        Some(one) => value.clone_into(&mut one.1),
        None => all.push((name.to_owned(), value.to_owned())),
    }
}

/// A place as it is written: “640,400”.
fn at_words((x, y): Point) -> String {
    use xenode_py::number::repr;
    let one = |v: f64| {
        if v.fract() == 0.0 {
            format!("{v:.0}")
        } else {
            repr(v)
        }
    };
    format!("{},{}", one(x), one(y))
}
