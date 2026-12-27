//! What the pieces do, by a clock that is turned by hand and with windows that only exist in memory.
#![cfg(windows)]

use serde_json::{Value, json};
use xenode_float::{
    Act, Float, Input,
    entry::Key,
    field::{Part, Shape},
    memory::Memory,
    overlay::{Mode, State},
    stage::{Piece, Shape as Pointer},
};
use xenode_glass::{Point, at, look::Mood};

struct Test {
    float: Float,
    world: Memory,
    now: f64,
}

impl Test {
    fn new() -> Test {
        let world = Memory::new(1920, 1080, 1.0);
        let mut float = Float::new(Box::new(world.clone()));
        float.begin(100.0);
        Test {
            float,
            world,
            now: 100.0,
        }
    }

    /// Let so many seconds go by, in small steps.
    fn wait(&mut self, seconds: f64) {
        let end = self.now + seconds;
        while self.now < end {
            let next = self.float.tick(self.now);
            self.float.flush(self.now);
            self.now = next.max(self.now + 0.001).min(end);
        }
        self.float.tick(self.now);
        self.float.flush(self.now);
    }

    fn arrange(&mut self) {
        self.float.arrange(self.now);
        self.wait(0.5);
    }

    fn shown(&self, piece: Piece) -> bool {
        self.world.shown(piece)
    }

    /// The middle of a part of the field.
    fn part(&self, part: Part) -> Point {
        let parts = self.float.field.parts();
        parts
            .iter()
            .find(|one| one.0 == part)
            .unwrap_or_else(|| panic!("{part:?} is not there"))
            .1
            .centre()
    }

    fn click(&mut self, piece: Piece, at: Point) {
        for what in [
            Input::Move(at),
            Input::Press {
                at,
                times: 1,
                shift: false,
            },
            Input::Release(at),
        ] {
            self.float.input(piece, what, self.now);
        }
        if self.world.0.borrow().focus == Some(Piece::Field) && !self.float.field.focused {
            self.float.input(Piece::Field, Input::Focus(true), self.now);
        }
        self.wait(0.3);
    }

    fn key(&mut self, key: Key) {
        let what = Input::Key {
            key,
            shift: false,
            ctrl: false,
        };
        self.float.input(Piece::Field, what, self.now);
    }

    fn acts(&mut self) -> Vec<Act> {
        std::mem::take(&mut self.float.acts)
    }

    fn ink(&mut self, e: Value) {
        self.float.ink(&e, self.now);
    }

    fn names(&self) -> Vec<&str> {
        self.float
            .overlay
            .things
            .iter()
            .map(|one| one.name.as_str())
            .collect()
    }
}

#[test]
fn nobody_listens_and_the_black_field_stands_there() {
    let mut test = Test::new();
    test.arrange();
    assert!(test.shown(Piece::Pill) && test.shown(Piece::Field) && test.shown(Piece::Catch));
    assert!(!test.shown(Piece::Stop), "there is nothing to stop");
    assert_eq!(test.float.field.shape, Shape::Rest);
    // In the middle at the top of the screen
    let pill = test.world.area(Piece::Pill);
    assert_eq!((pill.x + pill.w / 2, pill.y), (959, 3));
    // Where nothing is painted every click goes through
    let blossom = pill.w as f64 / 2.0;
    assert!(test.world.catches(Piece::Catch, blossom, 30.0));
    assert!(!test.world.catches(Piece::Catch, blossom + 60.0, 30.0));
    assert!(!test.world.catches(Piece::Field, 4.0, 30.0));
    assert!(test.world.catches(
        Piece::Field,
        test.world.area(Piece::Field).w as f64 / 2.0,
        30.0
    ));
}

#[test]
fn it_listens_and_the_pill_stands_there() {
    let mut test = Test::new();
    test.arrange();
    test.float.facts.wanted = true;
    test.float.facts.active = true;
    test.arrange();
    assert_eq!(test.float.field.shape, Shape::None);
    assert!(!test.shown(Piece::Field) && test.shown(Piece::Stop) && test.shown(Piece::Catch));
    test.float
        .say("Open my calendar", Some(Mood::Hearing), test.now);
    test.wait(0.6);
    let (button, pill) = (test.world.area(Piece::Stop), test.float.pill.pill());
    let end = test.world.area(Piece::Pill).x as f64 + pill.right();
    assert!(
        (end - (button.x + button.w) as f64 - 3.0).abs() < 1.5,
        "the button goes with the end of the pill"
    );
    // While it works with the mouse no click lands on any of this but on that button
    test.float.facts.task = true;
    test.arrange();
    assert!(test.shown(Piece::Stop) && !test.shown(Piece::Catch));
    test.click(Piece::Stop, at(11.0, 11.0));
    assert_eq!(test.acts(), [Act::Stopped]);
    assert_eq!(test.world.0.borrow().shapes[&Piece::Stop], Pointer::Hand);
}

#[test]
fn a_click_opens_the_field_and_it_takes_what_is_typed() {
    let mut test = Test::new();
    test.world.0.borrow_mut().front.window = 55;
    test.arrange();
    test.click(Piece::Field, at(238.0, 32.0));
    assert_eq!(test.float.field.shape, Shape::Open);
    assert_eq!(test.world.0.borrow().focus, Some(Piece::Field));
    for one in ["o", "p", "e", "n", " ", "mail"] {
        test.float
            .input(Piece::Field, Input::Text(one.into()), test.now);
    }
    test.wait(0.1);
    test.part(Part::Send);
    test.key(Key::Enter);
    assert_eq!(test.acts(), [Act::Run("open mail".into())]);
    // It was not taken: it stays
    test.float.sent(test.now);
    assert_eq!(test.float.field.shape, Shape::Open);
    // It was taken
    test.float.field.entry.clear();
    test.float.sent(test.now);
    assert_eq!(test.float.field.shape, Shape::Rest);
    assert_eq!(
        test.world.0.borrow().given,
        [55],
        "the keyboard goes back to where it was"
    );
}

#[test]
fn the_buttons_of_the_field() {
    let mut test = Test::new();
    test.arrange();
    let (microphone, gear) = (test.part(Part::Microphone), test.part(Part::Settings));
    test.click(Piece::Field, microphone);
    test.click(Piece::Field, gear);
    assert_eq!(test.acts(), [Act::Microphone, Act::Settings]);
    assert_eq!(test.float.field.shape, Shape::Rest, "they do not open it");
    // Whoever leaves the button before letting go has thought better of it
    let press = Input::Press {
        at: gear,
        times: 1,
        shift: false,
    };
    test.float.input(Piece::Field, press, test.now);
    test.float
        .input(Piece::Field, Input::Release(microphone), test.now);
    assert!(test.acts().is_empty());
}

#[test]
fn leaving_the_open_field() {
    let mut test = Test::new();
    test.arrange();
    test.click(Piece::Field, at(238.0, 32.0));
    // They click somewhere else: it closes, unless something stands in it
    test.float
        .input(Piece::Field, Input::Text("x".into()), test.now);
    test.float
        .input(Piece::Field, Input::Focus(false), test.now);
    test.wait(0.4);
    assert_eq!(test.float.field.shape, Shape::Open);
    test.float.input(Piece::Field, Input::Focus(true), test.now);
    test.key(Key::Back);
    test.float
        .input(Piece::Field, Input::Focus(false), test.now);
    test.wait(0.4);
    assert_eq!(test.float.field.shape, Shape::Rest);
    // Esc closes it as well. When something was asked, no answer is an answer too
    test.float.facts.open_question = true;
    test.float.open("Your answer", test.now);
    assert_eq!(test.float.field.hint, "Your answer");
    test.key(Key::Escape);
    assert_eq!(test.acts(), [Act::StopTask]);
    assert_eq!(test.float.field.shape, Shape::Rest);
    assert_eq!(test.float.field.hint, "Ask or type");
}

#[test]
fn the_shortcut_opens_and_closes() {
    let mut test = Test::new();
    test.arrange();
    test.float.type_something(test.now);
    test.float.input(Piece::Field, Input::Focus(true), test.now);
    assert_eq!(test.float.field.shape, Shape::Open);
    test.float.type_something(test.now);
    assert_eq!(test.float.field.shape, Shape::Rest);
    // Also when it was put away
    test.float.put_away(true, test.now);
    assert!(!test.shown(Piece::Pill) && !test.shown(Piece::Field));
    test.float.type_something(test.now);
    assert!(test.shown(Piece::Pill) && test.shown(Piece::Field));
}

#[test]
fn a_question_has_two_buttons() {
    let mut test = Test::new();
    test.arrange();
    test.float.facts.asks = true;
    test.float
        .present("Send it to Asha. Say “yes” or “no”.", true, test.now);
    test.arrange();
    assert_eq!(test.float.field.shape, Shape::Ask);
    let (question, buttons) = (
        test.world.area(Piece::Caption),
        test.world.area(Piece::Field),
    );
    let end = question.y as f64 + test.float.caption.capsule().bottom();
    assert!(
        (buttons.y as f64 + 16.0 - end - 9.0).abs() <= 1.0,
        "the question stands above its buttons"
    );
    let yes = test.part(Part::Yes);
    test.click(Piece::Field, yes);
    assert_eq!(test.acts(), [Act::Answer(true)]);
    test.float.facts.asks = false;
    test.arrange();
    assert_eq!(test.float.field.shape, Shape::Rest);
    assert!(
        !test.shown(Piece::Caption),
        "the question makes room at once"
    );
}

#[test]
fn an_answer_can_be_read_and_goes() {
    let mut test = Test::new();
    test.arrange();
    test.float.present("Saved.", true, test.now);
    test.wait(4.5);
    assert!(test.shown(Piece::Caption));
    test.wait(1.0);
    assert!(!test.shown(Piece::Caption));
    // A longer one stays longer
    let long =
        "This is a longer answer with some more words, so that it takes a while to read all of it.";
    test.float.present(long, true, test.now);
    test.wait(9.0);
    assert!(test.shown(Piece::Caption));
    test.wait(2.0);
    assert!(!test.shown(Piece::Caption));
    // A question stays until it is answered
    test.float.stay("Which one do you mean?", test.now);
    test.wait(60.0);
    assert!(test.shown(Piece::Caption));
    test.float.stay("", test.now);
    test.wait(1.5);
    assert!(!test.shown(Piece::Caption));
}

#[test]
fn it_steps_aside_for_a_click() {
    let mut test = Test::new();
    test.arrange();
    test.float.dodge(test.now);
    test.wait(0.2);
    assert!(!test.shown(Piece::Field) && !test.shown(Piece::Catch) && !test.shown(Piece::Stop));
    assert!(test.shown(Piece::Pill), "no click lands on it anyway");
    test.wait(1.2);
    assert!(test.shown(Piece::Field) && test.shown(Piece::Catch));
}

#[test]
fn nothing_lies_over_a_film() {
    let mut test = Test::new();
    test.arrange();
    test.world.0.borrow_mut().front.film = true;
    test.wait(0.5);
    assert!(!test.shown(Piece::Pill) && !test.shown(Piece::Field) && !test.shown(Piece::Catch));
    // Unless somebody wants something from it
    test.float.facts.wanted = true;
    test.wait(0.5);
    assert!(test.shown(Piece::Pill));
}

#[test]
fn what_windows_would_show_in_pictures_is_not_shown() {
    let mut test = Test::new();
    test.world.0.borrow_mut().protects = false;
    test.arrange();
    test.wait(1.0);
    assert!(!test.shown(Piece::Pill) && !test.shown(Piece::Field));
    // The PC is unlocked again
    test.world.0.borrow_mut().protects = true;
    test.wait(1.0);
    assert!(test.shown(Piece::Pill) && test.shown(Piece::Field));
}

#[test]
fn something_is_drawn_changed_and_erased() {
    let mut test = Test::new();
    test.arrange();
    test.ink(json!({"kind": "circle", "name": "ring", "x": 800, "y": 500, "radius": 60, "color": "red", "width": 4}));
    test.ink(json!({"kind": "text", "name": "ring-word", "x": 800, "y": 420, "text": "here", "size": 30, "color": "blue"}));
    assert_eq!(test.float.overlay.mode, Mode::Home);
    test.wait(0.1);
    assert!(test.shown(Piece::Glass(0)) && test.float.overlay.away());
    test.wait(2.5);
    assert_eq!(test.names(), ["ring", "ring-word"]);
    let picture = test.world.picture(Piece::Glass(0)).expect("it was painted");
    let dot = |x: usize, y: usize| picture.dots[y * 1920 + x];
    assert_eq!(dot(860, 500), 0xfff0_143c, "the ring is there");
    assert_eq!(dot(800, 500), 0, "and nothing in it");
    let told = test.float.told();
    assert_eq!(
        (told[0]["name"].as_str(), told[0]["x"].as_i64()),
        (Some("ring"), Some(800))
    );
    assert_eq!(
        (told[1]["text"].as_str(), told[1]["color"].as_str()),
        (Some("here"), Some("#1467d8"))
    );
    // Another colour: it stays where it is, and is not told twice
    test.ink(json!({"kind": "circle", "name": "ring", "x": 800, "y": 500, "radius": 60, "color": "green", "width": 4}));
    test.wait(1.5);
    assert_eq!(test.names(), ["ring", "ring-word"]);
    assert_eq!(test.float.told()[0]["color"], "#1fa84a");
    // A name stands for everything that begins like it
    test.ink(json!({"do": "erase", "name": "ring"}));
    test.wait(0.4);
    assert!(test.names().is_empty() && test.float.told().is_empty());
}

#[test]
fn the_answer_on_the_screen_can_be_changed() {
    let mut test = Test::new();
    test.arrange();
    test.float.present("Three o'clock.", true, test.now);
    test.wait(1.0);
    assert_eq!(test.float.told()[0]["name"], "answer");
    let (x, y) = (
        test.float.told()[0]["x"].clone(),
        test.float.told()[0]["y"].clone(),
    );
    test.ink(json!({"kind": "text", "name": "answer", "x": x, "y": y, "text": "Three o'clock.", "size": 17,
        "color": "red", "capsule": true}));
    test.wait(1.5);
    assert!(
        !test.shown(Piece::Caption),
        "from now on it is something drawn"
    );
    assert_eq!(test.float.told().len(), 1);
    assert_eq!(test.float.told()[0]["color"], "#f0143c");
}

#[test]
fn esc_clears_the_screen_but_not_during_a_task() {
    let mut test = Test::new();
    test.arrange();
    test.ink(json!({"kind": "box", "name": "b", "x": 500, "y": 500, "w": 100, "h": 50}));
    test.wait(1.0);
    test.float.facts.task = true;
    test.world.0.borrow_mut().escape = true;
    test.wait(0.1);
    test.world.0.borrow_mut().escape = false;
    test.wait(0.1);
    assert_eq!(
        test.names(),
        ["b"],
        "a task presses this key itself, to close a menu"
    );
    test.float.facts.task = false;
    test.float.facts.confirmation = true;
    test.world.0.borrow_mut().escape = true;
    test.wait(0.3);
    assert!(test.names().is_empty());
    assert_eq!(test.acts(), [Act::Refuse], "and it is never a yes");
}

#[test]
fn the_pointer_of_windows_is_given_back() {
    let mut test = Test::new();
    test.arrange();
    test.float.state(State::Working, test.now);
    test.float
        .fly(&json!({"x": 900, "y": 600, "verb": "click"}), test.now);
    assert!(test.world.0.borrow().dressed && test.float.overlay.mode == Mode::Hand);
    test.world.0.borrow_mut().pointer = at(900.0, 600.0);
    test.wait(1.0);
    test.float.state(State::Idle, test.now);
    let world = test.world.0.borrow();
    assert!(!world.dressed);
    assert_eq!(world.moved, [(300, 400)], "where the user had left it");
    drop(world);
    assert_eq!(test.float.overlay.mode, Mode::Rest);
    // After some time without work the drawn one goes home
    test.wait(46.0);
    assert_eq!(test.float.overlay.mode, Mode::Home);
}

#[test]
fn the_user_takes_the_mouse() {
    let mut test = Test::new();
    test.arrange();
    test.float.state(State::Working, test.now);
    test.float
        .fly(&json!({"x": 900, "y": 600, "verb": "click"}), test.now);
    test.world.0.borrow_mut().pointer = at(940.0, 640.0);
    test.wait(0.6);
    let world = test.world.0.borrow();
    assert!(
        !world.dressed && world.moved.is_empty(),
        "it stays where the user has it"
    );
}

#[test]
fn a_slow_click_waits_for_the_drawn_pointer() {
    let mut test = Test::new();
    test.arrange();
    test.float
        .fly(&json!({"x": 900, "y": 600, "flight": 7}), test.now);
    assert!(test.acts().is_empty());
    test.wait(1.0);
    assert_eq!(
        test.acts(),
        [Act::Send(json!({"cmd": "landed", "id": 7, "ok": true}))]
    );
    test.float
        .fly(&json!({"x": 100, "y": 100, "flight": 8}), test.now);
    test.float.clear();
    assert_eq!(
        test.acts(),
        [Act::Send(json!({"cmd": "landed", "id": 8, "ok": false}))]
    );
}

#[test]
fn a_ring_before_something_is_sent() {
    let mut test = Test::new();
    test.arrange();
    test.float.ring(
        &json!({"x": 1900, "y": 20, "text": "Sending", "seconds": 1.0}),
        test.now,
    );
    test.wait(0.5);
    assert!(test.shown(Piece::Glass(0)));
    test.wait(1.0);
    assert!(!test.shown(Piece::Glass(0)), "it goes by itself");
}

#[test]
fn less_movement_is_respected() {
    let mut test = Test::new();
    test.float.wear.reduce = true;
    test.arrange();
    test.float.facts.active = true;
    test.float.arrange(test.now);
    assert_eq!(
        (test.float.field.shape, test.shown(Piece::Field)),
        (Shape::None, false),
        "at once"
    );
    test.float
        .say("Reading a long page", Some(Mood::Working), test.now);
    assert_eq!(test.float.pill.wide, test.float.pill.aim);
    test.float.present("Saved.", true, test.now);
    test.float.flush(test.now);
    assert!(test.float.caption.visible);
}

#[test]
fn the_end_leaves_nothing_behind() {
    let mut test = Test::new();
    test.arrange();
    test.float
        .fly(&json!({"x": 900, "y": 600, "verb": "click"}), test.now);
    test.wait(0.2);
    test.float.end();
    assert!(!test.world.0.borrow().dressed);
    assert!(test.world.0.borrow().windows.values().all(|one| !one.shown));
}
