//! The user closes the Python app for good: what they have there is here, and as long as it runs, nobody gets in the way of the other.
#![cfg(windows)]

mod common;

use base64::{Engine, engine::general_purpose::STANDARD};
use common::Life;
use serde_json::{Value, json};
use std::{
    fs, io,
    path::{Path, PathBuf},
    sync::{Arc, Mutex},
};
use xenode_desk::{moving::first, store::Settings, window::Page};
use xenode_float::{Input, stage::Piece};
use xenode_glass::at;
use xenode_kit::{item::Item, sheet::id, voice};
use xenode_moving::{Before, Old, Real, Taken, Thing};

/// An old app that does what the test wants.
#[derive(Default)]
struct Pretend(Mutex<Now>);

#[derive(Default)]
struct Now {
    old: Option<Old>,
    runs: bool,
    starts: bool,
    borrowed: u64,
    full: bool,
    settings: Value,
    taken: Taken,
    shown: Option<Option<PathBuf>>,
    did: Vec<&'static str>,
}

impl Pretend {
    fn new(now: Now) -> Arc<Pretend> {
        Arc::new(Pretend(Mutex::new(now)))
    }

    fn set(&self, change: impl FnOnce(&mut Now)) {
        change(&mut self.0.lock().expect("now"));
    }

    fn did(&self) -> Vec<&'static str> {
        std::mem::take(&mut self.0.lock().expect("now").did)
    }
}

impl Before for Pretend {
    fn find(&self) -> Option<Old> {
        self.0.lock().expect("now").old.clone()
    }
    fn runs(&self) -> bool {
        self.0.lock().expect("now").runs
    }
    fn starts(&self) -> bool {
        self.0.lock().expect("now").starts
    }
    fn rests(&self) -> io::Result<()> {
        let mut now = self.0.lock().expect("now");
        now.did.push("rests");
        now.starts = false;
        Ok(())
    }
    fn take(&self, _: &Old) -> Taken {
        let mut now = self.0.lock().expect("now");
        now.did.push("take");
        let mut taken = std::mem::take(&mut now.taken);
        taken.settings = now.settings.as_object().cloned().unwrap_or_default();
        taken
    }
    fn borrowed(&self, _: &Old) -> u64 {
        self.0.lock().expect("now").borrowed
    }
    fn bring(&self, _: &Old) -> io::Result<()> {
        let mut now = self.0.lock().expect("now");
        now.did.push("bring");
        if now.full {
            return Err(io::ErrorKind::StorageFull.into());
        }
        now.borrowed = 0;
        Ok(())
    }
    fn choose(&self, _: &str) -> Option<Option<PathBuf>> {
        let mut now = self.0.lock().expect("now");
        now.did.push("choose");
        now.shown.clone()
    }
}

fn there() -> Old {
    Old {
        app: Some("C:/old".into()),
        ..Old::default()
    }
}

fn some(all: &[(Thing, usize)]) -> Taken {
    let mut taken = Taken::default();
    for (what, many) in all {
        taken.note(*what, Ok(*many));
    }
    taken
}

/// A desk that is set up and may work.
fn life(more: Value) -> Life {
    let mut s = json!({"onboarded": true, "plan": "key", "cloud_provider": "openai", "openai_direct_tasks": true});
    for (name, value) in more.as_object().into_iter().flatten() {
        s[name] = value.clone();
    }
    Life::new(s)
}

/// What stands on the page that is open, with its buttons.
fn texts(life: &Life) -> String {
    let sheet = &life.desk.window.as_ref().expect("a window").sheet;
    let buttons = sheet.placed().iter().filter_map(|one| match &one.item {
        Item::Button(one) => Some(format!("[{}]", one.title)),
        _ => None,
    });
    voice::texts(sheet)
        .into_iter()
        .chain(buttons)
        .collect::<Vec<_>>()
        .join(" | ")
}

fn click(life: &mut Life, name: &str) {
    let window = life.desk.window.as_mut().expect("a window");
    window.sheet.show(name); // as somebody would scroll to it
    let sheet = &life.desk.window.as_ref().expect("a window").sheet;
    let one = sheet
        .placed()
        .iter()
        .find(|one| id(&one.item) == Some(name));
    let one = one.unwrap_or_else(|| panic!("no {name}"));
    let c = one.area.fine().centre();
    let place = at(
        c.x,
        c.y - if one.inside { sheet.scroll as f64 } else { 0.0 },
    );
    let press = Input::Press {
        at: place,
        times: 1,
        shift: false,
    };
    for what in [Input::Move(place), press, Input::Release(place)] {
        life.desk.input(Piece::Sheet, what);
    }
    life.wait(0.1);
}

// ---- the first start

#[test]
fn the_settings_of_the_live_app_are_ours_from_the_first_start_on() {
    let file =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../migration/fixtures/old-things.json");
    let text = fs::read_to_string(file).expect("the scenes");
    let all: Vec<Value> = serde_json::from_str(&text).expect("the scenes");
    let life = life(json!({})); // it keeps the folder for itself
    let place = xenode_home::folder().join("old");
    for scene in &all {
        let title = scene["title"].as_str().expect("a title");
        _ = fs::remove_dir_all(xenode_home::folder());
        life.write("old/app/FreefallDesk.pyw", "");
        for (name, content) in scene["files"].as_object().expect("files") {
            let bytes = match content {
                Value::String(text) => text.clone().into_bytes(),
                other => STANDARD
                    .decode(other["base64"].as_str().expect("bytes"))
                    .expect("bytes"),
            };
            let file = place.join(name);
            fs::create_dir_all(file.parent().expect("a folder")).expect("a folder");
            fs::write(file, bytes).expect("written");
        }
        let old = Real::invented(place.clone());
        let mut s = Settings::load();
        assert_eq!(s, Settings::default(), "{title}: nothing is here yet");
        let taken = first(&old, &mut s);
        let theirs = scene["knows"]["settings"].as_object().expect("settings");
        assert_eq!(s, Settings::new(theirs), "{title}");
        assert_eq!(Settings::load(), s, "{title}: they are kept");
        let told = taken.map(|taken| taken.told()).unwrap_or_default();
        let settings = scene["files"]["app/desk-settings.json"].is_string();
        let broken = title.starts_with("the settings") && title.ends_with("as well");
        assert_eq!(
            told.contains("I took over from the old app: your settings"),
            settings && !broken,
            "{title}: {told}"
        );
        assert_eq!(
            told.contains("I left out your settings: that file is damaged."),
            broken,
            "{title}: {told}"
        );
        // The next start takes nothing more
        let again = first(&old, &mut s)
            .map(|taken| taken.new)
            .unwrap_or_default();
        assert_eq!(again, [], "{title}");
    }
}

#[test]
fn it_happens_once_and_only_when_nothing_is_set_up() {
    let life = life(json!({}));
    let old = Pretend::new(Now {
        old: Some(there()),
        settings: json!({"onboarded": true, "called": "Ada"}),
        taken: some(&[(Thing::Keys, 2)]),
        ..Now::default()
    });
    let mut s = Settings::new(json!({"onboarded": true}).as_object().expect("settings"));
    assert_eq!(first(&*old, &mut s), None);
    assert!(old.did().is_empty(), "it is not even asked");
    let mut s = Settings::default();
    let taken = first(&*old, &mut s).expect("something");
    assert_eq!(taken.new, [(Thing::Settings, 2), (Thing::Keys, 2)]);
    assert_eq!((s.text("called"), s.on("onboarded")), ("Ada", true));
    old.set(|now| now.old = None);
    assert_eq!(first(&*old, &mut Settings::default()), None);
    drop(life);
}

#[test]
fn one_line_says_what_came() {
    let mut life = life(json!({}));
    life.desk.log.live = true;
    let taken = some(&[(Thing::Settings, 30), (Thing::Logins, 2)]);
    life.desk
        .meet_old(Pretend::new(Now::default()), Some(taken), true);
    life.wait(1.5);
    assert_eq!(
        life.told(),
        "I took over from the old app: your settings and your logins."
    );
    let keys: Vec<usize> = life
        .world
        .0
        .borrow()
        .shortcuts
        .iter()
        .map(|one| one.0)
        .collect();
    assert_eq!(
        keys,
        [1, 2, 3],
        "it does not run, so the shortcuts are ours"
    );
    let folder = xenode_desk::log::folder();
    let file = fs::read_dir(folder)
        .expect("a log")
        .flatten()
        .next()
        .expect("a log");
    let log = fs::read_to_string(file.path()).expect("a log");
    assert!(
        log.contains("TOOK    from the old app: Settings 30, Logins 2"),
        "{log}"
    );
}

#[test]
fn during_the_welcome_it_waits() {
    let mut life = Life::new(json!({"plan": "key", "cloud_provider": "openai"}));
    let taken = some(&[(Thing::Memory, 3)]);
    life.desk
        .meet_old(Pretend::new(Now::default()), Some(taken), true);
    life.desk.begin();
    life.wait(5.0);
    assert!(matches!(
        life.desk.window.as_ref().expect("the welcome").page,
        Page::Welcome(_)
    ));
    assert!(!life.told().contains("old app"));
}

// ---- both of them run

#[test]
fn while_the_old_one_runs_the_shortcuts_are_its_own() {
    let mut life = life(json!({"gemini_live_start": true, "talk_key": 75}));
    let old = Pretend::new(Now {
        runs: true,
        ..Now::default()
    });
    life.desk.meet_old(old.clone(), None, true);
    assert!(!life.desk.is_alone());
    life.wait(20.0);
    assert!(
        life.told().starts_with("The old app is still running"),
        "{}",
        life.told()
    );
    assert!(
        life.world.0.borrow().shortcuts.is_empty(),
        "none is asked for"
    );
    assert!(!(life.desk.listener.wanted || life.desk.listener.active));
    // It is closed
    old.set(|now| now.runs = false);
    life.wait(4.0);
    assert!(life.desk.is_alone());
    assert_eq!(
        life.told(),
        "The old app is closed. The shortcuts and the microphone are mine now."
    );
    let first = life.world.0.borrow().shortcuts.clone();
    assert_eq!(
        first,
        [(1, 75), (2, 70), (3, 88)],
        "the user's own key stays"
    );
    assert!(life.desk.listener.wanted, "that is how the user has set it");
}

#[test]
fn it_does_not_listen_before_the_user_wants_it() {
    let mut life = life(json!({"gemini_live_start": false}));
    let old = Pretend::new(Now {
        runs: true,
        ..Now::default()
    });
    life.desk.meet_old(old.clone(), None, true);
    life.wait(5.0);
    old.set(|now| now.runs = false);
    life.wait(5.0);
    assert!(life.desk.is_alone() && !life.desk.listener.wanted);
    // Whoever turns it on by hand while the other one runs wants it like that
    old.set(|now| now.runs = true);
    life.wait(5.0);
    assert!(life.told().starts_with("The old app is still running"));
    life.desk.toggle_microphone();
    life.wait(10.0);
    assert!(life.desk.listener.wanted);
}

#[test]
fn it_comes_later_and_nothing_is_done_twice() {
    // Windows starts both, and this one was quicker
    let mut life = life(json!({"gemini_live_start": false}));
    let old = Pretend::new(Now::default());
    life.desk.meet_old(old.clone(), None, true);
    life.desk.toggle_microphone();
    life.wait(5.0);
    assert!(life.desk.listener.wanted);
    old.set(|now| now.runs = true);
    life.wait(5.0);
    assert!(!(life.desk.listener.wanted || life.desk.listener.active));
    assert!(
        life.told()
            .starts_with("The old app runs as well now, so I stopped listening")
    );
    old.set(|now| now.runs = false);
    life.wait(5.0);
    assert!(life.desk.listener.wanted, "it goes on where it was");
}

#[test]
fn a_test_takes_no_shortcuts() {
    let mut life = life(json!({}));
    let old = Pretend::new(Now {
        runs: true,
        ..Now::default()
    });
    life.desk.meet_old(old.clone(), None, false);
    old.set(|now| now.runs = false);
    life.wait(5.0);
    assert!(life.desk.is_alone() && life.world.0.borrow().shortcuts.is_empty());
}

// ---- in the settings

#[test]
fn without_an_old_app_the_page_is_as_it_was() {
    let mut life = life(json!({}));
    life.desk.open_settings("About");
    life.wait(0.5);
    let before = texts(&life);
    assert!(!before.contains("old app"));
    life.desk.meet_old(Pretend::new(Now::default()), None, true);
    life.desk.open_settings("General");
    life.desk.open_settings("About");
    life.wait(0.5);
    assert_eq!(texts(&life), before);
}

#[test]
fn everything_about_it_is_on_one_page() {
    let mut life = life(json!({"called": "Ada", "look": "light"}));
    let old = Pretend::new(Now {
        old: Some(there()),
        starts: true,
        borrowed: 1_410_453_952,
        settings: json!({"called": "Chitti", "look": "dark", "colors": "rose"}),
        taken: some(&[(Thing::Keys, 2)]),
        ..Now::default()
    });
    life.desk.meet_old(old.clone(), None, true);
    life.desk.open_settings("About");
    life.wait(0.5);
    if let Some(folder) = std::env::var_os("XENODE_SHOW_IN") {
        // To look at: the Python app has no such rows
        let picture = life.stage.picture(xenode_float::stage::Piece::Sheet);
        let picture = picture.expect("a picture");
        let dots = xenode_fixtures::pictures::on_ground(&picture.dots, [255; 3]);
        let file = std::path::Path::new(&folder).join("about-with-the-old-app.png");
        xenode_fixtures::pictures::write(file, picture.wide as usize, &dots);
    }
    let now = texts(&life);
    for part in [
        "The old app",
        "Your things from there",
        "Settings, keys, memory, words and logins. What you have here stays.",
        "Speech and reading",
        "1.4 GB are still used from its folder. Copy them before you delete it.",
        "It starts with Windows",
    ] {
        assert!(now.contains(part), "{part}\n{now}");
    }
    assert!(!now.contains("[Choose its folder]"));

    click(&mut life, "old/take");
    assert_eq!(old.did(), ["take"]);
    assert_eq!(life.desk.s.text("called"), "Ada", "what is set here stays");
    assert_eq!(
        (life.desk.s.text("look"), life.desk.s.text("colors")),
        ("light", "rose")
    );
    assert_eq!(life.desk.theme.set, "rose");
    assert!(texts(&life).contains("I took over from the old app: your settings and your keys."));
    click(&mut life, "old/take");
    assert!(texts(&life).contains("Everything from the old app is here already."));

    click(&mut life, "old/rest");
    assert_eq!(old.did(), ["take", "rests"]);
    assert!(!texts(&life).contains("It starts with Windows"));

    old.set(|now| now.full = true);
    click(&mut life, "old/copy");
    assert!(texts(&life).contains("There is not enough room on this disk"));
    old.set(|now| now.full = false);
    click(&mut life, "old/copy");
    assert_eq!(old.did(), ["bring", "bring"]);
    let now = texts(&life);
    assert!(
        now.contains("The large files are here now.") && !now.contains("1.4 GB"),
        "{now}"
    );
}

#[test]
fn it_can_be_shown_when_it_is_not_found() {
    let mut life = life(json!({}));
    life.desk.listener.wanted = true;
    let old = Pretend::new(Now::default());
    life.desk.meet_old(old.clone(), None, true);
    assert!(
        life.desk
            .mine("Take over my settings from the old app, please.")
    );
    life.wait(0.5);
    assert_eq!(
        life.told(),
        "I can't find the old app on this PC. Show me its folder."
    );
    assert!(texts(&life).contains("[Choose its folder]"));
    // Closed without a choice, then another folder, then the right one
    click(&mut life, "old/folder");
    assert!(texts(&life).contains("Show me its folder."));
    old.set(|now| now.shown = Some(None));
    click(&mut life, "old/folder");
    assert!(texts(&life).contains("The old app is not in that folder."));
    old.set(|now| {
        now.shown = Some(Some("C:/old".into()));
        now.old = Some(there());
        now.taken = some(&[(Thing::Words, 1)]);
    });
    click(&mut life, "old/folder");
    assert!(texts(&life).contains("I took over from the old app: your words."));
    assert_eq!(
        xenode_home::elsewhere(),
        [PathBuf::from("C:/old")],
        "it is known from now on"
    );
    assert_eq!(old.did(), ["choose", "choose", "choose", "take"]);
}

#[test]
fn by_voice() {
    let mut life = life(json!({}));
    let old = Pretend::new(Now {
        old: Some(there()),
        starts: true,
        ..Now::default()
    });
    life.desk.meet_old(old.clone(), None, true);
    for said in [
        "Take over my things from the old app.",
        "Please take over everything from the old app",
        "Import my settings and passwords from the old Freefall",
        "Bring my things over from the python app",
        "copy it from the old version",
        "Take over from the old app",
    ] {
        assert!(life.desk.mine(said), "{said}");
        life.wait(0.1);
        assert_eq!(old.did(), ["take"], "{said}");
        assert!(life.told().contains("is here already"), "{said}");
    }
    assert!(
        life.desk
            .mine("Don't start the old app with Windows any more")
    );
    assert_eq!(old.did(), ["rests"]);
    for said in [
        "Copy the text from the old app and paste it",
        "Take over",
        "Import the photos from my camera",
        "Open the old app",
        "Take my message from the other window",
        "Turn off the old app", // Windows does not start it any more, so this is something else
    ] {
        assert!(!life.desk.mine(said), "{said}");
    }
    assert!(old.did().is_empty());
}
